use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Named, Params, Reason};
use archforge_mof::{ClassId, Obj, PropId, Store, Value, same_name};
use serde_json::{Value as Json, json};

use crate::commands::{
    a_what, check_name, classifier_of, fail, has_classifier, name_of, refuse, refuse_for, refuse_unseen, set_name, text, uuid_of, what,
};
use crate::{ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, INTERFACE, PACKAGE, class, interface, package};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const OWNERS: [ClassId; 3] = [CLASS, INTERFACE, ASSOCIATION_CLASS];

pub const NESTABLE: [ClassId; 4] = [CLASS, INTERFACE, ENUMERATION, DATA_TYPE];

const MAX_DEPTH: usize = 256;

pub const KINDS: [(&str, ClassId); 4] = [("class", CLASS), ("interface", INTERFACE), ("enumeration", ENUMERATION), ("data-type", DATA_TYPE)];

pub fn can_own(class: ClassId) -> bool {
    OWNERS.contains(&class)
}

pub fn can_nest(class: ClassId) -> bool {
    NESTABLE.contains(&class)
}

fn list_of(class: ClassId) -> Option<PropId> {
    match class {
        c if c == CLASS || c == ASSOCIATION_CLASS => Some(class::NESTED_CLASSIFIER),
        c if c == INTERFACE => Some(interface::NESTED_CLASSIFIER),
        _ => None,
    }
}

pub fn nested(store: &Store, owner: Obj) -> Vec<Obj> {
    let Some(prop) = store.class_of(owner).ok().and_then(list_of) else { return Vec::new() };
    store
        .list(owner, prop)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|o| store.is_alive(*o) && store.class_of(*o).is_ok_and(crate::is_classifier))
        .collect()
}

fn within(store: &Store, owner: Obj, each: fn(&Store, Obj) -> Vec<Obj>) -> Vec<Obj> {
    let mut seen = std::collections::BTreeSet::from([owner]);
    let mut out = Vec::new();
    let mut stack: Vec<Obj> = each(store, owner).into_iter().rev().collect();
    while let Some(c) = stack.pop() {
        if !seen.insert(c) {
            continue;
        }
        out.push(c);
        stack.extend(each(store, c).into_iter().rev());
    }
    out
}

pub fn nested_within(store: &Store, owner: Obj) -> Vec<Obj> {
    within(store, owner, nested)
}

pub fn held(store: &Store, owner: Obj) -> Vec<Obj> {
    let mut out = crate::use_cases::owned(store, owner);
    out.extend(nested(store, owner));
    out
}

pub fn held_within(store: &Store, owner: Obj) -> Vec<Obj> {
    within(store, owner, held)
}

pub fn classifier_owner(store: &Store, c: Obj) -> Option<Obj> {
    let (owner, prop) = store.container(c).ok().flatten()?;
    let nests = store.class_of(owner).ok().and_then(list_of) == Some(prop);
    nests.then_some(owner)
}

pub fn is_nested(store: &Store, c: Obj) -> bool {
    classifier_owner(store, c).is_some()
}

fn holder(store: &Store, o: Obj) -> Option<Obj> {
    classifier_owner(store, o).or_else(|| crate::use_cases::classifier_owner(store, o))
}

pub fn owner_of(store: &Store, c: Obj) -> Option<Obj> {
    holder(store, c).or_else(|| crate::commands::package_of(store, c))
}

pub fn home_package(store: &Store, c: Obj) -> Option<Obj> {
    let mut at = c;
    for _ in 0..MAX_DEPTH {
        match holder(store, at) {
            Some(owner) => at = owner,
            None => return crate::commands::package_of(store, at),
        }
    }
    None
}

fn up(store: &Store, o: Obj, owner: fn(&Store, Obj) -> Option<Obj>) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut at = o;
    while let Some(next) = owner(store, at).filter(|o| out.len() < MAX_DEPTH && !out.contains(o)) {
        out.push(next);
        at = next;
    }
    out.reverse();
    out
}

pub fn owners(store: &Store, o: Obj) -> Vec<Obj> {
    up(store, o, owner_of)
}

