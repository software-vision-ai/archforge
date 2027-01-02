use archforge_diagram::ProjectView;
pub(crate) use archforge_diagram::with_article;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason, always, expected_revision};
use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::{
    ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, INSTANCE_SPECIFICATION, INTERFACE, PACKAGE, PRIMITIVE_TYPE, VisibilityKind, enumeration,
    named_element, package, packageable_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const MAX_NAME: usize = 128;

pub const NO_PACKAGES: &str = "There is no package yet.";

pub(crate) fn refuse(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

pub(crate) fn refuse_for(key: &str, (why, reason): (String, Reason)) -> CommandError {
    refuse(key, why).because(reason)
}

pub(crate) fn refuse_unseen(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

pub(crate) fn no_element(key: &str, id: &str) -> CommandError {
    refuse(key, format!("there is no element {}", short(id))).because(Reason::NoElement { id: short(id) })
}

pub(crate) fn fail(e: Invalid) -> CommandError {
    CommandError::new(e.to_string())
}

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

pub(crate) fn has_classifier(f: &Facts<'_, Store, ProjectView>, asked: impl Fn(ClassId) -> bool, why: &'static str) -> Result<(), &'static str> {
    let named = |c| [crate::ACTOR, crate::USE_CASE, crate::COMPONENT].contains(&c) || asked(c);
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(named)) { Ok(()) } else { Err(why) }
}

pub(crate) fn element_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let obj = live_element_of(store, p, key)?;
    match crate::templates::parameter_element_why(store, obj) {
        Some(why) => Err(refuse_for(key, why)),
        None => Ok(obj),
    }
}

pub(crate) fn live_element_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let id = text(p, key);
    let Some(uuid) = Uuid::parse(id) else { return Err(refuse_unseen(key, format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| no_element(key, id))
}

pub(crate) fn id_of(store: &Store, p: &Params, key: &str, class: ClassId, what: &str) -> Result<Obj, CommandError> {
    let obj = element_of(store, p, key)?;
    if store.class_of(obj).ok() != Some(class) {
        let refused = refuse_unseen(key, format!("{} is {}, not {what}", text(p, key), a_what(store, obj)));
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
    if let Some(refused) = crate::profiles::library_refusal(store, key, obj) {
        return Err(refused);
    }
    Ok(obj)
}

pub(crate) fn a_what(store: &Store, o: Obj) -> String {
    with_article(what(store, o))
}

pub(crate) fn classifier_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let obj = element_of(store, p, key)?;
    if !store.class_of(obj).is_ok_and(crate::is_classifier) {
        return Err(refuse_unseen(
            key,
            format!(
                "{} is {}, not a class, an interface, an enumeration, a data type, a primitive type or an association class",
                text(p, key),
                a_what(store, obj)
            ),
        ));
    }
    if let Some(refused) = crate::profiles::library_refusal(store, key, obj) {
        return Err(refused);
    }
    Ok(obj)
}

pub fn model(store: &Store) -> Result<Obj, CommandError> {
    store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_core::MODEL)).ok_or_else(|| fault("the project has no model root"))
}

pub(crate) fn members(store: &Store, owner: Obj, prop: archforge_mof::PropId, class: ClassId) -> Vec<Obj> {
    store
        .list(owner, prop)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|o| store.is_alive(*o) && store.class_of(*o).ok() == Some(class))
        .collect()
}

pub fn packages(store: &Store) -> Vec<Obj> {
    model(store).map(|m| members(store, m, archforge_core::model::MEMBER, PACKAGE)).unwrap_or_default()
}

pub fn subpackages(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, PACKAGE)
}

pub fn all_packages(store: &Store) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut stack: Vec<Obj> = packages(store).into_iter().rev().collect();
    while let Some(p) = stack.pop() {
        out.push(p);
        stack.extend(subpackages(store, p).into_iter().rev());
    }
    out
}

pub const ROOT_TAG: &str = "archforge.root";

pub fn root_package(store: &Store) -> Option<Obj> {
    let top = packages(store);
    let m = model(store).ok()?;
    store.list(m, archforge_core::model::TAG).ok()?.iter().filter_map(Value::as_ref).find_map(|tag| {
        let named = store.get(tag, archforge_core::tag::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).as_deref() == Some(ROOT_TAG);
        let element = store.list(tag, archforge_core::tag::ELEMENT).ok()?.iter().filter_map(Value::as_ref).next();
        element.filter(|e| named && top.contains(e))
    })
}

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

