//! Relating classes, interfaces, enumerations, data types and primitive types: associations, generalizations,
//! dependencies and interface realizations drawn between them, an association's ends set (role, multiplicity, navigability, aggregation),
//! any of them reconnected to another class, and the relationships that touch a class listed so
//! removing the class can say them and take them along.
//!
//! An association owns both its ends; navigability is marked by the association listing the end
//! as navigable, so relating classes never changes a class's attributes (owner decision). A new
//! association is a plain line: no roles, no multiplicities, navigable to neither end (owner
//! decision); a directed one is navigable to its second class only. Aggregation and composition sit on the
//! part's end, the line drawn from the whole to the part, and the diamond shows at the whole.
//!
//! What would make the model wrong is refused with a reason before anything changes: an interface
//! that specializes anything but an interface, a class that specializes an interface, an
//! enumeration that specializes anything but an enumeration or is specialized by anything else, a
//! data type that specializes anything but a data type or is specialized by anything else, a
//! primitive type likewise, a built-in type that would specialize anything, an
//! association to or from an enumeration, a data type or a primitive type (whose values are no
//! instances to link), a classifier
//! that specializes itself, directly or round a cycle, a classifier that specializes a final one (UML's
//! `isFinalSpecialization`, set with `uml.classifier.set`), the same generalization twice, both ends of an association aggregating, a composition whose whole's end allows more
//! than one, two ends of one association with the same role, and an interface realization from
//! anything but a class, to anything but an interface, or from a class to an interface it realizes
//! already. A realization is owned by its implementing class, as UML has it.
//!
//! A classifier of any kind may be made final (AR-137): nothing may specialize it then, so a new
//! generalization to it, or one whose general end moves onto it, is refused; it is made final only
//! while nothing specializes it, the refusal naming the classifiers that do. Clearing it changes
//! nothing else. It is UML's `isFinalSpecialization`, apart from a leaf element's `isLeaf`.
//!
//! A classifier, a property or an operation may be made leaf (AR-138), UML's `isLeaf`: nothing
//! may redefine it then. It is made leaf only while nothing redefines it, the refusal naming what
//! does ([`leaf_problem`]); a property that would redefine a leaf one is refused by the modifiers'
//! rules. Clearing it changes nothing else. A classifier's is set with `uml.classifier.set`, a
//! property's with the attribute commands and `uml.association.set-end`, an operation's with the
//! operation commands.
//!
//! A dependency (AR-696) joins two packages or classifiers in any mix, client to supplier; any
//! other end is refused as the wrong end, and a cycle is allowed. A package client owns its
//! dependencies, else the client's home package does, and a new client takes one along. Two ends,
//! no dependency on itself and both ends in one model are Archforge's own rules, not UML's.
//!
//! An association class (AR-125) is one element, UML's AssociationClass: a class and an
//! association at once. It is made between two classes as a plain association is, owning both its
//! ends, and its ends are set and reconnected as an association's are; it has attributes and
//! operations as a class has (`members`), and it is named among its package's classifiers. Its ends
//! are classes only: an interface, an enumeration, a data type or a primitive type is refused, and
//! so is the association class itself. As the class it is, it implements interfaces and takes
//! part in other relationships; nothing specializes it, since a plain class may not specialize an
//! association class in UML and another association class would bind its ends to these.

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Facts, Params, Reason, expected_revision, expected_revision_if_given};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{
    a_what, classifier_of, fail, id_of, name_of, packaged_visibility, refuse, refuse_for, refuse_unseen, set_name, set_packaged_visibility, text,
    uuid_of, what,
};
use crate::matches::{Kind, Reuse, existing_matches};
use crate::package_relationships::Checks;
use crate::{
    ASSOCIATION, ASSOCIATION_CLASS, CLASS, DATA_TYPE, DEPENDENCY, ENUMERATION, GENERALIZATION, INTERFACE, INTERFACE_REALIZATION, PACKAGE,
    PRIMITIVE_TYPE, PROPERTY, VisibilityKind, association, behaviored_classifier, classifier, dependency, generalization, interface_realization,
    package, property, substitution, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The kinds of association a line draws, as the commands name them.
pub const ASSOCIATION_KINDS: [&str; 4] = ["association", "directed", "aggregation", "composition"];
/// An end's aggregation, in the metamodel's order, as the commands name it.
const AGGREGATIONS: [&str; 3] = ["none", "shared", "composite"];
/// Why a command is not available.
pub const NO_CLASSES: &str = crate::members::NO_CLASSES;

/// Whether a class, an interface, an enumeration, a data type or a primitive type exists, which
/// relating needs.
fn has_classes(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(crate::is_classifier)) { Ok(()) } else { Err(NO_CLASSES) }
}

fn list(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// The classifiers `c` specializes, directly.
pub fn generals(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, classifier::GENERALIZATION).into_iter().filter_map(|g| one(store, g, generalization::GENERAL)).collect()
}

/// Whether `from` is `to` or specializes it, directly or through other classifiers; a seen-set
/// bounds the walk.
pub fn specializes(store: &Store, from: Obj, to: Obj) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![from];
    while let Some(c) = stack.pop() {
        if c == to {
            return true;
        }
        if seen.insert(c) {
            stack.extend(generals(store, c));
        }
    }
    false
}

/// The interfaces `c` realizes itself, never those a classifier it specializes does.
pub(crate) fn contracts(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, behaviored_classifier::INTERFACE_REALIZATION).into_iter().filter_map(|r| one(store, r, interface_realization::CONTRACT)).collect()
}

/// The classifiers `c` substitutes for itself, by UML's Substitution (UML 2.5.1 §9.9.22), which no
/// command makes, never those a classifier it specializes does.
pub(crate) fn substituted(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, classifier::SUBSTITUTION).into_iter().filter_map(|s| one(store, s, substitution::CONTRACT)).collect()
}

