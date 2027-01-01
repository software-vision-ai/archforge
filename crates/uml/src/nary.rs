use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Facts, Params, Reason, expected_revision_if_given};
use archforge_mof::{Obj, Store, Value, name_key};
use serde_json::{Value as Json, json};

use crate::commands::{
    a_what, classifier_of, fail, id_of, live_element_of, name_of, no_element, refuse, refuse_unseen, set_name, short, text, uuid_of,
};
use crate::{ASSOCIATION, PROPERTY, association, package, property, typed_element};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const MIN_ENDS: usize = 3;
pub const MAX_ENDS: usize = 32;
pub const DIAMOND_SIZE: (f64, f64) = (44.0, 28.0);
pub const NEW_MULTIPLICITY: &str = "*";

fn list<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

pub fn ends<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj) -> Vec<Obj> {
    list(store, a, association::MEMBER_END)
}

pub fn is_nary<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj) -> bool {
    store.class_of(a).ok() == Some(ASSOCIATION) && ends(store, a).len() >= MIN_ENDS
}

pub fn association_of_end<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> Option<Obj> {
    if store.class_of(end).ok() != Some(PROPERTY) {
        return None;
    }
    one(store, end, property::ASSOCIATION).filter(|a| is_nary(store, *a))
}

pub fn end_type<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> Option<Obj> {
    one(store, end, typed_element::TYPE)
}

pub fn leg_ends(store: &Store, end: Obj) -> Option<(Obj, Obj)> {
    Some((association_of_end(store, end)?, end_type(store, end)?))
}

pub fn default_role(store: &Store, c: Obj, taken: &[String]) -> String {
    let own = name_of(store, c);
    let mut chars = own.chars();
    let lowered: String = chars.next().map(|f| f.to_lowercase().chain(chars).collect()).unwrap_or_default();
    let stem = if lowered.is_empty() || archforge_core::skills::name_problem(&lowered, crate::commands::MAX_NAME.saturating_sub(4)).is_some() {
        "end".to_string()
    } else {
        lowered
    };
    let taken: BTreeSet<String> = taken.iter().map(|t| name_key(t)).collect();
    if !taken.contains(&name_key(&stem)) {
        return stem;
    }
    (2..=MAX_ENDS.saturating_add(2)).map(|n| format!("{stem}{n}")).find(|r| !taken.contains(&name_key(r))).unwrap_or(stem)
}

pub fn diamonds(store: &Store, a: Obj) -> Vec<(Obj, Obj)> {
    let (_, _, nodes) = archforge_diagram::views_of(store, a);
    nodes.into_iter().filter_map(|n| archforge_diagram::diagram_of(store, n).map(|d| (d, n))).collect()
}

pub fn node_in(store: &Store, d: Obj, element: Obj) -> Option<Obj> {
    let (_, _, nodes) = archforge_diagram::views_of(store, element);
    let mut on: Vec<Obj> = nodes.into_iter().filter(|n| archforge_diagram::diagram_of(store, *n) == Some(d)).collect();
    on.sort();
    on.first().copied()
}

pub(crate) fn new_edge(store: &mut Store, d: Obj, element: Obj, source: Obj, target: Obj) -> Result<Obj, CommandError> {
    use archforge_diagram::{EDGE, diagram, edge};
    let e = store.create(EDGE).map_err(fail)?;
    store.set(e, edge::ELEMENT, Value::Ref(element)).map_err(fail)?;
    store.set(e, edge::SOURCE, Value::Ref(source)).map_err(fail)?;
    store.set(e, edge::TARGET, Value::Ref(target)).map_err(fail)?;
    store.push(d, diagram::EDGE, Value::Ref(e)).map_err(fail)?;
    Ok(e)
}

