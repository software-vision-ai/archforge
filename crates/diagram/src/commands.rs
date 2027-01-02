use std::collections::{BTreeMap, BTreeSet};

use archforge_engine::{
    CommandError, CommandSpec, Ctx, EXPECTED_REVISION, End, Facts, NotOneOf, Params, Reason, WordPlace, always, cmd, expected_revision,
};
use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::figure::CardTitle;
use crate::rules::{self, MAX_DEPTH, MAX_LABELS, MAX_LINE, MAX_NAME, MAX_TEXT, MAX_WAYPOINTS, real, text};
use crate::{
    DIAGRAM, DiagramView, EDGE, LABEL, LabelPlace, NODE, POINT, Routing, STYLE, a_diagram, class_words, diagram, diagram_of, edge, label, node,
    node_tree, point, style, with_article,
};

type C<'a, V> = Ctx<'a, Store, V>;
type R = Result<Json, CommandError>;

pub const NO_DIAGRAMS: &str = "There is no diagram yet.";
pub const NOTE_SIZE: (f64, f64) = (160.0, 80.0);
pub const NOTE: &str = "note";
pub const NOTE_LINK: &str = "note link";
pub const DIAGRAM_ELEMENT: &str = "element a diagram is of";
pub const STYLED: &str = "styled element";
pub const ARRANGED: &str = "box arranged";

fn has_diagrams<V: DiagramView>(f: &Facts<'_, Store, V>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(DIAGRAM)) { Ok(()) } else { Err(NO_DIAGRAMS) }
}

fn refuse(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

fn fail(e: Invalid) -> CommandError {
    CommandError::new(e.to_string())
}

fn str_of<'a>(p: &'a Params, key: &str) -> &'a str {
    p.str(key).unwrap_or_default()
}

fn num(p: &Params, key: &str) -> f64 {
    p.number(key).unwrap_or(0.0)
}

fn uuid_of(store: &Store, obj: Obj) -> Result<String, CommandError> {
    store.uuid(obj).map(|u| u.to_string()).map_err(fail)
}

fn uuid_json(store: &Store, obj: Obj) -> Json {
    store.uuid(obj).map(|u| Json::String(u.to_string())).unwrap_or(Json::Null)
}

pub(crate) fn name_or_id(store: &Store, obj: Obj) -> String {
    let name = archforge_core::name_of(store, obj);
    if name.is_empty() { uuid_json(store, obj).as_str().unwrap_or_default().to_string() } else { name }
}

fn any_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    id_of(store, p, key, "element")
}

fn id_of(store: &Store, p: &Params, key: &str, kind: &'static str) -> Result<Obj, CommandError> {
    id_in(store, key, str_of(p, key), kind)
}

fn id_in(store: &Store, key: &str, id: &str, kind: &'static str) -> Result<Obj, CommandError> {
    let refused = |said: String| {
        let short: String = id.chars().take(40).collect();
        refuse(key, said).because(if id.is_empty() { Reason::IdEmpty { kind } } else { Reason::NoElement { id: short } })
    };
    let Some(uuid) = Uuid::parse(id) else { return Err(refused(format!("{id:?} is not an id"))) };
    store.by_uuid(uuid).ok_or_else(|| refused(format!("there is no element {id}")))
}

fn one_of(store: &Store, p: &Params, key: &str, class: ClassId, what: &'static str) -> Result<Obj, CommandError> {
    let kind = what.strip_prefix("an ").or_else(|| what.strip_prefix("a ")).unwrap_or(what);
    let obj = id_of(store, p, key, kind)?;
    if store.class_of(obj).ok() != Some(class) {
        let not_a = Reason::NotA { kind, name: name_or_id(store, obj) };
        return Err(refuse(key, format!("{} is not {what}", str_of(p, key))).because(not_a));
    }
    Ok(obj)
}

fn list_of(store: &Store, p: &Params, key: &str, classes: &[ClassId], kind: &'static str, what: &str, none: &str) -> Result<Vec<Obj>, CommandError> {
    let items = p.get(key).and_then(Json::as_array).cloned().unwrap_or_default();
    if items.len() > archforge_mof::store::MAX_LIST {
        return Err(refuse(key, format!("at most {} ids", archforge_mof::store::MAX_LIST)));
    }
    if items.is_empty() {
        return Err(refuse(key, none).because(Reason::TooFew { kind, min: 1 }));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for v in &items {
        let id = v.as_str().ok_or_else(|| refuse(key, "every id must be a string").because(Reason::IdsExpected { kind }))?;
        let obj = id_in(store, key, id, kind)?;
        if !store.class_of(obj).is_ok_and(|c| classes.contains(&c)) {
            return Err(refuse(key, format!("{id} is not {what}")).because(Reason::NotA { kind, name: name_or_id(store, obj) }));
        }
        if !seen.insert(obj) {
            let twice = Reason::NamedTwice { kind, name: id.chars().take(40).collect() };
            return Err(refuse(key, format!("{id} is listed twice")).because(twice));
        }
        out.push(obj);
    }
    Ok(out)
}

fn check_kind(key: &str, word: &str, what: &str) -> Result<(), CommandError> {
    match rules::kind_problem(word) {
        Some(p) => Err(refuse(key, format!("the {what} {p}")).because(p.reason)),
        None => Ok(()),
    }
}

fn not_one_of(key: &str, said: String, what: WordPlace, word: &str, known: &[&str]) -> CommandError {
    let known = known.iter().map(|k| k.to_string()).collect();
    refuse(key, said).because(Reason::NotOneOf(Box::new(NotOneOf { what, word: word.to_string(), known })))
}

fn check_text(key: &str, s: &str, max: usize) -> Result<(), CommandError> {
    match rules::text_problem(s, max) {
        Some(p) => Err(refuse(key, format!("the {key} {p}")).because(p.reason)),
        None => Ok(()),
    }
}

fn check_coord(key: &str, axis: &'static str, v: f64) -> Result<(), CommandError> {
    let Some(problem) = rules::coord_problem(v) else { return Ok(()) };
    let reason = if v.is_finite() { Reason::CoordinateTooFar { axis } } else { Reason::CoordinateNotANumber { axis } };
    Err(refuse(key, format!("the {axis} {problem}")).because(reason))
}

fn check_size(side: &'static str, v: f64) -> Result<(), CommandError> {
    let Some(problem) = rules::size_problem(v) else { return Ok(()) };
    Err(refuse(side, format!("the {side} {problem}")).because(Reason::SizeOutOfRange { side }))
}

fn a_class(store: &Store, class: ClassId) -> String {
    with_article(&class_words(store, class))
}

fn kind_of(store: &Store, d: Obj) -> String {
    text(store, d, diagram::KIND)
}

fn element_of(store: &Store, obj: Obj, prop: PropId) -> Option<Obj> {
    store.get(obj, prop).ok().and_then(|v| v.as_ref())
}

fn set_text(store: &mut Store, obj: Obj, prop: PropId, s: &str) -> Result<(), CommandError> {
    store.set(obj, prop, if s.is_empty() { Value::Null } else { Value::str(s) }).map_err(fail)
}

fn node_in(store: &Store, p: &Params, key: &str, d: Obj) -> Result<Obj, CommandError> {
    let n = one_of(store, p, key, NODE, "a node")?;
    if diagram_of(store, n) != Some(d) {
        return Err(refuse(key, "the node is in another diagram").because(Reason::OtherDiagram));
    }
    Ok(n)
}

pub fn nodes_showing(store: &Store, d: Obj, element: Obj) -> Vec<Obj> {
    store.referrers(element).into_iter().filter(|(n, prop)| *prop == node::ELEMENT && diagram_of(store, *n) == Some(d)).map(|(n, _)| n).collect()
}

pub fn edges_showing(store: &Store, d: Obj, element: Obj) -> Vec<Obj> {
    store.referrers(element).into_iter().filter(|(e, prop)| *prop == edge::ELEMENT && diagram_of(store, *e) == Some(d)).map(|(e, _)| e).collect()
}

fn select<V: DiagramView>(ctx: &mut C<'_, V>, objs: Vec<Obj>) {
    *ctx.view.selection_mut() = objs;
}

fn diagram_add<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let kind = str_of(p, "kind");
    check_kind("kind", kind, "kind")?;
    let kinds = ctx.view.kinds();
    if kinds.is_empty() {
        let said = "the project's view holds no notation, so it knows no diagram kind".to_string();
        return Err(not_one_of("kind", said, WordPlace::DiagramKind, kind, &[]));
    }
    if !kinds.contains(&kind) {
        return Err(not_one_of("kind", format!("{kind:?} is not one of {}", kinds.join(", ")), WordPlace::DiagramKind, kind, &kinds));
    }
    let name = str_of(p, "name");
    check_text("name", name, MAX_NAME)?;
    let ty = str_of(p, "type");
    let typed = if ty.is_empty() { None } else { Some(type_key(ctx.view, kind, ty)?) };
    let (element, binds) = if str_of(p, "element").is_empty() {
        if ctx.view.needs_element(kind) {
            let none = Reason::IdEmpty { kind: "element" };
            return Err(refuse("element", format!("{} is of an element; name it", a_diagram(kind))).because(none));
        }
        (None, false)
    } else {
        let e = any_of(ctx.doc, p, "element")?;
        let class = ctx.doc.class_of(e).map_err(fail)?;
        if let Some(said) = ctx.view.of_problem(ctx.doc, kind, e) {
            return Err(refuse("element", said).because(Reason::NotA { kind: DIAGRAM_ELEMENT, name: name_or_id(ctx.doc, e) }));
        }
        (Some(e), ctx.view.binds_default(kind, class))
    };
    let home = ctx.view.home(ctx.doc).map_err(CommandError::new)?;
    let d = crate::defaults::new_diagram_bound(ctx.doc, (kind, ctx.view.routing(kind)), name, element, home, binds).map_err(fail)?;
    crate::types::set(ctx.doc, d, typed).map_err(fail)?;
    ctx.view.set_open_diagram(Some(d));
    select(ctx, vec![d]);
    Ok(json!({ "id": uuid_of(ctx.doc, d)? }))
}