/// Whether nothing may specialize the classifier `c`: UML's `isFinalSpecialization` (AR-137).
pub fn is_final(store: &Store, c: Obj) -> bool {
    store.get(c, classifier::IS_FINAL_SPECIALIZATION).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Whether nothing may redefine the classifier, property or operation `o`: UML's `isLeaf`
/// (AR-138), apart from a classifier's `isFinalSpecialization`.
pub fn is_leaf<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.get(o, crate::redefinable_element::IS_LEAF).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The elements that redefine `o` directly: the properties that list it among the properties they
/// redefine, the operations among the operations, the classifiers among the classifiers; each
/// once, in a stable order.
pub fn redefiners(store: &Store, o: Obj) -> Vec<Obj> {
    let by = [property::REDEFINED_PROPERTY, crate::operation::REDEFINED_OPERATION, classifier::REDEFINED_CLASSIFIER];
    let mut out: Vec<Obj> =
        store.referrers(o).into_iter().filter(|(r, prop)| by.contains(prop) && *r != o && store.is_alive(*r)).map(|(r, _)| r).collect();
    out.sort();
    out.dedup();
    out
}

/// An element that redefines another, as a refusal names it: a property and an operation by
/// their classifier and name (`CardPayment::amount`, `CardPayment::authorise()`), a classifier by
/// its name.
pub fn redefiner_name(store: &Store, o: Obj) -> String {
    let own = name_of(store, o);
    if store.class_of(o).is_ok_and(crate::is_classifier) {
        return own;
    }
    let owner = match store.class_of(o).ok() {
        Some(k) if k == PROPERTY => crate::modifiers::context_of(store, o).first().copied(),
        _ => store.container(o).ok().flatten().map(|(c, _)| c),
    };
    let own = if store.class_of(o).ok() == Some(crate::OPERATION) { format!("{own}()") } else { own };
    match owner {
        Some(c) => format!("{}::{own}", name_of(store, c)),
        None => own,
    }
}

/// Why `o`, a classifier, a property or an operation, may not be made leaf, when it may not: a
/// built-in type is never changed, and an element something redefines already would break the
/// rule at once; the refusal, about `leaf`, names those elements and asks for their redefinitions to
/// go first, its reason typed.
pub fn leaf_problem(store: &Store, o: Obj) -> Option<CommandError> {
    let id = uuid_of(store, o).unwrap_or_default();
    if crate::members::is_built_in(store, o) {
        let name = name_of(store, o);
        let said = format!("{id} is the built-in type {name}, which is never made leaf");
        return Some(refuse("leaf", said).because(Reason::BuiltInNotLeaf { name }));
    }
    let by = redefiners(store, o);
    if by.is_empty() {
        return None;
    }
    let names: Box<[String]> = by.iter().map(|r| redefiner_name(store, *r)).collect();
    let listed: Vec<String> = by.iter().zip(&names).map(|(r, name)| format!("{name} ({})", uuid_of(store, *r).unwrap_or_default())).collect();
    let said = format!(
        "{id} is redefined by {}; remove those redefinitions (a property's redefines, with uml.attribute.set or uml.association.set-end) before making it leaf",
        listed.join(", ")
    );
    Some(refuse("leaf", said).because(Reason::Redefined(names)))
}

/// The generalizations that specialize the classifier `c` directly, each with its specific
/// classifier, in the order they were made.
pub fn specializations(store: &Store, c: Obj) -> Vec<(Obj, Obj)> {
    let mut out: Vec<(Obj, Obj)> = store
        .referrers(c)
        .into_iter()
        .filter(|(g, prop)| *prop == generalization::GENERAL && store.is_alive(*g) && store.class_of(*g).ok() == Some(GENERALIZATION))
        .filter_map(|(g, _)| {
            let specific = store.container(g).ok().flatten().filter(|(_, p)| *p == classifier::GENERALIZATION).map(|(o, _)| o)?;
            store.is_alive(specific).then_some((g, specific))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Why the classifier `c` may not be made final, when it may not: a built-in type is never changed,
/// and a classifier something specializes already would break the rule at once; the refusal names
/// those classifiers and asks for their generalizations to go first.
pub fn final_problem(store: &Store, c: Obj) -> Option<String> {
    let id = uuid_of(store, c).unwrap_or_default();
    if crate::members::is_built_in(store, c) {
        return Some(format!(
            "{id} is the built-in type {}, which is never made final; a primitive type of the model's own may specialize it",
            name_of(store, c)
        ));
    }
    let below = specializations(store, c);
    if below.is_empty() {
        return None;
    }
    let names: Vec<String> = below.iter().map(|(_, s)| format!("{} ({})", name_of(store, *s), uuid_of(store, *s).unwrap_or_default())).collect();
    Some(format!("{id} is specialized by {}; remove those generalizations (element.remove) before making it final", names.join(", ")))
}

/// `uml.classifier.set`: a classifier of any kind made final (AR-137) or leaf (AR-138) or not, and
/// public or private (AR-607); a field left out keeps its value. Made final only while nothing
/// specializes it, and leaf only while nothing redefines it, both checked before anything changes;
/// cleared, either changes nothing else. A visibility is set only on the revision its caller read,
/// and a built-in type keeps its own; without a visibility, the revision is checked when given.
fn classifier_set(ctx: &mut C<'_>, p: &Params) -> R {
    let visibility = p.str("visibility").map(|_| crate::package_relationships::visibility(p)).transpose()?;
    if visibility.is_some() {
        expected_revision(ctx, p)?;
    } else {
        expected_revision_if_given(ctx, p)?;
    }
    let c = classifier_of(ctx.doc, p, "classifier")?;
    let final_on = p.bool("final");
    let leaf_on = p.bool("leaf");
    if let Some(to) = visibility
        && packaged_visibility(ctx.doc, c) != Some(to)
        && let Some(why) = crate::members::built_in_problem(ctx.doc, c, &format!("made {}", to.literal()))
    {
        return Err(refuse_for("visibility", why));
    }
    if final_on == Some(true)
        && !is_final(ctx.doc, c)
        && let Some(why) = final_problem(ctx.doc, c)
    {
        return Err(refuse_unseen("final", why));
    }
    if leaf_on == Some(true)
        && !is_leaf(ctx.doc, c)
        && let Some(refused) = leaf_problem(ctx.doc, c)
    {
        return Err(refused);
    }
    if let Some(on) = final_on.filter(|on| *on != is_final(ctx.doc, c)) {
        ctx.doc.set(c, classifier::IS_FINAL_SPECIALIZATION, Value::Bool(on)).map_err(fail)?;
    }
    if let Some(on) = leaf_on.filter(|on| *on != is_leaf(ctx.doc, c)) {
        ctx.doc.set(c, crate::redefinable_element::IS_LEAF, Value::Bool(on)).map_err(fail)?;
    }
    if let Some(to) = visibility {
        set_packaged_visibility(ctx.doc, c, to)?;
    }
    let visibility = packaged_visibility(ctx.doc, c).map(VisibilityKind::literal);
    Ok(json!({ "id": uuid_of(ctx.doc, c)?, "final": is_final(ctx.doc, c), "leaf": is_leaf(ctx.doc, c), "visibility": visibility }))
}

/// The aggregation of an association's end, as an index into [`AGGREGATIONS`].
fn aggregation(store: &Store, end: Obj) -> usize {
    match store.get(end, property::AGGREGATION) {
        Ok(Value::Enum(i)) => (i as usize).min(AGGREGATIONS.len() - 1),
        _ => 0,
    }
}

/// The upper bound of an end's multiplicity: none for many, one when it names none.
fn upper(store: &Store, end: Obj) -> Option<u64> {
    match one(store, end, crate::multiplicity_element::UPPER_VALUE).map(|u| store.get(u, crate::literal_unlimited_natural::VALUE)) {
        Some(Ok(Value::Unlimited(n))) => n,
        _ => Some(1),
    }
}

/// The relationships that touch class `c`: the associations and association classes with an end
/// typed by it, the generalizations to and from it, the dependencies it is a client or supplier of,
/// the interface realizations it implements or is the contract of, and the template bindings it
/// owns as the bound element or that bind it as a template (AR-131); each once. An association
/// class's own ends are not among an association class's relationships: they touch its classes.
pub fn relationships_of(store: &Store, c: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    for (src, prop) in store.referrers(c) {
        let r = if prop == typed_element::TYPE && store.class_of(src).ok() == Some(PROPERTY) {
            // Its association, or the association that owns it.
            let owner = store
                .container(src)
                .ok()
                .flatten()
                .filter(|(o, p)| *p == association::OWNED_END && store.class_of(*o).is_ok_and(crate::is_association))
                .map(|(o, _)| o);
            one(store, src, property::ASSOCIATION).or(owner)
        } else if [
            generalization::GENERAL,
            dependency::CLIENT,
            dependency::SUPPLIER,
            interface_realization::CONTRACT,
            interface_realization::IMPLEMENTING_CLASSIFIER,
        ]
        .contains(&prop)
        {
            Some(src)
        } else {
            None
        };
        out.extend(r.filter(|r| store.is_alive(*r)));
    }
    out.extend(list(store, c, classifier::GENERALIZATION));
    out.extend(list(store, c, behaviored_classifier::INTERFACE_REALIZATION));
    out.extend(crate::bindings::bindings_of(store, c));
    out.extend(crate::templates::bindings_to(store, c));
    out.sort();
    out.dedup();
    out
}

/// The classifier under `key`, which must sit in a package, its owner's when it is nested
/// (AR-132).
fn class_in_package(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let c = classifier_of(store, p, key)?;
    let pkg = crate::nesting::home_package(store, c).ok_or_else(|| refuse_unseen(key, format!("the {} is in no package", what(store, c))))?;
    Ok((c, pkg))
}

/// A relationship's name: empty, or a name.
fn check_name(name: &str) -> Result<(), CommandError> {
    if name.is_empty() {
        return Ok(());
    }
    match archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        Some(p) => Err(refuse("name", format!("the name {p}")).because(p.reason)),
        None => Ok(()),
    }
}

/// Lists `end` among the association's navigable ends, or takes it off.
fn set_navigable(store: &mut Store, a: Obj, end: Obj, navigable: bool) -> Result<(), CommandError> {
    let listed = list(store, a, association::NAVIGABLE_OWNED_END).contains(&end);
    if navigable && !listed {
        store.push(a, association::NAVIGABLE_OWNED_END, Value::Ref(end)).map_err(fail)?;
    } else if !navigable && listed {
        // Taking an end off the navigable ends takes it off the lists those subset too, the owned
        // and the member ends; it goes back to its place there.
        let at = store.list(a, association::MEMBER_END).map_err(fail)?.iter().position(|v| *v == Value::Ref(end)).unwrap_or(0);
        store.remove_value(a, association::NAVIGABLE_OWNED_END, &Value::Ref(end)).map_err(fail)?;
        if !store.list(a, association::MEMBER_END).map_err(fail)?.contains(&Value::Ref(end)) {
            store.insert(a, association::MEMBER_END, at as u32, Value::Ref(end)).map_err(fail)?;
        }
        if !store.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            store.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
    }
    Ok(())
}

/// Why an association may not have an end at `c`, when it may not: a data type, an enumeration
/// and a primitive type among them, has values without identity, and an association joins classes
/// and interfaces, whose instances it links. The refusal names `c`'s id, what it is and what an end
/// may be.
pub fn association_end_problem(store: &Store, c: Obj) -> Option<String> {
    let is = match store.class_of(c).ok() {
        Some(k) if k == ENUMERATION => "an enumeration, a data type,",
        Some(k) if k == DATA_TYPE => "a data type",
        Some(k) if k == PRIMITIVE_TYPE => "a primitive type",
        _ => return None,
    };
    let id = uuid_of(store, c).unwrap_or_default();
    Some(format!("{id} is {is} and joins no association; an association joins classes and interfaces"))
}

/// The refusal of an association's `end` at `c`, under the parameter `key`, when there is one
/// ([`association_end_problem`]), its reason typed.
pub(crate) fn association_end_refusal(store: &Store, key: &str, end: End, c: Obj) -> Option<CommandError> {
    let why = association_end_problem(store, c)?;
    Some(refuse(key, why).because(Reason::WrongEnd { relationship: "association", end, kind: what(store, c) }))
}

/// `uml.association.add`: an association of the kind asked for between two classifiers, owning
/// both ends; never to or from an enumeration, a data type or a primitive type.
fn association_add(ctx: &mut C<'_>, p: &Params) -> R {
    let (from, pkg) = class_in_package(ctx.doc, p, "from")?;
    let to = classifier_of(ctx.doc, p, "to")?;
    for (key, end, c) in [("from", End::Source, from), ("to", End::Target, to)] {
        if let Some(refused) = association_end_refusal(ctx.doc, key, end, c) {
            return Err(refused);
        }
    }
    let kind = match text(p, "kind") {
        "" => "association",
        k if ASSOCIATION_KINDS.contains(&k) => k,
        k => return Err(refuse_unseen("kind", format!("{k:?} is not one of {}", ASSOCIATION_KINDS.join(", ")))),
    };
    let name = text(p, "name");
    check_name(name)?;
    let a = ctx.doc.create(ASSOCIATION).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(a)).map_err(fail)?;
    let mut ends = Vec::new();
    for ty in [from, to] {
        let end = ctx.doc.create(PROPERTY).map_err(fail)?;
        ctx.doc.set(end, typed_element::TYPE, Value::Ref(ty)).map_err(fail)?;
        // A member end first, which tells the end its association, then owned by it (owned
        // ends subset the member ends; pushing only the owned end leaves the end not knowing).
        ctx.doc.push(a, association::MEMBER_END, Value::Ref(end)).map_err(fail)?;
        if !ctx.doc.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            ctx.doc.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
        ends.push(end);
    }
    // Navigable to neither end, or only to the second class; the part's end aggregates.
    set_navigable(ctx.doc, a, ends[0], false)?;
    set_navigable(ctx.doc, a, ends[1], kind == "directed")?;
    let aggregation = match kind {
        "aggregation" => 1,
        "composition" => 2,
        _ => 0,
    };
    ctx.doc.set(ends[1], property::AGGREGATION, Value::Enum(aggregation)).map_err(fail)?;
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, a)?, "ends": [uuid_of(ctx.doc, ends[0])?, uuid_of(ctx.doc, ends[1])?] }))
}

/// Why association class `ac` (none while it is being made) may not have an end at `c`, when it
/// may not: its ends are classes, plain or association classes, never an interface, an
/// enumeration, a data type or a primitive type, and never the association class itself. The
/// refusal names `c`'s id, what it is and what an end may be.
pub fn association_class_end_problem(store: &Store, c: Obj, ac: Option<Obj>) -> Option<String> {
    let id = uuid_of(store, c).unwrap_or_default();
    if Some(c) == ac {
        return Some(format!("{id} is the association class itself; its ends are other classes"));
    }
    match store.class_of(c).ok() {
        Some(k) if k == CLASS || k == ASSOCIATION_CLASS => None,
        _ => Some(format!("{id} is {}; an association class joins only classes (a class or an association class)", a_what(store, c))),
    }
}

/// The refusal of association class `ac`'s `end` at `c`, under the parameter `key`, when there is
/// one ([`association_class_end_problem`]), its reason typed: the association class itself, or
/// what is no class.
fn association_class_end_refusal(store: &Store, key: &str, end: End, c: Obj, ac: Option<Obj>) -> Option<CommandError> {
    let why = association_class_end_problem(store, c, ac)?;
    let kind = what(store, c);
    let reason = if Some(c) == ac {
        Reason::Itself { relationship: "association class", kind }
    } else {
        Reason::WrongEnd { relationship: "association class", end, kind }
    };
    Some(refuse(key, why).because(reason))
}