pub(crate) fn draw_legs(store: &mut Store, of: Obj, end: Obj, at: Obj) -> Result<(), CommandError> {
    let (_, shown, _) = archforge_diagram::views_of(store, end);
    for (d, diamond) in diamonds(store, of) {
        if shown.iter().any(|e| store.container(*e).ok().flatten().map(|(c, _)| c) == Some(d)) {
            continue;
        }
        if let Some(card) = node_in(store, d, at) {
            new_edge(store, d, end, diamond, card)?;
        }
    }
    Ok(())
}

pub fn follow_legs(store: &mut Store, a: Obj) -> Result<(), CommandError> {
    for end in ends(store, a) {
        let ty = end_type(store, end);
        follow_leg(store, end, ty)?;
    }
    Ok(())
}

pub(crate) fn follow_leg(store: &mut Store, end: Obj, at: Option<Obj>) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let (_, legs, _) = archforge_diagram::views_of(store, end);
    for leg in legs {
        let Some((d, _)) = store.container(leg).map_err(fail)? else { continue };
        let target = one(store, leg, edge::TARGET);
        let showing = |n: Obj| one(store, n, archforge_diagram::node::ELEMENT);
        if target.is_some_and(|t| showing(t) == at && at.is_some()) {
            continue;
        }
        let Some(card) = at.and_then(|o| node_in(store, d, o)) else {
            archforge_diagram::destroy_edge_with_links(store, leg).map_err(fail)?;
            continue;
        };
        store.set(leg, edge::TARGET, Value::Ref(card)).map_err(fail)?;
        for w in list(store, leg, edge::WAYPOINT) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

fn new_end(store: &mut Store, a: Obj, c: Obj, role: &str) -> Result<Obj, CommandError> {
    let end = store.create(PROPERTY).map_err(fail)?;
    store.set(end, typed_element::TYPE, Value::Ref(c)).map_err(fail)?;
    store.push(a, association::MEMBER_END, Value::Ref(end)).map_err(fail)?;
    if !store.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
        store.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
    }
    set_name(store, end, role)?;
    crate::members::set_multiplicity(store, end, NEW_MULTIPLICITY, "multiplicity")?;
    Ok(end)
}

pub fn role_problem(store: &Store, a: Obj, role: &str, except: Option<Obj>) -> Option<CommandError> {
    if role.is_empty() {
        return None;
    }
    if let Some(p) = archforge_core::skills::name_problem(role, crate::commands::MAX_NAME) {
        return Some(refuse("role", format!("the role {p}")).because(p.reason));
    }
    let other = crate::names::clash(store, a, PROPERTY, role, except)?;
    let message = format!(
        "another end of the association, {}, has the role {} already; each end takes a role of its own",
        uuid_of(store, other).unwrap_or_default(),
        name_of(store, other)
    );
    Some(refuse("role", message).because(Reason::NameTaken { kind: "association end", name: name_of(store, other) }))
}

fn classifiers_of(store: &Store, p: &Params, key: &str) -> Result<Vec<Obj>, CommandError> {
    let items = p.get(key).and_then(Json::as_array).map(Vec::as_slice).unwrap_or_default();
    if items.len() < MIN_ENDS || items.len() > MAX_ENDS {
        let kind = "association end";
        let reason = if items.len() < MIN_ENDS { Reason::TooFew { kind, min: MIN_ENDS } } else { Reason::TooMany { kind, max: MAX_ENDS } };
        return Err(refuse(
            key,
            format!(
                "an n-ary association joins {MIN_ENDS} to {MAX_ENDS} ends; {} given (two make a binary association: uml.association.add)",
                items.len()
            ),
        )
        .because(reason));
    }
    let mut out = Vec::with_capacity(items.len());
    for v in items {
        let id = v.as_str().ok_or_else(|| refuse_unseen(key, "every id must be a string"))?;
        let c = archforge_mof::Uuid::parse(id).and_then(|u| store.by_uuid(u)).filter(|o| store.is_alive(*o)).ok_or_else(|| no_element(key, id))?;
        if let Some(refused) = crate::participations::nary_refusal(store, key, c) {
            return Err(refused);
        }
        if !store.class_of(c).is_ok_and(crate::is_classifier) {
            return Err(refuse_unseen(key, format!("{} is {}; an association's ends are classes and interfaces", short(id), a_what(store, c))));
        }
        if let Some(refused) = crate::profiles::library_refusal(store, key, c) {
            return Err(refused);
        }
        out.push(c);
    }
    Ok(out)
}

