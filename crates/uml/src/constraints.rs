use std::collections::BTreeSet;

use archforge_diagram::{ProjectView, diagram, node};
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason};
use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{a_what, fail, name_of, refuse, short, text, uuid_of};
use crate::{CONSTRAINT, OPAQUE_EXPRESSION, PACKAGE, constraint, named_element, namespace, opaque_expression};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const BRACES: &str = "uml.constraint.braces";
pub const NOTE: &str = "uml.constraint.note";
pub const MAX_CONSTRAINED: usize = 256;
pub const SHORT: usize = 40;
pub const NOTE_WIDTH: f64 = 240.0;
const NOTE_MIN_HEIGHT: f64 = 96.0;
const NOTE_MAX_HEIGHT: f64 = 400.0;
const NOTE_LINES: usize = 16;
const BRACES_HEIGHT: f64 = 20.0;
const BRACES_GAP: f64 = 4.0;
const NOTE_GAP: f64 = 40.0;
const BRACES_CHAR: f64 = 6.5;
const BRACES_MAX_WIDTH: f64 = 480.0;

pub const NO_CONTEXTS: &str = "There is no class, interface, enumeration, data type, primitive type, association class or package yet.";
const CONTEXTS: &str = "a class, an interface, an enumeration, a data type, a primitive type of the model's own, an association class or a package";
const CONSTRAINABLE: &str = "a package, a classifier, an attribute or association end, an operation, a parameter, a literal, an association, a generalization, a dependency, an interface realization or a template binding of this model";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Braces,
    Note,
}

impl Form {
    pub fn kind(self) -> &'static str {
        match self {
            Form::Braces => BRACES,
            Form::Note => NOTE,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Form::Braces => "braces",
            Form::Note => "note",
        }
    }
}

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn refs(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

pub fn is_constraint(store: &Store, o: Obj) -> bool {
    store.is_alive(o) && store.class_of(o).ok() == Some(CONSTRAINT)
}

pub fn in_model(store: &Store, o: Obj) -> bool {
    store.is_alive(o) && crate::commands::model(store).is_ok_and(|m| store.contains(m, o)) && !crate::profiles::in_library(store, o)
}

pub fn is_context(store: &Store, o: Obj) -> bool {
    let Ok(class) = store.class_of(o) else { return false };
    let kind = (crate::is_classifier(class) && !crate::members::is_built_in(store, o)) || class == PACKAGE;
    kind && in_model(store, o) && !crate::templates::is_parameter_element(store, o)
}

pub fn is_constrainable(store: &Store, o: Obj) -> bool {
    let Ok(class) = store.class_of(o) else { return false };
    let kind = crate::is_classifier(class)
        || crate::is_relationship(class)
        || [PACKAGE, crate::PROPERTY, crate::OPERATION, crate::PARAMETER, crate::ENUMERATION_LITERAL].contains(&class);
    kind && in_model(store, o) && !crate::templates::is_parameter_element(store, o)
}

pub fn constraints_of(store: &Store, context: Obj) -> Vec<Obj> {
    let listed = store.reflect(context).ok().and_then(|r| r.list(namespace::OWNED_RULE)).unwrap_or(&[]);
    listed.iter().filter_map(Value::as_ref).filter(|c| is_constraint(store, *c)).collect()
}

pub fn context_of(store: &Store, c: Obj) -> Option<Obj> {
    one(store, c, constraint::CONTEXT).or_else(|| store.container(c).ok().flatten().map(|(o, _)| o))
}

pub fn constrained(store: &Store, c: Obj) -> Vec<Obj> {
    refs(store, c, constraint::CONSTRAINED_ELEMENT)
}

fn opaque(store: &Store, c: Obj) -> Option<Obj> {
    one(store, c, constraint::SPECIFICATION).filter(|s| store.class_of(*s).ok() == Some(OPAQUE_EXPRESSION))
}

fn first_string(store: &Store, o: Obj, prop: archforge_mof::PropId) -> String {
    store.list(o, prop).ok().and_then(|l| l.first().and_then(|v| v.as_str().map(str::to_string))).unwrap_or_default()
}

pub fn expression(store: &Store, c: Obj) -> String {
    opaque(store, c).map(|s| first_string(store, s, opaque_expression::BODY)).unwrap_or_default()
}

pub fn language(store: &Store, c: Obj) -> String {
    opaque(store, c).map(|s| first_string(store, s, opaque_expression::LANGUAGE)).unwrap_or_default()
}

pub fn braces(store: &Store, c: Obj) -> String {
    format!("{{{}}}", expression(store, c))
}

pub fn expression_problem(text: &str) -> Option<&'static str> {
    text.trim().is_empty().then_some("type an expression; a constraint without one states no rule")
}