/// `uml.association-class.add`: one association class between two classes, in the first class's
/// package, owning both its ends as an association does: no roles, no multiplicities, navigable to
/// neither end. Its name, when it has one, is free among the package's classifiers.
fn association_class_add(ctx: &mut C<'_>, p: &Params) -> R {
    let (from, pkg) = class_in_package(ctx.doc, p, "from")?;
    let to = classifier_of(ctx.doc, p, "to")?;
    for (key, end, c) in [("from", End::Source, from), ("to", End::Target, to)] {
        if let Some(refused) = association_class_end_refusal(ctx.doc, key, end, c, None) {
            return Err(refused);
        }
    }
    let name = text(p, "name");
    if !name.is_empty() {
        if let Some(why) = crate::members::reserved_problem(ctx.doc, pkg, name) {
            return Err(refuse_for("name", why));
        }
        crate::commands::check_name(ctx.doc, Some(pkg), ASSOCIATION_CLASS, name, None)?;
    }
    let a = ctx.doc.create(ASSOCIATION_CLASS).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(a)).map_err(fail)?;
    let mut ends = Vec::new();
    for ty in [from, to] {
        let end = ctx.doc.create(PROPERTY).map_err(fail)?;
        ctx.doc.set(end, typed_element::TYPE, Value::Ref(ty)).map_err(fail)?;
        // A member end first, which tells the end its association, then owned by it.
        ctx.doc.push(a, association::MEMBER_END, Value::Ref(end)).map_err(fail)?;
        if !ctx.doc.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            ctx.doc.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
        ends.push(end);
    }
    for end in &ends {
        set_navigable(ctx.doc, a, *end, false)?;
    }
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, a)?, "ends": [uuid_of(ctx.doc, ends[0])?, uuid_of(ctx.doc, ends[1])?] }))
}

/// Why a generalization from `specific` to `general` is refused: a rule between the two kinds, or
/// one between the two classifiers themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralizationProblem {
    /// An interface specializes only an interface, and the general one is none.
    NotAnInterface,
    /// A class specializes no interface: the specific one is a class.
    ClassOfInterface,
    /// An enumeration specializes only an enumeration, and the general one is none.
    NotAnEnumeration,
    /// Only an enumeration specializes an enumeration, and the specific one is none.
    NoEnumeration,
    /// A data type specializes only a data type, and the general one is none.
    NotADataType,
    /// Only a data type specializes a data type, and the specific one is none.
    NoDataType,
    /// A primitive type specializes only a primitive type, and the general one is none.
    NotAPrimitiveType,
    /// Only a primitive type specializes a primitive type, and the specific one is none.
    NoPrimitiveType,
    /// A built-in type is never changed, so it specializes nothing: the specific one is one.
    BuiltIn,
    /// Nothing specializes an association class: the general one is one. A plain class may not in
    /// UML (`maySpecializeType`), and another association class would bind its ends to these.
    AssociationClass,
    /// A classifier specializes another, never itself.
    Itself,
    /// The general classifier is final (`isFinalSpecialization`): nothing may specialize it.
    Final,
    /// The specific classifier specializes the general one already.
    Again,
    /// The general classifier specializes the specific one already: a cycle.
    Cycle,
}

impl GeneralizationProblem {
    /// The parameter of `uml.generalization.add` a refusal names: the end that breaks the rule.
    pub fn key(self) -> &'static str {
        match self {
            GeneralizationProblem::ClassOfInterface
            | GeneralizationProblem::NoEnumeration
            | GeneralizationProblem::NoDataType
            | GeneralizationProblem::NoPrimitiveType
            | GeneralizationProblem::BuiltIn => "specific",
            _ => "general",
        }
    }

    /// Why, as a refusal says it: the offending classifier's id and what is accepted instead.
    pub fn why(self, store: &Store, specific: Obj, general: Obj) -> String {
        let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
        let (s, g) = (id(specific), id(general));
        let (kind, a_kind) = (what(store, specific), a_what(store, specific));
        match self {
            GeneralizationProblem::NotAnInterface => {
                format!("{g} is {}; an interface specializes only an interface", a_what(store, general))
            }
            GeneralizationProblem::ClassOfInterface => {
                format!("{s} is {a_kind}; a class cannot specialize an interface, only a class")
            }
            GeneralizationProblem::AssociationClass => {
                format!("{g} is an association class, which nothing specializes; {s} specializes a class instead")
            }
            GeneralizationProblem::NotAnEnumeration => {
                format!("{g} is {}; an enumeration specializes only an enumeration", a_what(store, general))
            }
            GeneralizationProblem::NoEnumeration => {
                format!("{s} is {a_kind}; only an enumeration specializes an enumeration")
            }
            GeneralizationProblem::NotADataType => {
                format!("{g} is {}; a data type specializes only a data type", a_what(store, general))
            }
            GeneralizationProblem::NoDataType => {
                format!("{s} is {a_kind}; only a data type specializes a data type")
            }
            GeneralizationProblem::NotAPrimitiveType => {
                format!("{g} is {}; a primitive type specializes only a primitive type", a_what(store, general))
            }
            GeneralizationProblem::NoPrimitiveType => {
                format!("{s} is {a_kind}; only a primitive type specializes a primitive type")
            }
            GeneralizationProblem::BuiltIn => {
                format!(
                    "{s} is the built-in type {}, which specializes nothing; a primitive type of the model's own may specialize it",
                    name_of(store, specific)
                )
            }
            GeneralizationProblem::Itself => format!("{s}: {a_kind} cannot specialize itself; it specializes another {kind}"),
            GeneralizationProblem::Final => {
                format!("{g} is final (isFinalSpecialization), so nothing may specialize it; clear final with uml.classifier.set first")
            }
            GeneralizationProblem::Again => format!("{s}: the {kind} specializes that {kind} already, {g}; one generalization joins two"),
            GeneralizationProblem::Cycle => {
                format!("{g}: that {kind} specializes this one already, which would make a cycle; {s} specializes only what is not below it")
            }
        }
    }

    /// The problem as a typed reason, for an interface to say in the user's language: the kinds
    /// whose rule is broken, or the final classifier's name.
    pub fn reason(self, store: &Store, specific: Obj, general: Obj) -> Reason {
        let (s, g) = (what(store, specific), what(store, general));
        match self {
            GeneralizationProblem::NotAnInterface
            | GeneralizationProblem::NotAnEnumeration
            | GeneralizationProblem::NotADataType
            | GeneralizationProblem::NotAPrimitiveType => Reason::SpecializesOnlyItsKind { kind: s },
            GeneralizationProblem::NoEnumeration | GeneralizationProblem::NoDataType | GeneralizationProblem::NoPrimitiveType => {
                Reason::OnlyItsKindSpecializes { kind: g }
            }
            GeneralizationProblem::ClassOfInterface => Reason::CannotSpecialize { kind: s, general: g },
            GeneralizationProblem::BuiltIn => Reason::SpecializesNothing { kind: "built-in type" },
            GeneralizationProblem::AssociationClass => Reason::NothingSpecializes { kind: g },
            GeneralizationProblem::Itself => Reason::Itself { relationship: "generalization", kind: s },
            GeneralizationProblem::Final => Reason::Final { name: name_of(store, general) },
            GeneralizationProblem::Again => Reason::Again { relationship: "generalization" },
            GeneralizationProblem::Cycle => Reason::Cycle { relationship: "generalization" },
        }
    }

    /// The refusal of `specific` specializing `general`, under the parameter `key`: the English
    /// sentence with the reason typed.
    pub fn refusal(self, store: &Store, key: &str, specific: Obj, general: Obj) -> CommandError {
        refuse(key, self.why(store, specific, general)).because(self.reason(store, specific, general))
    }
}

/// Why `specific` may not specialize `general`, when it may not: an interface specializes only an
/// interface, and a class never specializes one; nothing specializes an association class; an
/// enumeration specializes only an enumeration,
/// and only an enumeration specializes one; a data type likewise only a data type, and a primitive
/// type only a primitive type; a built-in type specializes nothing, though one of the model's own
/// may specialize it; no classifier specializes itself, a final one, another twice, or round a
/// cycle. `except` is a generalization being reconnected, which never clashes with itself.
///
/// The kinds are checked in a fixed order, each by its own metaclass (an enumeration and a
/// primitive type are DataTypes in UML's metamodel, but only the DataType metaclass is a data type
/// here): an enumeration's rule first, then a data type's, then a primitive type's, then an
/// interface's. So a refusal always names the kind whose rule is broken, and
/// [`GeneralizationProblem::ClassOfInterface`] is said only of a class.
pub fn generalization_problem(store: &Store, specific: Obj, general: Obj, except: Option<Obj>) -> Option<GeneralizationProblem> {
    let is = |o: Obj, k| store.class_of(o).ok() == Some(k);
    match (is(specific, ENUMERATION), is(general, ENUMERATION)) {
        (true, false) => return Some(GeneralizationProblem::NotAnEnumeration),
        (false, true) => return Some(GeneralizationProblem::NoEnumeration),
        _ => {}
    }
    match (is(specific, DATA_TYPE), is(general, DATA_TYPE)) {
        (true, false) => return Some(GeneralizationProblem::NotADataType),
        (false, true) => return Some(GeneralizationProblem::NoDataType),
        _ => {}
    }
    match (is(specific, PRIMITIVE_TYPE), is(general, PRIMITIVE_TYPE)) {
        (true, false) => return Some(GeneralizationProblem::NotAPrimitiveType),
        (false, true) => return Some(GeneralizationProblem::NoPrimitiveType),
        _ => {}
    }
    if crate::members::is_built_in(store, specific) {
        return Some(GeneralizationProblem::BuiltIn);
    }
    match (is(specific, INTERFACE), is(general, INTERFACE)) {
        (true, false) => return Some(GeneralizationProblem::NotAnInterface),
        (false, true) => return Some(GeneralizationProblem::ClassOfInterface),
        _ => {}
    }
    if is(general, ASSOCIATION_CLASS) {
        return Some(GeneralizationProblem::AssociationClass);
    }
    if specific == general {
        return Some(GeneralizationProblem::Itself);
    }
    if is_final(store, general) {
        return Some(GeneralizationProblem::Final);
    }
    if list(store, specific, classifier::GENERALIZATION)
        .into_iter()
        .any(|g| Some(g) != except && one(store, g, generalization::GENERAL) == Some(general))
    {
        return Some(GeneralizationProblem::Again);
    }
    specializes(store, general, specific).then_some(GeneralizationProblem::Cycle)
}

/// `uml.generalization.add`: `specific` specializes `general`, unless the classifier rules refuse it.
fn generalization_add(ctx: &mut C<'_>, p: &Params) -> R {
    let specific = classifier_of(ctx.doc, p, "specific")?;
    let general = classifier_of(ctx.doc, p, "general")?;
    if let Some(problem) = generalization_problem(ctx.doc, specific, general, None) {
        return Err(problem.refusal(ctx.doc, problem.key(), specific, general));
    }
    let g = ctx.doc.create(GENERALIZATION).map_err(fail)?;
    ctx.doc.set(g, generalization::GENERAL, Value::Ref(general)).map_err(fail)?;
    ctx.doc.push(specific, classifier::GENERALIZATION, Value::Ref(g)).map_err(fail)?;
    ctx.view.selection = vec![g];
    Ok(json!({ "id": uuid_of(ctx.doc, g)? }))
}

