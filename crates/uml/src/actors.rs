//! Actors (UML 2.5.1, 18.2.1; AR-1071): the roles that people and other systems play towards the
//! system a use case diagram describes. An actor sits in a package beside its packages and
//! classifiers and is named, renamed, moved to another package (AR-1072) and listed here; it is
//! described through the shared `element.describe` and removed through `element.remove`, and a
//! nested package removed hands it up with everything else it holds.
//!
//! Actors are a kind of their own ([`crate::names`]): two actors of one package never share a name,
//! whatever the case, while an actor and a class may. To UML an actor is a classifier; here it is
//! none of [`crate::CLASSIFIERS`], since it has no members, instances or template parameters and
//! types nothing ([`crate::members::is_type`]). A command that takes a classifier refuses it and says
//! that it is an actor.

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, always};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{all_packages, check_name, detach, fail, has_packages, id_of, members, name_of, package_of, set_name, text, uuid_of};
use crate::{ACTOR, PACKAGE, package};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The actors a package holds itself, in its order.
pub fn actors(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ACTOR)
}

/// `uml.actor.add`: an actor in a package, its name free among the package's actors.
fn actor_add(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let name = text(p, "name");
    check_name(ctx.doc, Some(pkg), ACTOR, name, None)?;
    let actor = ctx.doc.create(ACTOR).map_err(fail)?;
    set_name(ctx.doc, actor, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(actor)).map_err(fail)?;
    ctx.view.selection = vec![actor];
    Ok(json!({ "id": uuid_of(ctx.doc, actor)? }))
}

/// `uml.actor.rename`: an actor renamed, its new name free among its package's actors.
fn actor_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let actor = id_of(ctx.doc, p, "actor", ACTOR, "an actor")?;
    let name = text(p, "name");
    check_name(ctx.doc, package_of(ctx.doc, actor), ACTOR, name, Some(actor))?;
    set_name(ctx.doc, actor, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, actor)? }))
}

/// `uml.actor.move`: an actor into another package, its name free among that package's actors,
/// keeping its id, its description and whatever names it; selected. Only a package holds an actor.
/// Into its own package it changes nothing.
fn actor_move(ctx: &mut C<'_>, p: &Params) -> R {
    let actor = id_of(ctx.doc, p, "actor", ACTOR, "an actor")?;
    let to = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if package_of(ctx.doc, actor) == Some(to) {
        return Ok(json!({ "id": uuid_of(ctx.doc, actor)? }));
    }
    check_name(ctx.doc, Some(to), ACTOR, &name_of(ctx.doc, actor), Some(actor))?;
    detach(ctx.doc, actor)?;
    ctx.doc.push(to, package::PACKAGED_ELEMENT, Value::Ref(actor)).map_err(fail)?;
    ctx.view.selection = vec![actor];
    Ok(json!({ "id": uuid_of(ctx.doc, actor)? }))
}

/// `uml.actor.list`: the actors of one package, or of every package, each package before the
/// packages it holds, with the package that holds each and the names of its owners from the root
/// down, which tell two actors of one name apart.
fn actor_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let packages = if text(p, "package").is_empty() { all_packages(store) } else { vec![id_of(store, p, "package", PACKAGE, "a package")?] };
    let mut items: Vec<Json> = Vec::new();
    for pkg in packages {
        let package = uuid_of(store, pkg)?;
        for actor in actors(store, pkg) {
            items.push(json!({
                "id": uuid_of(store, actor)?, "name": name_of(store, actor),
                "description": crate::descriptions::description_of(store, actor),
                "package": package, "path": crate::figures::owner_path(store, actor),
            }));
        }
    }
    Ok(json!({ "actors": items }))
}

/// The actor commands; an actor is described through `element.describe` and removed through
/// `element.remove`.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.actor.add",
            "Add actor",
            &["Actor"],
            None,
            "package: string; the package's id\nname: string; the actor's name, the role it plays, free among the package's actors whatever the case; a class or a package there may have it",
            has_packages,
            actor_add
        ),
        cmd!(
            "uml.actor.rename",
            "Rename actor",
            &["Actor"],
            None,
            "actor: string; the actor's id\nname: string; the new name, free among its package's actors whatever the case",
            has_packages,
            actor_rename
        ),
        cmd!(
            "uml.actor.move",
            "Move actor",
            &["Actor"],
            None,
            "actor: string; the actor's id\npackage: string; the id of the package it goes into, never a class or a profile, where its name is free among the actors whatever the case; it keeps its id, its name and its description",
            has_packages,
            actor_move
        ),
        cmd!(
            query "uml.actor.list",
            "List actors",
            &["Actor"],
            None,
            "package: string = \"\"; the package's id, for its own actors, not those of the packages it holds; nothing for every actor of the model; each with its id, its name, its description, its package's id and the names of its owners from the root down (path)",
            always,
            actor_list
        ),
    ]
}