fn type_key<V: DiagramView>(view: &V, kind: &str, ty: &str) -> Result<&'static str, CommandError> {
    check_kind("type", ty, "type")?;
    let types = view.types(kind);
    let Some(found) = types.iter().copied().find(|t| *t == ty) else {
        let said = if types.is_empty() {
            format!("{} has no types; leave type out", a_diagram(kind))
        } else {
            format!("{ty:?} is not one of {}, the types of {}", types.join(", "), a_diagram(kind))
        };
        return Err(not_one_of("type", said, WordPlace::DiagramType, ty, types));
    };
    Ok(found)
}

fn diagram_set_type<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let ty = str_of(p, "type");
    let typed = type_key(ctx.view, &kind_of(ctx.doc, d), ty)?;
    crate::types::set(ctx.doc, d, Some(typed)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, d)?, "type": ty }))
}

pub fn new_diagram(
    store: &mut Store,
    (kind, routing): (&str, Routing),
    name: &str,
    element: Option<Obj>,
    home: Option<(Obj, PropId)>,
) -> Result<Obj, Invalid> {
    store.transaction(|st| {
        let d = st.create(DIAGRAM)?;
        st.set(d, diagram::KIND, Value::str(kind))?;
        if !name.is_empty() {
            st.set(d, diagram::NAME, Value::str(name))?;
        }
        if let Some(e) = element {
            st.set(d, diagram::ELEMENT, Value::Ref(e))?;
        }
        let look = st.create(STYLE)?;
        st.set(look, style::ROUTING, Value::Enum(routing.index()))?;
        st.set(look, style::AVOID, Value::Bool(routing == Routing::RightAngled))?;
        st.set(d, diagram::STYLE, Value::Ref(look))?;
        if let Some((owner, prop)) = home {
            st.push(owner, prop, Value::Ref(d))?;
        }
        Ok(d)
    })
}

fn diagram_rename<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let name = str_of(p, "name");
    check_text("name", name, MAX_NAME)?;
    set_text(ctx.doc, d, diagram::NAME, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, d)? }))
}

const REPLACEMENT: &str = "replacement_diagram";

const CREATE: &str = "create_replacement";

#[derive(Clone, Copy)]
enum Replacement<'a> {
    Existing(Obj),
    New(&'a str),
}

fn diagram_remove<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let (named, create) = (!str_of(p, REPLACEMENT).is_empty(), p.get(CREATE));
    if named && create.is_some() {
        let said = format!("give {REPLACEMENT} or {CREATE}, not both");
        return Err(refuse(CREATE, said).because(Reason::OneReplacement));
    }
    let new_name = create.map(replacement_name).transpose()?;
    let (replacing, key) = (named || create.is_some(), if named { REPLACEMENT } else { CREATE });
    if replacing || p.get(EXPECTED_REVISION).is_some() {
        expected_revision(ctx, p)?;
    }
    let store = &*ctx.doc;
    let (id, problem) = (uuid_of(store, d)?, crate::defaults::diagram_removal_problem(store, d, "diagram", |_| false));
    let package = match problem {
        None if replacing => {
            let name = name_or_id(store, d);
            let said = format!("the diagram {name} is no default diagram, so it is removed without a replacement; leave {key} out");
            return Err(refuse(key, said).because(Reason::ReplacementNotNeeded { diagram: name.into() }));
        }
        None => None,
        Some(mut refused) => match refused.reason.clone() {
            Some(Reason::DefaultDiagramOf { package, fault: None, .. }) if replacing => Some(package),
            Some(Reason::DefaultDiagramOf { package, fault: None, .. }) => {
                refused.message = format!(
                    "the diagram {id} is the default diagram of {package}; name another of its diagrams of the same kind as {REPLACEMENT}, or a new one as {CREATE}, with the {EXPECTED_REVISION} the project state gives"
                );
                return Err(refused);
            }
            _ => return Err(refused),
        },
    };
    let replacement = match (package, new_name) {
        (Some(_), Some(name)) => Some(Replacement::New(name)),
        (Some(package), None) => Some(Replacement::Existing(replacement_of(store, p, d, &package)?)),
        (None, _) => None,
    };
    let home = match replacement {
        Some(Replacement::New(_)) => ctx.view.home(store).map_err(CommandError::new)?,
        _ => None,
    };
    let (kind, element) = (kind_of(store, d), element_of(store, d, diagram::ELEMENT));
    let routing = ctx.view.routing(&kind);
    let owner = replacement.as_ref().and(element);
    let mut extra = owner.map(|o| crate::defaults::bindings_of(store, o)).unwrap_or_default();
    extra.sort_by_key(|b| store.uuid(*b).ok());
    let kept = (!extra.is_empty()).then(|| extra.remove(0));
    let binding = kept.map(|b| uuid_of(store, b)).transpose()?;
    let bindings_removed = extra.iter().map(|b| uuid_of(store, *b)).collect::<Result<Vec<_>, _>>()?;
    let created = matches!(replacement, Some(Replacement::New(_)));
    let (gone, r) = ctx
        .doc
        .transaction(|st| {
            let r = match replacement {
                Some(Replacement::Existing(r)) => Some(r),
                Some(Replacement::New(name)) => Some(new_diagram(st, (&kind, routing), name, element, home)?),
                None => None,
            };
            if let (Some(b), Some(r)) = (kept, r) {
                st.set(b, crate::default_diagram_binding::DEFAULT_DIAGRAM, Value::Ref(r))?;
            }
            let mut gone: usize = 0;
            for b in &extra {
                gone = gone.saturating_add(archforge_core::destroy_with_links(st, *b)?);
            }
            crate::types::set(st, d, None)?;
            Ok((gone.saturating_add(archforge_core::destroy_with_links(st, d)?), r))
        })
        .map_err(fail)?;
    let (replacement, removed) = (r.map(|r| uuid_of(ctx.doc, r)).transpose()?, bindings_removed);
    Ok(json!({ "removed": gone, "diagram": id, "replacement": replacement, "binding": binding, "bindings_removed": removed, "created": created }))
}

fn replacement_name(given: &Json) -> Result<&str, CommandError> {
    const TAKES: &[&str] = &["name"];
    let fields = given.as_object().ok_or_else(|| refuse(CREATE, format!("{CREATE} is an object, {{\"name\": n}}")))?;
    if let Some(other) = fields.keys().find(|k| !TAKES.contains(&k.as_str())) {
        let key: String = other.chars().take(40).collect();
        let said = format!("{CREATE} holds {key:?}, where it takes only name");
        return Err(refuse(CREATE, said).because(Reason::UnknownKey { key, takes: TAKES }));
    }
    let name = match fields.get("name") {
        None | Some(Json::Null) => "",
        Some(Json::String(name)) => name.as_str(),
        Some(other) => return Err(refuse(CREATE, format!("the name in {CREATE} is text, not {other}")).because(Reason::NameNotText)),
    };
    if name.trim().is_empty() {
        return Err(refuse(CREATE, format!("the name in {CREATE} is blank; give the new diagram a name")).because(Reason::NameEmpty));
    }
    check_text(CREATE, name, MAX_NAME)?;
    Ok(name)
}