/// Whether a dependency may be drawn or renamed: a classifier or a package of the model exists,
/// either of which may be its end; one outside the model may be neither (AR-696).
fn has_dependency_ends(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    let fits = |o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || c == PACKAGE) && crate::constraints::in_model(f.doc, o);
    if f.doc.alive().any(fits) { Ok(()) } else { Err(crate::constraints::NO_CONTEXTS) }
}

/// Whether a relationship's end may be moved: a classifier exists, as for every relationship, or a
/// package of the model, which a dependency's end may move onto (AR-696).
fn has_reconnect_ends(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    let fits = |o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || (c == PACKAGE && crate::constraints::in_model(f.doc, o)));
    if f.doc.alive().any(fits) { Ok(()) } else { Err(crate::constraints::NO_CONTEXTS) }
}

/// The dependency's end under `key`: a package or a classifier of the project's model, never the
/// UML library or one of its metaclasses; anything else is refused as the wrong `end`. Joining
/// two elements of one model is Archforge's rule, not UML's.
fn dependency_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    model_end(store, p, key, end, "dependency", |c| crate::is_classifier(c) || c == PACKAGE, "packages and classifiers")
}

/// The `end` of a `relationship` under `key`: an element of the project's model whose metaclass
/// `fits`, never the UML library or one of its metaclasses. One of another metaclass is refused
/// as the wrong end, typed, the sentence saying the relationship joins `joins` only; one outside
/// the model is refused, as joining two elements of one model is Archforge's rule, not UML's.
/// A template parameter's classifier, of whatever metaclass, is its template's own, never the
/// model's: it is the wrong end too, of kind "template parameter", the sentence naming it and its
/// template. A dependency's ends and a package import's are checked alike.
pub(crate) fn model_end(
    store: &Store,
    p: &Params,
    key: &str,
    end: End,
    relationship: &'static str,
    fits: fn(archforge_mof::ClassId) -> bool,
    joins: &str,
) -> Result<Obj, CommandError> {
    let o = crate::commands::live_element_of(store, p, key)?;
    if let Some(refused) = crate::profiles::library_refusal(store, key, o) {
        return Err(refused);
    }
    if let Some(parameter) = crate::templates::parameter_of(store, o) {
        let template = crate::templates::template_of(store, parameter).map(|t| name_of(store, t)).unwrap_or_default();
        let why = Reason::WrongEnd { relationship, end, kind: "template parameter" };
        let said = format!("the template parameter {} of {template}", name_of(store, o));
        let message = format!("{} is {said}; a {relationship} here joins {joins} only", text(p, key));
        return Err(refuse(key, message).because(why));
    }
    if !store.class_of(o).is_ok_and(fits) {
        let why = Reason::WrongEnd { relationship, end, kind: what(store, o) };
        let message = format!("{} is {}; a {relationship} here joins {joins} only", text(p, key), a_what(store, o));
        return Err(refuse(key, message).because(why));
    }
    if !crate::constraints::in_model(store, o) {
        return Err(refuse_unseen(
            key,
            format!("{} is outside this project's model; a {relationship} here joins elements of one model", text(p, key)),
        ));
    }
    Ok(o)
}

/// The package that owns a dependency from `client`: the client itself when it is a package, its
/// home package otherwise; a classifier in no package is refused under `key` (AR-696).
pub(crate) fn dependency_owner(store: &Store, client: Obj, key: &str) -> Result<Obj, CommandError> {
    if store.class_of(client).ok() == Some(PACKAGE) {
        return Ok(client);
    }
    crate::nesting::home_package(store, client).ok_or_else(|| refuse_unseen(key, format!("the {} is in no package", what(store, client))))
}

/// Puts the dependency `d` among `owner`'s elements, taken out of what held it; one held nowhere,
/// as a loaded document may have it, is attached there (AR-696).
fn rehome(store: &mut Store, d: Obj, owner: Obj) -> Result<(), CommandError> {
    let held = store.container(d).map_err(fail)?;
    if held.is_some_and(|(was, _)| was == owner) {
        return Ok(());
    }
    if let Some((was, by)) = held {
        store.remove_value(was, by, &Value::Ref(d)).map_err(fail)?;
    }
    store.push(owner, package::PACKAGED_ELEMENT, Value::Ref(d)).map_err(fail).map(|_| ())
}

/// Moves the dependencies whose only client is the classifier `c`, or one it nests, to the package
/// that owns their dependencies now that `c` has moved, as a new client does (AR-696).
pub(crate) fn follow_client(store: &mut Store, c: Obj) -> Result<(), CommandError> {
    for x in std::iter::once(c).chain(crate::nesting::nested_within(store, c)) {
        let is_client = |(d, prop): &(Obj, archforge_mof::PropId)| *prop == dependency::CLIENT && store.class_of(*d).ok() == Some(DEPENDENCY);
        // One of several clients does not decide where the dependency is held, as no reconnect moves it.
        let held: Vec<Obj> =
            store.referrers(x).into_iter().filter(is_client).map(|(d, _)| d).filter(|d| list(store, *d, dependency::CLIENT).len() == 1).collect();
        if held.is_empty() {
            continue;
        }
        let owner = dependency_owner(store, x, "classifier")?;
        for d in held {
            rehome(store, d, owner)?;
        }
    }
    Ok(())
}

/// `uml.dependency.add`: a client depends on a supplier, each a package or a classifier, never on
/// itself (Archforge's rule, not UML's); a package client owns the dependency, a classifier
/// client's home package does otherwise.
///
/// A dependency that joins the client to the supplier already is reused rather than repeated
/// (AR-699), as Archforge's rule, not UML's: one is selected, changing nothing in the model and
/// leaving no undo step; several make the caller choose one, under `existing`, with nothing
/// changed. A choice that no longer joins the two is refused, naming those that do. A dependency
/// reused keeps its name and description. Every result has `id`, null only while a choice is
/// needed, its `outcome` and its `candidates`: every dependency that joins the two while a choice
/// is needed, the one selected after a selection, none after one is added.
///
/// With a diagram and two of its nodes, `source` showing the client and `target` the supplier,
/// the dependency is shown there too (AR-700): a new one gets its line with its name, in the same
/// undo step; one reused that the diagram shows is selected with nothing changed (`selected`),
/// and one it does not show gets its line and nothing else (`appearanceAdded`). Each candidate
/// then says whether the diagram showed it (`shown`). Nodes that do not show the two ends are
/// refused as `diagram.connect` refuses them, with nothing changed.
fn dependency_add(ctx: &mut C<'_>, p: &Params) -> R {
    let client = dependency_end(ctx.doc, p, "client", End::Source)?;
    let supplier = dependency_end(ctx.doc, p, "supplier", End::Target)?;
    let owner = dependency_owner(ctx.doc, client, "client")?;
    if client == supplier {
        let why = Reason::DependsOnItself { kind: crate::commands::what(ctx.doc, client) };
        return Err(refuse("supplier", format!("{} cannot depend on itself", a_what(ctx.doc, client))).because(why));
    }
    let name = text(p, "name");
    check_name(name)?;
    let at = match crate::matches::reuse(ctx, Kind::Dependency, p, (client, supplier), ["client", "supplier"])? {
        Reuse::Reused { relationship, outcome, candidate } => {
            return Ok(json!({ "id": uuid_of(ctx.doc, relationship)?, "outcome": outcome, "candidates": [candidate] }));
        }
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let d = new_dependency(ctx.doc, owner, (client, supplier), name)?;
    // The line's check needs the dependency; a line refused fails the call, which the engine rolls
    // back whole, the new dependency with it.
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, d)?;
    }
    ctx.view.selection = vec![d];
    Ok(json!({ "id": uuid_of(ctx.doc, d)?, "outcome": "created", "candidates": [] }))
}

/// A new dependency named `name` from `client` to `supplier`, held by `owner`, as
/// [`dependency_owner`] gives it: the one place a dependency is made, by `uml.dependency.add` and
/// by a conversion applied (AR-712). Its ends are checked by the caller.
pub(crate) fn new_dependency(store: &mut Store, owner: Obj, (client, supplier): (Obj, Obj), name: &str) -> Result<Obj, CommandError> {
    let d = store.create(DEPENDENCY).map_err(fail)?;
    set_name(store, d, name)?;
    store.push(owner, package::PACKAGED_ELEMENT, Value::Ref(d)).map_err(fail)?;
    store.push(d, dependency::CLIENT, Value::Ref(client)).map_err(fail)?;
    store.push(d, dependency::SUPPLIER, Value::Ref(supplier)).map_err(fail)?;
    Ok(d)
}

/// The most candidates a stale choice's sentence names; its reason holds them all.
const NAMED_CHOICES: usize = 12;

/// The relationship of `kind` that `chosen` names among `found`, those that join `from` to `to`
/// now; one that is gone, was reconnected or never joined them is refused as a stale choice under
/// `existing`, naming the current ones, so the caller chooses again rather than another being
/// picked (AR-699, AR-602).
pub(crate) fn chosen_match(store: &Store, kind: Kind, found: &[Obj], chosen: &str, (from, to): (Obj, Obj)) -> Result<Obj, CommandError> {
    let picked = archforge_mof::Uuid::parse(chosen).and_then(|u| store.by_uuid(u));
    if let Some(d) = picked.filter(|d| found.contains(d)) {
        return Ok(d);
    }
    let ids = found.iter().map(|d| uuid_of(store, *d)).collect::<Result<Vec<String>, CommandError>>()?;
    // A damaged or old document may hold any number of them: the sentence names the first few.
    let more = ids.len().saturating_sub(NAMED_CHOICES);
    let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
    let named = ids.iter().take(NAMED_CHOICES).cloned().collect::<Vec<_>>().join(", ");
    let now = if ids.is_empty() { "none does now".to_string() } else { format!("those that do now: {named}{tail}") };
    let message = format!(
        "{} is no {} from {} to {}; {now}",
        crate::commands::short(chosen),
        kind.word(),
        crate::applications::name_or_id(store, from),
        crate::applications::name_or_id(store, to)
    );
    Err(refuse("existing", message).because(Reason::StaleChoice { candidates: ids.into_iter().map(String::into_boxed_str).collect() }))
}

/// Why a classifier may not realize another: what a realization from anything but a class (an
/// association class is one), to anything but an interface, or a second one between the same two
/// would be refused for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealizationProblem {
    /// Only a class implements, an association class among them: UML's implementing classifier is
    /// behaviored.
    NotAClass,
    /// Only an interface is a contract.
    NotAnInterface,
    /// The class realizes that interface already.
    Again,
}

