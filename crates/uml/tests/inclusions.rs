#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::BTreeSet;

use archforge_diagram::{EDGE, POINT, ProjectView, diagram, edge, node, point};
use archforge_engine::{End, EngineError, InclusionRule, Named, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml::inclusions::{self, Choice, Kept, Problem, Way};
use archforge_uml::{self as u, ALONE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, commands, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

const HELD: PropId = u::package::PACKAGED_ELEMENT;
const ADD: &str = "uml.include.add";
const MOVE: &str = "uml.relationship.reconnect";
const ITSELF: &str = "A use case cannot include itself, even through another use case.";

fn store(mut n: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), u::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(u::INDEX, Box::new(u::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    let ids = move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    };
    Store::new(universe, Box::new(slabs), Box::new(ids))
}

fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn rooted() -> (Store, Obj) {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    let root = commands::ensure_root(&mut st).unwrap();
    (st, root)
}

fn put(st: &mut Store, owner: Obj, list: PropId, class: ClassId, name: &str) -> Obj {
    let o = st.create(class).unwrap();
    if !name.is_empty() {
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, list, Value::Ref(o)).unwrap();
    o
}

fn schema() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(u::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(u::JUNCTIONS).copied().collect(),
    )
}

fn saved(st: &Store) -> rows::Rows {
    let (tables, junctions) = schema();
    rows::snapshot(st, &tables, &junctions).unwrap()
}

fn reopened(st: &Store) -> Store {
    let (tables, junctions) = schema();
    let last = st.alive().map(|o| st.uuid(o).unwrap().0).max().unwrap();
    let mut opened = store((u64::from_be_bytes(last[8..].try_into().unwrap()) & (u64::MAX >> 2)) + (1 << 20));
    rows::restore(&mut opened, &saved(st), &tables, &junctions).unwrap();
    opened
}

fn read(s: &mut S, cmd: &str, p: Json) -> Json {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    read(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = saved(s.doc());
    let id = run(s, cmd, p.clone());
    let after = saved(s.doc());
    s.undo().unwrap();
    assert!(saved(s.doc()) == before, "one undo takes {cmd} {p} back");
    s.redo().unwrap();
    assert!(saved(s.doc()) == after, "one redo brings {cmd} {p} back with its ids");
    id
}

fn refused(s: &mut S, cmd: &str, p: Json) -> (Option<Reason>, String) {
    let state = |s: &S| (saved(s.doc()), s.revision(), s.undo_label().map(str::to_string));
    let before = state(s);
    let why = match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => (error.reason, error.message),
        other => panic!("{cmd} {p} is not refused: {other:?}"),
    };
    assert!(state(s) == before, "{cmd} {p} left something");
    why
}

fn at_fault(s: &mut S, cmd: &str, p: Json) -> String {
    match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => error.key.unwrap_or_default(),
        other => panic!("{cmd} {p} is not refused: {other:?}"),
    }
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

fn at(s: &S) -> Json {
    let token = s.token();
    json!({ "history": token.history, "revision": token.revision })
}

fn moved(line: &str, end: &str, onto: &str) -> Json {
    json!({ "relationship": line, "end": end, "class": onto })
}

fn both(line: &str, end: &str, onto: &str, other: &str) -> Json {
    json!({ "relationship": line, "end": end, "class": onto, "other": other })
}

fn relationships(s: &mut S, of: &str) -> Vec<Json> {
    read(s, "uml.relationship.list", json!({ "class": of }))["relationships"].as_array().unwrap().clone()
}

fn include(including: &str, included: &str) -> Json {
    json!({ "including": including, "included": included })
}

fn link(st: &mut Store, including: Obj, included: Obj) -> Obj {
    let i = st.create(u::INCLUDE).unwrap();
    st.set(i, u::include::ADDITION, Value::Ref(included)).unwrap();
    st.push(including, u::use_case::INCLUDE, Value::Ref(i)).unwrap();
    i
}

fn named(name: &str) -> Named {
    Named::Name(name.into())
}

const UNNAMED: Named = Named::Unnamed { kind: "use case" };

fn again(including: &str, included: &str) -> Option<Reason> {
    Some(Reason::Inclusion(Box::new(InclusionRule::Again { including: named(including), included: named(included) })))
}

fn circle(way: &[&str]) -> Option<Reason> {
    let [included, through @ .., including] = way else { panic!("{way:?}") };
    let through = through.iter().map(|name| named(name)).collect();
    Some(Reason::Inclusion(Box::new(InclusionRule::Circle { included: named(included), through, omitted: 0, including: named(including) })))
}

fn itself() -> Option<Reason> {
    Some(Reason::Itself { relationship: "include", kind: "use case" })
}

fn joins(s: &mut S, of: &str) -> Vec<[String; 3]> {
    let text = |r: &Json, key: &str| r[key].as_str().unwrap_or_else(|| panic!("{key} of {r}")).to_string();
    let all = relationships(s, of).into_iter().filter(|r| r["kind"] == json!("include"));
    all.map(|r| ["id", "including", "included"].map(|key| text(&r, key))).collect()
}

fn goal(s: &mut S, owner: &str, name: &str) -> String {
    run(s, "uml.use-case.add", json!({ "owner": owner, "name": name }))
}

fn goals<const N: usize>(names: [&str; N]) -> (S, [String; N]) {
    let (st, root) = rooted();
    let root = id(&st, root);
    let mut s = over(st);
    let made = names.map(|name| goal(&mut s, &root, name));
    (s, made)
}

fn chain<const N: usize>(names: [&str; N]) -> (S, [String; N]) {
    let (mut s, made) = goals(names);
    for two in made.windows(2) {
        run(&mut s, ADD, include(&two[0], &two[1]));
    }
    (s, made)
}

fn said(s: &mut S, cmd: &str, p: Json) -> (Option<Reason>, String) {
    let selection = s.view().selection.clone();
    let out = refused(s, cmd, p);
    assert_eq!(s.view().selection, selection, "the selection stays");
    out
}

#[test]
fn a_use_case_includes_another_wherever_both_are_owned() {
    let (st, root) = rooted();
    let root = id(&st, root);
    let mut s = over(st);
    let desks = run(&mut s, "uml.package.add", json!({ "name": "Desks" }));
    let class = run(&mut s, "uml.class.add", json!({ "package": desks, "name": "Book" }));
    let component = run(&mut s, "uml.component.add", json!({ "package": desks, "name": "Kiosk" }));
    let outer = goal(&mut s, &root, "Lend a book");
    let owners = [&root, &desks, &class, &component, &outer].map(Clone::clone);
    let shared = goal(&mut s, &desks, "Check availability");
    for owner in &owners {
        let reserve = goal(&mut s, owner, "Reserve a book");
        for (including, included) in [(&reserve, &shared), (&shared, &reserve)] {
            let i = one_step(&mut s, ADD, include(including, included));
            assert_eq!(s.undo_label(), Some("Add include"));
            let st = s.doc();
            let i = obj(st, &i);
            assert_eq!(st.container(i).unwrap(), Some((obj(st, including), u::use_case::INCLUDE)), "the including use case owns it");
            assert_eq!(inclusions::ends(st, i), (Some(obj(st, including)), Some(obj(st, included))));
            assert_eq!(archforge_core::name_of(st, i), "", "it has no name");
            for of in [including, included] {
                assert_eq!(joins(&mut s, of), [[id(s.doc(), i), including.clone(), included.clone()]], "listed at either goal");
            }
            s.undo().unwrap();
        }
    }
    let i = run(&mut s, ADD, include(&shared, &outer));
    assert_eq!(s.view().selection, [obj(s.doc(), &i)]);
}

#[test]
fn one_goal_includes_five_and_five_include_one() {
    let (mut s, [all, shared, a, b, c, d, e]) = goals(["Run a library", "Check availability", "A", "B", "C", "D", "E"]);
    for one in [&a, &b, &c, &d, &e] {
        run(&mut s, ADD, include(&all, one));
        run(&mut s, ADD, include(one, &shared));
    }
    let listed = read(&mut s, "uml.use-case.list", json!({}))["use_cases"].as_array().unwrap().clone();
    assert_eq!(listed.len(), 7, "nothing is copied");
    let includes = |name: &str| {
        let goal = listed.iter().find(|goal| goal["name"] == json!(name)).unwrap();
        let of = |i: &Json| ["id", "name"].map(|key| i[key].as_str().unwrap().to_string());
        goal["includes"].as_array().unwrap().iter().map(of).collect::<BTreeSet<[String; 2]>>()
    };
    let pairs = |goals: &[(&String, &str)]| goals.iter().map(|(id, name)| [id.to_string(), name.to_string()]).collect::<BTreeSet<_>>();
    assert_eq!(includes("Run a library"), pairs(&[(&a, "A"), (&b, "B"), (&c, "C"), (&d, "D"), (&e, "E")]));
    for name in ["A", "B", "C", "D", "E"] {
        assert_eq!(includes(name), pairs(&[(&shared, "Check availability")]));
    }
    assert!(includes("Check availability").is_empty());
    let joined = joins(&mut s, &shared);
    assert_eq!(joined.len(), 5);
    assert!(joined.iter().all(|[_, _, included]| *included == shared), "the five include the one use case");
    let first = listed.iter().find(|goal| goal["name"] == json!("A")).unwrap();
    let i = joined.iter().find(|[_, including, _]| *including == a).unwrap();
    assert_eq!(first["includes"][0]["include"], json!(i[0]), "with the include itself, to remove or move it");
}

#[test]
fn an_include_takes_nothing_but_use_cases_and_says_what_else_it_was_given() {
    let (mut st, root) = rooted();
    let of_uml = |c: &ClassId| c.metamodel() == u::INDEX && *c != u::USE_CASE;
    let kinds: Vec<ClassId> = st.universe().classes().filter(of_uml).filter(|c| !st.universe().class(*c).unwrap().is_abstract).collect();
    assert!(kinds.len() > 40, "{}", kinds.len());
    let others: Vec<(ClassId, Obj)> = kinds.into_iter().map(|class| (class, st.create(class).unwrap())).collect();
    let held: Vec<(Obj, &str)> = [
        (u::ACTOR, "an actor"),
        (u::CLASS, "a class"),
        (u::COMPONENT, "a component"),
        (u::INTERFACE, "an interface"),
        (u::ENUMERATION, "an enumeration"),
        (u::DATA_TYPE, "a data type"),
        (u::PRIMITIVE_TYPE, "a primitive type"),
        (u::PACKAGE, "a package"),
        (u::PROFILE, "a profile"),
        (u::DEPENDENCY, "a dependency"),
    ]
    .map(|(class, is)| (put(&mut st, root, HELD, class, "One"), is))
    .into();
    let own = put(&mut st, root, HELD, u::USE_CASE, "Reserve a book");
    let second = put(&mut st, root, HELD, u::USE_CASE, "Check availability");
    let inner: Vec<(Obj, &str)> = vec![
        (link(&mut st, own, second), "an include"),
        (put(&mut st, own, u::use_case::EXTENSION_POINT, u::EXTENSION_POINT, "No copy"), "an extension point"),
    ];
    let lonely = st.create(u::USE_CASE).unwrap();
    let [own, lonely] = [own, lonely].map(|o| id(&st, o));
    let word = |class: ClassId| match class {
        u::PROPERTY => "attribute".into(),
        u::ENUMERATION_LITERAL => "literal".into(),
        other => archforge_diagram::class_words(&st, other),
    };
    let asked: Vec<(String, String)> = others
        .iter()
        .map(|(class, o)| (id(&st, *o), word(*class)))
        .chain(held.iter().chain(&inner).map(|(o, is)| (id(&st, *o), is.to_string())))
        .collect();
    let mut s = over(st);
    let sides = [("including", "included", End::Source), ("included", "including", End::Target)];
    for (o, is) in &asked {
        for (wrong, right, end) in sides {
            let p = json!({ wrong: o, right: own });
            let (reason, text) = said(&mut s, ADD, p.clone());
            assert!(matches!(reason, Some(Reason::WrongEnd { relationship: "include", end: at, .. }) if at == end), "{is}: {reason:?}");
            assert!(text.contains(is) && text.ends_with("an include here joins use cases only"), "{is}: {text}");
            assert_eq!(at_fault(&mut s, ADD, p), wrong, "{is}");
        }
    }
    let root = id(s.doc(), root);
    let gone = goal(&mut s, &root, "Gone");
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let class = id(s.doc(), held[1].0);
    for (wrong, right, _) in sides {
        let fits = |o: &str| json!({ wrong: o, right: own });
        assert_eq!(said(&mut s, ADD, fits(&gone)).0, Some(Reason::NoElement { id: gone.clone() }));
        assert!(said(&mut s, ADD, fits("no id")).1.contains("is not an id"));
        assert!(said(&mut s, ADD, fits(&lonely)).1.contains("outside this project's model"));
        assert!(matches!(said(&mut s, ADD, fits(&class)).0, Some(Reason::WrongEnd { kind: "class", .. })));
    }
    s.set_read_only(true).unwrap();
    for p in [include(&own, &own), include(&own, &class)] {
        assert!(matches!(s.execute(ADD, &p), Err(EngineError::ReadOnly)));
    }
}

#[test]
fn a_pair_includes_once_in_each_direction_of_asking() {
    let (mut s, [reserve, check, find]) = goals(["Reserve a book", "Check availability", "Find a copy"]);
    let first = run(&mut s, ADD, include(&reserve, &check));
    let (reason, text) = said(&mut s, ADD, include(&reserve, &check));
    assert_eq!(reason, again("Reserve a book", "Check availability"));
    assert_eq!(text, format!("Reserve a book includes Check availability already, by the include {first}"));
    assert_eq!(said(&mut s, ADD, include(&check, &reserve)).0, circle(&["Reserve a book", "Check availability"]), "the other way is a circle");
    let second = run(&mut s, ADD, include(&reserve, &find));
    assert_eq!(said(&mut s, MOVE, moved(&second, "target", &check)).0, again("Reserve a book", "Check availability"));
    let third = run(&mut s, ADD, include(&find, &check));
    assert_eq!(said(&mut s, MOVE, moved(&third, "source", &reserve)).0, again("Reserve a book", "Check availability"));
    assert_eq!(said(&mut s, MOVE, both(&third, "target", &find, &reserve)).0, again("Reserve a book", "Find a copy"));
}

#[test]
fn two_of_one_name_are_told_apart_by_their_owners() {
    let (st, _) = rooted();
    let mut s = over(st);
    let [shop, web] = ["Shop", "Web"].map(|name| run(&mut s, "uml.package.add", json!({ "name": name })));
    let [one, two] = [&shop, &web].map(|owner| goal(&mut s, owner, "Pay"));
    let check = goal(&mut s, &web, "Check availability");
    run(&mut s, ADD, include(&one, &two));
    let [in_shop, in_web] = ["Model::Shop::Pay", "Model::Web::Pay"].map(|path| path.replace("Model", &root_name(s.doc())));
    assert_eq!(said(&mut s, ADD, include(&one, &two)).0, again(&in_shop, &in_web));
    run(&mut s, ADD, include(&two, &check));
    let (reason, text) = said(&mut s, ADD, include(&check, &one));
    assert_eq!(reason, circle(&[&in_shop, &in_web, "Check availability"]));
    assert_eq!(text, format!("{in_shop} already includes Check availability through {in_web}. {ITSELF}"));
    assert_eq!(said(&mut s, ADD, include(&check, &two)).0, circle(&["Pay", "Check availability"]), "alone in its sentence, the name is enough");
}

fn root_name(st: &Store) -> String {
    archforge_core::name_of(st, commands::root_package(st).unwrap())
}

#[test]
fn a_use_case_never_includes_itself_and_the_reason_names_the_way_back_in_order() {
    let (mut s, [reserve]) = goals(["Reserve a book"]);
    let (reason, text) = said(&mut s, ADD, include(&reserve, &reserve));
    assert_eq!((reason, text.as_str()), (itself(), "a use case cannot include itself"));
    let names = ["Reserve a book", "Find a copy", "Look up a shelf", "Walk there", "Scan it", "Check availability", "Ring the bell"];
    let (mut s, made) = chain(names);
    let full = |to: usize| circle(&names[..=to]);
    let back = [
        (1, full(1), ""),
        (2, full(2), " through Find a copy"),
        (3, full(3), " through Find a copy and Look up a shelf"),
        (4, full(4), " through Find a copy, Look up a shelf and Walk there"),
        (5, full(5), " through Find a copy, Look up a shelf, Walk there and Scan it"),
        (6, None, " through Find a copy, Look up a shelf, 2 more and Check availability"),
    ];
    for (from, want, through) in back {
        let (reason, text) = said(&mut s, ADD, include(&made[from], &made[0]));
        assert_eq!(text, format!("Reserve a book already includes {}{through}. {ITSELF}", names[from]));
        assert_eq!(at_fault(&mut s, ADD, include(&made[from], &made[0])), "included");
        match want {
            Some(_) => assert_eq!(reason, want),
            None => {
                let through = [names[1], names[2], names[5]].map(named).into();
                let rule = InclusionRule::Circle { included: named(names[0]), through, omitted: 2, including: named(names[6]) };
                assert_eq!(reason, Some(Reason::Inclusion(Box::new(rule))));
            }
        }
    }
    run(&mut s, ADD, include(&made[0], &made[4]));
    assert_eq!(
        said(&mut s, ADD, include(&made[6], &made[0])).0,
        circle(&[names[0], names[4], names[5], names[6]]),
        "the shorter of the two ways, though it was made later"
    );
}

#[test]
fn an_unnamed_goal_on_the_way_reads_as_a_use_case() {
    let (mut st, root) = rooted();
    let [reserve, check] = ["Reserve a book", "Check availability"].map(|name| put(&mut st, root, HELD, u::USE_CASE, name));
    let [first, second] = [(); 2].map(|()| put(&mut st, root, HELD, u::USE_CASE, ""));
    for (including, included) in [(reserve, first), (first, second), (second, check)] {
        link(&mut st, including, included);
    }
    let [reserve, check, first] = [reserve, check, first].map(|o| id(&st, o));
    let mut s = over(reopened(&st));
    let (reason, text) = said(&mut s, ADD, include(&check, &reserve));
    let through = [UNNAMED, UNNAMED].into();
    let rule = InclusionRule::Circle { included: named("Reserve a book"), through, omitted: 0, including: named("Check availability") };
    assert_eq!(reason, Some(Reason::Inclusion(Box::new(rule))));
    assert_eq!(text, format!("Reserve a book already includes Check availability through a use case and a use case. {ITSELF}"));
    let (reason, _) = said(&mut s, ADD, include(&reserve, &first));
    let rule = InclusionRule::Again { including: named("Reserve a book"), included: UNNAMED };
    assert_eq!(reason, Some(Reason::Inclusion(Box::new(rule))));
}

#[test]
fn other_relationships_between_use_cases_make_no_circle() {
    let (mut st, root) = rooted();
    let [reserve, check] = ["Reserve a book", "Check availability"].map(|name| put(&mut st, root, HELD, u::USE_CASE, name));
    let extend = put(&mut st, reserve, u::use_case::EXTEND, u::EXTEND, "");
    st.set(extend, u::extend::EXTENDED_CASE, Value::Ref(check)).unwrap();
    let specializes = put(&mut st, reserve, u::classifier::GENERALIZATION, u::GENERALIZATION, "");
    st.set(specializes, u::generalization::GENERAL, Value::Ref(check)).unwrap();
    let uses = put(&mut st, root, HELD, u::ASSOCIATION, "");
    for of in [reserve, check] {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(of)).unwrap();
        st.push(uses, u::association::OWNED_END, Value::Ref(end)).unwrap();
    }
    let depends = put(&mut st, root, HELD, u::DEPENDENCY, "");
    st.push(depends, u::dependency::CLIENT, Value::Ref(reserve)).unwrap();
    st.push(depends, u::dependency::SUPPLIER, Value::Ref(check)).unwrap();
    for (including, included) in [(reserve, check), (check, reserve)] {
        let mut s = over(reopened(&st));
        let p = include(&id(&st, including), &id(&st, included));
        one_step(&mut s, ADD, p);
    }
}