pub fn suggested_form(store: &Store, c: Obj) -> Form {
    form_for(&expression(store, c), constrained(store, c).len())
}

pub fn form_for(expression: &str, elements: usize) -> Form {
    if elements <= 1 && !expression.contains('\n') && expression.chars().count() <= SHORT { Form::Braces } else { Form::Note }
}

pub fn shown_on(store: &Store, diagram: Obj, c: Obj) -> Option<(Obj, Form)> {
    let (_, _, nodes) = archforge_diagram::views_of(store, c);
    nodes.into_iter().filter(|n| archforge_diagram::diagram_of(store, *n) == Some(diagram)).find_map(|n| Some((n, form_of(store, n)?)))
}

pub fn form_of(store: &Store, n: Obj) -> Option<Form> {
    let element = one(store, n, node::ELEMENT)?;
    if !is_constraint(store, element) {
        return None;
    }
    let kind = store.get(n, node::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    Some(if kind == BRACES { Form::Braces } else { Form::Note })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub constraint: Obj,
    pub remaining: Vec<Obj>,
}

pub fn dropped_by(store: &Store, objs: &[Obj]) -> Vec<Dropped> {
    let mut roots: Vec<(Obj, bool)> = Vec::new();
    let mut classes: Vec<Obj> = Vec::new();
    for o in objs.iter().copied().filter(|o| store.is_alive(*o)) {
        let class = store.class_of(o).ok();
        let nested = class == Some(PACKAGE) && crate::commands::package_of(store, o).is_some();
        roots.push((o, !nested));
        match class {
            Some(c) if crate::use_cases::is_owning_classifier(store, c) => classes.push(o),
            Some(c) if c == PACKAGE && !nested => classes.extend(crate::commands::classifiers_within(store, o)),
            _ => {}
        }
    }
    roots.extend(crate::commands::going_with(store, &classes).into_iter().map(|r| (r, true)));
    let goes = |e: Obj| roots.iter().any(|(r, deep)| *r == e || (*deep && store.contains(*r, e)));
    let mut out = Vec::new();
    for c in store.alive().filter(|c| store.class_of(*c).ok() == Some(CONSTRAINT)) {
        let context = context_of(store, c);
        if goes(c) || context.is_some_and(|x| roots.iter().any(|(r, _)| *r == x) || goes(x)) {
            continue;
        }
        let elements = constrained(store, c);
        if elements.iter().any(|e| goes(*e)) {
            out.push(Dropped { constraint: c, remaining: elements.into_iter().filter(|e| !goes(*e)).collect() });
        }
    }
    out
}

fn has_contexts(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_context(f.doc, o)) { Ok(()) } else { Err(NO_CONTEXTS) }
}

pub const NO_CONSTRAINTS: &str = "There is no constraint yet.";

fn has_constraints(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_constraint(f.doc, o)) { Ok(()) } else { Err(NO_CONSTRAINTS) }
}

fn object(store: &Store, key: &str, id: &str, kind: &'static str) -> Result<Obj, CommandError> {
    let refused = |said: String| {
        let reason = if id.is_empty() { Reason::IdEmpty { kind } } else { Reason::NoElement { id: short(id) } };
        refuse(key, said).because(reason)
    };
    let Some(uuid) = Uuid::parse(id) else { return Err(refused(format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| refused(format!("there is no element {} in this model", short(id))))
}

fn context_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let o = object(store, key, text(p, key), "element")?;
    if !is_context(store, o) {
        let said = format!("{} is {}, which owns no constraint; {CONTEXTS} does", text(p, key), a_what(store, o));
        return Err(refuse(key, said).because(Reason::NotAContext));
    }
    Ok(o)
}

fn constraint_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let o = object(store, key, text(p, key), "constraint")?;
    if !is_constraint(store, o) || !in_model(store, o) {
        let reason = Reason::NotA { kind: "constraint", name: crate::applications::name_or_id(store, o) };
        return Err(refuse(key, format!("{} is not a constraint of this model", text(p, key))).because(reason));
    }
    Ok(o)
}