fn holder_of(store: &Store, parent: Option<Obj>) -> Option<Obj> {
    parent.or_else(|| model(store).ok())
}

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

pub fn classes(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, CLASS)
}

pub fn interfaces(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, INTERFACE)
}

pub fn enumerations(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ENUMERATION)
}

pub fn data_types(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, DATA_TYPE)
}

pub fn primitive_types(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, PRIMITIVE_TYPE)
}

pub fn association_classes(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ASSOCIATION_CLASS)
}

pub fn literals(store: &Store, enumeration: Obj) -> Vec<Obj> {
    members(store, enumeration, enumeration::OWNED_LITERAL, crate::ENUMERATION_LITERAL)
}

pub fn classifiers(store: &Store, package: Obj) -> Vec<Obj> {
    store
        .list(package, package::PACKAGED_ELEMENT)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|o| store.is_alive(*o) && store.class_of(*o).is_ok_and(crate::is_classifier))
        .collect()
}

pub(crate) fn what(store: &Store, o: Obj) -> &'static str {
    match store.class_of(o).ok() {
        Some(c) if c == CLASS => "class",
        Some(c) if c == ASSOCIATION_CLASS => "association class",
        Some(c) if c == crate::ASSOCIATION => "association",
        Some(c) if c == crate::GENERALIZATION => "generalization",
        Some(c) if c == crate::INCLUDE => "include",
        Some(c) if c == INTERFACE => "interface",
        Some(c) if c == ENUMERATION => "enumeration",
        Some(c) if c == DATA_TYPE => "data type",
        Some(c) if c == PRIMITIVE_TYPE => "primitive type",
        Some(c) if c == crate::ACTOR => "actor",
        Some(c) if c == crate::USE_CASE => "use case",
        Some(c) if c == crate::COMPONENT => "component",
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

pub fn package_of(store: &Store, class: Obj) -> Option<Obj> {
    store.container(class).ok().flatten().map(|(c, _)| c).filter(|c| store.class_of(*c).ok() == Some(PACKAGE))
}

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

fn parent_param(store: &mut Store, p: &Params, key: &str) -> Result<Option<Obj>, CommandError> {
    if text(p, key).is_empty() { ensure_root(store).map(Some) } else { id_of(store, p, key, PACKAGE, "a package").map(Some) }
}

fn model_root(ctx: &mut C<'_>, _p: &Params) -> R {
    let root = ensure_root(ctx.doc)?;
    Ok(json!({ "id": uuid_of(ctx.doc, root)? }))
}

fn place_package(store: &mut Store, pkg: Obj, parent: Option<Obj>) -> Result<(), CommandError> {
    match parent {
        Some(parent) => store.push(parent, package::PACKAGED_ELEMENT, Value::Ref(pkg)).map_err(fail)?,
        None => store.push(model(store)?, archforge_core::model::MEMBER, Value::Ref(pkg)).map_err(fail)?,
    };
    Ok(())
}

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

fn package_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let name = text(p, "name");
    if let Some(refused) = crate::members::types_problem(ctx.doc, pkg, name, package_of(ctx.doc, pkg), "name") {
        return Err(refused);
    }
    check_name(ctx.doc, holder_of(ctx.doc, package_of(ctx.doc, pkg)), PACKAGE, name, Some(pkg))?;
    let old = name_of(ctx.doc, pkg);
    set_name(ctx.doc, pkg, name)?;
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

pub fn packaged_visibility(store: &Store, o: Obj) -> Option<VisibilityKind> {
    match store.get(o, packageable_element::VISIBILITY) {
        Ok(Value::Enum(i)) => VisibilityKind::from_index(i),
        _ => None,
    }
}

pub(crate) fn set_packaged_visibility(store: &mut Store, o: Obj, to: VisibilityKind) -> Result<(), CommandError> {
    store.set(o, packageable_element::VISIBILITY, Value::Enum(to.index())).map_err(fail)
}

fn package_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if p.str("visibility").is_some() {
        let to = crate::package_relationships::visibility(p)?;
        set_packaged_visibility(ctx.doc, pkg, to)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)?, "visibility": packaged_visibility(ctx.doc, pkg).map(VisibilityKind::literal) }))
}