fn draw(st: &mut Store, d: &str, line: &str, bends: &[(f64, f64)]) -> Obj {
    let (d, line) = (obj(st, d), obj(st, line));
    let (from, to) = u::figures::ends(st, line).unwrap();
    let nodes = [from, to].map(|element| u::nary::node_in(st, d, element).unwrap());
    let e = st.create(EDGE).unwrap();
    st.set(e, edge::ELEMENT, Value::Ref(line)).unwrap();
    st.set(e, edge::SOURCE, Value::Ref(nodes[0])).unwrap();
    st.set(e, edge::TARGET, Value::Ref(nodes[1])).unwrap();
    for (x, y) in bends {
        let w = st.create(POINT).unwrap();
        st.set(w, point::X, Value::Real(*x)).unwrap();
        st.set(w, point::Y, Value::Real(*y)).unwrap();
        st.push(e, edge::WAYPOINT, Value::Ref(w)).unwrap();
    }
    st.push(d, diagram::EDGE, Value::Ref(e)).unwrap();
    e
}

fn drawn(st: &Store, d: &str) -> Vec<(String, String, usize)> {
    let shown = |n: &Value| archforge_core::name_of(st, st.get(n.as_ref().unwrap(), node::ELEMENT).unwrap().as_ref().unwrap());
    let end = |e: Obj, p| shown(&st.get(e, p).unwrap());
    let edges = st.list(obj(st, d), diagram::EDGE).unwrap().to_vec();
    let edges = edges.iter().filter_map(Value::as_ref);
    edges.map(|e| (end(e, edge::SOURCE), end(e, edge::TARGET), st.list(e, edge::WAYPOINT).unwrap().len())).collect()
}