impl RealizationProblem {
    /// The parameter of `uml.realization.add` a refusal names.
    pub fn key(self) -> &'static str {
        match self {
            RealizationProblem::NotAClass => "class",
            RealizationProblem::NotAnInterface | RealizationProblem::Again => "interface",
        }
    }

    /// Why, as a refusal says it.
    pub fn why(self) -> &'static str {
        match self {
            RealizationProblem::NotAClass => "only a class implements an interface",
            RealizationProblem::NotAnInterface => "a class realizes only an interface",
            RealizationProblem::Again => "the class realizes that interface already",
        }
    }

    /// Why, as a refusal says it with the offending classifier: its id and what it is (the
    /// implementing one when it is no class, else the contract), then the rule.
    pub fn said(self, store: &Store, implementing: Obj, contract: Obj) -> String {
        let offending = if self == RealizationProblem::NotAClass { implementing } else { contract };
        format!("{} is {}; {}", uuid_of(store, offending).unwrap_or_default(), a_what(store, offending), self.why())
    }

    /// The refusal of `implementing` realizing `contract`, under the parameter `key`: the English
    /// sentence with the reason typed, the end that breaks the rule and its kind, or the
    /// realization made already.
    pub fn refusal(self, store: &Store, key: &str, implementing: Obj, contract: Obj) -> CommandError {
        let reason = match self {
            RealizationProblem::NotAClass => Reason::WrongEnd { relationship: "realization", end: End::Source, kind: what(store, implementing) },
            RealizationProblem::NotAnInterface => Reason::WrongEnd { relationship: "realization", end: End::Target, kind: what(store, contract) },
            RealizationProblem::Again => Reason::Again { relationship: "realization" },
        };
        refuse(key, self.said(store, implementing, contract)).because(reason)
    }
}

/// Why `implementing` may not realize `contract`, when it may not: only a class implements (an
/// association class is a class), only an interface is a contract, and a class realizes an
/// interface once. `except` is a realization being reconnected, which never clashes with itself.
pub fn realization_problem(store: &Store, implementing: Obj, contract: Obj, except: Option<Obj>) -> Option<RealizationProblem> {
    if !store.class_of(implementing).is_ok_and(|k| k == CLASS || k == ASSOCIATION_CLASS) {
        return Some(RealizationProblem::NotAClass);
    }
    if store.class_of(contract).ok() != Some(INTERFACE) {
        return Some(RealizationProblem::NotAnInterface);
    }
    let again = list(store, implementing, behaviored_classifier::INTERFACE_REALIZATION)
        .into_iter()
        .any(|r| Some(r) != except && one(store, r, interface_realization::CONTRACT) == Some(contract));
    again.then_some(RealizationProblem::Again)
}

/// Keeps a realization's client and supplier, the dependency's ends its implementing classifier and
/// contract subset, holding exactly those two: the store carries a list into the lists it subsets,
/// but not a single reference.
fn mirror_ends(store: &mut Store, r: Obj) -> Result<(), CommandError> {
    let ends = [
        (dependency::CLIENT, one(store, r, interface_realization::IMPLEMENTING_CLASSIFIER)),
        (dependency::SUPPLIER, one(store, r, interface_realization::CONTRACT)),
    ];
    for (prop, want) in ends {
        for old in list(store, r, prop).into_iter().filter(|o| Some(*o) != want) {
            store.remove_value(r, prop, &Value::Ref(old)).map_err(fail)?;
        }
        if let Some(w) = want
            && !list(store, r, prop).contains(&w)
        {
            store.push(r, prop, Value::Ref(w)).map_err(fail)?;
        }
    }
    Ok(())
}

/// `uml.realization.add`: a class realizes an interface, the realization owned by the class.
fn realization_add(ctx: &mut C<'_>, p: &Params) -> R {
    let implementing = classifier_of(ctx.doc, p, "class")?;
    let contract = classifier_of(ctx.doc, p, "interface")?;
    if let Some(problem) = realization_problem(ctx.doc, implementing, contract, None) {
        return Err(problem.refusal(ctx.doc, problem.key(), implementing, contract));
    }
    let r = ctx.doc.create(INTERFACE_REALIZATION).map_err(fail)?;
    ctx.doc.set(r, interface_realization::CONTRACT, Value::Ref(contract)).map_err(fail)?;
    // Owned by the class, which makes the class its implementing classifier and its client.
    ctx.doc.push(implementing, behaviored_classifier::INTERFACE_REALIZATION, Value::Ref(r)).map_err(fail)?;
    mirror_ends(ctx.doc, r)?;
    ctx.view.selection = vec![r];
    Ok(json!({ "id": uuid_of(ctx.doc, r)? }))
}

/// The association or dependency under `key`; an association class is named as the classifier it
/// is, and the refusal says so.
fn named_relationship(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    if let Ok(ac) = id_of(store, p, key, ASSOCIATION_CLASS, "") {
        return Err(refuse_unseen(
            key,
            format!("{} is an association class; rename it with uml.association-class.rename, as the classifier it is", uuid_of(store, ac)?),
        ));
    }
    let r = id_of(store, p, key, ASSOCIATION, "an association").or_else(|_| id_of(store, p, key, DEPENDENCY, "a dependency"));
    r.map_err(|_| refuse_unseen(key, format!("{} is no association or dependency", crate::commands::short(text(p, key)))))
}

fn relationship_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let r = named_relationship(ctx.doc, p, "relationship")?;
    let name = text(p, "name");
    check_name(name)?;
    set_name(ctx.doc, r, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, r)? }))
}

/// An association's two ends, in its member order.
fn ends_of(store: &Store, a: Obj, key: &str) -> Result<[Obj; 2], CommandError> {
    crate::figures::member_ends(store, a).ok_or_else(|| refuse_unseen(key, "the association has not two ends"))
}

/// The end an end owned by a class becomes: the association's own, as every end drawn here is.
fn own_end(store: &mut Store, a: Obj, end: Obj) -> Result<(), CommandError> {
    if let Some((owner, prop)) = store.container(end).map_err(fail)?
        && owner != a
    {
        // An end its class owned was navigable; it stays so, now marked on the association.
        store.remove_value(owner, prop, &Value::Ref(end)).map_err(fail)?;
        store.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        set_navigable(store, a, end, true)?;
    }
    Ok(())
}

/// The association or association class under `key`: what has ends to set.
fn association_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    id_of(store, p, key, ASSOCIATION, "")
        .or_else(|_| id_of(store, p, key, ASSOCIATION_CLASS, ""))
        .map_err(|_| refuse_unseen(key, format!("{} is no association or association class", crate::commands::short(text(p, key)))))
}

/// `uml.association.set-end`: one end of an association or an association class set: its role,
/// multiplicity, navigability and aggregation, with the rules between the two ends kept, and its
/// static and modifiers (AR-126), its context the class at the other end. A field the call leaves
/// out keeps what the end has; clearing is said explicitly. Links past the bounds it takes are a
/// finding ([`crate::object_findings`]).
fn association_set_end(ctx: &mut C<'_>, p: &Params) -> R {
    let a = association_of(ctx.doc, p, "association")?;
    // An n-ary association's ends are set one by one as a binary one's are (AR-128).
    if crate::nary::is_nary(ctx.doc, a) {
        return nary_set_end(ctx, p, a);
    }
    let ends = ends_of(ctx.doc, a, "association")?;
    let i = match p.integer("end") {
        Some(i @ 0..=1) => i as usize,
        _ => return Err(refuse_unseen("end", "the end is 0 or 1")),
    };
    let (end, other) = (ends[i], ends[1 - i]);
    // A field left out keeps what the end has.
    let kept_role = name_of(ctx.doc, end);
    let role = p.str("role").unwrap_or(&kept_role);
    if let Some(problem) = (!role.is_empty()).then(|| archforge_core::skills::name_problem(role, crate::commands::MAX_NAME)).flatten() {
        return Err(refuse("role", format!("the role {problem}")).because(problem.reason));
    }
    let other_role = name_of(ctx.doc, other);
    if !role.is_empty() && archforge_mof::same_name(&other_role, role) {
        let message = format!("the other end's role is {other_role} already");
        return Err(refuse("role", message).because(Reason::NameTaken { kind: "association end", name: other_role }));
    }
    // An association class's ends' roles and its attributes share its names.
    if let Some(attribute) = crate::members::attribute_clash(ctx.doc, a, role) {
        let taken = Reason::NameTaken { kind: "attribute", name: name_of(ctx.doc, attribute) };
        return Err(refuse(
            "role",
            format!(
                "the association class {} has an attribute {} named {}; its ends' roles and its attributes share its names, so the role {role} takes another",
                uuid_of(ctx.doc, a)?,
                uuid_of(ctx.doc, attribute)?,
                name_of(ctx.doc, attribute)
            ),
        )
        .because(taken));
    }
    let kind = match p.str("aggregation") {
        None => aggregation(ctx.doc, end),
        Some(k) => AGGREGATIONS
            .iter()
            .position(|w| *w == k)
            .ok_or_else(|| refuse_unseen("aggregation", format!("{k:?} is not one of {}", AGGREGATIONS.join(", "))))?,
    };
    if kind != 0 && aggregation(ctx.doc, other) != 0 {
        return Err(refuse("aggregation", "the other end aggregates already: only the part's end can").because(Reason::OtherEndAggregates));
    }
    // Left out, the multiplicity is the stored one as it is, never read again.
    let bounds = match p.str("multiplicity") {
        Some(typed) => crate::members::parse_multiplicity(typed).map_err(|why| crate::members::unread_multiplicity("multiplicity", &why))?,
        None => Some(crate::modifiers::bounds(ctx.doc, end)),
    };
    // A part belongs to at most one whole: the whole's end allows one at most.
    if kind == 2 && upper(ctx.doc, other).is_none_or(|u| u > 1) {
        let why = "a composition's whole end allows one at most; set the other end's multiplicity to 1 or 0..1 first";
        return Err(refuse("aggregation", why).because(Reason::WholeAllowsMany));
    }
    if aggregation(ctx.doc, other) == 2 && bounds.is_some_and(|(_, u)| u.is_none_or(|u| u > 1)) {
        return Err(refuse("multiplicity", "this end is a composition's whole, which allows one at most").because(Reason::WholeAllowsOne));
    }
    // The whole's end, where the diamond sits, is never navigable (owner decision); left out, an
    // end keeps whether it is.
    let whole = aggregation(ctx.doc, other) != 0;
    let navigable = p.bool("navigable").unwrap_or(!whole && crate::figures::navigable(ctx.doc, a, end));
    if whole && navigable {
        return Err(refuse("navigable", "the whole's end of an aggregation or composition is not navigable").because(Reason::WholeNavigable));
    }
    // Its modifiers, checked against the end as it will be: its role, bounds and aggregation.
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    let shape = crate::modifiers::Shape {
        itself: Some(end),
        context: one(ctx.doc, other, typed_element::TYPE).into_iter().collect(),
        ty: one(ctx.doc, end, typed_element::TYPE),
        lower,
        upper,
        composite: kind == 2,
        name: role.to_string(),
    };
    let modifiers = crate::modifiers::read(ctx.doc, p, &shape, Some(end))?;
    let role = role.to_string();
    own_end(ctx.doc, a, end)?;
    set_name(ctx.doc, end, &role)?;
    if let Some(typed) = p.str("multiplicity") {
        crate::members::set_multiplicity(ctx.doc, end, typed, "multiplicity")?;
    }
    if let Some(on) = p.bool("static") {
        ctx.doc.set(end, crate::feature::IS_STATIC, Value::Bool(on)).map_err(fail)?;
    }
    crate::modifiers::apply(ctx.doc, end, &modifiers)?;
    set_navigable(ctx.doc, a, end, navigable)?;
    ctx.doc.set(end, property::AGGREGATION, Value::Enum(kind as u32)).map_err(fail)?;
    // This end aggregating makes the other end the whole's: it stops being navigable.
    if kind != 0 {
        own_end(ctx.doc, a, other)?;
        set_navigable(ctx.doc, a, other, false)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, end)? }))
}