fn replacement_of(store: &Store, p: &Params, d: Obj, package: &str) -> Result<Obj, CommandError> {
    let r = one_of(store, p, REPLACEMENT, DIAGRAM, "a diagram")?;
    if r == d {
        let said = "the diagram removed cannot replace itself; name another of its element's diagrams of the same kind";
        return Err(refuse(REPLACEMENT, said).because(Reason::ReplacementIsRemoved));
    }
    let of = |o: Obj| (element_of(store, o, diagram::ELEMENT), kind_of(store, o));
    if of(r) != of(d) {
        let (name, kind) = (name_or_id(store, r), kind_of(store, d));
        let said = format!("the diagram {name} is not {} of {package}; name one of its own as {REPLACEMENT}", a_diagram(&kind));
        return Err(refuse(REPLACEMENT, said).because(Reason::NotReplacement { diagram: name.into(), package: package.into() }));
    }
    Ok(r)
}

fn view_open_diagram<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    ctx.view.set_open_diagram(Some(d));
    Ok(json!({ "id": uuid_of(ctx.doc, d)? }))
}

fn parent_in(store: &Store, p: &Params, d: Obj) -> Result<(Obj, PropId), CommandError> {
    if str_of(p, "parent").is_empty() {
        return Ok((d, diagram::NODE));
    }
    let parent = node_in(store, p, "parent", d)?;
    let depth = rules::depth_of(store, parent).ok_or_else(|| refuse("parent", "the node belongs to no diagram"))?;
    if depth.saturating_add(1) > MAX_DEPTH {
        let deep = Reason::TooMany { kind: "nesting level", max: MAX_DEPTH };
        return Err(refuse("parent", format!("nodes nest at most {MAX_DEPTH} deep")).because(deep));
    }
    Ok((parent, node::CHILD))
}

fn new_node(store: &mut Store, p: &Params, parent: (Obj, PropId), element: Option<Obj>, kind: &str, size: (f64, f64)) -> Result<Obj, CommandError> {
    let (x, y) = (num(p, "x"), num(p, "y"));
    check_coord("x", "x", x)?;
    check_coord("y", "y", y)?;
    let width = if num(p, "width") == 0.0 { size.0 } else { num(p, "width") };
    let height = if num(p, "height") == 0.0 { size.1 } else { num(p, "height") };
    check_size("width", width)?;
    check_size("height", height)?;
    let text = str_of(p, "text");
    store
        .transaction(|st| {
            let n = st.create(NODE)?;
            if let Some(e) = element {
                st.set(n, node::ELEMENT, Value::Ref(e))?;
            } else if !text.is_empty() {
                st.set(n, node::TEXT, Value::str(text))?;
            }
            if !kind.is_empty() {
                st.set(n, node::KIND, Value::str(kind))?;
            }
            st.set(n, node::X, Value::Real(x))?;
            st.set(n, node::Y, Value::Real(y))?;
            st.set(n, node::WIDTH, Value::Real(width))?;
            st.set(n, node::HEIGHT, Value::Real(height))?;
            st.push(parent.0, parent.1, Value::Ref(n))?;
            Ok(n)
        })
        .map_err(fail)
}

fn diagram_place<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let kind = kind_of(ctx.doc, d);
    let e = any_of(ctx.doc, p, "element")?;
    let class = ctx.doc.class_of(e).map_err(fail)?;
    let name = || name_or_id(ctx.doc, e);
    if !ctx.view.shows(&kind, class) {
        let said = format!("{} does not show {}", a_diagram(&kind), a_class(ctx.doc, class));
        return Err(refuse("element", said).because(Reason::NotShown { name: name() }));
    }
    if !ctx.view.may_show(ctx.doc, d, e) {
        return Err(refuse("element", "the element is outside what this diagram shows").because(Reason::OutsideDiagram { name: name() }));
    }
    if !nodes_showing(ctx.doc, d, e).is_empty() {
        return Err(refuse("element", "the diagram shows this element already").because(Reason::ShownAlready { name: name() }));
    }
    let role = str_of(p, "kind");
    if !role.is_empty() {
        check_kind("kind", role, "kind")?;
    }
    let parent = parent_in(ctx.doc, p, d)?;
    let n = new_node(ctx.doc, p, parent, Some(e), role, ctx.view.new_size(ctx.doc, e, d))?;
    select(ctx, vec![n]);
    Ok(json!({ "id": uuid_of(ctx.doc, n)? }))
}

fn diagram_note<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let text = str_of(p, "text");
    if text.is_empty() {
        return Err(refuse("text", "the text is empty").because(Reason::TextEmpty));
    }
    check_text("text", text, MAX_TEXT)?;
    let parent = parent_in(ctx.doc, p, d)?;
    let n = new_node(ctx.doc, p, parent, None, NOTE, NOTE_SIZE)?;
    select(ctx, vec![n]);
    Ok(json!({ "id": uuid_of(ctx.doc, n)? }))
}

fn diagram_set_text<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let n = one_of(ctx.doc, p, "node", NODE, "a node")?;
    if element_of(ctx.doc, n, node::ELEMENT).is_some() {
        return Err(refuse("node", "the node shows an element and draws its text").because(Reason::ShowsElement));
    }
    let text = str_of(p, "text");
    if text.is_empty() {
        return Err(refuse("text", "the text is empty").because(Reason::TextEmpty));
    }
    check_text("text", text, MAX_TEXT)?;
    set_text(ctx.doc, n, node::TEXT, text)?;
    Ok(json!({ "id": uuid_of(ctx.doc, n)? }))
}

fn diagram_move<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let nodes = list_of(ctx.doc, p, "nodes", &[NODE], "node", "a node", "nothing to move")?;
    let (dx, dy) = (num(p, "dx"), num(p, "dy"));
    let d = nodes.first().and_then(|n| diagram_of(ctx.doc, *n)).ok_or_else(|| refuse("nodes", "the node belongs to no diagram"))?;
    let mut moving: BTreeSet<Obj> = BTreeSet::new();
    for n in &nodes {
        if diagram_of(ctx.doc, *n) != Some(d) {
            return Err(refuse("nodes", "the nodes are in different diagrams").because(Reason::OtherDiagram));
        }
        moving.extend(node_tree(ctx.doc, *n));
    }
    let mut points: BTreeSet<Obj> = BTreeSet::new();
    for n in &moving {
        for (e, prop) in ctx.doc.referrers(*n) {
            if prop == edge::SOURCE && element_of(ctx.doc, e, edge::TARGET).is_some_and(|t| moving.contains(&t)) {
                points.extend(ctx.doc.list(e, edge::WAYPOINT).unwrap_or_default().iter().filter_map(Value::as_ref));
            }
        }
    }
    for (o, xp, yp) in moving.iter().map(|n| (*n, node::X, node::Y)).chain(points.iter().map(|w| (*w, point::X, point::Y))) {
        if let Some(problem) = rules::coord_problem(real(ctx.doc, o, xp) + dx) {
            return Err(refuse("dx", format!("moves {o} to an x that {problem}")));
        }
        if let Some(problem) = rules::coord_problem(real(ctx.doc, o, yp) + dy) {
            return Err(refuse("dy", format!("moves {o} to a y that {problem}")));
        }
    }
    let moved = moving.len().saturating_add(points.len());
    ctx.doc
        .transaction(|st| {
            for n in &moving {
                let (x, y) = (real(st, *n, node::X), real(st, *n, node::Y));
                st.set(*n, node::X, Value::Real(x + dx))?;
                st.set(*n, node::Y, Value::Real(y + dy))?;
            }
            for w in &points {
                let (x, y) = (real(st, *w, point::X), real(st, *w, point::Y));
                st.set(*w, point::X, Value::Real(x + dx))?;
                st.set(*w, point::Y, Value::Real(y + dy))?;
            }
            Ok(())
        })
        .map_err(fail)?;
    Ok(json!({ "moved": moved }))
}