fn nary_class(store: &Store, p: &Params) -> Result<Obj, CommandError> {
    let taker = live_element_of(store, p, "class")?;
    match crate::participations::nary_refusal(store, "class", taker) {
        Some(refused) => Err(refused),
        None => classifier_of(store, p, "class"),
    }
}

fn nary_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let a = id_of(store, p, key, ASSOCIATION, "an association")?;
    let n = ends(store, a).len();
    if n < MIN_ENDS {
        return Err(refuse_unseen(
            key,
            format!("{} has {n} ends; ends are added and removed only on an n-ary association, of {MIN_ENDS} ends or more", uuid_of(store, a)?),
        ));
    }
    Ok(a)
}

fn end_at(store: &Store, a: Obj, p: &Params, key: &str) -> Result<(usize, Obj), CommandError> {
    let all = ends(store, a);
    let last = all.len().saturating_sub(1);
    let i = p.integer(key).and_then(|i| usize::try_from(i).ok()).filter(|i| *i <= last);
    let i = i.ok_or_else(|| refuse_unseen(key, format!("the end is one of 0 to {last}")))?;
    all.get(i).map(|e| (i, *e)).ok_or_else(|| refuse_unseen(key, format!("the end is one of 0 to {last}")))
}

pub const NO_NARY: &str = "There is no n-ary association yet.";

fn has_nary(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_nary(f.doc, o)) { Ok(()) } else { Err(NO_NARY) }
}

fn add_nary(ctx: &mut C<'_>, p: &Params) -> R {
    let classes = classifiers_of(ctx.doc, p, "classes")?;
    for c in &classes {
        if let Some(refused) = crate::relations::association_end_refusal(ctx.doc, "classes", End::Any, *c) {
            return Err(refused);
        }
    }
    let first = classes.first().copied().ok_or_else(|| refuse_unseen("classes", "no classifier is given"))?;
    let pkg = crate::nesting::home_package(ctx.doc, first)
        .ok_or_else(|| refuse_unseen("classes", format!("{} is in no package", uuid_of(ctx.doc, first).unwrap_or_default())))?;
    let name = text(p, "name");
    if !name.is_empty()
        && let Some(problem) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME)
    {
        return Err(refuse("name", format!("the name {problem}")).because(problem.reason));
    }
    let a = ctx.doc.create(ASSOCIATION).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(a)).map_err(fail)?;
    let mut roles: Vec<String> = Vec::new();
    let mut made = Vec::new();
    for c in classes {
        let role = default_role(ctx.doc, c, &roles);
        made.push(new_end(ctx.doc, a, c, &role)?);
        roles.push(role);
    }
    ctx.view.selection = vec![a];
    let ids = made.iter().map(|e| uuid_of(ctx.doc, *e)).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "id": uuid_of(ctx.doc, a)?, "ends": ids }))
}

fn add_end(ctx: &mut C<'_>, p: &Params) -> R {
    let a = nary_of(ctx.doc, p, "association")?;
    let c = nary_class(ctx.doc, p)?;
    if let Some(refused) = crate::relations::association_end_refusal(ctx.doc, "class", End::Any, c) {
        return Err(refused);
    }
    let all = ends(ctx.doc, a);
    if all.len() >= MAX_ENDS {
        let most = Reason::TooMany { kind: "association end", max: MAX_ENDS };
        return Err(refuse("association", format!("{} has {MAX_ENDS} ends, the most an association takes", uuid_of(ctx.doc, a)?)).because(most));
    }
    let taken: Vec<String> = all.iter().map(|e| name_of(ctx.doc, *e)).collect();
    let role = match p.str("role") {
        Some(r) => r.to_string(),
        None => default_role(ctx.doc, c, &taken),
    };
    if let Some(refused) = role_problem(ctx.doc, a, &role, None) {
        return Err(refused);
    }
    let end = new_end(ctx.doc, a, c, &role)?;
    draw_legs(ctx.doc, a, end, c)?;
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, end)?, "association": uuid_of(ctx.doc, a)? }))
}