pub(crate) fn told_apart(store: &Store, among: &[Obj], o: Obj) -> Named {
    let name = name_of(store, o);
    let shared = among.iter().any(|other| *other != o && same_name(&name_of(store, *other), &name));
    if name.is_empty() || !shared {
        return crate::profiles::named(store, o);
    }
    let path: Vec<String> = owners(store, o).into_iter().chain([o]).map(|o| name_of(store, o)).collect();
    Named::Name(path.join("::"))
}

pub fn owner_chain(store: &Store, c: Obj) -> Vec<Obj> {
    up(store, c, holder)
}

pub fn qualified_name(store: &Store, c: Obj) -> String {
    let mut parts: Vec<String> = owner_chain(store, c).into_iter().map(|o| name_of(store, o)).collect();
    parts.push(name_of(store, c));
    parts.join("::")
}

pub fn names_under(store: &Store, owner: Obj) -> Vec<Obj> {
    store.owned_elements(owner).unwrap_or_default().into_iter().filter(|o| store.is_alive(*o) && !name_of(store, *o).is_empty()).collect()
}

pub fn classifier_clash(store: &Store, owner: Obj, name: &str, except: Option<Obj>) -> Option<Obj> {
    crate::names::clash(store, owner, CLASS, name, except)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerProblem {
    Itself,
    Inside,
    OwnsNone,
    NotNestable,
    NameTaken(Obj),
    Reserved,
    BuiltIn,
}

pub fn owner_problem(store: &Store, c: Obj, owner: Obj) -> Option<OwnerProblem> {
    if crate::members::is_built_in(store, c) {
        return Some(OwnerProblem::BuiltIn);
    }
    if owner == c {
        return Some(OwnerProblem::Itself);
    }
    let kind = store.class_of(owner).ok()?;
    if kind != PACKAGE {
        if nested_within(store, c).contains(&owner) {
            return Some(OwnerProblem::Inside);
        }
        if !can_own(kind) {
            return Some(OwnerProblem::OwnsNone);
        }
        if !store.class_of(c).is_ok_and(can_nest) {
            return Some(OwnerProblem::NotNestable);
        }
    }
    let name = name_of(store, c);
    if kind == PACKAGE && crate::members::reserved_problem(store, owner, &name).is_some() {
        return Some(OwnerProblem::Reserved);
    }
    if name.is_empty() {
        return None;
    }
    classifier_clash(store, owner, &name, Some(c)).map(OwnerProblem::NameTaken)
}

pub fn problem_text(store: &Store, c: Obj, owner: Obj, problem: &OwnerProblem) -> String {
    let (cn, on) = (name_of(store, c), name_of(store, owner));
    match problem {
        OwnerProblem::Itself => format!("{cn} cannot own itself"),
        OwnerProblem::Inside => format!("{on} is nested in {cn}: owning {cn} would make a cycle"),
        OwnerProblem::OwnsNone => {
            format!("{on} is {} and owns no classifiers; a package, a class, an interface or an association class does", a_what(store, owner))
        }
        OwnerProblem::NotNestable => format!("{cn} is {}, which stays in a package and is never nested in a classifier", a_what(store, c)),
        OwnerProblem::NameTaken(s) => format!("{on} has {} named {} already", a_what(store, *s), name_of(store, *s)),
        OwnerProblem::Reserved => format!("the package {on} keeps the name {cn} for a built-in type"),
        OwnerProblem::BuiltIn => format!("{cn} is a built-in type, which stays in the package {}", crate::members::TYPES),
    }
}

pub fn candidates(store: &Store, c: Obj) -> Vec<(Obj, Option<OwnerProblem>)> {
    let inside = nested_within(store, c);
    let mut out: Vec<(Obj, Option<OwnerProblem>)> = Vec::new();
    for pkg in crate::commands::all_packages(store) {
        out.push((pkg, owner_problem(store, c, pkg)));
    }
    for pkg in crate::commands::all_packages(store) {
        let mut stack: Vec<Obj> = crate::commands::classifiers(store, pkg).into_iter().rev().collect();
        let mut seen = std::collections::BTreeSet::new();
        while let Some(o) = stack.pop() {
            if !seen.insert(o) || crate::members::is_built_in(store, o) {
                continue;
            }
            if !inside.contains(&o) {
                out.push((o, owner_problem(store, c, o)));
            }
            stack.extend(nested(store, o).into_iter().rev());
        }
    }
    out
}

fn owner_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let id = text(p, key);
    let obj = archforge_mof::Uuid::parse(id).and_then(|u| store.by_uuid(u)).filter(|o| store.is_alive(*o)).ok_or_else(|| {
        let id = crate::commands::short(id);
        refuse(key, format!("there is no package or classifier {id}")).because(Reason::NoElement { id })
    })?;
    if let Some(why) = crate::templates::parameter_element_why(store, obj) {
        return Err(refuse_for(key, why));
    }
    match store.class_of(obj).ok() {
        Some(c) if c == PACKAGE || crate::is_classifier(c) => Ok(obj),
        _ => Err(refuse_unseen(key, format!("{id} is {}, which owns no classifiers; a package or a classifier does", a_what(store, obj)))),
    }
}