fn owner(store: &Store, c: Obj) -> Result<Obj, CommandError> {
    context_of(store, c).ok_or_else(|| refuse("constraint", "the constraint has no context").because(Reason::NoContext))
}

fn constrained_param(store: &Store, p: &Params, key: &str, context: Obj) -> Result<Vec<Obj>, CommandError> {
    let items = p.get(key).and_then(Json::as_array).cloned().unwrap_or_default();
    if items.len() > MAX_CONSTRAINED {
        let most = Reason::TooMany { kind: "constrained element", max: MAX_CONSTRAINED };
        return Err(refuse(key, format!("a constraint names at most {MAX_CONSTRAINED} elements; {} were given", items.len())).because(most));
    }
    if items.is_empty() {
        return Ok(vec![context]);
    }
    let mut out: Vec<Obj> = Vec::with_capacity(items.len());
    for item in &items {
        let expected = || refuse(key, "every element is an id, as a string").because(Reason::IdsExpected { kind: "constrained element" });
        let id = item.as_str().ok_or_else(expected)?;
        let o = object(store, key, id, "element")?;
        if !is_constrainable(store, o) {
            let of_model = in_model(store, o) && store.class_of(o).is_ok_and(|c| c.metamodel() == crate::INDEX);
            let said = if of_model { a_what(store, o) } else { "outside this model".to_string() };
            return Err(refuse(key, format!("{} is {said}; a constraint names {CONSTRAINABLE}", short(id))).because(Reason::NotConstrainable));
        }
        if out.contains(&o) {
            let twice = Reason::NamedTwice { kind: "constrained element", name: short(id) };
            return Err(refuse(key, format!("{} is named twice; name each element once", short(id))).because(twice));
        }
        out.push(o);
    }
    Ok(out)
}

fn expression_param<'a>(p: &'a Params, key: &str) -> Result<&'a str, CommandError> {
    let e = text(p, key);
    match expression_problem(e) {
        Some(why) => Err(refuse(key, why).because(Reason::NoExpression)),
        None => Ok(e),
    }
}

fn set_constrained(st: &mut Store, c: Obj, elements: &[Obj]) -> Result<(), archforge_mof::Invalid> {
    while !st.list(c, constraint::CONSTRAINED_ELEMENT)?.is_empty() {
        st.remove_at(c, constraint::CONSTRAINED_ELEMENT, 0)?;
    }
    for e in elements {
        st.push(c, constraint::CONSTRAINED_ELEMENT, Value::Ref(*e))?;
    }
    Ok(())
}

fn set_specification(st: &mut Store, c: Obj, expression: &str, language: &str) -> Result<(), archforge_mof::Invalid> {
    let spec = match opaque(st, c) {
        Some(s) => s,
        None => {
            if let Some(old) = one(st, c, constraint::SPECIFICATION) {
                st.destroy(old)?;
            }
            let s = st.create(OPAQUE_EXPRESSION)?;
            st.set(c, constraint::SPECIFICATION, Value::Ref(s))?;
            s
        }
    };
    for prop in [opaque_expression::BODY, opaque_expression::LANGUAGE] {
        while !st.list(spec, prop)?.is_empty() {
            st.remove_at(spec, prop, 0)?;
        }
    }
    st.push(spec, opaque_expression::BODY, Value::str(expression))?;
    if !language.is_empty() {
        st.push(spec, opaque_expression::LANGUAGE, Value::str(language))?;
    }
    Ok(())
}

fn braces_width(text: &str) -> f64 {
    let chars = text.chars().count().min(1000) as f64;
    (chars * BRACES_CHAR + 8.0).clamp(archforge_diagram::rules::MIN_SIZE, BRACES_MAX_WIDTH)
}

fn note_height(expression: &str) -> f64 {
    let lines = expression.lines().count().clamp(1, NOTE_LINES) as f64;
    (44.0 + 18.0 * lines + 14.0).clamp(NOTE_MIN_HEIGHT, NOTE_MAX_HEIGHT)
}