pub(crate) fn detach(store: &mut Store, obj: Obj) -> Result<(), CommandError> {
    if let Some((owner, prop)) = store.container(obj).map_err(fail)? {
        store.remove_value(owner, prop, &Value::Ref(obj)).map_err(fail)?;
    }
    Ok(())
}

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

pub(crate) fn classifier_move(ctx: &mut C<'_>, p: &Params, kind: ClassId, key: &str, what: &str) -> R {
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

pub(crate) fn classifier_add(ctx: &mut C<'_>, p: &Params, kind: ClassId) -> R {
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

pub(crate) fn classifier_rename(ctx: &mut C<'_>, p: &Params, kind: ClassId, key: &str, what: &str) -> R {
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
    check_name(ctx.doc, crate::nesting::owner_of(ctx.doc, c), kind, name, Some(c))?;
    set_name(ctx.doc, c, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn class_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, CLASS, "class", "a class")
}

fn class_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, CLASS)
}

fn class_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, CLASS, "class", "a class")
}

fn interface_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, INTERFACE, "interface", "an interface")
}

fn interface_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, INTERFACE)
}

fn interface_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, INTERFACE, "interface", "an interface")
}

fn enumeration_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, ENUMERATION, "enumeration", "an enumeration")
}

fn enumeration_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, ENUMERATION)
}

fn enumeration_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, ENUMERATION, "enumeration", "an enumeration")
}

fn data_type_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, DATA_TYPE, "data_type", "a data type")
}

fn data_type_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, DATA_TYPE)
}

fn data_type_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, DATA_TYPE, "data_type", "a data type")
}

fn primitive_type_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, PRIMITIVE_TYPE, "primitive_type", "a primitive type")
}

fn primitive_type_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, PRIMITIVE_TYPE)
}

fn primitive_type_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, PRIMITIVE_TYPE, "primitive_type", "a primitive type")
}

fn association_class_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, ASSOCIATION_CLASS, "association_class", "an association class")
}

fn association_class_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, ASSOCIATION_CLASS, "association_class", "an association class")
}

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
                "actors": crate::actors::actors(store, pkg).len(), "use_cases": crate::use_cases::owned(store, pkg).len(),
                "components": crate::components::components(store, pkg).len(),
                "findings": store.uuid(pkg).map_or(Json::Array(Vec::new()), |u| crate::findings::about(&found, u)),
            })
        })
        .collect();
    Ok(json!({ "packages": items }))
}

fn class_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> =
        classes(store, pkg).into_iter().map(|c| json!({ "id": uuid_of(store, c).unwrap_or_default(), "name": name_of(store, c) })).collect();
    Ok(json!({ "classes": items }))
}

fn interface_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> =
        interfaces(store, pkg).into_iter().map(|c| json!({ "id": uuid_of(store, c).unwrap_or_default(), "name": name_of(store, c) })).collect();
    Ok(json!({ "interfaces": items }))
}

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

fn primitive_type_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> = primitive_types(store, pkg)
        .into_iter()
        .map(|t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t), "built_in": crate::members::is_built_in(store, t) }))
        .collect();
    Ok(json!({ "primitive_types": items }))
}

fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    store.list(pkg, package::PACKAGED_ELEMENT).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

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

pub fn at_packages_going(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let package = |o: Obj| store.is_alive(o) && store.class_of(o).ok() == Some(PACKAGE);
    let taken: std::collections::BTreeSet<Obj> = objs
        .iter()
        .copied()
        .filter(|o| store.is_alive(*o) && !(package(*o) && package_of(store, *o).is_some()))
        .flat_map(|o| archforge_diagram::within(store, o).unwrap_or_default())
        .collect();
    let any_package =
        |o: Obj| store.is_alive(o) && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, archforge_mof::TypeRef::Class(PACKAGE)));
    let packages: Vec<Obj> = objs.iter().chain(&taken).copied().filter(|o| any_package(*o)).collect();
    incident_to_packages(store, &packages, &[crate::DEPENDENCY, crate::PACKAGE_IMPORT, crate::PACKAGE_MERGE])
}

pub fn going_along(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let (classes, _) = going_for_constraints(store, objs);
    let classes: Vec<Obj> = classes.into_iter().collect();
    at_packages_going(store, objs).into_iter().chain(going_with(store, &classes)).collect()
}