fn diagram_resize<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let n = one_of(ctx.doc, p, "node", NODE, "a node")?;
    let (width, height) = (num(p, "width"), num(p, "height"));
    check_size("width", width)?;
    check_size("height", height)?;
    ctx.doc
        .transaction(|st| {
            st.set(n, node::WIDTH, Value::Real(width))?;
            st.set(n, node::HEIGHT, Value::Real(height))
        })
        .map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, n)? }))
}

fn diagram_unplace<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let nodes = list_of(ctx.doc, p, "nodes", &[NODE], "node", "a node", "nothing to remove")?;
    let (mut lines, mut going): (Vec<Obj>, Vec<Obj>) = (Vec::new(), Vec::new());
    for n in nodes.iter().flat_map(|top| node_tree(ctx.doc, *top)) {
        if let (Some(e), Some(d)) = (element_of(ctx.doc, n, node::ELEMENT), diagram_of(ctx.doc, n)) {
            lines.extend(edges_showing(ctx.doc, d, e));
        }
        going.extend(ctx.doc.referrers(n).into_iter().filter(|(_, prop)| *prop == edge::SOURCE || *prop == edge::TARGET).map(|(e, _)| e));
    }
    lines.sort();
    lines.dedup();
    going.extend_from_slice(&lines);
    let (before, asking) = (fitting_of_lines(ctx.doc, &*ctx.view, &going), asking_of_lines(ctx.doc, &*ctx.view, &going));
    let gone = ctx
        .doc
        .transaction(|st| {
            let mut gone = 0;
            for e in &lines {
                if st.is_alive(*e) {
                    gone += crate::destroy_edge_with_links(st, *e)?;
                }
            }
            for n in &nodes {
                if st.is_alive(*n) {
                    gone += crate::destroy_node_with_edges(st, *n)?;
                }
            }
            Ok(gone)
        })
        .map_err(fail)?;
    fit_all(ctx.doc, &*ctx.view, before).map_err(fail)?;
    grow_all(ctx.doc, &*ctx.view, asking).map_err(fail)?;
    Ok(json!({ "removed": gone }))
}

fn check_edge<V: DiagramView>(
    view: &V,
    store: &Store,
    d: Obj,
    kind: &str,
    element: Option<Obj>,
    source: Obj,
    target: Obj,
) -> Result<(), CommandError> {
    let Some(e) = element else {
        let shows = |n: Obj| element_of(store, n, node::ELEMENT).is_some();
        if shows(source) && shows(target) {
            return Err(refuse("element", "an edge between two elements shows a relationship; name it").because(Reason::NoRelationship));
        }
        if source == target {
            return Err(note_to_itself());
        }
        if !shows(source) && !shows(target) {
            return Err(note_to_note());
        }
        return check_unlinked(store, source, target);
    };
    check_ends(view, store, kind, e, source, target)?;
    if !edges_showing(store, d, e).is_empty() {
        return Err(refuse("element", "the diagram shows this relationship already").because(Reason::ShownAlready { name: name_or_id(store, e) }));
    }
    Ok(())
}

fn note_to_itself() -> CommandError {
    refuse("target", "a note does not link to itself").because(Reason::Itself { relationship: NOTE_LINK, kind: NOTE })
}

fn note_to_note() -> CommandError {
    refuse("target", "a note links to an element or a relationship, not to another note").because(Reason::NotLinkable)
}

fn check_unlinked(store: &Store, one: Obj, target: Obj) -> Result<(), CommandError> {
    let linked = store.referrers(one).into_iter().any(|(e, prop)| {
        let other = match prop {
            p if p == edge::SOURCE => element_of(store, e, edge::TARGET),
            p if p == edge::TARGET => element_of(store, e, edge::SOURCE),
            _ => None,
        };
        store.class_of(e).ok() == Some(EDGE) && element_of(store, e, edge::ELEMENT).is_none() && other == Some(target)
    });
    if linked {
        return Err(refuse("target", "the note is linked to it already").because(Reason::Again { relationship: NOTE_LINK }));
    }
    Ok(())
}

fn check_ends<V: DiagramView>(view: &V, store: &Store, kind: &str, e: Obj, source: Obj, target: Obj) -> Result<(), CommandError> {
    let class = store.class_of(e).map_err(fail)?;
    if !view.connects(kind, class) {
        let said = format!("{} does not connect {}", a_diagram(kind), a_class(store, class));
        return Err(refuse("element", said).because(Reason::NotShown { name: name_or_id(store, e) }));
    }
    if let Some(refused) = view.line_problem(store, kind, e) {
        return Err(refused);
    }
    let lacks = || refuse("element", "the relationship lacks an end").because(Reason::LacksEnd);
    let (from, to) = view.ends(store, e).ok_or_else(lacks)?;
    if element_of(store, source, node::ELEMENT) != Some(from) {
        return Err(refuse("source", "the node does not show the relationship's first end").because(Reason::NotAtEnd { end: End::Source }));
    }
    if element_of(store, target, node::ELEMENT) != Some(to) {
        return Err(refuse("target", "the node does not show the relationship's second end").because(Reason::NotAtEnd { end: End::Target }));
    }
    Ok(())
}

fn new_edge(store: &mut Store, d: Obj, element: Option<Obj>, source: Obj, target: Obj) -> Result<Obj, Invalid> {
    store.transaction(|st| {
        let e = st.create(EDGE)?;
        if let Some(el) = element {
            st.set(e, edge::ELEMENT, Value::Ref(el))?;
        }
        st.set(e, edge::SOURCE, Value::Ref(source))?;
        st.set(e, edge::TARGET, Value::Ref(target))?;
        st.push(d, diagram::EDGE, Value::Ref(e))?;
        Ok(e)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub diagram: Obj,
    pub source: Obj,
    pub target: Obj,
}

pub fn placement(store: &Store, p: &Params) -> Result<Option<Placement>, CommandError> {
    if str_of(p, "diagram").is_empty() {
        if let Some(key) = ["source", "target"].into_iter().find(|k| !str_of(p, k).is_empty()) {
            let said = format!("the {key} node is given without the diagram it is on");
            return Err(refuse("diagram", said).because(Reason::IdEmpty { kind: "diagram" }));
        }
        return Ok(None);
    }
    let d = one_of(store, p, "diagram", DIAGRAM, "a diagram")?;
    Ok(Some(Placement { diagram: d, source: node_in(store, p, "source", d)?, target: node_in(store, p, "target", d)? }))
}

pub fn check_line<V: DiagramView>(view: &V, store: &Store, at: Placement, element: Obj) -> Result<(), CommandError> {
    check_ends(view, store, &kind_of(store, at.diagram), element, at.source, at.target)
}

pub fn draw_line<V: DiagramView>(view: &V, store: &mut Store, at: Placement, element: Obj) -> Result<Obj, CommandError> {
    check_edge(view, store, at.diagram, &kind_of(store, at.diagram), Some(element), at.source, at.target)?;
    let named = view.text_slots(store.class_of(element).map_err(fail)?).contains(&"name");
    let before = fitting(store, view, at.diagram, element);
    store
        .transaction(|st| {
            let e = new_edge(st, at.diagram, Some(element), at.source, at.target)?;
            if named {
                new_label(st, e, "name", LabelPlace::Middle, (0.0, 0.0))?;
            }
            fit_all(st, view, before)?;
            Ok(e)
        })
        .map_err(fail)
}

fn diagram_connect<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let kind = kind_of(ctx.doc, d);
    let source = node_in(ctx.doc, p, "source", d)?;
    let target = node_in(ctx.doc, p, "target", d)?;
    let element = if str_of(p, "element").is_empty() { None } else { Some(any_of(ctx.doc, p, "element")?) };
    check_edge(&*ctx.view, ctx.doc, d, &kind, element, source, target)?;
    let before = element.map(|o| fitting(ctx.doc, &*ctx.view, d, o)).unwrap_or_default();
    let e = new_edge(ctx.doc, d, element, source, target).map_err(fail)?;
    fit_all(ctx.doc, &*ctx.view, before).map_err(fail)?;
    select(ctx, vec![e]);
    Ok(json!({ "id": uuid_of(ctx.doc, e)? }))
}

fn diagram_connect_all<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let kind = kind_of(ctx.doc, d);
    let mut shown: BTreeMap<Obj, Obj> = BTreeMap::new();
    for top in ctx.doc.list(d, diagram::NODE).map_err(fail)?.iter().filter_map(Value::as_ref) {
        for n in node_tree(ctx.doc, top) {
            if let Some(e) = element_of(ctx.doc, n, node::ELEMENT) {
                shown.entry(e).or_insert(n);
            }
        }
    }
    let mut missing: Vec<(Obj, Obj, Obj)> = Vec::new();
    for o in ctx.doc.alive() {
        let Ok(class) = ctx.doc.class_of(o) else { continue };
        if !ctx.view.connects(&kind, class) {
            continue;
        }
        let Some((from, to)) = ctx.view.ends(ctx.doc, o) else { continue };
        if let (Some(s), Some(t)) = (shown.get(&from), shown.get(&to))
            && edges_showing(ctx.doc, d, o).is_empty()
            && ctx.view.line_problem(ctx.doc, &kind, o).is_none()
        {
            missing.push((o, *s, *t));
        }
    }
    let before: Vec<(Obj, (f64, f64))> = missing.iter().flat_map(|(o, _, _)| fitting(ctx.doc, &*ctx.view, d, *o)).collect();
    let view = &*ctx.view;
    let added = ctx
        .doc
        .transaction(|st| {
            let mut edges = Vec::with_capacity(missing.len());
            for (o, s, t) in &missing {
                edges.push(new_edge(st, d, Some(*o), *s, *t)?);
            }
            fit_all(st, view, before)?;
            Ok(edges)
        })
        .map_err(fail)?;
    let n = added.len();
    select(ctx, added);
    Ok(json!({ "added": n }))
}