fn node_for(store: &Store, d: Obj, e: Obj) -> Option<Obj> {
    let mut at = Some(e);
    for _ in 0..4 {
        let o = at?;
        let (_, _, nodes) = archforge_diagram::views_of(store, o);
        if let Some(n) = nodes.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d) && form_of(store, *n).is_none()) {
            return Some(n);
        }
        at = store.container(o).ok().flatten().map(|(c, _)| c);
    }
    None
}

pub fn note_links(store: &Store, element: Obj, diagram: Obj) -> Vec<Obj> {
    if !is_constraint(store, element) {
        return Vec::new();
    }
    match shown_on(store, diagram, element) {
        Some((_, Form::Note)) => linked_nodes(store, diagram, element),
        _ => Vec::new(),
    }
}

pub fn linked_nodes(store: &Store, d: Obj, c: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    for e in constrained(store, c) {
        if let Some(n) = node_for(store, d, e)
            && !out.contains(&n)
        {
            out.push(n);
        }
    }
    out
}

pub fn show(store: &mut Store, d: Obj, c: Obj, form: Form, at: Option<(f64, f64)>) -> Result<Obj, CommandError> {
    let was = shown_on(store, d, c);
    let rect = |n: Obj| archforge_diagram::grid::bounds_of(store, n);
    let anchor = constrained(store, c).into_iter().chain(context_of(store, c)).find_map(|e| node_for(store, d, e));
    let expr = expression(store, c);
    let (parent, size, place) = match form {
        Form::Braces => {
            let Some(anchor) = anchor else {
                let said =
                    format!("braces sit by an element they constrain, and this diagram shows none of {}'s; show it as a note", name_of(store, c));
                return Err(refuse("as", said).because(Reason::BracesNoElement));
            };
            let r = rect(anchor);
            ((anchor, node::CHILD), (braces_width(&format!("{{{expr}}}")), BRACES_HEIGHT), (r.x, r.y + r.height + BRACES_GAP))
        }
        Form::Note => {
            let around: Vec<archforge_diagram::Rect> = linked_nodes(store, d, c).into_iter().map(rect).collect();
            let place = match around.split_first() {
                Some((first, rest)) => {
                    let right = rest.iter().fold(first.x + first.width, |m, r| m.max(r.x + r.width));
                    let top = rest.iter().fold(first.y, |m, r| m.min(r.y));
                    (right + NOTE_GAP, top)
                }
                None => (0.0, 0.0),
            };
            ((d, diagram::NODE), (NOTE_WIDTH, note_height(&expr)), place)
        }
    };
    let (x, y) = at.unwrap_or(place);
    for (key, v) in [("x", x), ("y", y)] {
        if let Some(why) = archforge_diagram::rules::coord_problem(v) {
            let reason = if v.is_finite() { Reason::CoordinateTooFar { axis: key } } else { Reason::CoordinateNotANumber { axis: key } };
            return Err(refuse(key, format!("the {key} {why}")).because(reason));
        }
    }
    if let Some((n, f)) = was
        && f == form
        && at.is_none()
    {
        return Ok(n);
    }
    store
        .transaction(|st| {
            if let Some((n, _)) = was {
                archforge_diagram::destroy_node_with_edges(st, n)?;
            }
            let n = st.create(archforge_diagram::NODE)?;
            st.set(n, node::ELEMENT, Value::Ref(c))?;
            st.set(n, node::KIND, Value::str(form.kind()))?;
            st.set(n, node::X, Value::Real(x))?;
            st.set(n, node::Y, Value::Real(y))?;
            st.set(n, node::WIDTH, Value::Real(size.0))?;
            st.set(n, node::HEIGHT, Value::Real(size.1))?;
            st.push(parent.0, parent.1, Value::Ref(n))?;
            Ok(n)
        })
        .map_err(fail)
}

fn fit_braces(st: &mut Store, c: Obj) -> Result<(), archforge_mof::Invalid> {
    let width = braces_width(&braces(st, c));
    let (_, _, nodes) = archforge_diagram::views_of(st, c);
    for n in nodes {
        if form_of(st, n) == Some(Form::Braces) {
            st.set(n, node::WIDTH, Value::Real(width))?;
        }
    }
    Ok(())
}