/// `uml.association.set-end` on an n-ary association's end (AR-128): its role, free among all its
/// ends' roles whatever the case; its multiplicity, navigability, static and modifiers, its context
/// the classes at all its other ends. Its ends are never aggregations: none but `none` is taken.
fn nary_set_end(ctx: &mut C<'_>, p: &Params, a: Obj) -> R {
    let ends = crate::nary::ends(ctx.doc, a);
    let last = ends.len().saturating_sub(1);
    let end = p.integer("end").and_then(|i| usize::try_from(i).ok()).and_then(|i| ends.get(i).copied());
    let end = end.ok_or_else(|| refuse_unseen("end", format!("the end is one of 0 to {last}")))?;
    let kept_role = name_of(ctx.doc, end);
    let role = p.str("role").unwrap_or(&kept_role).to_string();
    if let Some(refused) = crate::nary::role_problem(ctx.doc, a, &role, Some(end)) {
        return Err(refused);
    }
    if let Some(k) = p.str("aggregation").filter(|k| *k != "none") {
        if !AGGREGATIONS.contains(&k) {
            return Err(refuse_unseen("aggregation", format!("{k:?} is not one of {}", AGGREGATIONS.join(", "))));
        }
        let why = "an n-ary association's ends are not aggregations: only a binary association has a whole and a part";
        return Err(refuse("aggregation", why).because(Reason::NaryAggregates));
    }
    let bounds = match p.str("multiplicity") {
        Some(typed) => crate::members::parse_multiplicity(typed).map_err(|why| crate::members::unread_multiplicity("multiplicity", &why))?,
        None => Some(crate::modifiers::bounds(ctx.doc, end)),
    };
    let navigable = p.bool("navigable").unwrap_or_else(|| crate::figures::navigable(ctx.doc, a, end));
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    let mut context: Vec<Obj> = ends.iter().filter(|e| **e != end).filter_map(|e| one(ctx.doc, *e, typed_element::TYPE)).collect();
    context.sort();
    context.dedup();
    let shape = crate::modifiers::Shape {
        itself: Some(end),
        context,
        ty: one(ctx.doc, end, typed_element::TYPE),
        lower,
        upper,
        composite: false,
        name: role.clone(),
    };
    let modifiers = crate::modifiers::read(ctx.doc, p, &shape, Some(end))?;
    own_end(ctx.doc, a, end)?;
    set_name(ctx.doc, end, &role)?;
    if let Some(typed) = p.str("multiplicity") {
        crate::members::set_multiplicity(ctx.doc, end, typed, "multiplicity")?;
    }
    if let Some(on) = p.bool("static") {
        ctx.doc.set(end, crate::feature::IS_STATIC, Value::Bool(on)).map_err(fail)?;
    }
    crate::modifiers::apply(ctx.doc, end, &modifiers)?;
    set_navigable(ctx.doc, a, end, navigable)?;
    // A file may give an end an aggregation; any edit takes it away.
    if aggregation(ctx.doc, end) != 0 {
        ctx.doc.set(end, property::AGGREGATION, Value::Enum(0)).map_err(fail)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, end)? }))
}