fn diagram_disconnect<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let e = one_of(ctx.doc, p, "edge", EDGE, "an edge")?;
    let (before, asking) = (fitting_of_lines(ctx.doc, &*ctx.view, &[e]), asking_of_lines(ctx.doc, &*ctx.view, &[e]));
    let gone = crate::destroy_edge_with_links(ctx.doc, e).map_err(fail)?;
    fit_all(ctx.doc, &*ctx.view, before).map_err(fail)?;
    grow_all(ctx.doc, &*ctx.view, asking).map_err(fail)?;
    Ok(json!({ "removed": gone }))
}

fn rows_said_of<V: DiagramView>(store: &Store, view: &V, lines: &[Obj]) -> BTreeSet<(Obj, Obj)> {
    let up = |o: &Obj| store.container(*o).ok().flatten().map(|(up, _)| up);
    let of = |e: &Obj| {
        let (element, d) = (element_of(store, *e, edge::ELEMENT)?, diagram_of(store, *e)?);
        let holder = std::iter::successors(up(&element), up).find(|o| !nodes_showing(store, d, *o).is_empty())?;
        Some((d, holder))
    };
    lines.iter().filter(|e| view.line_role(store, **e) != crate::LineRole::Own).filter_map(of).collect()
}

fn fitting_of_lines<V: DiagramView>(store: &Store, view: &V, lines: &[Obj]) -> Vec<(Obj, (f64, f64))> {
    let mut said = rows_said_of(store, view, lines);
    said.extend(lines.iter().filter_map(|e| Some((diagram_of(store, *e)?, element_of(store, *e, edge::ELEMENT)?))));
    said.into_iter().flat_map(|(d, element)| fitting(store, view, d, element)).collect()
}

fn asking_of_lines<V: DiagramView>(store: &Store, view: &V, lines: &[Obj]) -> Vec<(Obj, f32)> {
    let asks = |(d, element): (Obj, Obj)| {
        let card = view.own_card(store, element, d).filter(|_| view.fitted_size(store, element, d).is_none())?;
        Some(nodes_showing(store, d, element).into_iter().map(move |n| (n, card.height())))
    };
    rows_said_of(store, view, lines).into_iter().filter_map(asks).flatten().collect()
}

fn grow_all<V: DiagramView>(store: &mut Store, view: &V, before: Vec<(Obj, f32)>) -> Result<(), Invalid> {
    for (n, was) in before {
        let (Some(element), Some(d)) = (store.is_alive(n).then(|| element_of(store, n, node::ELEMENT)).flatten(), diagram_of(store, n)) else {
            continue;
        };
        if let Some(card) = view.own_card(store, element, d) {
            grow_back(store, n, was, card.height())?;
        }
    }
    Ok(())
}

pub fn grow_back(store: &mut Store, n: Obj, was: f32, now: f32) -> Result<(), Invalid> {
    let needed = f64::from(now).min(crate::rules::MAX_SIZE);
    if now > was && crate::grid::bounds_of(store, n).height < needed {
        store.set(n, node::HEIGHT, Value::Real(needed))?;
    }
    Ok(())
}

fn fitting<V: DiagramView>(store: &Store, view: &V, d: Obj, element: Obj) -> Vec<(Obj, (f64, f64))> {
    match view.fitted_size(store, element, d) {
        Some(asked) => nodes_showing(store, d, element).into_iter().map(|n| (n, asked)).collect(),
        None => Vec::new(),
    }
}

fn fit_all<V: DiagramView>(store: &mut Store, view: &V, before: Vec<(Obj, (f64, f64))>) -> Result<(), Invalid> {
    for (n, was) in before {
        let (Some(element), Some(d)) = (store.is_alive(n).then(|| element_of(store, n, node::ELEMENT)).flatten(), diagram_of(store, n)) else {
            continue;
        };
        if let Some(now) = view.fitted_size(store, element, d) {
            fit_node(store, n, was, now)?;
        }
    }
    Ok(())
}

pub fn fit(stored: (f64, f64), was: (f64, f64), now: (f64, f64)) -> (f64, f64) {
    let one = |stored: f64, was: f64, now: f64| {
        if (was - now).abs() < FIT_SLACK {
            stored
        } else if (stored - was).abs() < FIT_SLACK {
            now
        } else {
            (now + (stored - was).max(0.0)).min(crate::rules::MAX_SIZE)
        }
    };
    (one(stored.0, was.0, now.0), one(stored.1, was.1, now.1))
}

const FIT_SLACK: f64 = 0.5;

pub fn fit_node(store: &mut Store, n: Obj, was: (f64, f64), now: (f64, f64)) -> Result<(), Invalid> {
    let b = crate::grid::bounds_of(store, n);
    let (width, height) = fit((b.width, b.height), was, now);
    if width != b.width {
        store.set(n, node::WIDTH, Value::Real(width))?;
    }
    if height != b.height {
        store.set(n, node::HEIGHT, Value::Real(height))?;
    }
    Ok(())
}

fn diagram_link_note<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let note = node_in(ctx.doc, p, "note", d)?;
    if let Some(shown) = element_of(ctx.doc, note, node::ELEMENT) {
        let not_a = Reason::NotA { kind: NOTE, name: name_or_id(ctx.doc, shown) };
        return Err(refuse("note", "the node shows an element; only a note links").because(not_a));
    }
    let target = any_of(ctx.doc, p, "target")?;
    if target == note {
        return Err(note_to_itself());
    }
    let unlinkable = |said: &str| Err(refuse("target", said).because(Reason::NotLinkable));
    match ctx.doc.class_of(target).ok() {
        Some(c) if c == NODE => {
            if element_of(ctx.doc, target, node::ELEMENT).is_none() {
                return Err(note_to_note());
            }
        }
        Some(c) if c == EDGE => {
            if element_of(ctx.doc, target, edge::ELEMENT).is_none() {
                return unlinkable("a note links to a relationship's line, not to another link");
            }
        }
        _ => return unlinkable("a note links to a node or an edge"),
    }
    if diagram_of(ctx.doc, target) != Some(d) {
        return Err(refuse("target", "the target is in another diagram").because(Reason::TargetOtherDiagram));
    }
    check_unlinked(ctx.doc, note, target)?;
    let e = new_edge(ctx.doc, d, None, note, target).map_err(fail)?;
    select(ctx, vec![e]);
    Ok(json!({ "id": uuid_of(ctx.doc, e)? }))
}