fn constraint_add(ctx: &mut C<'_>, p: &Params) -> R {
    let context = context_param(ctx.doc, p, "context")?;
    let expression = expression_param(p, "expression")?;
    let elements = constrained_param(ctx.doc, p, "constrained", context)?;
    let (name, language) = (text(p, "name"), text(p, "language"));
    let c = ctx
        .doc
        .transaction(|st| {
            let c = st.create(CONSTRAINT)?;
            if !name.is_empty() {
                st.set(c, named_element::NAME, Value::str(name))?;
            }
            set_specification(st, c, expression, language)?;
            set_constrained(st, c, &elements)?;
            st.push(context, namespace::OWNED_RULE, Value::Ref(c))?;
            Ok(c)
        })
        .map_err(fail)?;
    ctx.view.selection = vec![c];
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn constraint_set(ctx: &mut C<'_>, p: &Params) -> R {
    let c = constraint_param(ctx.doc, p, "constraint")?;
    let context = owner(ctx.doc, c)?;
    let expression = match p.str("expression") {
        Some(_) => Some(expression_param(p, "expression")?.to_string()),
        None => None,
    };
    let elements = match p.get("constrained") {
        Some(_) => Some(constrained_param(ctx.doc, p, "constrained", context)?),
        None => None,
    };
    let name = p.str("name").map(str::to_string);
    let language = p.str("language").map(str::to_string);
    let (now_expression, now_language) = (self::expression(ctx.doc, c), self::language(ctx.doc, c));
    ctx.doc
        .transaction(|st| {
            if let Some(name) = &name {
                st.set(c, named_element::NAME, if name.is_empty() { Value::Null } else { Value::str(name.as_str()) })?;
            }
            if expression.is_some() || language.is_some() {
                let e = expression.clone().unwrap_or(now_expression);
                let l = language.clone().unwrap_or(now_language);
                set_specification(st, c, &e, &l)?;
                fit_braces(st, c)?;
            }
            if let Some(elements) = &elements {
                set_constrained(st, c, elements)?;
            }
            Ok(())
        })
        .map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn constraint_move(ctx: &mut C<'_>, p: &Params) -> R {
    let c = constraint_param(ctx.doc, p, "constraint")?;
    let context = owner(ctx.doc, c)?;
    let all: Vec<Obj> = ctx.doc.list(context, namespace::OWNED_RULE).unwrap_or_default().iter().filter_map(Value::as_ref).collect();
    let last = all.len().saturating_sub(1);
    let unlisted = || refuse("constraint", "the constraint is not among its context's").because(Reason::NoContext);
    let from = all.iter().position(|x| *x == c).ok_or_else(unlisted)?;
    let at = p.integer("at").unwrap_or(-1);
    let nowhere = |said: String| refuse("at", said).because(Reason::NoPlace { kind: "constraint", at, last });
    let to = match at {
        -1 => last,
        _ => match usize::try_from(at) {
            Ok(i) if i <= last => i,
            Ok(_) => return Err(nowhere(format!("{at} is past the last constraint; a place from 0 to {last}, or -1 for the last"))),
            Err(_) => return Err(nowhere(format!("{at} is no place; a place from 0 to {last}, or -1 for the last"))),
        },
    };
    let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
        return Err(nowhere(format!("{at} is too far; a place from 0 to {last}")));
    };
    ctx.doc.move_item(context, namespace::OWNED_RULE, from, to).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn constraint_show(ctx: &mut C<'_>, p: &Params) -> R {
    let d = object(ctx.doc, "diagram", text(p, "diagram"), "UML structure diagram")?;
    let kind = ctx.doc.get(d, diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    if ctx.doc.class_of(d).ok() != Some(archforge_diagram::DIAGRAM) || kind != crate::STRUCTURE_DIAGRAM {
        let reason = Reason::NotA { kind: "UML structure diagram", name: crate::applications::name_or_id(ctx.doc, d) };
        return Err(refuse("diagram", format!("{} is not a UML structure diagram", text(p, "diagram"))).because(reason));
    }
    let c = constraint_param(ctx.doc, p, "constraint")?;
    let form = match text(p, "as") {
        "braces" => Form::Braces,
        _ => Form::Note,
    };
    let at = match (p.number("x"), p.number("y")) {
        (Some(x), Some(y)) => Some((x, y)),
        (None, None) => None,
        _ => return Err(refuse("x", "give both x and y, or neither for where it reads").because(Reason::OneCoordinate)),
    };
    let n = show(ctx.doc, d, c, form, at)?;
    ctx.view.selection = vec![n];
    Ok(json!({ "id": uuid_of(ctx.doc, n)? }))
}

pub fn constraint_json(store: &Store, c: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let elements: Vec<Json> = constrained(store, c).into_iter().map(|e| json!({ "id": id(e), "name": name_of(store, e) })).collect();
    let shown: Vec<Json> = archforge_diagram::views_of(store, c)
        .2
        .into_iter()
        .filter_map(|n| Some(json!({ "diagram": id(archforge_diagram::diagram_of(store, n)?), "as": form_of(store, n)?.word(), "node": id(n) })))
        .collect();
    json!({
        "id": id(c),
        "name": name_of(store, c),
        "expression": expression(store, c),
        "language": language(store, c),
        "constrained": elements,
        "shown": shown,
        "evaluated": false,
    })
}

fn constraint_list(ctx: &mut C<'_>, p: &Params) -> R {
    let context = context_param(ctx.doc, p, "context")?;
    let items: Vec<Json> = constraints_of(ctx.doc, context).into_iter().map(|c| constraint_json(ctx.doc, c)).collect();
    Ok(json!({ "constraints": items }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.constraint.add",
            "Add constraint",
            &["Constraint"],
            None,
            concat!(
                "context: string; the id of the element that owns it: a class, an interface, an enumeration, a data type, a primitive type of the model's own, an association class or a package\n",
                "expression: string; the rule, kept exactly as typed and never evaluated; anything but empty\n",
                "name: string = \"\"; its name, or nothing\n",
                "language: string = \"\"; the language the expression is written in, as typed (OCL, English, any other), or nothing for plain text\n",
                "constrained: array = []; the ids of the elements it constrains, in order, each of this model (a package, a classifier, an attribute or end, an operation, a parameter, a literal, an association, a generalization, a dependency, an interface realization or a template binding), at most 256; [] for the context alone"
            ),
            has_contexts,
            constraint_add
        ),
        cmd!(
            "uml.constraint.set",
            "Set constraint",
            &["Constraint"],
            None,
            concat!(
                "constraint: string; the constraint's id\n",
                "expression: string?; the rule, kept exactly as typed and never evaluated; anything but empty; left out, kept\n",
                "name: string?; its name, \"\" for none; left out, kept\n",
                "language: string?; the language, as typed, \"\" for plain text; left out, kept\n",
                "constrained: array?; the ids of the elements it constrains, in order, each of this model, at most 256, [] for its context alone; left out, kept"
            ),
            has_constraints,
            constraint_set
        ),
        cmd!(
            "uml.constraint.move",
            "Move constraint",
            &["Constraint"],
            None,
            "constraint: string; the constraint's id\nat: integer = -1, -1..1000000; its new place among its context's constraints, from 0, or -1 for the last",
            has_constraints,
            constraint_move
        ),
        cmd!(
            "uml.constraint.show",
            "Show constraint on diagram",
            &["Constraint", "Diagram"],
            None,
            concat!(
                "diagram: string; the UML structure diagram's id\n",
                "constraint: string; the constraint's id\n",
                "as: string = \"note\", braces|note; braces beside the first of its elements the diagram shows, for short text, or a note linked to its elements, for long text; it replaces how the diagram showed it\n",
                "x: number?; the left edge, with y; left out, where it reads\n",
                "y: number?; the top edge, with x"
            ),
            has_constraints,
            constraint_show
        ),
        cmd!(
            query "uml.constraint.list",
            "List constraints",
            &["Constraint"],
            None,
            "context: string; the id of the element that owns them",
            has_contexts,
            constraint_list
        ),
    ]
}

pub(crate) fn orphans(dropped: &[Dropped]) -> BTreeSet<Obj> {
    dropped.iter().filter(|d| d.remaining.is_empty()).map(|d| d.constraint).collect()
}