pub(crate) fn classifiers_within(store: &Store, pkg: Obj) -> Vec<Obj> {
    let (mut out, mut stack, mut seen) = (Vec::new(), vec![pkg], std::collections::BTreeSet::new());
    while let Some(p) = stack.pop() {
        if !seen.insert(p) {
            continue;
        }
        for c in held(store, p).into_iter().filter(|c| store.class_of(*c).is_ok_and(|c| crate::use_cases::is_owning_classifier(store, c))) {
            out.push(c);
            out.extend(crate::nesting::held_within(store, c));
        }
        stack.extend(subpackages(store, p).into_iter().rev());
    }
    out
}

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

struct HandUp {
    going: std::collections::BTreeSet<Obj>,
    types: Option<Obj>,
    handed: std::collections::BTreeMap<(Obj, String), Vec<(archforge_mof::NameKind, Obj)>>,
}

impl HandUp {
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

    fn problem(&mut self, store: &Store, pkg: Obj) -> Result<(), CommandError> {
        let Some(home) = home_of_held(store, pkg, &self.going) else { return Ok(()) };
        let up = |why: String, reason: Reason| refuse("ids", format!("its contents cannot move up: {why}")).because(reason);
        for o in held(store, pkg).into_iter().filter(|o| !self.going.contains(o)) {
            let n = name_of(store, o);
            let Ok(class) = store.class_of(o) else { continue };
            if crate::names::kind(class) == Some(crate::names::CLASSIFIER)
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

fn receiver(store: &Store, objs: &[Obj], parent: Obj) -> Option<Obj> {
    let (mut at, mut taker, mut seen, mut again) = (parent, None, std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let holder = |o: Obj| {
        let up = store.container(o).ok().flatten().map(|(c, _)| c);
        up.filter(|c| store.class_of(*c).is_ok_and(|class| class == PACKAGE || class == crate::PROFILE))
    };
    while seen.insert(at) || (taker.is_none() && again.insert(at)) {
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

fn not_removable(store: &Store, o: Obj) -> CommandError {
    match uuid_of(store, o) {
        Ok(id) => refuse("ids", format!("{id} cannot be removed yet"))
            .because(Reason::ElementNotRemovable { name: crate::applications::name_or_id(store, o) }),
        Err(e) => e,
    }
}

fn outermost(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let named: std::collections::BTreeSet<Obj> = objs.iter().copied().collect();
    let takes_along = |o: Obj| store.class_of(o).ok() != Some(PACKAGE) || package_of(store, o).is_none();
    let mut above = Above::new(|h| named.contains(&h) && takes_along(h));
    objs.iter().copied().filter(|o| above.first(store, *o).is_none()).collect()
}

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

fn apart(store: &Store, objs: &[Obj], with: Vec<Obj>, classes: &[Obj]) -> Vec<Obj> {
    let named: std::collections::BTreeSet<Obj> = objs.iter().copied().collect();
    let takes_along = |o: Obj| store.class_of(o).ok() != Some(PACKAGE) || package_of(store, o).is_none();
    let mut above = Above::new(|h| named.contains(&h) && takes_along(h));
    let mut holder_of = |o: Obj| above.first(store, o);
    let held: std::collections::BTreeMap<Obj, Obj> = with.iter().copied().filter_map(|r| Some((r, holder_of(r)?))).collect();
    let mut crossing = std::collections::BTreeSet::new();
    if !held.is_empty() {
        let related = |c: Obj| crate::relations::relationships_of(store, c).into_iter().chain(crate::templates::bindings_to(store, c));
        let mut queue: Vec<Obj> = classes.to_vec();
        let mut seen: std::collections::BTreeSet<Obj> = queue.iter().copied().collect();
        while let Some(c) = queue.pop() {
            let tag = if named.contains(&c) { Some(c) } else { holder_of(c) };
            for n in crate::nesting::held(store, c) {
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
            early.extend(crate::nesting::held(store, c));
            for r in related(c) {
                if held.contains_key(&r) && crossing.insert(r) && store.class_of(r).ok() == Some(ASSOCIATION_CLASS) {
                    early.push(r);
                }
            }
        }
    }
    with.into_iter().filter(|r| !held.contains_key(r) || crossing.contains(r)).collect()
}

struct Removal {
    objs: Vec<Obj>,
    incident: Vec<Obj>,
    receivers: std::collections::BTreeMap<Obj, Obj>,
    links: Vec<Obj>,
    doomed: std::collections::BTreeSet<Obj>,
    empty: std::collections::BTreeSet<Obj>,
    plan: std::collections::BTreeSet<Obj>,
}

pub fn removal_refusal(store: &Store, objs: &[Obj]) -> Option<CommandError> {
    removal_of(store, objs).err()
}

fn removal_of(store: &Store, objs: &[Obj]) -> Result<Removal, CommandError> {
    let kept = outermost(store, objs);
    let objs = kept.as_slice();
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
        crate::ACTOR,
        crate::USE_CASE,
        crate::COMPONENT,
        crate::INCLUDE,
    ];
    let incident = at_packages_going(store, objs);
    let (gone_classes, gone_generalizations) = going_for_constraints(store, objs);
    let classes: Vec<Obj> = gone_classes.iter().copied().collect();
    let with = going_with(store, &classes);
    let params = removed_parameters(store, objs);
    if let Some(refused) = crate::templates::removals_problem(store, &params, |b| goes_by(store, objs, &with, b)) {
        return Err(refused);
    }
    let taken = with.iter().copied().filter(|r| store.class_of(*r).ok() == Some(ASSOCIATION_CLASS));
    let taken = taken.flat_map(|r| std::iter::once(r).chain(crate::nesting::held_within(store, r)));
    let gone_classifiers: std::collections::BTreeSet<Obj> = gone_classes.iter().copied().chain(taken).collect();
    let named: Vec<Obj> = incident.iter().chain(&with).chain(objs).copied().collect();
    let nested = |o: Obj| store.class_of(o).ok() == Some(PACKAGE) && package_of(store, o).is_some();
    let Whole { roots, links, all: mut doomed } = whole(store, objs, with.clone(), &classes);
    let mut hand_up = HandUp::new(store, objs, &doomed, with.clone(), &classes);
    for o in objs.iter().filter(|o| store.is_alive(**o)) {
        if let Some(why) = crate::templates::parameter_element_why(store, *o) {
            return Err(refuse_for("ids", why));
        }
        let class = store.class_of(*o).map_err(fail)?;
        let end = class == crate::PROPERTY && store.get(*o, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_some();
        if end && crate::nary::association_of_end(store, *o).is_some() {
            return Err(refuse_unseen(
                "ids",
                format!("{} is an end of an n-ary association; remove it with uml.association.remove-end", uuid_of(store, *o)?),
            ));
        }
        if let Some(refused) = crate::profiles::removal_problem_with(store, *o, &named) {
            return Err(refused);
        }
        let no_object = class == INSTANCE_SPECIFICATION && !crate::objects::is_object(store, *o) && !crate::links::is_link(store, *o);
        if !removable.contains(&class) || end || no_object {
            return Err(not_removable(store, *o));
        }
        if Some(*o) == root_package(store) {
            return Err(refuse("ids", "the model's root package holds the whole model and stays").because(Reason::RootPackageKept));
        }
        if let Some(why) = crate::members::removal_problem(store, *o) {
            return Err(refuse_for("ids", why));
        }
        if class == crate::CLASSIFIER_TEMPLATE_PARAMETER && !crate::templates::is_parameter(store, *o) {
            return Err(not_removable(store, *o));
        }
        if class == PACKAGE
            && let Some(parent) = package_of(store, *o)
        {
            hand_up.problem(store, *o)?;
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
    if let Some(why) = crate::templates::constraint_problem(store, &gone_classifiers, &gone_generalizations, objs) {
        return Err(refuse_for("ids", why));
    }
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
    let going: Vec<Obj> =
        gone_classes.iter().chain(&gone_generalizations).copied().chain(going_with(store, &classes)).chain(incident.iter().copied()).collect();
    if let Some(refused) = crate::applications::literal_refusal(store, "ids", |o| goes_by(store, objs, &going, o)) {
        return Err(refused);
    }
    if let Some(refused) = crate::objects::named_refusal(store, &doomed) {
        return Err(refused);
    }
    Ok(Removal { objs: kept, incident, receivers, links, doomed, empty, plan })
}

pub fn remove_elements(store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, CommandError> {
    let Removal { objs, incident, receivers, links, mut doomed, empty, plan } = removal_of(store, objs)?;
    let first: std::collections::BTreeSet<Obj> = incident.iter().copied().collect();
    let mut objs: Vec<Obj> = incident.into_iter().chain(objs.iter().copied().filter(|o| !first.contains(o))).collect();
    let nested: Vec<Obj> = objs
        .iter()
        .filter(|o| store.is_alive(**o) && store.class_of(**o).is_ok_and(|c| crate::use_cases::is_owning_classifier(store, c)))
        .flat_map(|o| crate::nesting::held_within(store, *o))
        .collect();
    for n in nested {
        if !objs.contains(&n) {
            objs.push(n);
        }
    }
    let standing = archforge_diagram::Standing::before(store, |c| is_relationship_kind(store, c));
    let mut gone = 0;
    for s in empty {
        gone += crate::data_values::destroy(store, s).map_err(fail)?;
    }
    let params = removed_parameters(store, &objs);
    objs.retain(|o| !params.contains(o) && !crate::templates::is_parameter(store, *o));
    let objs = objs.as_slice();
    let orphans = crate::constraints::orphans(&crate::constraints::dropped_by(store, objs));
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
    let mut classes: Vec<Obj> = Vec::new();
    for o in objs.iter().filter(|o| store.is_alive(**o)) {
        match store.class_of(*o).ok() {
            Some(c) if crate::use_cases::is_owning_classifier(store, c) => classes.push(*o),
            Some(c) if c == PACKAGE => classes.extend(classifiers_within(store, *o)),
            _ => {}
        }
    }
    let whole: Vec<Obj> = objs.iter().copied().filter(|o| store.class_of(*o).ok() == Some(PACKAGE) && package_of(store, *o).is_none()).collect();
    let mut all = apart(store, &whole, going_with(store, &classes), &classes);
    all.sort_by_key(|r| store.class_of(*r).ok() == Some(ASSOCIATION_CLASS));
    all.extend(objs);
    all.extend(orphans);
    let emptied = crate::generalization_sets::emptied_by(store, &all);
    all.extend(emptied);
    all.sort_by_key(|o| store.class_of(*o).ok() != Some(crate::TEMPLATE_BINDING));
    let all: Vec<Obj> = links.into_iter().chain(all).collect();
    let all: Vec<Obj> = crate::profiles::applications_on(store, &all).into_iter().chain(all).collect();
    let taken: Vec<Obj> = objs
        .iter()
        .filter(|o| store.is_alive(**o) && store.class_of(**o).ok() == Some(PACKAGE) && package_of(store, **o).is_none())
        .flat_map(|o| crate::profiles::profiles_within(store, *o))
        .collect();
    for profile in taken {
        crate::profiles::before_profile_removal(store, profile)?;
    }
    gone += archforge_diagram::defaults::remove_bindings_of(store, plan).map_err(fail)?;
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
    let standing_now = |set: &std::collections::BTreeSet<Obj>| set.iter().filter(|o| store.is_alive(**o)).count();
    let (moved_elements, moved_diagrams) = (standing_now(&moved), standing_now(&moved_diagrams));
    Ok(archforge_diagram::Removed { moved_elements, moved_diagrams, ..standing.removed(store, gone) })
}

struct Whole {
    roots: Vec<Obj>,
    links: Vec<Obj>,
    all: std::collections::BTreeSet<Obj>,
}

fn whole(store: &Store, objs: &[Obj], with: Vec<Obj>, classes: &[Obj]) -> Whole {
    let nested = |o: Obj| store.class_of(o).ok() == Some(PACKAGE) && package_of(store, o).is_some();
    let within = |o: &Obj| archforge_diagram::within(store, *o).unwrap_or_default();
    let objects = |set: &[Obj]| set.iter().copied().filter(|o| crate::objects::is_object(store, *o)).collect::<Vec<Obj>>();
    let mut roots: Vec<Obj> = objs.iter().copied().filter(|o| store.is_alive(*o) && !nested(*o)).collect();
    roots.extend(apart(store, &roots, with, classes));
    let mut all: std::collections::BTreeSet<Obj> = roots.iter().flat_map(within).collect();
    let mut links: Vec<Obj> = Vec::new();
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

fn is_relationship_kind(store: &Store, class: archforge_mof::ClassId) -> bool {
    store.universe().conforms(class, archforge_mof::TypeRef::Class(crate::RELATIONSHIP))
}

pub fn is_a_relationship(store: &Store, o: Obj) -> bool {
    store.class_of(o).is_ok_and(|class| is_relationship_kind(store, class))
}

fn going_for_constraints(store: &Store, objs: &[Obj]) -> (std::collections::BTreeSet<Obj>, std::collections::BTreeSet<Obj>) {
    let mut classes = std::collections::BTreeSet::new();
    for o in objs.iter().copied().filter(|o| store.is_alive(*o)) {
        match store.class_of(o).ok() {
            Some(c) if crate::use_cases::is_owning_classifier(store, c) => {
                classes.insert(o);
                classes.extend(crate::nesting::held_within(store, o));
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

fn goes_by(store: &Store, objs: &[Obj], going: &[Obj], o: Obj) -> bool {
    let handed_up = |x: Obj| store.class_of(x).ok() == Some(PACKAGE) && package_of(store, x).is_some();
    objs.iter().any(|x| *x == o || (store.contains(*x, o) && !handed_up(*x))) || going.iter().any(|x| *x == o || store.contains(*x, o))
}

fn removed_parameters(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let classes: Vec<Obj> = going_for_constraints(store, objs).0.into_iter().collect();
    let going = going_with(store, &classes);
    objs.iter().copied().filter(|o| crate::templates::template_of(store, *o).is_some_and(|t| !goes_by(store, objs, &going, t))).collect()
}

pub fn going_with(store: &Store, classes: &[Obj]) -> Vec<Obj> {
    let mut seen: std::collections::BTreeSet<Obj> = classes.iter().copied().collect();
    let mut queue: Vec<Obj> = classes.to_vec();
    let mut out = Vec::new();
    while let Some(c) = queue.pop() {
        for n in crate::nesting::held(store, c) {
            if seen.insert(n) {
                queue.push(n);
            }
        }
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
            "class: string; the class's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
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
            "package: string; the package's id\nname: string; the class's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            class_add
        ),
        cmd!(
            "uml.class.rename",
            "Rename class",
            &["Class"],
            None,
            "class: string; the class's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            class_rename
        ),
        cmd!(
            "uml.interface.add",
            "Add interface",
            &["Interface"],
            None,
            "package: string; the package's id\nname: string; the interface's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_add
        ),
        cmd!(
            "uml.interface.rename",
            "Rename interface",
            &["Interface"],
            None,
            "interface: string; the interface's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_rename
        ),
        cmd!(
            "uml.interface.move",
            "Move interface",
            &["Interface"],
            None,
            "interface: string; the interface's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_move
        ),
        cmd!(
            "uml.enumeration.add",
            "Add enumeration",
            &["Enumeration"],
            None,
            "package: string; the package's id\nname: string; the enumeration's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_add
        ),
        cmd!(
            "uml.enumeration.rename",
            "Rename enumeration",
            &["Enumeration"],
            None,
            "enumeration: string; the enumeration's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_rename
        ),
        cmd!(
            "uml.enumeration.move",
            "Move enumeration",
            &["Enumeration"],
            None,
            "enumeration: string; the enumeration's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_move
        ),
        cmd!(
            "uml.data-type.add",
            "Add data type",
            &["Data type"],
            None,
            "package: string; the package's id\nname: string; the data type's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_add
        ),
        cmd!(
            "uml.data-type.rename",
            "Rename data type",
            &["Data type"],
            None,
            "data_type: string; the data type's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_rename
        ),
        cmd!(
            "uml.data-type.move",
            "Move data type",
            &["Data type"],
            None,
            "data_type: string; the data type's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_move
        ),
        cmd!(
            "uml.primitive-type.add",
            "Add primitive type",
            &["Primitive type"],
            None,
            "package: string; the package's id\nname: string; the primitive type's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_add
        ),
        cmd!(
            "uml.primitive-type.rename",
            "Rename primitive type",
            &["Primitive type"],
            None,
            "primitive_type: string; the primitive type's id, one of the model's own: a built-in type keeps its name\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_rename
        ),
        cmd!(
            "uml.primitive-type.move",
            "Move primitive type",
            &["Primitive type"],
            None,
            "primitive_type: string; the primitive type's id, one of the model's own: a built-in type stays in Types\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_move
        ),
        cmd!(
            "uml.association-class.rename",
            "Rename association class",
            &["Association class"],
            None,
            "association_class: string; the association class's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components), or nothing for none; in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            association_class_rename
        ),
        cmd!(
            "uml.association-class.move",
            "Move association class",
            &["Association class"],
            None,
            "association_class: string; the association class's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural); its ends stay at their classes",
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