fn diagram_route<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let e = one_of(ctx.doc, p, "edge", EDGE, "an edge")?;
    if element_of(ctx.doc, e, edge::ELEMENT).is_none() {
        return Err(refuse("edge", "a note link is straight").because(Reason::StraightLink));
    }
    let items = p.get("points").and_then(Json::as_array).cloned().unwrap_or_default();
    if items.len() > MAX_WAYPOINTS {
        let most = Reason::TooMany { kind: "waypoint", max: MAX_WAYPOINTS };
        return Err(refuse("points", format!("at most {MAX_WAYPOINTS} waypoints")).because(most));
    }
    let mut points = Vec::with_capacity(items.len());
    for item in &items {
        let coord = |axis: &'static str| {
            let none = || refuse("points", format!("every point needs a number {axis}")).because(Reason::CoordinateNotANumber { axis });
            item.get(axis).and_then(Json::as_f64).ok_or_else(none)
        };
        let (x, y) = (coord("x")?, coord("y")?);
        check_coord("points", "x", x)?;
        check_coord("points", "y", y)?;
        points.push((x, y));
    }
    let old: Vec<Obj> = ctx.doc.list(e, edge::WAYPOINT).map_err(fail)?.iter().filter_map(Value::as_ref).collect();
    ctx.doc
        .transaction(|st| {
            for w in old {
                st.destroy(w)?;
            }
            for (x, y) in &points {
                let w = st.create(POINT)?;
                st.set(w, point::X, Value::Real(*x))?;
                st.set(w, point::Y, Value::Real(*y))?;
                st.push(e, edge::WAYPOINT, Value::Ref(w))?;
            }
            Ok(())
        })
        .map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, e)?, "points": points.len() }))
}

fn place(p: &Params) -> Result<LabelPlace, CommandError> {
    match str_of(p, "at") {
        "source" => Ok(LabelPlace::Source),
        "middle" | "" => Ok(LabelPlace::Middle),
        "target" => Ok(LabelPlace::Target),
        other => Err(refuse("at", format!("{other:?} is not source, middle or target"))),
    }
}

pub fn place_name(at: LabelPlace) -> &'static str {
    match at {
        LabelPlace::Source => "source",
        LabelPlace::Middle => "middle",
        LabelPlace::Target => "target",
    }
}

fn diagram_label<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let e = one_of(ctx.doc, p, "edge", EDGE, "an edge")?;
    let unlabelled = || refuse("edge", "the edge shows no element, so there is no text to label it with").because(Reason::LinkUnlabelled);
    let element = element_of(ctx.doc, e, edge::ELEMENT).ok_or_else(unlabelled)?;
    let class = ctx.doc.class_of(element).map_err(fail)?;
    let kind = str_of(p, "kind");
    check_kind("kind", kind, "kind")?;
    let slots = ctx.view.text_slots(class);
    let Some(slot) = slots.iter().copied().find(|s| *s == kind) else {
        let has = if slots.is_empty() { "none".to_string() } else { slots.join(", ") };
        let said = format!("{} has no text slot {kind:?}; it has {has}", a_class(ctx.doc, class));
        return Err(not_one_of("kind", said, WordPlace::TextSlot, kind, slots));
    };
    let labels = ctx.doc.list(e, edge::LABEL).map_err(fail)?;
    if labels.len() >= MAX_LABELS {
        return Err(refuse("edge", format!("the edge has {MAX_LABELS} labels already")));
    }
    if labels.iter().filter_map(Value::as_ref).any(|l| text(ctx.doc, l, label::KIND) == kind) {
        return Err(refuse("kind", format!("the edge has a {kind} label already")).because(Reason::Labelled { slot }));
    }
    let at = place(p)?;
    let (dx, dy) = (num(p, "dx"), num(p, "dy"));
    check_coord("dx", "dx", dx)?;
    check_coord("dy", "dy", dy)?;
    let l = new_label(ctx.doc, e, kind, at, (dx, dy)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

fn new_label(store: &mut Store, e: Obj, slot: &str, at: LabelPlace, (dx, dy): (f64, f64)) -> Result<Obj, Invalid> {
    store.transaction(|st| {
        let l = st.create(LABEL)?;
        st.set(l, label::KIND, Value::str(slot))?;
        st.set(l, label::AT, Value::Enum(at.index()))?;
        st.set(l, label::DX, Value::Real(dx))?;
        st.set(l, label::DY, Value::Real(dy))?;
        st.push(e, edge::LABEL, Value::Ref(l))?;
        Ok(l)
    })
}

fn diagram_unlabel<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let l = one_of(ctx.doc, p, "label", LABEL, "a label")?;
    let gone = ctx.doc.destroy(l).map_err(fail)?;
    Ok(json!({ "removed": gone }))
}

fn diagram_style<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let ids = list_of(ctx.doc, p, "ids", &[DIAGRAM, NODE, EDGE], STYLED, "a diagram, a node or an edge", "nothing to style")?;
    let name = str_of(p, "name");
    if !name.is_empty() {
        check_kind("name", name, "style name")?;
    }
    let colours = [("fill", style::FILL), ("stroke", style::STROKE), ("text", style::TEXT)];
    for (part, _) in colours {
        let c = str_of(p, part);
        if !c.is_empty()
            && let Some(problem) = rules::colour_problem(c)
        {
            return Err(refuse(part, problem).because(Reason::NotAColour { part }));
        }
    }
    let line = num(p, "line");
    if !line.is_finite() || !(0.0..=MAX_LINE).contains(&line) {
        return Err(refuse("line", format!("the line width is not between 0 and {MAX_LINE}")));
    }
    let routing_name = if str_of(p, "routing").is_empty() { ROUTINGS[0] } else { str_of(p, "routing") };
    let routing = ROUTINGS
        .iter()
        .position(|r| *r == routing_name)
        .ok_or_else(|| refuse("routing", format!("{routing_name:?} is not one of {}", ROUTINGS.join(", "))))?;
    let avoid = p.bool("avoid").unwrap_or(false);
    let clear = name.is_empty() && colours.iter().all(|(k, _)| str_of(p, k).is_empty()) && line == 0.0 && routing == 0 && !avoid;
    let cleared = ctx
        .doc
        .transaction(|st| {
            let mut cleared = 0usize;
            for o in &ids {
                let prop = match st.class_of(*o)? {
                    c if c == NODE => node::STYLE,
                    c if c == DIAGRAM => diagram::STYLE,
                    _ => edge::STYLE,
                };
                let existing = st.get(*o, prop)?.as_ref();
                if clear {
                    if let Some(s) = existing {
                        st.destroy(s)?;
                        cleared = cleared.saturating_add(1);
                    }
                    continue;
                }
                let s = match existing {
                    Some(s) => s,
                    None => {
                        let s = st.create(STYLE)?;
                        st.set(*o, prop, Value::Ref(s))?;
                        s
                    }
                };
                st.set(s, style::NAME, if name.is_empty() { Value::Null } else { Value::str(name) })?;
                for (key, sp) in colours {
                    let c = str_of(p, key);
                    st.set(s, sp, if c.is_empty() { Value::Null } else { Value::str(c) })?;
                }
                st.set(s, style::LINE, Value::Real(line))?;
                st.set(s, style::ROUTING, Value::Enum(routing as u32))?;
                st.set(s, style::AVOID, Value::Bool(avoid))?;
            }
            Ok(cleared)
        })
        .map_err(fail)?;
    Ok(json!({ "styled": if clear { 0 } else { ids.len() }, "cleared": cleared }))
}