struct Drawn {
    s: S,
    line: String,
    goals: [String; 5],
    diagrams: [String; 2],
}

fn on_diagrams() -> Drawn {
    let (mut s, goals) = goals(["Reserve a book", "Check availability", "Lend a book", "Find a copy", "Scan the book"]);
    let line = run(&mut s, ADD, include(&goals[0], &goals[1]));
    run(&mut s, "element.describe", json!({ "element": line, "text": "Before a copy is kept." }));
    let root = id(s.doc(), commands::root_package(s.doc()).unwrap());
    let diagrams = ["All", "Few"].map(|name| run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": root, "name": name })));
    for (d, shown) in [(&diagrams[0], &goals[..4]), (&diagrams[1], &goals[..2])] {
        for element in shown {
            run(&mut s, "diagram.place", json!({ "diagram": d, "element": element }));
        }
    }
    let mut st = reopened(s.doc());
    draw(&mut st, &diagrams[0], &line, &[(10.0, 20.0), (30.0, 40.0)]);
    draw(&mut st, &diagrams[1], &line, &[(50.0, 60.0)]);
    Drawn { s: over(st), line, goals, diagrams }
}

fn way(from: &str, to: &str, bends: usize) -> (String, String, usize) {
    (from.into(), to.into(), bends)
}

#[test]
fn either_end_and_both_move_and_the_include_keeps_the_rest() {
    let Drawn { mut s, line, goals: [reserve, check, lend, find, scan], diagrams: [all, few] } = on_diagrams();
    let moves = [
        (moved(&line, "source", &lend), [&lend, &check], ["Lend a book", "Check availability"]),
        (moved(&line, "target", &find), [&reserve, &find], ["Reserve a book", "Find a copy"]),
        (both(&line, "source", &lend, &find), [&lend, &find], ["Lend a book", "Find a copy"]),
        (both(&line, "target", &find, &lend), [&lend, &find], ["Lend a book", "Find a copy"]),
        (both(&line, "source", &check, &reserve), [&check, &reserve], ["Check availability", "Reserve a book"]),
    ];
    for (asked, [including, included], [from, to]) in moves {
        let was = drawn(s.doc(), &few);
        assert_eq!(one_step(&mut s, MOVE, asked.clone()), line, "{asked}: the same include");
        assert_eq!(s.undo_label(), Some("Reconnect relationship"));
        let st = s.doc();
        let i = obj(st, &line);
        assert_eq!(s.view().selection, [i]);
        assert_eq!(st.container(i).unwrap(), Some((obj(st, including), u::use_case::INCLUDE)), "{asked}: owned by its including end");
        assert_eq!(drawn(st, &all), [way(from, to, 0)], "{asked}: its line follows");
        let shown = [including, included].iter().all(|o| [&reserve, &check].contains(o));
        assert_eq!(drawn(st, &few), if shown { vec![way(from, to, 0)] } else { Vec::new() }, "{asked}: and leaves a diagram without the new end");
        assert_eq!(joins(&mut s, including), [[line.clone(), including.to_string(), included.to_string()]]);
        let r = relationships(&mut s, included).into_iter().find(|r| r["id"] == json!(line)).unwrap();
        assert_eq!(r["description"], json!("Before a copy is kept."));
        s.undo().unwrap();
        assert_eq!(drawn(s.doc(), &few), was);
    }
    let bent = [way("Reserve a book", "Check availability", 2)];
    let (before, label) = (saved(s.doc()), s.undo_label().map(str::to_string));
    let same = [
        moved(&line, "source", &reserve),
        moved(&line, "target", &check),
        both(&line, "source", &reserve, &check),
        both(&line, "target", &check, &reserve),
    ];
    for asked in same {
        run(&mut s, MOVE, asked.clone());
        assert!(saved(s.doc()) == before, "{asked}: nothing changes");
        assert_eq!(s.undo_label().map(str::to_string), label, "{asked}: and there is nothing to undo");
        assert_eq!(drawn(s.doc(), &all), bent, "{asked}");
    }
    let onward = run(&mut s, ADD, include(&check, &scan));
    one_step(&mut s, MOVE, both(&line, "source", &scan, &reserve));
    assert_eq!(joins(&mut s, &scan).len(), 2, "{onward} and the moved one join it");
}

#[test]
fn a_move_is_judged_without_the_include_that_moves() {
    let (mut s, [a, b, c]) = chain(["A", "B", "C"]);
    let [first, second] = [[&a, &b], [&b, &c]].map(|[from, to]| joins(&mut s, from).into_iter().find(|i| i[2] == *to).unwrap()[0].clone());
    one_step(&mut s, MOVE, both(&first, "source", &b, &a));
    assert_eq!(joins(&mut s, &a), [[first.clone(), b.clone(), a.clone()]], "turned round: a circle only if the old link counted");
    s.undo().unwrap();
    assert_eq!(said(&mut s, MOVE, moved(&second, "target", &a)).0, circle(&["A", "B"]), "the other link still counts");
    one_step(&mut s, MOVE, moved(&first, "target", &c));
    s.undo().unwrap();
    one_step(&mut s, MOVE, both(&first, "source", &c, &a));
    assert_eq!(said(&mut s, MOVE, moved(&first, "target", &b)).0, circle(&["B", "C"]));
}

#[test]
fn a_refused_move_leaves_everything_where_it_was() {
    let Drawn { mut s, line, goals: [reserve, check, lend, find, scan], diagrams: [all, few] } = on_diagrams();
    for (including, included) in [(&check, &find), (&find, &lend), (&lend, &scan), (&reserve, &scan)] {
        run(&mut s, ADD, include(including, included));
    }
    let root = id(s.doc(), commands::root_package(s.doc()).unwrap());
    let actor = run(&mut s, "uml.actor.add", json!({ "package": root, "name": "Member" }));
    let gone = goal(&mut s, &root, "Gone");
    let stale = at(&s);
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let wrong = |end| Some(Reason::WrongEnd { relationship: "include", end, kind: "actor" });
    let gone_reason = Some(Reason::NoElement { id: gone.clone() });
    let no = [
        (moved(&line, "source", &check), itself(), "class"),
        (moved(&line, "target", &reserve), itself(), "class"),
        (moved(&line, "target", &scan), again("Reserve a book", "Scan the book"), "class"),
        (moved(&line, "source", &find), circle(&["Check availability", "Find a copy"]), "class"),
        (moved(&line, "source", &scan), circle(&["Check availability", "Find a copy", "Lend a book", "Scan the book"]), "class"),
        (both(&line, "source", &lend, &find), circle(&["Find a copy", "Lend a book"]), "class"),
        (both(&line, "target", &find, &lend), circle(&["Find a copy", "Lend a book"]), "class"),
        (both(&line, "source", &lend, &lend), itself(), "class"),
        (both(&line, "source", &lend, &scan), again("Lend a book", "Scan the book"), "class"),
        (both(&line, "source", &reserve, &scan), again("Reserve a book", "Scan the book"), "other"),
        (both(&line, "target", &check, &find), circle(&["Check availability", "Find a copy"]), "other"),
        (moved(&line, "source", &actor), wrong(End::Source), "class"),
        (moved(&line, "target", &actor), wrong(End::Target), "class"),
        (both(&line, "source", &lend, &actor), wrong(End::Target), "other"),
        (both(&line, "target", &find, &actor), wrong(End::Source), "other"),
        (moved(&line, "source", &gone), gone_reason.clone(), "class"),
        (both(&line, "source", &lend, &gone), gone_reason, "other"),
    ];
    for (asked, why, key) in no {
        assert_eq!(said(&mut s, MOVE, asked.clone()).0, why, "{asked}");
        assert_eq!(at_fault(&mut s, MOVE, asked.clone()), key, "{asked}");
        assert_eq!(drawn(s.doc(), &all), [way("Reserve a book", "Check availability", 2)], "{asked}: the route stays");
        assert_eq!(drawn(s.doc(), &few), [way("Reserve a book", "Check availability", 1)], "{asked}: on the other diagram too");
    }
    let asked = json!({ "relationship": line, "end": "source", "class": lend, "expected_revision": stale });
    assert!(matches!(said(&mut s, MOVE, asked).0, Some(Reason::StaleRevision { .. })));
    s.set_read_only(true).unwrap();
    assert!(matches!(s.execute(MOVE, &moved(&line, "target", &find)), Err(EngineError::ReadOnly)));
}

#[test]
fn a_batch_that_closes_a_circle_changes_nothing() {
    let (mut s, [a, b, c]) = goals(["A", "B", "C"]);
    let before = (saved(s.doc()), s.undo_label().map(str::to_string));
    let batch =
        |s: &mut S, steps: &[(&str, Json)]| s.batch("Include", |b| steps.iter().try_for_each(|(cmd, p)| b.execute(cmd, p).map(|_| ()))).map(|_| ());
    let reason = |out: Result<(), EngineError>| match out {
        Err(EngineError::Failed { error, .. }) => error.reason,
        other => panic!("{other:?}"),
    };
    let last = batch(&mut s, &[(ADD, include(&a, &b)), (ADD, include(&b, &c)), (ADD, include(&c, &a))]);
    assert_eq!(reason(last), circle(&["A", "B", "C"]), "with its last command");
    assert!((saved(s.doc()), s.undo_label().map(str::to_string)) == before, "none of the three is left");
    let first = run(&mut s, ADD, include(&a, &b));
    let kept = saved(s.doc());
    let remove = ("element.remove", json!({ "ids": [first] }));
    let between = batch(&mut s, &[(ADD, include(&b, &a)), remove.clone()]);
    assert_eq!(reason(between), circle(&["A", "B"]), "a command that closes one in between is refused where it stands");
    assert!(saved(s.doc()) == kept);
    batch(&mut s, &[remove, (ADD, include(&b, &a))]).unwrap();
    assert_eq!(joins(&mut s, &a).len(), 1, "opened first, the pair turns round in one batch");
    s.undo().unwrap();
    assert!(saved(s.doc()) == kept);
}

fn checked(st: &mut Store, edit: impl FnOnce(&mut Store)) -> Result<(), Option<Reason>> {
    use archforge_engine::Document;
    st.begin();
    edit(st);
    let delta = st.end().unwrap();
    u::revalidation::commit_check(st, &delta).map_err(|e| {
        assert_eq!(e.key, None, "the check is about the whole edit");
        e.reason
    })
}

#[test]
fn the_check_of_a_finished_edit_finds_a_new_circle_however_it_was_written() {
    let world = || {
        let (mut st, root) = rooted();
        let goals = ["A", "B", "C", "D"].map(|name| put(&mut st, root, HELD, u::USE_CASE, name));
        let lines = [link(&mut st, goals[0], goals[1]), link(&mut st, goals[1], goals[2])];
        (st, goals, lines)
    };
    let (mut st, [a, _, c, _], _) = world();
    assert_eq!(checked(&mut st, |st| _ = link(st, c, a)), Err(circle(&["A", "B", "C"])), "by a new include");
    let (mut st, [a, ..], _) = world();
    assert_eq!(checked(&mut st, |st| _ = link(st, a, a)), Err(itself()));
    let (mut st, [a, ..], [_, second]) = world();
    assert_eq!(checked(&mut st, |st| st.set(second, u::include::ADDITION, Value::Ref(a)).unwrap()), Err(circle(&["A", "B"])), "by its addition");
    let (mut st, [_, _, c, _], [first, _]) = world();
    let rehomed = checked(&mut st, |st| {
        let was = inclusions::ends(st, first).0.unwrap();
        st.remove_value(was, u::use_case::INCLUDE, &Value::Ref(first)).unwrap();
        st.push(c, u::use_case::INCLUDE, Value::Ref(first)).unwrap();
    });
    assert_eq!(rehomed, Err(circle(&["B", "C"])), "by another owner");
    let (mut st, [a, _, c, _], [_, second]) = world();
    let opened = checked(&mut st, |st| {
        link(st, c, a);
        st.destroy(second).unwrap();
    });
    assert_eq!(opened, Ok(()), "closed in between and open at the end");

    let (mut st, [a, b, c, d], [first, second]) = world();
    link(&mut st, c, a);
    assert_eq!(checked(&mut st, |st| _ = link(st, d, a)), Ok(()), "an include beside a circle that is there");
    assert_eq!(checked(&mut st, |st| _ = link(st, c, d)), Err(circle(&["D", "A", "B", "C"])), "a second circle");
    let there_and_back = checked(&mut st, |st| {
        st.set(first, u::include::ADDITION, Value::Ref(c)).unwrap();
        st.set(first, u::include::ADDITION, Value::Ref(b)).unwrap();
    });
    assert_eq!(there_and_back, Ok(()), "what was so before the edit stays");
    let renamed = checked(&mut st, |st| {
        st.set(second, u::named_element::NAME, Value::str("takes in")).unwrap();
        st.set(a, u::named_element::NAME, Value::str("Another")).unwrap();
    });
    assert_eq!(renamed, Ok(()));
}

struct Broken {
    s: S,
    goals: [String; 4],
    lines: [String; 5],
}

fn broken() -> Broken {
    let (mut st, root) = rooted();
    let goals = ["Reserve a book", "Check availability", "Find a copy", "Lend a book"].map(|name| put(&mut st, root, HELD, u::USE_CASE, name));
    let [reserve, check, find, lend] = goals;
    let pairs = [(reserve, check), (check, reserve), (find, find), (find, lend), (find, lend)];
    let lines = pairs.map(|(including, included)| link(&mut st, including, included));
    let of = |o: Obj| id(&st, o);
    Broken { goals: goals.map(of), lines: lines.map(of), s: over(reopened(&st)) }
}

#[test]
fn a_file_with_a_circle_and_a_pair_twice_keeps_them_and_takes_edits_beside_them() {
    let Broken { mut s, goals: [reserve, check, find, lend], lines: [there, back, own, one, two] } = broken();
    let pairs = |s: &mut S, of: &str| joins(s, of).into_iter().map(|[i, ..]| i).collect::<BTreeSet<String>>();
    assert_eq!(pairs(&mut s, &reserve), [&there, &back].map(Clone::clone).into());
    assert_eq!(pairs(&mut s, &find), [&own, &one, &two].map(Clone::clone).into());
    assert!(read(&mut s, "uml.use-case.list", json!({}))["use_cases"].as_array().unwrap().len() == 4);
    let kept = saved(s.doc());
    assert!(saved(&reopened(s.doc())) == kept, "saved and opened as it was");
    one_step(&mut s, "uml.use-case.rename", json!({ "use_case": reserve, "name": "Reserve a copy" }));
    one_step(&mut s, "element.describe", json!({ "element": there, "text": "As the file has it." }));
    one_step(&mut s, ADD, include(&lend, &reserve));
    one_step(&mut s, ADD, include(&lend, &check));
    assert_eq!(said(&mut s, ADD, include(&reserve, &check)).0, again("Reserve a copy", "Check availability"));
    assert_eq!(said(&mut s, ADD, include(&reserve, &lend)).0, circle(&["Lend a book", "Reserve a copy"]), "a walk through a circle ends");
    assert_eq!(said(&mut s, MOVE, moved(&there, "target", &lend)).0, circle(&["Lend a book", "Reserve a copy"]));
    for line in [&there, &back, &own, &one, &two] {
        let ends = inclusions::ends(s.doc(), obj(s.doc(), line));
        let onto = id(s.doc(), ends.1.unwrap());
        run(&mut s, MOVE, moved(line, "target", &onto));
    }
}

#[test]
fn a_broken_file_is_repaired_by_removing_or_moving_an_include() {
    let Broken { mut s, goals: [reserve, check, find, lend], lines: [there, back, own, one, two] } = broken();
    let before = saved(s.doc());
    one_step(&mut s, MOVE, moved(&back, "target", &lend));
    assert_eq!(joins(&mut s, &reserve).len(), 1);
    one_step(&mut s, MOVE, moved(&own, "source", &reserve));
    one_step(&mut s, MOVE, moved(&two, "target", &check));
    assert_eq!(said(&mut s, MOVE, moved(&one, "target", &check)).0, again("Find a copy", "Check availability"));
    while s.undo_label().is_some() {
        s.undo().unwrap();
    }
    assert!(saved(s.doc()) == before);
    for line in [&there, &own, &one] {
        one_step(&mut s, "element.remove", json!({ "ids": [line] }));
    }
    assert_eq!([&reserve, &check, &find, &lend].map(|goal| joins(&mut s, goal).len()), [1, 1, 1, 1]);
    assert_eq!(said(&mut s, ADD, include(&reserve, &check)).0, circle(&["Check availability", "Reserve a book"]), "and then counts as any other");
}

#[test]
fn an_include_goes_with_either_end_and_with_what_owns_one() {
    let (st, root) = rooted();
    let root = id(&st, root);
    let mut s = over(st);
    let book = run(&mut s, "uml.class.add", json!({ "package": root, "name": "Book" }));
    let lend = goal(&mut s, &book, "Lend a book");
    let scan = goal(&mut s, &lend, "Scan the book");
    let [reserve, check] = ["Reserve a book", "Check availability"].map(|name| goal(&mut s, &root, name));
    let lines = [(&reserve, &scan), (&scan, &check), (&lend, &check)].map(|(from, to)| run(&mut s, ADD, include(from, to)));
    let alive = |s: &S| lines.each_ref().map(|line| s.doc().by_uuid(Uuid::parse(line).unwrap()).is_some_and(|o| s.doc().is_alive(o)));
    let cases = [
        (&reserve, [false, true, true]),
        (&check, [true, false, false]),
        (&scan, [false, false, true]),
        (&lend, [false; 3]),
        (&book, [false; 3]),
        (&lines[0], [false, true, true]),
    ];
    for (gone, left) in cases {
        let before = saved(s.doc());
        run(&mut s, "element.remove", json!({ "ids": [gone] }));
        assert_eq!(alive(&s), left);
        let others = [&reserve, &check].into_iter().filter(|o| *o != gone);
        assert!(others.into_iter().all(|o| s.doc().is_alive(obj(s.doc(), o))), "the other end stays");
        s.undo().unwrap();
        assert!(saved(s.doc()) == before, "and it comes back with its include");
    }
}

#[test]
fn an_include_stays_while_its_goals_get_other_names_owners_and_subjects() {
    let (mut s, [reserve, check]) = chain(["Reserve a book", "Check availability"]);
    let joined = joins(&mut s, &reserve);
    let root = id(s.doc(), commands::root_package(s.doc()).unwrap());
    let desks = run(&mut s, "uml.package.add", json!({ "name": "Desks" }));
    let kiosk = run(&mut s, "uml.component.add", json!({ "package": desks, "name": "Kiosk" }));
    for goal in [&reserve, &check] {
        one_step(&mut s, "uml.use-case.move", json!({ "use_case": goal, "owner": kiosk }));
        one_step(&mut s, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": kiosk }));
    }
    one_step(&mut s, "uml.use-case.rename", json!({ "use_case": check, "name": "Look for a copy" }));
    one_step(&mut s, "uml.component.move", json!({ "component": kiosk, "package": root }));
    one_step(&mut s, "uml.use-case.move", json!({ "use_case": check, "owner": reserve }));
    for of in [&reserve, &check] {
        assert_eq!(joins(&mut s, of), joined, "the same include between the same two");
    }
    assert_eq!(said(&mut s, ADD, include(&check, &reserve)).0, circle(&["Reserve a book", "Look for a copy"]));
}

#[test]
fn an_include_is_described_like_another_relationship() {
    let (mut s, [reserve, check]) = chain(["Reserve a book", "Check availability"]);
    let line = joins(&mut s, &reserve)[0][0].clone();
    one_step(&mut s, "element.describe", json!({ "element": line, "text": "Before a copy is kept." }));
    for of in [&reserve, &check] {
        let all = relationships(&mut s, of);
        let want = json!({
            "id": line, "kind": "include", "name": "", "including": reserve, "included": check,
            "description": "Before a copy is kept.", "findings": [],
        });
        assert_eq!(all, [want], "the same at either goal, and no from or to beside it");
    }
    one_step(&mut s, "element.describe", json!({ "element": line, "text": "" }));
}

#[test]
fn no_diagram_draws_an_include_yet_and_says_so() {
    let (mut s, [reserve, check]) = chain(["Reserve a book", "Check availability"]);
    let line = joins(&mut s, &reserve)[0][0].clone();
    let root = id(s.doc(), commands::root_package(s.doc()).unwrap());
    let d = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": root, "name": "Library" }));
    let nodes = [&reserve, &check].map(|goal| run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal })));
    assert!(drawn(s.doc(), &d).is_empty(), "placing both goals draws nothing");
    let asked = json!({ "diagram": d, "source": nodes[0], "target": nodes[1], "element": line });
    let (reason, text) = said(&mut s, "diagram.connect", asked);
    assert_eq!(reason, Some(Reason::NotShown { name: line.clone() }));
    assert!(text.ends_with("does not connect an include"), "{text}");
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    assert!(drawn(s.doc(), &d).is_empty());
    let package = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let structure = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": package, "name": "Shop" }));
    run(&mut s, "diagram.connect-all", json!({ "diagram": structure }));
    assert!(drawn(s.doc(), &structure).is_empty());
}