fn name_label(store: &mut Store, e: Obj) -> Result<(), CommandError> {
    use archforge_diagram::{LABEL, LabelPlace, edge, label};
    let l = store.create(LABEL).map_err(fail)?;
    store.set(l, label::KIND, Value::str("name")).map_err(fail)?;
    store.set(l, label::AT, Value::Enum(LabelPlace::Middle.index())).map_err(fail)?;
    store.set(l, label::DX, Value::Real(0.0)).map_err(fail)?;
    store.set(l, label::DY, Value::Real(0.0)).map_err(fail)?;
    store.push(e, edge::LABEL, Value::Ref(l)).map_err(fail)?;
    Ok(())
}

fn remove_end(ctx: &mut C<'_>, p: &Params) -> R {
    let a = nary_of(ctx.doc, p, "association")?;
    let (_, end) = end_at(ctx.doc, a, p, "end")?;
    let count = ends(ctx.doc, a).len();
    let binary = p.bool("binary").unwrap_or(false);
    let id = uuid_of(ctx.doc, a)?;
    if count == MIN_ENDS && !binary {
        return Err(refuse(
            "binary",
            format!(
                "{id} has {MIN_ENDS} ends, and without {} only two would remain: an n-ary association needs three ends or more. Say binary: true to make it a binary association between the two classifiers left, or keep its ends",
                short(&name_of(ctx.doc, end))
            ),
        )
        .because(Reason::TooFew { kind: "association end", min: MIN_ENDS }));
    }
    if count > MIN_ENDS && binary {
        return Err(refuse_unseen(
            "binary",
            format!("{id} keeps {} ends without this one, so it stays n-ary; binary is said only when two would remain", count - 1),
        ));
    }
    let taken = archforge_diagram::within(ctx.doc, end).unwrap_or_default().into_iter().collect();
    let empty = crate::objects::removal_refusal(ctx.doc, "end", end, &taken)?;
    let orphans = crate::constraints::orphans(&crate::constraints::dropped_by(ctx.doc, &[end]));
    let diamonds = diamonds(ctx.doc, a);
    for s in empty {
        crate::data_values::destroy(ctx.doc, s).map_err(fail)?;
    }
    archforge_diagram::remove_views_of(ctx.doc, end).map_err(fail)?;
    archforge_core::destroy_with_links(ctx.doc, end).map_err(fail)?;
    for o in orphans {
        if ctx.doc.is_alive(o) {
            archforge_diagram::remove_views_of(ctx.doc, o).map_err(fail)?;
            archforge_core::destroy_with_links(ctx.doc, o).map_err(fail)?;
        }
    }
    let mut dropped: Vec<Json> = Vec::new();
    let left = ends(ctx.doc, a);
    for e in &left {
        for (list, t) in crate::modifiers::drop_stale(ctx.doc, *e)? {
            dropped.push(json!({ "end": uuid_of(ctx.doc, *e)?, "list": list, "id": uuid_of(ctx.doc, t)?, "name": name_of(ctx.doc, t) }));
        }
    }
    let mut lines = Vec::new();
    if binary {
        let types: Vec<Option<Obj>> = left.iter().map(|e| end_type(ctx.doc, *e)).collect();
        for (d, diamond) in diamonds {
            if ctx.doc.is_alive(diamond) {
                archforge_diagram::destroy_node_with_edges(ctx.doc, diamond).map_err(fail)?;
            }
            let cards: Vec<Option<Obj>> = types.iter().map(|t| t.and_then(|t| node_in(ctx.doc, d, t))).collect();
            if let [Some(from), Some(to)] = cards.as_slice() {
                let e = new_edge(ctx.doc, d, a, *from, *to)?;
                name_label(ctx.doc, e)?;
                lines.push(uuid_of(ctx.doc, e)?);
            }
        }
    }
    ctx.view.selection = vec![a];
    Ok(json!({ "id": id, "ends": left.len(), "binary": binary, "lines": lines, "dropped": dropped }))
}