fn diagram_arrange<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let st = &*ctx.doc;
    let tops: Vec<Obj> = st.list(d, diagram::NODE).map_err(fail)?.iter().filter_map(Value::as_ref).collect();
    if tops.is_empty() {
        return Err(refuse("diagram", "the diagram shows nothing to arrange").because(Reason::TooFew { kind: ARRANGED, min: 1 }));
    }
    let index: BTreeMap<Obj, usize> = tops.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let top_of = |mut n: Obj| -> Option<usize> {
        for _ in 0..=MAX_DEPTH {
            if let Some(i) = index.get(&n) {
                return Some(*i);
            }
            n = st.container(n).ok().flatten()?.0;
        }
        None
    };
    let rects: Vec<crate::Rect> = tops.iter().map(|n| crate::grid::bounds_of(st, *n)).collect();
    let edges: Vec<Obj> = st.list(d, diagram::EDGE).map_err(fail)?.iter().filter_map(Value::as_ref).collect();
    let lines: Vec<(usize, usize)> = edges
        .iter()
        .filter(|e| !ctx.view.line_hidden(st, **e))
        .filter_map(|e| {
            let (s, t) = (element_of(st, *e, edge::SOURCE)?, element_of(st, *e, edge::TARGET)?);
            if st.class_of(t).ok() != Some(NODE) {
                return None;
            }
            Some((top_of(s)?, top_of(t)?))
        })
        .collect();
    let kind = kind_of(st, d);
    let layout = ctx.view.layout(&kind, crate::types::type_of(st, d, ctx.view.types(&kind)));
    let places = layout.arrange(&rects.iter().map(|r| (r.width, r.height)).collect::<Vec<_>>(), &lines);
    let places = crate::arrange::aside::off_the_lines(st, ctx.view, d, &tops, places);
    let left = rects.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    let top = rects.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
    let moves: Vec<(Obj, f64, f64)> = tops.iter().zip(&places).zip(&rects).map(|((n, (x, y)), r)| (*n, left + x - r.x, top + y - r.y)).collect();
    let mut moving: Vec<(Obj, f64, f64)> = Vec::new();
    for (n, dx, dy) in &moves {
        for m in node_tree(st, *n) {
            let (x, y) = (real(st, m, node::X) + dx, real(st, m, node::Y) + dy);
            if let Some(problem) = rules::coord_problem(x).or_else(|| rules::coord_problem(y)) {
                let said = format!("arranged, a box would land at a place that {problem}");
                return Err(refuse("diagram", said).because(Reason::ArrangedTooFar));
            }
            moving.push((m, x, y));
        }
    }
    let points: Vec<Obj> = edges.iter().flat_map(|e| st.list(*e, edge::WAYPOINT).unwrap_or_default()).filter_map(|v| v.as_ref()).collect();
    ctx.doc
        .transaction(|st| {
            for (m, x, y) in &moving {
                st.set(*m, node::X, Value::Real(*x))?;
                st.set(*m, node::Y, Value::Real(*y))?;
            }
            for w in &points {
                st.destroy(*w)?;
            }
            Ok(())
        })
        .map_err(fail)?;
    Ok(json!({ "arranged": tops.len() }))
}

fn style_json(store: &Store, owner: Obj, prop: PropId) -> Json {
    match element_of(store, owner, prop) {
        None => Json::Null,
        Some(s) => {
            let opt = |p| store.get(s, p).ok().and_then(|v| v.as_str().map(str::to_string));
            let routing = match store.get(s, style::ROUTING) {
                Ok(Value::Enum(i)) => ROUTINGS.get(i as usize).copied().unwrap_or(ROUTINGS[0]),
                _ => ROUTINGS[0],
            };
            let avoid = matches!(store.get(s, style::AVOID), Ok(Value::Bool(true)));
            json!({ "name": opt(style::NAME), "fill": opt(style::FILL), "stroke": opt(style::STROKE), "text": opt(style::TEXT), "line": real(store, s, style::LINE), "routing": routing, "avoid": avoid })
        }
    }
}

fn node_json<V: DiagramView>(view: &V, store: &Store, d: Obj, n: Obj, row_lines: bool, depth: usize) -> Json {
    let children: Vec<Json> = if depth > MAX_DEPTH {
        Vec::new()
    } else {
        store
            .list(n, node::CHILD)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_ref)
            .map(|c| node_json(view, store, d, c, row_lines, depth.saturating_add(1)))
            .collect()
    };
    let element = element_of(store, n, node::ELEMENT);
    let card = element.and_then(|e| view.card_on(store, e, d, row_lines));
    let rows = card.as_ref().filter(|c| matches!(c.title, CardTitle::Instance { .. }));
    json!({
        "id": uuid_json(store, n),
        "element": element.map(|e| uuid_json(store, e)).unwrap_or(Json::Null),
        "title": card.as_ref().map(|c| c.title.text()),
        "rows": rows.map(|c| c.compartments.iter().flatten().map(|r| r.text.as_str()).collect::<Vec<_>>()),
        "rows_fit": rows.map(|c| c.shows_every_row(crate::grid::drawn_height(store, view, n, real(store, n, node::HEIGHT), 1.0) as f32)),
        "kind": store.get(n, node::KIND).ok().and_then(|v| v.as_str().map(str::to_string)),
        "text": store.get(n, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)),
        "x": real(store, n, node::X),
        "y": real(store, n, node::Y),
        "width": real(store, n, node::WIDTH),
        "height": real(store, n, node::HEIGHT),
        "children": children,
        "style": style_json(store, n, node::STYLE),
    })
}

pub fn edge_json(store: &Store, e: Obj) -> Json {
    let end = |p| element_of(store, e, p).map(|n| uuid_json(store, n)).unwrap_or(Json::Null);
    let points: Vec<Json> = store
        .list(e, edge::WAYPOINT)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .map(|w| json!({ "x": real(store, w, point::X), "y": real(store, w, point::Y) }))
        .collect();
    let labels: Vec<Json> = store
        .list(e, edge::LABEL)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .map(|l| {
            let at = match store.get(l, label::AT) {
                Ok(Value::Enum(i)) => LabelPlace::from_index(i).map(place_name),
                _ => None,
            };
            json!({ "id": uuid_json(store, l), "kind": text(store, l, label::KIND), "at": at, "dx": real(store, l, label::DX), "dy": real(store, l, label::DY) })
        })
        .collect();
    json!({
        "id": uuid_json(store, e),
        "element": end(edge::ELEMENT),
        "source": end(edge::SOURCE),
        "target": end(edge::TARGET),
        "points": points,
        "labels": labels,
        "style": style_json(store, e, edge::STYLE),
    })
}

fn drawn_edge_json<V: DiagramView>(view: &V, store: &Store, d: Obj, (e, role): (Obj, crate::LineRole), row_lines: bool) -> Json {
    let mut out = edge_json(store, e);
    let drawn = element_of(store, e, edge::ELEMENT).filter(|_| role != crate::LineRole::Hidden);
    let line = drawn.and_then(|element| view.line_on(store, element, d, row_lines)).unwrap_or_default();
    let said = |end: crate::figure::End| Some([end.role, end.text].into_iter().flatten().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty());
    out["title"] = line.title.map_or(Json::Null, |t| json!(t.text()));
    out["texts"] = json!(line.ends.map(said));
    out
}

fn diagram_head<V: DiagramView>(view: &V, store: &Store, d: Obj) -> Json {
    let kind = kind_of(store, d);
    json!({
        "id": uuid_json(store, d),
        "kind": kind,
        "type": crate::types::type_of(store, d, view.types(&kind)),
        "name": store.get(d, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)),
        "element": element_of(store, d, diagram::ELEMENT).map(|e| uuid_json(store, e)).unwrap_or(Json::Null),
    })
}

fn diagram_list<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let of = if str_of(p, "element").is_empty() { None } else { Some(any_of(ctx.doc, p, "element")?) };
    let list: Vec<Json> = ctx
        .doc
        .alive()
        .filter(|o| ctx.doc.class_of(*o).ok() == Some(DIAGRAM))
        .filter(|d| of.is_none() || element_of(ctx.doc, *d, diagram::ELEMENT) == of)
        .map(|d| diagram_head(ctx.view, ctx.doc, d))
        .collect();
    Ok(Json::Array(list))
}

fn diagram_get<V: DiagramView>(ctx: &mut C<'_, V>, p: &Params) -> R {
    let d = one_of(ctx.doc, p, "diagram", DIAGRAM, "a diagram")?;
    let mut out = diagram_head(ctx.view, ctx.doc, d);
    let (view, store) = (&*ctx.view, &*ctx.doc);
    let edges = store.list(d, diagram::EDGE).map_err(fail)?;
    let edges: Vec<_> = edges.iter().filter_map(Value::as_ref).map(|e| (e, view.line_role(store, e))).collect();
    let row_lines = edges.iter().any(|(_, role)| *role == crate::LineRole::Row);
    let nodes = store.list(d, diagram::NODE).map_err(fail)?;
    let nodes: Vec<Json> = nodes.iter().filter_map(Value::as_ref).map(|n| node_json(view, store, d, n, row_lines, 0)).collect();
    let edges: Vec<Json> = edges.into_iter().map(|e| drawn_edge_json(view, store, d, e, row_lines)).collect();
    if let Some(o) = out.as_object_mut() {
        o.insert("style".into(), style_json(ctx.doc, d, diagram::STYLE));
        o.insert("nodes".into(), Json::Array(nodes));
        o.insert("edges".into(), Json::Array(edges));
    }
    Ok(out)
}

