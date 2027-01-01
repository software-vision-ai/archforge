use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, id_of, name_of, refuse, refuse_unseen, set_name, short, text, uuid_of};
use crate::{ASSOCIATION, ASSOCIATION_CLASS, PROPERTY, property, typed_element};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const MAX_QUALIFIERS: usize = 32;
pub const NO_ASSOCIATIONS: &str = "There is no association or association class yet.";

fn has_associations(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(crate::is_association)) { Ok(()) } else { Err(NO_ASSOCIATIONS) }
}

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

pub fn qualifiers<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> Vec<Obj> {
    store.list(end, property::QUALIFIER).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|q| store.is_alive(*q)).collect()
}

pub fn qualified_end(store: &Store, q: Obj) -> Option<Obj> {
    if store.class_of(q).ok() != Some(PROPERTY) {
        return None;
    }
    match store.container(q).ok()?? {
        (end, prop) if prop == property::QUALIFIER => Some(end),
        _ => None,
    }
}

pub fn is_qualifier(store: &Store, o: Obj) -> bool {
    qualified_end(store, o).is_some()
}

pub fn association_of(store: &Store, q: Obj) -> Option<(Obj, usize)> {
    let end = qualified_end(store, q)?;
    let a = one(store, end, property::ASSOCIATION)?;
    let i = crate::figures::member_ends(store, a)?.iter().position(|e| *e == end)?;
    Some((a, i))
}

pub fn name_clash(store: &Store, end: Obj, name: &str, except: Option<Obj>) -> Option<Obj> {
    crate::names::clash(store, end, PROPERTY, name, except)
}

pub fn qualifier_text<S: crate::reads::Reads + ?Sized>(store: &S, q: Obj) -> String {
    let mut out = crate::figures::clipped_name(store, q);
    if let Some(t) = one(store, q, typed_element::TYPE) {
        out.push_str(&format!(" : {}", crate::figures::clipped_name(store, t)));
    }
    let m = crate::figures::multiplicity(store, q);
    if !m.is_empty() && m != "1" {
        out.push_str(&format!(" [{m}]"));
    }
    out.chars().take(200).collect()
}

pub fn qualifiers_json(store: &Store, end: Obj) -> Json {
    Json::Array(
        qualifiers(store, end)
            .into_iter()
            .map(|q| {
                json!({
                    "id": uuid_of(store, q).unwrap_or_default(),
                    "name": name_of(store, q),
                    "type": one(store, q, typed_element::TYPE).map_or(Json::Null, |t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t) })),
                    "multiplicity": crate::figures::multiplicity(store, q),
                })
            })
            .collect(),
    )
}

fn check_name(store: &Store, end: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if let Some(p) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        return Err(refuse("name", format!("the name {p}")).because(p.reason));
    }
    if let Some(q) = name_clash(store, end, name, except) {
        let class = one(store, end, typed_element::TYPE).map(|t| name_of(store, t)).unwrap_or_default();
        let existing = name_of(store, q);
        return Err(refuse(
            "name",
            format!(
                "the end at {class} has a qualifier named {existing} already, {}, and {:?} matches it whatever the case; choose a name none of the end's other qualifiers has",
                uuid_of(store, q)?,
                short(name)
            ),
        )
        .because(Reason::NameTaken { kind: "qualifier", name: existing }));
    }
    Ok(())
}

fn check_multiplicity(p: &Params) -> Result<(), CommandError> {
    crate::members::parse_multiplicity(text(p, "multiplicity")).map(|_| ()).map_err(|why| crate::members::unread_multiplicity("multiplicity", &why))
}

fn qualifier_of(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let q = id_of(store, p, key, PROPERTY, "a qualifier")?;
    let end = qualified_end(store, q).ok_or_else(|| {
        refuse_unseen(
            key,
            format!("{} is no qualifier; an attribute is set with uml.attribute.set and an end with uml.association.set-end", short(text(p, key))),
        )
    })?;
    Ok((q, end))
}

fn qualifier_add(ctx: &mut C<'_>, p: &Params) -> R {
    let a = id_of(ctx.doc, p, "association", ASSOCIATION, "")
        .or_else(|_| id_of(ctx.doc, p, "association", ASSOCIATION_CLASS, ""))
        .map_err(|_| refuse_unseen("association", format!("{} is no association or association class", short(text(p, "association")))))?;
    let ends = crate::figures::member_ends(ctx.doc, a).ok_or_else(|| {
        refuse_unseen(
            "association",
            format!(
                "{} has not two ends: qualifiers go on a binary association's or an association class's ends",
                uuid_of(ctx.doc, a).unwrap_or_default()
            ),
        )
    })?;
    let i = match p.integer("end") {
        Some(i @ 0..=1) => i as usize,
        _ => return Err(refuse_unseen("end", "the end is 0 or 1")),
    };
    let end = ends[i];
    let count = qualifiers(ctx.doc, end).len();
    if count >= MAX_QUALIFIERS {
        return Err(refuse(
            "end",
            format!("the end holds {count} qualifiers already, and an end holds at most {MAX_QUALIFIERS}; remove one before adding another"),
        )
        .because(Reason::TooMany { kind: "qualifier", max: MAX_QUALIFIERS }));
    }
    let name = text(p, "name");
    check_name(ctx.doc, end, name, None)?;
    check_multiplicity(p)?;
    let at = match p.integer("at").unwrap_or(-1) {
        -1 => count,
        at => usize::try_from(at).ok().filter(|k| *k <= count).ok_or_else(|| {
            refuse_unseen("at", format!("{at} is past the end of {count} qualifiers; a place from 0 to {count}, or -1 for the end"))
        })?,
    };
    let at = u32::try_from(at).map_err(|_| refuse_unseen("at", format!("{at} is too far; a place from 0 to {count}, or -1 for the end")))?;
    let ty = crate::members::resolve_type(ctx.doc, "type", text(p, "type"), None)?;
    let q = ctx.doc.create(PROPERTY).map_err(fail)?;
    set_name(ctx.doc, q, name)?;
    ctx.doc.set(q, typed_element::TYPE, ty.map_or(Value::Null, Value::Ref)).map_err(fail)?;
    crate::members::set_multiplicity(ctx.doc, q, text(p, "multiplicity"), "multiplicity")?;
    ctx.doc.insert(end, property::QUALIFIER, at, Value::Ref(q)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, q)?, "end": uuid_of(ctx.doc, end)? }))
}