/// Moves the drawn lines of `element` to the nodes of its classes on each diagram, a link's to its
/// objects'; a diagram that does not show one the element now joins loses the line.
pub(crate) fn follow_ends(store: &mut Store, element: Obj) -> Result<(), CommandError> {
    let Some((from, to)) = crate::figures::ends(store, element).or_else(|| crate::links::line_ends(store, element)) else { return Ok(()) };
    let (_, edges, _) = archforge_diagram::views_of(store, element);
    for e in edges {
        let Some((d, _)) = store.container(e).map_err(fail)? else { continue };
        let node_of = |c: Obj| {
            list(store, d, archforge_diagram::diagram::NODE).into_iter().find(|n| one(store, *n, archforge_diagram::node::ELEMENT) == Some(c))
        };
        let (Some(source), Some(target)) = (node_of(from), node_of(to)) else {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
            continue;
        };
        if one(store, e, archforge_diagram::edge::SOURCE) == Some(source) && one(store, e, archforge_diagram::edge::TARGET) == Some(target) {
            continue;
        }
        store.set(e, archforge_diagram::edge::SOURCE, Value::Ref(source)).map_err(fail)?;
        store.set(e, archforge_diagram::edge::TARGET, Value::Ref(target)).map_err(fail)?;
        // Its bends were for the old ends.
        for w in list(store, e, archforge_diagram::edge::WAYPOINT) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

/// Why a realization's end that stays, `end`, named `which`, is wrong already: its id, the kind it
/// is, and the kind it needs (`needs`, with its article).
fn wrong_end(store: &Store, which: &str, end: Obj, needs: &str) -> String {
    let id = uuid_of(store, end).unwrap_or_default();
    let is = store.class_of(end).map(|c| store.universe().class_name(c)).unwrap_or_else(|_| "nothing".into());
    format!("the realization's existing {which} end {id} is of kind {is}; it must be {needs}")
}

/// `uml.relationship.reconnect`: one end of a relationship moved to another classifier, its rules kept and its lines following;
/// an association's ends drop, in the same step, what they subset or redefine that the rules no
/// longer allow, each listed under `dropped` (AR-126).
fn relationship_reconnect(ctx: &mut C<'_>, p: &Params) -> R {
    // A revision given is checked before anything else, so a caller that read the model before its
    // relationship went hears that the model changed, not that the relationship is unknown (AR-697).
    expected_revision_if_given(ctx, p)?;
    let key = "relationship";
    let id = text(p, key);
    let r = crate::RELATIONSHIPS.into_iter().find_map(|k| id_of(ctx.doc, p, key, k, "").ok()).ok_or_else(|| {
        refuse_unseen(
            key,
            format!(
                "{} is no association, generalization, dependency, interface realization, association class or template binding",
                crate::commands::short(id)
            ),
        )
    })?;
    let source = match text(p, "end") {
        "source" => true,
        "target" => false,
        e => return Err(refuse_unseen("end", format!("{e:?} is not source or target"))),
    };
    let class = ctx.doc.class_of(r).map_err(fail)?;
    // A dependency is reconnected only on the revision its caller read, as the contract for it says;
    // every other relationship keeps its released call, without one (AR-697).
    if class == DEPENDENCY {
        expected_revision(ctx, p)?;
    }
    // A dependency's end moves onto a package or a classifier, as one is drawn; every other
    // relationship's onto a classifier only (AR-696).
    let c = if class == DEPENDENCY {
        dependency_end(ctx.doc, p, "class", if source { End::Source } else { End::Target })?
    } else {
        classifier_of(ctx.doc, p, "class")?
    };
    let mut dropped: Vec<Json> = Vec::new();
    if crate::is_association(class) {
        let end = if source { End::Source } else { End::Target };
        let refused = if class == ASSOCIATION_CLASS {
            association_class_end_refusal(ctx.doc, "class", end, c, Some(r))
        } else {
            association_end_refusal(ctx.doc, "class", end, c)
        };
        if let Some(refused) = refused {
            return Err(refused);
        }
        let ends = ends_of(ctx.doc, r, key)?;
        let end = ends[if source { 0 } else { 1 }];
        if let Some(refused) = crate::objects::retype_refusal(ctx.doc, "class", end, Some(c)) {
            return Err(refused);
        }
        own_end(ctx.doc, r, end)?;
        crate::modifiers::set_type(ctx.doc, end, Some(c))?;
        // Moved, an end's type and the other end's context changed: what either subsets or
        // redefines that the rules no longer allow goes, in the same step, and is said.
        for e in ends {
            for (list, t) in crate::modifiers::drop_stale(ctx.doc, e)? {
                dropped.push(json!({ "end": uuid_of(ctx.doc, e)?, "list": list, "id": uuid_of(ctx.doc, t)?, "name": name_of(ctx.doc, t) }));
            }
        }
    } else if class == GENERALIZATION {
        let (specific, general) =
            crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the generalization joins no two classifiers"))?;
        let (s, g) = if source { (c, general) } else { (specific, c) };
        // A member of a generalization set keeps its ends, so every set stays one of a single
        // general classifier (AR-129).
        if (s, g) != (specific, general)
            && let Some(why) = crate::generalization_sets::reconnect_problem(ctx.doc, r)
        {
            return Err(refuse_unseen(key, why));
        }
        if let Some(problem) = generalization_problem(ctx.doc, s, g, Some(r)) {
            return Err(problem.refusal(ctx.doc, "class", s, g));
        }
        if source && s != specific {
            ctx.doc.remove_value(specific, classifier::GENERALIZATION, &Value::Ref(r)).map_err(fail)?;
            ctx.doc.push(s, classifier::GENERALIZATION, Value::Ref(r)).map_err(fail)?;
        }
        ctx.doc.set(r, generalization::GENERAL, Value::Ref(g)).map_err(fail)?;
    } else if class == INTERFACE_REALIZATION {
        let (implementing, contract) =
            crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the interface realization joins no class and interface"))?;
        let (i, c) = if source { (c, contract) } else { (implementing, c) };
        // The end that stays may be wrong already (a project edited by hand): that is the
        // realization's fault, not the classifier the moved end was dropped on.
        match realization_problem(ctx.doc, i, c, Some(r)) {
            Some(RealizationProblem::NotAClass) if !source => {
                let reason = Reason::WrongEnd { relationship: "realization", end: End::Source, kind: what(ctx.doc, implementing) };
                return Err(refuse(key, wrong_end(ctx.doc, "implementing", implementing, "a Class")).because(reason));
            }
            Some(RealizationProblem::NotAnInterface) if source => {
                let reason = Reason::WrongEnd { relationship: "realization", end: End::Target, kind: what(ctx.doc, contract) };
                return Err(refuse(key, wrong_end(ctx.doc, "contract", contract, "an Interface")).because(reason));
            }
            Some(problem) => return Err(problem.refusal(ctx.doc, "class", i, c)),
            None => {}
        }
        if i != implementing {
            ctx.doc.remove_value(implementing, behaviored_classifier::INTERFACE_REALIZATION, &Value::Ref(r)).map_err(fail)?;
            ctx.doc.push(i, behaviored_classifier::INTERFACE_REALIZATION, Value::Ref(r)).map_err(fail)?;
        }
        ctx.doc.set(r, interface_realization::CONTRACT, Value::Ref(c)).map_err(fail)?;
        mirror_ends(ctx.doc, r)?;
    } else if class == crate::TEMPLATE_BINDING {
        // A binding's source moves to another bound element, keeping its arguments; its target to
        // another template only when that one's parameters all have defaults (AR-131).
        if crate::figures::ends(ctx.doc, r).map(|(a, b)| if source { a } else { b }) != Some(c) {
            crate::bindings::reconnect(ctx.doc, r, source, c)?;
        }
    } else {
        // Only one client to one supplier is reconnected, and only within the model (AR-696).
        if list(ctx.doc, r, dependency::CLIENT).len() != 1 || list(ctx.doc, r, dependency::SUPPLIER).len() != 1 {
            return Err(refuse_unseen(key, "the dependency does not join one client to one supplier; remove it and draw it again"));
        }
        let (client, supplier) = crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the dependency joins no two elements"))?;
        let (cl, su) = if source { (c, supplier) } else { (client, c) };
        // The pair it leaves is checked, the end that stays among it: a loaded document may hold a
        // wrong one, which is the dependency's fault, said under `relationship` with its role; only
        // the new end is the class's (AR-696).
        let (kept, role, end) = if source { (supplier, "supplier", End::Target) } else { (client, "client", End::Source) };
        if !ctx.doc.class_of(kept).is_ok_and(|k| crate::is_classifier(k) || k == PACKAGE) {
            let why = Reason::WrongEnd { relationship: "dependency", end, kind: what(ctx.doc, kept) };
            let message = format!("the dependency's {role} is {}; a dependency here joins packages and classifiers only", a_what(ctx.doc, kept));
            return Err(refuse(key, message).because(why));
        }
        let outside = |o| format!("{} is outside this project's model, which a dependency stays within", uuid_of(ctx.doc, o).unwrap_or_default());
        if !crate::constraints::in_model(ctx.doc, kept) {
            return Err(refuse_unseen(key, format!("the dependency's {role} {}", outside(kept))));
        }
        if let Some((why, reason)) = crate::templates::parameter_element_why(ctx.doc, kept) {
            return Err(refuse(key, format!("the dependency's {role}: {why}")).because(reason));
        }
        if !crate::constraints::in_model(ctx.doc, c) {
            return Err(refuse_unseen("class", outside(c)));
        }
        if cl == su {
            let why = Reason::DependsOnItself { kind: crate::commands::what(ctx.doc, cl) };
            return Err(refuse("class", format!("{} cannot depend on itself", a_what(ctx.doc, cl))).because(why));
        }
        let (prop, old) = if source { (dependency::CLIENT, client) } else { (dependency::SUPPLIER, supplier) };
        // A new client moves the dependency to the package that owns its dependencies; the client
        // kept must have one too, or the dependency would be held nowhere (AR-696).
        let owner = if source { Some(dependency_owner(ctx.doc, c, "class")?) } else { dependency_owner(ctx.doc, client, key).map(|_| None)? };
        // Moved onto the ends another dependency has, it would repeat it: refused, never merged,
        // as Archforge's rule, not UML's; checked once the ends themselves are sound, so a client in
        // no package is said as that (AR-697).
        if (cl, su) != (client, supplier)
            && let Some(&other) = existing_matches(ctx.doc, Kind::Dependency, cl, su).first()
        {
            let message = format!(
                "{} depends on {} through the dependency {} already; select that one instead",
                a_what(ctx.doc, cl),
                a_what(ctx.doc, su),
                uuid_of(ctx.doc, other)?
            );
            let existing = crate::applications::name_or_id(ctx.doc, other).into();
            return Err(refuse("class", message).because(Reason::ConnectionExists { relationship: "dependency", existing }));
        }
        // Dropped back on the end it has, it changes nothing in the model, its owner and its lines
        // included, though a loaded document may draw a line elsewhere, and leaves no undo step; it
        // is selected, as after any reconnect (AR-697).
        if c == old {
            ctx.view.selection = vec![r];
            return Ok(json!({ "id": uuid_of(ctx.doc, r)?, "dropped": dropped }));
        }
        ctx.doc.remove_value(r, prop, &Value::Ref(old)).map_err(fail)?;
        ctx.doc.push(r, prop, Value::Ref(c)).map_err(fail)?;
        if let Some(owner) = owner {
            rehome(ctx.doc, r, owner)?;
        }
    }
    follow_ends(ctx.doc, r)?;
    ctx.view.selection = vec![r];
    Ok(json!({ "id": uuid_of(ctx.doc, r)?, "dropped": dropped }))
}

/// An association's or an association class's ends, two or more (AR-128), as the query commands
/// give them: each with its class, role, multiplicity, navigability, aggregation, static,
/// modifiers and qualifiers.
pub(crate) fn ends_json(store: &Store, r: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let ends: Vec<Json> = crate::nary::ends(store, r)
        .iter()
        .map(|e| {
            let mut end = json!({
                "id": id(*e),
                "class": one(store, *e, typed_element::TYPE).map_or(Json::Null, |t| json!(id(t))),
                "role": name_of(store, *e),
                "multiplicity": crate::figures::multiplicity(store, *e),
                "navigable": crate::figures::navigable(store, r, *e),
                "aggregation": AGGREGATIONS[aggregation(store, *e)],
                "static": store.get(*e, crate::feature::IS_STATIC).ok().and_then(|v| v.as_bool()).unwrap_or(false),
            });
            crate::modifiers::merge_into(store, *e, &mut end);
            // Its qualifiers, in order (AR-127).
            if let Some(fields) = end.as_object_mut() {
                fields.insert("qualifiers".to_string(), crate::qualifiers::qualifiers_json(store, *e));
            }
            end
        })
        .collect();
    Json::Array(ends)
}

/// A relationship as the query commands give it, with its description or nothing (AR-186) and the
/// findings of `found` about it (400-10a2), a merge with its status read with `checks`, whose
/// check past its limits is refused.
fn describe(store: &Store, r: Obj, found: &[crate::findings::Finding], checks: &mut Checks<'_>) -> R {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let (from, to) = crate::figures::ends(store, r).map_or((Json::Null, Json::Null), |(a, b)| (json!(id(a)), json!(id(b))));
    let mut out = match store.class_of(r).ok() {
        // An n-ary one has no from and to: its ends say its classes (AR-128).
        Some(c) if c == ASSOCIATION && crate::nary::is_nary(store, r) => {
            json!({ "id": id(r), "kind": "n-ary association", "name": name_of(store, r), "ends": ends_json(store, r) })
        }
        Some(c) if c == ASSOCIATION => {
            json!({ "id": id(r), "kind": "association", "name": name_of(store, r), "from": from, "to": to, "ends": ends_json(store, r) })
        }
        Some(c) if c == ASSOCIATION_CLASS => {
            json!({ "id": id(r), "kind": "association_class", "name": name_of(store, r), "from": from, "to": to, "ends": ends_json(store, r) })
        }
        Some(c) if c == GENERALIZATION => {
            let sets: Vec<Json> = crate::generalization_sets::sets_of(store, r)
                .into_iter()
                .map(|s| json!({ "id": id(s), "name": name_of(store, s), "label": crate::generalization_sets::label(store, s) }))
                .collect();
            json!({ "id": id(r), "kind": "generalization", "specific": from, "general": to, "sets": sets })
        }
        Some(c) if c == INTERFACE_REALIZATION => json!({ "id": id(r), "kind": "realization", "implementing": from, "contract": to }),
        Some(c) if c == crate::TEMPLATE_BINDING => crate::bindings::binding_json(store, r),
        // A package import goes by its two packages and its visibility; it has no name (AR-590).
        Some(c) if c == crate::PACKAGE_IMPORT => json!({
            "id": id(r),
            "kind": "package_import",
            "importing": from,
            "imported": to,
            "visibility": crate::package_relationships::visibility_of(store, r).map_or(Json::Null, |v| json!(v.literal())),
        }),
        // A package merge goes by its two packages and its current validation status (AR-611).
        Some(c) if c == crate::PACKAGE_MERGE => json!({
            "id": id(r),
            "kind": "package_merge",
            "receiving": from,
            "merged": to,
            "status": crate::package_relationships::merge_status(store, checks, r)?,
        }),
        _ => json!({ "id": id(r), "kind": "dependency", "name": name_of(store, r), "client": from, "supplier": to }),
    };
    if let Some(fields) = out.as_object_mut() {
        fields.insert("description".to_string(), Json::String(crate::descriptions::description_of(store, r)));
        fields.insert("findings".to_string(), store.uuid(r).map_or(Json::Array(Vec::new()), |u| crate::findings::about(found, u)));
    }
    Ok(out)
}

/// `uml.relationship.list`: the relationships that touch a class, an interface, an enumeration, a
/// data type or a primitive type, given as `class`, or a package, given as `package`: its imports
/// either way and its dependencies (AR-590), and its merges either way (AR-611); exactly one of the
/// two is given. Each comes with UML's
/// findings about it, read at the revision the call runs on from the thread's one findings source,
/// which collects once for a state (400-10a2).
fn relationship_list(ctx: &mut C<'_>, p: &Params) -> R {
    let at = ctx.revision();
    let store = &*ctx.doc;
    let listed = match (p.str("class"), p.str("package")) {
        (Some(_), None) => relationships_of(store, classifier_of(store, p, "class")?),
        (None, Some(_)) => crate::package_relationships::relationships_of(store, id_of(store, p, "package", PACKAGE, "a package")?),
        (Some(_), Some(_)) => return Err(refuse_unseen("package", "give a class or a package, not both")),
        (None, None) => return Err(refuse_unseen("class", "give a class or a package whose relationships to list")),
    };
    let found = crate::findings::shared(store, at);
    // A merge's status is its receiving package's check, kept in the view for the model as it is.
    let mut checks = Checks::new(&mut ctx.view.kept, at, "package");
    Ok(json!({ "relationships": listed.into_iter().map(|r| describe(store, r, &found, &mut checks)).collect::<Result<Vec<_>, _>>()? }))
}

/// Whether there is anything whose relationships may be listed: a classifier, or a package (AR-590).
fn has_related(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || c == PACKAGE)) {
        Ok(())
    } else {
        Err(crate::constraints::NO_CONTEXTS)
    }
}