fn kind(problem: Option<Problem>) -> &'static str {
    match problem {
        None => "free",
        Some(Problem::Itself) => "itself",
        Some(Problem::Again(_)) => "again",
        Some(Problem::Circle(_)) => "circle",
    }
}

#[test]
fn a_choice_at_either_end_says_what_each_pair_alone_is_told() {
    let (mut st, root) = rooted();
    let goals: Vec<Obj> = (0..14).map(|n| put(&mut st, root, HELD, u::USE_CASE, &format!("Goal {n}"))).collect();
    let (mut seed, mut lines) = (7_u64, Vec::new());
    for _ in 0..24 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let pick = |by: u32| goals[usize::try_from((seed >> by) % 14).unwrap()];
        lines.push(link(&mut st, pick(33), pick(47)));
    }
    let mut seen = BTreeSet::new();
    for except in [None, Some(lines[3]), Some(lines[11])] {
        for kept in &goals {
            let from = Choice::of(&st, Kept::Including(*kept), except);
            let onto = Choice::of(&st, Kept::Included(*kept), except);
            for goal in &goals {
                let made = inclusions::problem(&st, *kept, *goal, except);
                assert_eq!(from.problem(*goal), made, "the one kept includes the one offered");
                assert_eq!(onto.problem(*goal), inclusions::problem(&st, *goal, *kept, except), "the one offered includes the one kept");
                if let Some(Problem::Circle(way)) = &made {
                    assert!(way.through.len() <= 4, "a sentence names four at most");
                }
                seen.insert(kind(made));
            }
        }
    }
    assert_eq!(seen, ["again", "circle", "free", "itself"].into(), "the model has every case");
}