fn qualifier_set(ctx: &mut C<'_>, p: &Params) -> R {
    let (q, end) = qualifier_of(ctx.doc, p, "qualifier")?;
    let name = match p.str("name") {
        Some(n) => n.to_string(),
        None => name_of(ctx.doc, q),
    };
    check_name(ctx.doc, end, &name, Some(q))?;
    if p.str("multiplicity").is_some() {
        check_multiplicity(p)?;
    }
    let ty = match p.str("type") {
        Some(t) => crate::members::resolve_type(ctx.doc, "type", t, None)?,
        None => one(ctx.doc, q, typed_element::TYPE),
    };
    set_name(ctx.doc, q, &name)?;
    ctx.doc.set(q, typed_element::TYPE, ty.map_or(Value::Null, Value::Ref)).map_err(fail)?;
    if p.str("multiplicity").is_some() {
        crate::members::set_multiplicity(ctx.doc, q, text(p, "multiplicity"), "multiplicity")?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, q)? }))
}

fn qualifier_move(ctx: &mut C<'_>, p: &Params) -> R {
    let (q, end) = qualifier_of(ctx.doc, p, "qualifier")?;
    let all = qualifiers(ctx.doc, end);
    let last = all.len().saturating_sub(1);
    let from = all.iter().position(|x| *x == q).ok_or_else(|| refuse_unseen("qualifier", "it is not among its end's qualifiers"))?;
    let to = match p.integer("at").unwrap_or(-1) {
        -1 => last,
        at => usize::try_from(at)
            .ok()
            .filter(|k| *k <= last)
            .ok_or_else(|| refuse_unseen("at", format!("{at} is past the last qualifier; a place from 0 to {last}, or -1 for the last")))?,
    };
    let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
        return Err(refuse_unseen("at", format!("a place from 0 to {last}, or -1 for the last")));
    };
    ctx.doc.move_item(end, property::QUALIFIER, from, to).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, q)? }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.qualifier.add",
            "Add qualifier",
            &["Association", "Association class"],
            None,
            concat!(
                "association: string; the association's or association class's id\n",
                "end: integer, 0..1; the qualified end, 0 at the class it was drawn from, 1 at the other, or for an association with an actor or a use case 0 at from and 1 at to as uml.relationship.list gives them: the qualifier box is drawn beside that end's class, and the other end's multiplicity counts what one qualifier value picks\n",
                "name: string; the qualifier's name, free among the end's qualifiers whatever the case; an end holds at most 32\n",
                "type: string = \"\"; a type's id, or Integer, String, Boolean, Real or UnlimitedNatural, the built-in types kept in the package Types (never a type of the model's own named alike), or nothing\n",
                "multiplicity: string = \"\"; 1, 0..1, *, 1..*, 2..5, or nothing for one\n",
                "at: integer = -1, -1..1000000; where among the end's qualifiers, from 0 to their count, -1 for the end"
            ),
            has_associations,
            qualifier_add
        ),
        cmd!(
            "uml.qualifier.set",
            "Set qualifier",
            &["Association", "Association class"],
            None,
            concat!(
                "qualifier: string; the qualifier's id; every other field left out keeps what the qualifier has\n",
                "name: string?; the qualifier's name, free among its end's other qualifiers whatever the case; left out, kept\n",
                "type: string?; a type's id, or Integer, String, Boolean, Real or UnlimitedNatural, the built-in types kept in the package Types (never a type of the model's own named alike); \"\" for none; left out, kept\n",
                "multiplicity: string?; 1, 0..1, *, 1..*, 2..5; \"\" for none; left out, kept"
            ),
            has_associations,
            qualifier_set
        ),
        cmd!(
            "uml.qualifier.move",
            "Move qualifier",
            &["Association", "Association class"],
            None,
            "qualifier: string; the qualifier's id\nat: integer = -1, -1..1000000; its new place among its end's qualifiers, from 0 to their count less one, -1 for the last",
            has_associations,
            qualifier_move
        ),
    ]
}