const REMOVE_PARAMS: &str = "diagram: string; the diagram's id\nreplacement_diagram: string = \"\"; for a default diagram, the id of another diagram of its element and kind, its element's default from now on; nothing for any other diagram\ncreate_replacement: object?; for a default diagram, instead of replacement_diagram, {\"name\": n}: a new empty diagram of its element and kind named n, its element's default from now on\nexpected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; needed with a replacement, and checked whenever given";
const PLACE_PARAMS: &str = "diagram: string; the diagram's id\nelement: string; the id of the element shown, without its lines: diagram.connect-all adds those to what the diagram shows\nx: number = 0, -1000000..1000000; the left edge\ny: number = 0, -1000000..1000000; the top edge\nwidth: number = 0, 0..10000; the width, 0 for the element's default, else 20 or more\nheight: number = 0, 0..10000; the height, 0 for the element's default, else 20 or more\nparent: string = \"\"; the node it nests in, or nothing\nkind: string = \"\"; a role such as compartment or port, or nothing";
const NOTE_PARAMS: &str = "diagram: string; the diagram's id\ntext: string; the note's text\nx: number = 0, -1000000..1000000; the left edge\ny: number = 0, -1000000..1000000; the top edge\nwidth: number = 0, 0..10000; the width, 0 for the default, else 20 or more\nheight: number = 0, 0..10000; the height, 0 for the default, else 20 or more\nparent: string = \"\"; the node it nests in, or nothing";
const MOVE_PARAMS: &str = "nodes: array; the ids of the nodes moved, with what they contain\ndx: number, -2000000..2000000; how far right\ndy: number, -2000000..2000000; how far down";
const RESIZE_PARAMS: &str = "node: string; the node's id\nwidth: number, 20..10000; the new width\nheight: number, 20..10000; the new height";
const LABEL_PARAMS: &str = "edge: string; the edge's id\nkind: string; the text slot of the edge's element the label shows\nat: string = \"middle\", source|middle|target; where along the edge\ndx: number = 0, -1000000..1000000; the offset right of that place\ndy: number = 0, -1000000..1000000; the offset down";
const STYLE_PARAMS: &str = "ids: array; the ids of the diagrams, nodes and edges styled, whose style is set as a whole: a call naming nothing removes it; a diagram's style is the look its lines take unless they have their own\nname: string = \"\"; a style of the shipped sheet, or nothing\nfill: string = \"\"; a fill colour #rrggbb, or nothing\nstroke: string = \"\"; a stroke colour #rrggbb, or nothing\ntext: string = \"\"; a text colour #rrggbb, or nothing\nline: number = 0, 0..100; the stroke width, 0 for the sheet's\nrouting: string = \"as-diagram\", as-diagram|straight|right-angled|curved; how a line runs: as its diagram's lines, or its own way (a diagram as-diagram: straight)\navoid: bool = false; a right-angled line goes around the tables in its way";

const ROUTINGS: [&str; 4] = ["as-diagram", "straight", "right-angled", "curved"];

pub fn specs<V: DiagramView>() -> Vec<CommandSpec<Store, V>> {
    vec![
        cmd!(
            "diagram.add",
            "Add diagram",
            &["Diagram"],
            None,
            "kind: string; the diagram's kind\nelement: string = \"\"; the id of what the diagram is of, or nothing\nname: string = \"\"; the diagram's name\ntype: string = \"\"; the diagram's type, one its kind has, or nothing for the kind's default; a kind without types takes none",
            always,
            diagram_add::<V>
        ),
        cmd!(
            "diagram.rename",
            "Rename diagram",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id\nname: string = \"\"; the new name, or nothing",
            has_diagrams::<V>,
            diagram_rename::<V>
        ),
        cmd!(
            "diagram.set-type",
            "Set diagram type",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id\ntype: string; the diagram's new type, one its kind has",
            has_diagrams::<V>,
            diagram_set_type::<V>
        ),
        cmd!("diagram.remove", "Remove diagram", &["Diagram"], None, REMOVE_PARAMS, has_diagrams::<V>, diagram_remove::<V>),
        cmd!("diagram.place", "Place element", &["Diagram"], None, PLACE_PARAMS, has_diagrams::<V>, diagram_place::<V>),
        cmd!("diagram.note", "Add note", &["Diagram"], None, NOTE_PARAMS, has_diagrams::<V>, diagram_note::<V>),
        cmd!(
            "diagram.set-text",
            "Set note text",
            &["Diagram"],
            None,
            "node: string; the note's id\ntext: string; the new text",
            has_diagrams::<V>,
            diagram_set_text::<V>
        ),
        cmd!("diagram.move", "Move", &["Diagram"], None, MOVE_PARAMS, has_diagrams::<V>, diagram_move::<V>),
        cmd!("diagram.resize", "Resize", &["Diagram"], None, RESIZE_PARAMS, has_diagrams::<V>, diagram_resize::<V>),
        cmd!(
            "diagram.unplace",
            "Remove from diagram",
            &["Diagram"],
            None,
            "nodes: array; the ids of the nodes removed, with the nodes nested in them, the edges on any of them, and the edges of their diagram that show the same element as one of them (an association class's line with its card)",
            has_diagrams::<V>,
            diagram_unplace::<V>
        ),
        cmd!(
            "diagram.connect",
            "Connect",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id\nsource: string; the first node's id\ntarget: string; the second node's id\nelement: string = \"\"; the id of the relationship shown, or nothing for an anchor to a note, which joins the two once, never the note to itself or to another note",
            has_diagrams::<V>,
            diagram_connect::<V>
        ),
        cmd!(
            "diagram.connect-all",
            "Show all relationships",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id",
            has_diagrams::<V>,
            diagram_connect_all::<V>
        ),
        cmd!("diagram.disconnect", "Disconnect", &["Diagram"], None, "edge: string; the edge's id", has_diagrams::<V>, diagram_disconnect::<V>),
        cmd!(
            "diagram.link-note",
            "Link note",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id\nnote: string; the note's node\ntarget: string; the node, or the edge of a relationship, it points at",
            has_diagrams::<V>,
            diagram_link_note::<V>
        ),
        cmd!(
            "diagram.route",
            "Route edge",
            &["Diagram"],
            None,
            "edge: string; the edge's id\npoints: array = []; the waypoints as {x, y} objects, in order",
            has_diagrams::<V>,
            diagram_route::<V>
        ),
        cmd!("diagram.label", "Add label", &["Diagram"], None, LABEL_PARAMS, has_diagrams::<V>, diagram_label::<V>),
        cmd!("diagram.unlabel", "Remove label", &["Diagram"], None, "label: string; the label's id", has_diagrams::<V>, diagram_unlabel::<V>),
        cmd!("diagram.style", "Style", &["Diagram"], None, STYLE_PARAMS, has_diagrams::<V>, diagram_style::<V>),
        cmd!(
            "diagram.arrange",
            "Arrange diagram",
            &["Diagram"],
            None,
            "diagram: string; the diagram's id: its boxes are laid out as its notation lays out its type, by default in layers along their lines, the box a line starts at above the box it ends at, or in a grid for lines that rank nothing, each box near those it is joined to",
            has_diagrams::<V>,
            diagram_arrange::<V>
        ),
        cmd!(noundo "view.open-diagram", "Open diagram", &["View"], None, "diagram: string; the diagram's id", has_diagrams::<V>, view_open_diagram::<V>),
        cmd!(query "diagram.list", "List diagrams", &["Diagram"], None, "element: string = \"\"; only the diagrams of this element, or all", always, diagram_list::<V>),
        cmd!(query "diagram.get", "Get diagram", &["Diagram"], None, "diagram: string; the diagram's id; each node comes with the title of its card, null when it draws none, and, when that title names an instance, as a UML object's does, with the rows the card lists, whatever its height, and in rows_fit whether it is drawn tall enough to show them all, a card drawn taller than its node's height by the rows its lines give back while they do not say them, else null for both; each edge with the title its line writes at its middle, as a UML link's : frames, else null, and in texts what it writes at its source end and at its target end, each end's role before its own text and null for nothing, as a UML slot's path [null, \"size\"] and an association [\"0..1\", \"panes 1..*\"], the qualifiers an association draws in boxes at its ends not among them, an edge kept but not drawn, as a merge may leave a slot's path, writing nothing", has_diagrams::<V>, diagram_get::<V>),
    ]
}