macro_rules! end_lines {
    () => {
        concat!(
            "association: string; the association's or association class's id\n",
            "end: integer, 0..31; which end, 0 at the class or interface it was drawn from, 1 at the other; an n-ary association's end by its place among its ends from 0; every other field left out keeps what the end has, and clearing is said explicitly\n",
            "role: string?; the end's role name, \"\" for none; never another end's role whatever the case; an association class's end never takes one of its attributes' names; left out, kept\n",
            "multiplicity: string?; 1, 0..1, *, 1..*, 2..5, \"\" for none; left out, kept\n",
            "navigable: bool?; the association navigates to this end; never the whole's end of an aggregation or composition; left out, kept\n",
            "aggregation: string?, none|shared|composite; this end is a part of the other end's class, shared or composed; an n-ary association's ends take none; left out, kept\n",
            "static: bool?; belongs to the class, not its instances; left out, kept\n",
            kept_modifier_lines!()
        )
    };
}

/// Relating classes' commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.association.add",
            "Add association",
            &["Association"],
            None,
            concat!(
                "from: string; the id of the class or interface it is drawn from, the whole of an aggregation or composition; never an enumeration, a data type or a primitive type\n",
                "to: string; the id of the class or interface it is drawn to, the part of an aggregation or composition; never an enumeration, a data type or a primitive type\n",
                "kind: string = \"association\", association|directed|aggregation|composition; directed navigates only to the second class\n",
                "name: string = \"\"; the association's name, or nothing"
            ),
            has_classes,
            association_add
        ),
        cmd!(
            "uml.association.set-end",
            "Set association end",
            &["Association", "Association class"],
            None,
            end_lines!(),
            has_classes,
            association_set_end
        ),
        cmd!(
            "uml.association-class.add",
            "Add association class",
            &["Association class"],
            None,
            concat!(
                "from: string; the id of the class it is drawn from, in whose package it goes; a class or an association class, never an interface, an enumeration, a data type or a primitive type\n",
                "to: string; the id of the class it is drawn to; a class or an association class, never an interface, an enumeration, a data type or a primitive type\n",
                "name: string = \"\"; its name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types and association classes), or nothing; its ends have no roles or multiplicities and navigate to neither class until set with uml.association.set-end, and its attributes and operations are added as a class's"
            ),
            has_classes,
            association_class_add
        ),
        cmd!(
            "uml.generalization.add",
            "Add generalization",
            &["Generalization"],
            None,
            concat!(
                "specific: string; the id of the class, interface, enumeration, data type or primitive type that specializes; never a built-in type\n",
                "general: string; the id of the class, interface, enumeration, data type or primitive type it specializes: an interface specializes only an interface, a class never specializes one, an enumeration specializes only an enumeration and is specialized only by one, and a data type and a primitive type likewise only their own kind; never a final one"
            ),
            has_classes,
            generalization_add
        ),
        cmd!(
            "uml.classifier.set",
            "Set classifier",
            &["Class", "Interface", "Enumeration", "Data type", "Primitive type", "Association class"],
            None,
            concat!(
                "classifier: string; the id of the class, interface, enumeration, data type, primitive type or association class; every field left out keeps its value\n",
                "final: bool?; nothing may specialize it (UML's isFinalSpecialization, not the leaf setting): made final only while no generalization specializes it and never for a built-in type; cleared, other classifiers may specialize it again; left out, kept\n",
                "leaf: bool?; nothing may redefine it (UML's isLeaf), written {leaf} after its name: made leaf only while nothing redefines it and never for a built-in type; cleared, it may be redefined again; left out, kept\n",
                "visibility: string?, public|private; whether it is visible outside its owner: public, as every classifier is until set, passes it on to what imports its package; private keeps it to its owner; never changed for a built-in type; left out, kept\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; needed with visibility, refused when left out, null or not the revision the model is at; without visibility checked whenever given, and left out or null not checked"
            ),
            has_classes,
            classifier_set
        ),
        cmd!(
            "uml.dependency.add",
            "Add dependency",
            &["Dependency"],
            None,
            concat!(
                "client: string; the id of the package, class, interface, enumeration, data type, primitive type or association class that depends; a package owns the dependency, a classifier's package does otherwise\n",
                "supplier: string; the id of the package, class, interface, enumeration, data type, primitive type or association class it depends on, never the client itself\n",
                "name: string = \"\"; the dependency's name, or nothing; a dependency reused keeps its own\n",
                "existing: string?; the id of the dependency to reuse among the candidates a call gave, one that joins the client to the supplier; refused when it no longer does (removed or reconnected since), naming the ones that do; left out or null, a single dependency that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one\n",
                "diagram: string?; the id of a diagram to show the dependency on as well, between the nodes source and target: a dependency added gets its line there with its name, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded); with it, each candidate has shown, whether the diagram showed it before the call; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the client; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the supplier; refused as diagram.connect refuses it, with nothing changed"
            ),
            has_dependency_ends,
            dependency_add
        ),
        cmd!(
            "uml.realization.add",
            "Add interface realization",
            &["Interface realization"],
            None,
            concat!(
                "class: string; the id of the class that implements the interface, its implementing classifier; only a class implements\n",
                "interface: string; the id of the interface it implements, its contract; a class realizes an interface once"
            ),
            has_classes,
            realization_add
        ),
        cmd!(
            "uml.relationship.rename",
            "Rename relationship",
            &["Association", "Dependency"],
            None,
            "relationship: string; the association's or dependency's id\nname: string; the new name, or nothing",
            has_dependency_ends,
            relationship_rename
        ),
        cmd!(
            "uml.relationship.reconnect",
            "Reconnect relationship",
            &["Association", "Generalization", "Dependency", "Interface realization", "Association class", "Template binding"],
            None,
            concat!(
                "relationship: string; the association's, generalization's, dependency's, interface realization's, association class's or template binding's id\n",
                "end: string, source|target; the end to move: the classifier it was drawn from (the specific one, the client, the implementing class, the bound element) or to\n",
                "class: string; the id of the class, interface, enumeration, data type or primitive type the end moves to; an association's end never moves to an enumeration, a data type or a primitive type; a generalization in a generalization set keeps its ends, refused naming its sets; a generalization's end keeps its rules: an interface specializes only an interface, a class never one, an enumeration only an enumeration, a data type only a data type, a primitive type only a primitive type, a built-in type nothing, and the general end never moves onto a final classifier; a realization's source is a class and its target an interface, the class realizing it once; an association class's ends move only onto a class or another association class; a template binding's source moves onto another class, interface or data type of the template's kind, keeping its arguments, and its target onto another template only when every parameter of that one has a default (else uml.template-binding.set gives the template with its arguments); a moved association's ends drop what they subset or redefine that the rules no longer allow, listed under dropped in the result; a dependency's end moves onto a package as well, of the model, never so that it joins one client to one supplier that another dependency of just those two ends joins already; dropped back on the end it has, with its expected_revision and its kept ends checked as for any move, it changes nothing in the model and is selected\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; needed to move a dependency's end, refused when left out, null or not the revision the model is at; for any other relationship checked whenever given, and left out or null not checked"
            ),
            has_reconnect_ends,
            relationship_reconnect
        ),
        cmd!(
            query "uml.relationship.list",
            "List relationships",
            &["Association", "Generalization", "Dependency", "Interface realization", "Association class", "Template binding"],
            None,
            concat!(
                "class: string?; the class's, interface's, enumeration's, data type's, primitive type's or association class's id; give it or package, not both\n",
                "package: string?; a package's id, to list its imports, those it holds and those that import it, its merges, those it holds and those that merge it, and its dependencies either way; give it or class, not both"
            ),
            has_related,
            relationship_list
        ),
        cmd!(
            query "uml.relationship.convert.preview",
            "Preview relationship conversion",
            &["Dependency", "Package import", "Package merge"],
            None,
            concat!(
                "relationship: string; the id of the ordinary dependency (one client, one supplier; never a usage or another specialised dependency), package import or package merge to convert; nothing changes\n",
                "target_kind: string, dependency|package_import|package_merge; the kind it would become, never the kind it is (refused as SameKind); direction kept: client, importing package and receiving package stand for one another, as do supplier, imported package and merged package; an import or a merge joins two packages of the model only, a classifier end refused as WrongEnd; a merge meets merge.general.C1-C3, and its other merge rules are checked as uml.package-merge.add checks them, a broken one listed under validation and never refused, a check that reaches its limits refused as ResourceLimit\n",
                "visibility: string?, public|private; the new import's visibility, needed for package_import and never assumed (refused as VisibilityNeeded when left out); refused for dependency and package_merge, which take none here; with a survivor only requested, the survivor keeping its own\n",
                "survivor: string?; the id of the existing relationship of target_kind, joining the same two ends in the same direction, to reuse in its place instead of a new one; refused when it does not (removed or reconnected since), naming those that do (StaleChoice); left out or null, the only one is reused, several are refused naming them (SurvivorNeeded), and none gives a new one\n",
                "final_visibility: string?, public|private; the visibility a package import reused as survivor ends with, listed under changes when it is not its own; left out or null, it keeps its own; refused without a survivor and for dependency and package_merge"
            ),
            crate::commands::has_packages,
            crate::convert::preview
        ),
        cmd!(
            "uml.relationship.convert.apply",
            "Apply relationship conversion",
            &["Dependency", "Package import", "Package merge"],
            None,
            concat!(
                "relationship: string; the id of the relationship a preview converted, as uml.relationship.convert.preview took it\n",
                "target_kind: string, dependency|package_import|package_merge; the kind it becomes, as the preview took it\n",
                "visibility: string?, public|private; the new import's visibility, as the preview took it: needed for package_import, refused for the other kinds\n",
                "survivor: string?; as the preview took it; a preview that reuses a survivor, chosen or the only one, writes its final values to it and moves the original's comments, references, stereotypes and lines onto it, the answer mapping the original to it\n",
                "final_visibility: string?, public|private; as the preview took it; one left without the import the preview reused is refused as ReviewRequired\n",
                "token: object; the preview's token, {\"history\": h, \"revision\": r, \"preview\": n, \"digest\": d}, applied once: one of another history is refused as ReviewRequired, one an apply in this session used already, its number and digest both, as PreviewSpent with the earlier answer's old and new ids, nothing applied again, one whose preview number this session did not give for its digest, or gave before its last 64 previews, or so long ago that it is no longer among its last 64 applies, as PreviewUnverifiable, and one lacking history, preview or digest as PreviewTokenMissing; the preview is recomputed from the parameters above, and a token of another history or whose digest is not the recomputed one's (the model changed what the preview says since) is refused as ReviewRequired, nothing changed and nothing recomputed and applied in its place; preview again and review that"
            ),
            crate::commands::has_packages,
            crate::convert::apply
        ),
    ]
}
