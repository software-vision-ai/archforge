use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, always};
use archforge_mof::{Obj, Store};
use serde_json::{Value as Json, json};

use crate::commands::{all_packages, classifier_add, classifier_move, classifier_rename, has_packages, id_of, members, name_of, text, uuid_of};
use crate::{COMPONENT, PACKAGE, package, use_cases};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub fn components(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, COMPONENT)
}

fn component_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, COMPONENT)
}

fn component_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, COMPONENT, "component", "a component")
}

fn component_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, COMPONENT, "component", "a component")
}

fn component_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let packages = if text(p, "package").is_empty() { all_packages(store) } else { vec![id_of(store, p, "package", PACKAGE, "a package")?] };
    let goals = |found: Vec<Obj>| {
        let goal = |g| Ok(json!({ "id": uuid_of(store, g)?, "name": name_of(store, g) }));
        found.into_iter().map(goal).collect::<Result<Vec<Json>, CommandError>>()
    };
    let mut items: Vec<Json> = Vec::new();
    for pkg in packages {
        let package = uuid_of(store, pkg)?;
        for component in components(store, pkg) {
            items.push(json!({
                "id": uuid_of(store, component)?, "name": name_of(store, component),
                "description": crate::descriptions::description_of(store, component),
                "package": package, "path": crate::figures::owner_path(store, component),
                "owned_use_cases": goals(use_cases::owned(store, component))?,
                "offered_use_cases": goals(use_cases::offered(store, component))?,
            }));
        }
    }
    Ok(json!({ "components": items }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.component.add",
            "Add component",
            &["Component"],
            None,
            "package: string; the package's id\nname: string; the component's name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components) whatever the case; an actor, a use case or a package there may have it; in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural); a component owns use cases and offers them (uml.use-case.add, uml.use-case.subject.add) and nothing else: no attribute, operation or nested classifier, and it is no type and no relationship is made with it",
            has_packages,
            component_add
        ),
        cmd!(
            "uml.component.rename",
            "Rename component",
            &["Component"],
            None,
            "component: string; the component's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components) whatever the case; in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            component_rename
        ),
        cmd!(
            "uml.component.move",
            "Move component",
            &["Component"],
            None,
            "component: string; the component's id; only its package changes: it keeps its id, its name, its description, the use cases it owns and those it offers, and its diagrams\npackage: string; the id of the package it goes into, never a class or a profile, where its name is free among the classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components) whatever the case; in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural); deleting a component deletes the use cases it owns and its diagrams, while deleting a package that lies in another package moves its components up into that one",
            has_packages,
            component_move
        ),
        cmd!(
            query "uml.component.list",
            "List components",
            &["Component"],
            None,
            "package: string = \"\"; the package's id, for its own components, not those of the packages it holds; nothing for every component of the model; each with its id, its name, its description, its package's id, the names of its owners from the root down (path), the use cases it owns (owned_use_cases) and those it offers as a subject (offered_use_cases), each an id and a name",
            always,
            component_list
        ),
    ]
}
