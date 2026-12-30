use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, always};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{all_packages, check_name, detach, fail, has_packages, id_of, members, name_of, package_of, set_name, text, uuid_of};
use crate::{ACTOR, PACKAGE, package};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub fn actors(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ACTOR)
}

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

fn actor_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let actor = id_of(ctx.doc, p, "actor", ACTOR, "an actor")?;
    let name = text(p, "name");
    check_name(ctx.doc, package_of(ctx.doc, actor), ACTOR, name, Some(actor))?;
    set_name(ctx.doc, actor, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, actor)? }))
}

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