fn place(store: &mut Store, c: Obj, owner: Obj) -> Result<(), CommandError> {
    let prop = match store.class_of(owner).map_err(fail)? {
        k if k == PACKAGE => package::PACKAGED_ELEMENT,
        k => list_of(k).ok_or_else(|| refuse_unseen("owner", format!("{} owns no classifiers", name_of(store, owner))))?,
    };
    store.push(owner, prop, Value::Ref(c)).map_err(fail)?;
    Ok(())
}

fn nested_add(ctx: &mut C<'_>, p: &Params) -> R {
    let owner = classifier_of(ctx.doc, p, "owner")?;
    let owner_class = ctx.doc.class_of(owner).map_err(fail)?;
    if !can_own(owner_class) {
        return Err(refuse_unseen(
            "owner",
            format!(
                "{} is {} and owns no classifiers; a class, an interface or an association class does",
                name_of(ctx.doc, owner),
                a_what(ctx.doc, owner)
            ),
        ));
    }
    let kind = text(p, "kind");
    let Some((_, metaclass)) = KINDS.iter().find(|(k, _)| *k == kind) else {
        let names: Vec<&str> = KINDS.iter().map(|(k, _)| *k).collect();
        return Err(refuse_unseen("kind", format!("{kind:?} is not one of {}", names.join(", "))));
    };
    let name = text(p, "name");
    check_name(ctx.doc, Some(owner), *metaclass, name, None)?;
    let c = ctx.doc.create(*metaclass).map_err(fail)?;
    set_name(ctx.doc, c, name)?;
    place(ctx.doc, c, owner)?;
    ctx.view.selection = vec![c];
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn set_owner(ctx: &mut C<'_>, p: &Params) -> R {
    let c = classifier_of(ctx.doc, p, "classifier")?;
    let owner = owner_param(ctx.doc, p, "owner")?;
    if let Some(problem) = owner_problem(ctx.doc, c, owner) {
        let key = if problem == OwnerProblem::BuiltIn || problem == OwnerProblem::NotNestable { "classifier" } else { "owner" };
        let said = problem_text(ctx.doc, c, owner, &problem);
        return Err(match problem {
            OwnerProblem::NameTaken(s) => refuse(key, said).because(Reason::NameTaken { kind: what(ctx.doc, s), name: name_of(ctx.doc, s) }),
            OwnerProblem::Reserved => refuse(key, said).because(Reason::NameReserved { name: name_of(ctx.doc, c) }),
            OwnerProblem::BuiltIn => refuse(key, said).because(Reason::BuiltInKept { name: name_of(ctx.doc, c) }),
            OwnerProblem::Itself | OwnerProblem::Inside | OwnerProblem::OwnsNone | OwnerProblem::NotNestable => refuse_unseen(key, said),
        });
    }
    if owner_of(ctx.doc, c) != Some(owner) {
        let uses = crate::profiles::moving_uses(ctx.doc, c, owner);
        if !uses.is_empty() {
            return Err(crate::profiles::stranding(ctx.doc, "owner", c, &uses));
        }
        if let Some((from, prop)) = ctx.doc.container(c).map_err(fail)? {
            ctx.doc.remove_value(from, prop, &Value::Ref(c)).map_err(fail)?;
        }
        place(ctx.doc, c, owner)?;
        crate::relations::follow_client(ctx.doc, c)?;
    }
    ctx.view.selection = vec![c];
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

pub(crate) fn entry(store: &Store, c: Obj) -> Json {
    let kind = crate::contexts::kind_word(store, c).replace(' ', "_");
    json!({ "id": uuid_of(store, c).unwrap_or_default(), "kind": kind, "name": name_of(store, c) })
}

fn nested_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let owner = classifier_of(store, p, "owner")?;
    fn tree(store: &Store, o: Obj, depth: usize) -> Json {
        let mut row = entry(store, o);
        if depth < MAX_DEPTH
            && let Some(fields) = row.as_object_mut()
        {
            fields.insert("nested".into(), Json::Array(nested(store, o).into_iter().map(|n| tree(store, n, depth + 1)).collect()));
        }
        row
    }
    let items: Vec<Json> = nested(store, owner).into_iter().map(|n| tree(store, n, 1)).collect();
    Ok(json!({ "owner": uuid_of(store, owner)?, "nested": items }))
}

fn owners_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let c = classifier_of(store, p, "classifier")?;
    let current = owner_of(store, c);
    let items: Vec<Json> = candidates(store, c)
        .into_iter()
        .map(|(o, problem)| {
            let mut row = entry(store, o);
            if let Some(fields) = row.as_object_mut() {
                fields.insert("current".into(), Json::Bool(Some(o) == current));
                fields.insert("allowed".into(), Json::Bool(problem.is_none()));
                if let Some(problem) = &problem {
                    fields.insert("reason".into(), Json::String(problem_text(store, c, o, problem)));
                }
            }
            row
        })
        .collect();
    let owner = current.map_or(Json::Null, |o| entry(store, o));
    Ok(json!({ "classifier": uuid_of(store, c)?, "owner": owner, "qualified_name": qualified_name(store, c), "owners": items }))
}