#[test]
fn a_thousand_goals_in_a_row_are_judged_at_once() {
    let (mut st, root) = rooted();
    let goals: Vec<Obj> = (0..1000).map(|n| put(&mut st, root, HELD, u::USE_CASE, &format!("Goal {n}"))).collect();
    for two in goals.windows(2) {
        link(&mut st, two[0], two[1]);
    }
    let apart: Vec<Obj> = (0..1000).map(|n| put(&mut st, root, HELD, u::USE_CASE, &format!("Free {n}"))).collect();
    let (first, last) = (goals[0], goals[999]);
    let quick = |what: &str, work: &dyn Fn()| {
        let best = (0..5).map(|_| std::time::Instant::now()).map(|from| (work(), from.elapsed()).1).min().unwrap();
        println!("{what}: {best:?}");
        assert!(best < std::time::Duration::from_millis(16), "{what} takes {best:?}");
    };
    quick("the longest way back", &|| {
        let Some(Problem::Circle(way)) = inclusions::problem(&st, last, first, None) else { panic!("a circle") };
        assert_eq!(way, Way { through: vec![goals[1], goals[2], goals[998]], omitted: 995 });
        assert!(matches!(Problem::Circle(way).reason(&st, last, first), Reason::Inclusion(_)));
    });
    for (what, kept) in [("the included end", Kept::Including(last)), ("the including end", Kept::Included(first))] {
        quick(&format!("two thousand goals offered for {what}"), &|| {
            let choice = Choice::of(&st, kept, None);
            let (no, yes) = (goals.iter().filter_map(|g| choice.problem(*g)).count(), apart.iter().filter_map(|g| choice.problem(*g)).count());
            assert_eq!((no, yes), (1000, 0));
        });
    }
}