fn reconnect_end(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision_if_given(ctx, p)?;
    let a = nary_of(ctx.doc, p, "association")?;
    let (_, end) = end_at(ctx.doc, a, p, "end")?;
    let c = nary_class(ctx.doc, p)?;
    if let Some(refused) = crate::relations::association_end_refusal(ctx.doc, "class", End::Any, c) {
        return Err(refused);
    }
    if let Some(refused) = crate::objects::retype_refusal(ctx.doc, "class", end, Some(c)) {
        return Err(refused);
    }
    let mut dropped: Vec<Json> = Vec::new();
    if end_type(ctx.doc, end) != Some(c) {
        crate::modifiers::set_type(ctx.doc, end, Some(c))?;
        for e in ends(ctx.doc, a) {
            for (list, t) in crate::modifiers::drop_stale(ctx.doc, e)? {
                dropped.push(json!({ "end": uuid_of(ctx.doc, e)?, "list": list, "id": uuid_of(ctx.doc, t)?, "name": name_of(ctx.doc, t) }));
            }
        }
        follow_legs(ctx.doc, a)?;
        draw_legs(ctx.doc, a, end, c)?;
    }
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, end)?, "class": uuid_of(ctx.doc, c)?, "kind": a_what(ctx.doc, c), "dropped": dropped }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.association.add-nary",
            "Add n-ary association",
            &["Association"],
            None,
            concat!(
                "classes: array; the ids of the classes or interfaces at its ends, 3 to 32, in order; one given twice has two ends, told apart by their roles; never an enumeration, a data type, a primitive type, an actor, a use case or a component; it goes in the first one's package\n",
                "name: string = \"\"; the association's name, or nothing; each end's role is its class's name with a lower-case first letter (customer, customer2 for a second end there) and its multiplicity *, navigable from none and no aggregation, until set with uml.association.set-end"
            ),
            crate::members::has_classes,
            add_nary
        ),
        cmd!(
            "uml.association.add-end",
            "Add association end",
            &["Association"],
            None,
            concat!(
                "association: string; the id of an n-ary association, of three ends or more; a binary one takes no third end\n",
                "class: string; the id of the class or interface at the new end; one at another end already is fine; never an enumeration, a data type, a primitive type, an actor, a use case or a component\n",
                "role: string?; the new end's role, free among its ends' roles whatever the case; left out, its class's name with a lower-case first letter, numbered when taken"
            ),
            has_nary,
            add_end
        ),
        cmd!(
            "uml.association.remove-end",
            "Remove association end",
            &["Association"],
            None,
            concat!(
                "association: string; the id of an n-ary association\n",
                "end: integer, 0..31; which end, by its place among the ends from 0\n",
                "binary: bool = false; with three ends, two would remain: refused unless true, which makes it a binary association between the two classifiers left, a line with its name in place of the diamond on each diagram that shows both; refused when more than two remain"
            ),
            has_nary,
            remove_end
        ),
        cmd!(
            "uml.association.reconnect-end",
            "Reconnect association end",
            &["Association"],
            None,
            concat!(
                "association: string; the id of an n-ary association\n",
                "end: integer, 0..31; which end, by its place among the ends from 0\n",
                "class: string; the id of the class or interface the end moves to; one at another end already is fine; never an enumeration, a data type, a primitive type, an actor, a use case or a component; the end's legs follow it on every diagram, and what the ends subset or redefine that the rules no longer allow is dropped, listed under dropped\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; checked whenever given, and left out or null not checked"
            ),
            has_nary,
            reconnect_end
        ),
    ]
}