pub const NO_OWNERS: &str = "There is no class or interface yet.";

fn has_owners(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    has_classifier(f, can_own, NO_OWNERS)
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.nested.add",
            "Add nested classifier",
            &["Class", "Interface", "Enumeration", "Data type"],
            None,
            concat!(
                "owner: string; the id of the class, interface or association class that owns it (an enumeration, a data type or a primitive type owns none)\n",
                "kind: string = \"class\", class|interface|enumeration|data-type; what it is\n",
                "name: string; its name, free among the owner's nested classifiers whatever the case; an attribute or an operation of the owner may share it"
            ),
            has_owners,
            nested_add
        ),
        cmd!(
            "uml.classifier.set-owner",
            "Change owner",
            &["Class", "Interface", "Enumeration", "Data type", "Primitive type", "Association class"],
            None,
            concat!(
                "classifier: string; the classifier's id; it keeps its id, members, relationships and every type reference to it; a built-in type stays in Types\n",
                "owner: string; the id of a package, or of a class, an interface or an association class it is nested in; never the classifier itself nor one nested in it; only a class, an interface, an enumeration or a data type is nested in a classifier; its name must be free among the classifiers there, whatever the case (an attribute, an operation or a package may share it)"
            ),
            crate::members::has_classes,
            set_owner
        ),
        cmd!(query "uml.nested.list", "List nested classifiers", &["Class", "Interface"], None, "owner: string; the id of the class, interface or association class", has_owners, nested_list),
        cmd!(
            query "uml.classifier.owners",
            "List possible owners",
            &["Class", "Interface", "Enumeration", "Data type", "Primitive type", "Association class"],
            None,
            "classifier: string; the classifier's id; its owner, its qualified name and every package and classifier it may be offered to go under, each allowed or with the reason it may not, those nested in it left out",
            crate::members::has_classes,
            owners_list
        ),
    ]
}
