#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::{BTreeMap, HashSet};

use archforge_diagram::{EDGE, ProjectView, diagram, edge, node};
use archforge_engine::{CommonSubject, EngineError, Options, ParticipationRule, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml::participations;
use archforge_uml::{self as u, ALONE, USE_CASE_DIAGRAM, commands, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

const HELD: PropId = u::package::PACKAGED_ELEMENT;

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

fn join(st: &mut Store, package: Obj, name: &str, types: &[Obj]) -> Obj {
    let a = put(st, package, HELD, u::ASSOCIATION, name);
    for ty in types {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(*ty)).unwrap();
        st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        if !st.list(a, u::association::OWNED_END).unwrap().contains(&Value::Ref(end)) {
            st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
        }
    }
    a
}

fn offer(st: &mut Store, subject: Obj, goal: Obj) {
    st.push(goal, u::use_case::SUBJECT, Value::Ref(subject)).unwrap();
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

fn pair(from: &str, to: &str) -> Json {
    json!({ "from": from, "to": to })
}

fn moved(line: &str, end: &str, onto: &str) -> Json {
    json!({ "relationship": line, "end": end, "class": onto })
}

fn relationships(s: &mut S, of: &str) -> Vec<Json> {
    read(s, "uml.relationship.list", json!({ "class": of }))["relationships"].as_array().unwrap().clone()
}

fn ends(s: &mut S, of: &str, line: &str) -> (Json, Json) {
    let all = relationships(s, of);
    let r = all.iter().find(|r| r["id"] == json!(line)).unwrap_or_else(|| panic!("{line} is listed for {of}: {all:?}"));
    (r["from"].clone(), r["to"].clone())
}

fn rule(rule: ParticipationRule) -> Option<Reason> {
    Some(Reason::Participation(rule))
}

fn in_common(goal: &str, other: &str, subject: &str) -> Option<Reason> {
    let other = (goal != other).then(|| other.into());
    Some(Reason::CommonSubject(Box::new(CommonSubject { goal: goal.into(), other, subject: subject.into() })))
}

const AGAIN: Option<Reason> = Some(Reason::Again { relationship: "association" });

struct Library {
    services: String,
    people: String,
    member: String,
    librarian: String,
    reserve: String,
    lend: String,
    scan: String,
    book: String,
}

fn library() -> (S, Library) {
    let (st, _) = rooted();
    let mut s = over(st);
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let people = run(&mut s, "uml.package.add", json!({ "name": "People" }));
    let desks = run(&mut s, "uml.package.add", json!({ "name": "Desks", "parent": services }));
    let [member, librarian] = ["Member", "Librarian"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": people, "name": name })));
    let book = run(&mut s, "uml.class.add", json!({ "package": desks, "name": "Book" }));
    let reserve = run(&mut s, "uml.use-case.add", json!({ "owner": services, "name": "Reserve a book" }));
    let lend = run(&mut s, "uml.use-case.add", json!({ "owner": book, "name": "Lend a book" }));
    let scan = run(&mut s, "uml.use-case.add", json!({ "owner": lend, "name": "Scan the book" }));
    (s, Library { services, people, member, librarian, reserve, lend, scan, book })
}

#[test]
fn an_actor_and_a_use_case_are_associated_the_same_from_either_side() {
    for from_actor in [true, false] {
        let (mut s, l) = library();
        for (goal, home) in [(&l.reserve, "Services"), (&l.lend, "Desks"), (&l.scan, "Desks")] {
            let asked = if from_actor { pair(&l.member, goal) } else { pair(goal, &l.member) };
            let line = one_step(&mut s, "uml.association.add", asked.clone());
            assert_eq!(s.undo_label(), Some("Add association"));
            let st = s.doc();
            let a = obj(st, &line);
            let held = archforge_core::name_of(st, st.container(a).unwrap().unwrap().0);
            assert_eq!(held, if from_actor { "People" } else { home }, "{asked}: in the package of the element it was made from");
            let found = participations::of(st, a).unwrap();
            assert_eq!((found.actor, found.goal), (obj(st, &l.member), obj(st, goal)));
            assert_eq!(u::figures::member_ends(st, a), Some([found.actor_end, found.goal_end]), "{asked}: the actor's end comes first");
            for listed_at in [&l.member, goal] {
                let all = relationships(&mut s, listed_at);
                let r = all.iter().find(|r| r["id"] == json!(line)).unwrap();
                assert_eq!((&r["kind"], &r["from"], &r["to"]), (&json!("association"), &json!(l.member), &json!(goal)), "{asked}");
                for end in r["ends"].as_array().unwrap() {
                    assert_eq!(
                        (&end["navigable"], &end["aggregation"], &end["multiplicity"]),
                        (&json!(false), &json!("none"), &json!("")),
                        "{asked}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_participation_takes_a_name_when_it_is_made_and_later() {
    let (mut s, l) = library();
    let line = run(&mut s, "uml.association.add", json!({ "from": l.reserve, "to": l.member, "name": "reserves" }));
    assert_eq!(s.view().selection, [obj(s.doc(), &line)]);
    assert_eq!(relationships(&mut s, &l.member)[0]["name"], json!("reserves"));
    one_step(&mut s, "uml.relationship.rename", json!({ "relationship": line, "name": "asks for" }));
    one_step(&mut s, "element.describe", json!({ "element": line, "text": "Members only." }));
    let r = relationships(&mut s, &l.reserve).remove(0);
    assert_eq!((&r["name"], &r["description"]), (&json!("asks for"), &json!("Members only.")));
}

#[test]
fn an_actor_takes_part_in_many_goals_and_a_goal_has_many_actors() {
    let (mut s, l) = library();
    let goals: Vec<String> = (0..5).map(|n| run(&mut s, "uml.use-case.add", json!({ "owner": l.services, "name": format!("Goal {n}") }))).collect();
    let actors: Vec<String> = (0..5).map(|n| run(&mut s, "uml.actor.add", json!({ "package": l.people, "name": format!("Role {n}") }))).collect();
    let of_member: Vec<String> = goals.iter().map(|g| run(&mut s, "uml.association.add", pair(&l.member, g))).collect();
    let of_reserve: Vec<String> = actors.iter().map(|a| run(&mut s, "uml.association.add", pair(&l.reserve, a))).collect();
    let listed = |s: &mut S, of: &str| -> Vec<String> { relationships(s, of).iter().map(|r| r["id"].as_str().unwrap().to_string()).collect() };
    assert_eq!((listed(&mut s, &l.member), listed(&mut s, &l.reserve)), (of_member, of_reserve));
    assert_eq!((listed(&mut s, &goals[3]).len(), listed(&mut s, &actors[3]).len(), listed(&mut s, &l.librarian).len()), (1, 1, 0));
}

#[test]
fn a_pair_is_associated_once() {
    let (mut s, l) = library();
    let line = run(&mut s, "uml.association.add", pair(&l.member, &l.reserve));
    for asked in [pair(&l.member, &l.reserve), pair(&l.reserve, &l.member)] {
        let (reason, said) = refused(&mut s, "uml.association.add", asked);
        assert_eq!(reason, AGAIN);
        assert!(said.contains(&line) && said.contains("Member") && said.contains("Reserve a book"), "{said}");
    }
    let other = run(&mut s, "uml.association.add", pair(&l.librarian, &l.reserve));
    let third = run(&mut s, "uml.association.add", pair(&l.member, &l.lend));
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", moved(&other, "source", &l.member)).0, AGAIN);
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", moved(&third, "target", &l.reserve)).0, AGAIN);
    run(&mut s, "uml.relationship.reconnect", moved(&line, "source", &l.member));
    run(&mut s, "element.remove", json!({ "ids": [line] }));
    run(&mut s, "uml.relationship.reconnect", moved(&other, "source", &l.member));
}

#[test]
fn a_file_with_one_pair_twice_keeps_both() {
    let (mut st, root) = rooted();
    let member = put(&mut st, root, HELD, u::ACTOR, "Member");
    let librarian = put(&mut st, root, HELD, u::ACTOR, "Librarian");
    let reserve = put(&mut st, root, HELD, u::USE_CASE, "Reserve a book");
    let first = join(&mut st, root, "one", &[member, reserve]);
    let second = join(&mut st, root, "two", &[reserve, member]);
    let ids = [member, librarian, first, second].map(|o| id(&st, o));
    let mut s = over(reopened(&st));
    let [member, librarian, first, second] = ids;
    assert_eq!(relationships(&mut s, &member).len(), 2);
    for line in [&first, &second] {
        one_step(&mut s, "uml.relationship.rename", json!({ "relationship": line, "name": "renamed" }));
        one_step(&mut s, "uml.association.set-end", json!({ "association": line, "end": 0, "multiplicity": "1..*" }));
    }
    one_step(&mut s, "uml.relationship.reconnect", moved(&second, "target", &librarian));
    assert_eq!((relationships(&mut s, &member).len(), relationships(&mut s, &librarian).len()), (1, 1));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Made,
    Uml,
    Scope,
    Twice,
    NoClassifier,
    DataType,
}

#[test]
fn every_pair_is_associated_or_refused_with_its_own_sort_of_reason() {
    let (mut st, root) = rooted();
    let kinds: [(&str, ClassId); 10] = [
        ("actor", u::ACTOR),
        ("goal", u::USE_CASE),
        ("class", u::CLASS),
        ("component", u::COMPONENT),
        ("interface", u::INTERFACE),
        ("enumeration", u::ENUMERATION),
        ("data type", u::DATA_TYPE),
        ("primitive type", u::PRIMITIVE_TYPE),
        ("package", u::PACKAGE),
        ("profile", u::PROFILE),
    ];
    let two = |st: &mut Store, name: &str, class: ClassId| ["One", "Two"].map(|n| put(st, root, HELD, class, &format!("{n} {name}")));
    let mut made: Vec<(&str, [String; 2])> = Vec::new();
    for (name, class) in kinds {
        let both = two(&mut st, name, class);
        made.push((name, both.map(|o| id(&st, o))));
    }
    let root = id(&st, root);
    let mut s = over(st);
    let class = made.iter().find(|(kind, _)| *kind == "class").unwrap().1.clone();
    let booked = ["One booking", "Two booking"]
        .map(|name| run(&mut s, "uml.association-class.add", json!({ "name": name, "from": class[0], "to": class[1] })));
    made.push(("association class", booked));
    made.push(("object", ["ada", "bo"].map(|name| run(&mut s, "uml.object.add", json!({ "package": root, "name": name })))));
    let access = made.iter().find(|(kind, _)| *kind == "profile").unwrap().1[0].clone();
    made.push((
        "stereotype",
        ["Entity", "Role"].map(|name| run(&mut s, "uml.stereotype.add", json!({ "profile": access, "name": name, "extends": ["Class"] }))),
    ));
    let expected = |a: &str, b: &str| {
        let is = |kinds: &[&str]| kinds.contains(&a) || kinds.contains(&b);
        let both = |kinds: &[&str]| kinds.contains(&a) && kinds.contains(&b);
        match () {
            () if is(&["package", "profile", "object", "stereotype"]) => Sort::NoClassifier,
            () if both(&["actor", "goal"]) && a != b => Sort::Made,
            () if is(&["actor"]) && !is(&["class", "component", "association class"]) => Sort::Uml,
            () if is(&["actor", "goal"]) => Sort::Scope,
            () if a == "component" => Sort::NoClassifier,
            () if ["enumeration", "data type", "primitive type"].contains(&a) => Sort::DataType,
            () if b == "component" => Sort::NoClassifier,
            () if ["enumeration", "data type", "primitive type"].contains(&b) => Sort::DataType,
            () => Sort::Made,
        }
    };
    for (from, [a, _]) in &made {
        for (to, [_, b]) in &made {
            let asked = pair(a, b);
            let want = expected(from, to);
            if want == Sort::Made {
                one_step(&mut s, "uml.association.add", asked);
                s.undo().unwrap();
                continue;
            }
            let (reason, said) = refused(&mut s, "uml.association.add", asked);
            let sort = match reason {
                Some(Reason::Participation(ParticipationRule::ActorPartner)) => Sort::Uml,
                Some(Reason::Participation(ParticipationRule::OnlyActorWithGoal)) => Sort::Scope,
                Some(Reason::Again { .. }) => Sort::Twice,
                Some(Reason::WrongEnd { relationship: "association", .. }) => Sort::DataType,
                _ => Sort::NoClassifier,
            };
            assert_eq!(sort, want, "{from} with {to}: {said}");
            let words = match sort {
                Sort::Uml => "UML associates an actor only with a use case, a component or a class",
                Sort::Scope => "UML allows their association, but Archforge",
                Sort::DataType => "joins no association",
                _ => "not a class, an interface, an enumeration, a data type, a primitive type or an association class",
            };
            assert!(said.contains(words), "{from} with {to}: {said}");
        }
    }
}

#[test]
fn a_use_case_is_not_associated_with_itself() {
    let (mut s, l) = library();
    assert_eq!(refused(&mut s, "uml.association.add", pair(&l.reserve, &l.reserve)).0, rule(ParticipationRule::OnlyActorWithGoal));
    assert_eq!(refused(&mut s, "uml.association.add", pair(&l.member, &l.member)).0, rule(ParticipationRule::ActorPartner));
    run(&mut s, "uml.use-case.subject.add", json!({ "use_case": l.reserve, "subject": l.book }));
    let (reason, said) = refused(&mut s, "uml.association.add", pair(&l.reserve, &l.reserve));
    assert_eq!(reason, in_common("Reserve a book", "Reserve a book", "Book"));
    assert!(said.contains("with itself"), "{said}");
}

#[test]
fn a_participation_has_no_direction_and_no_aggregation() {
    let (mut s, l) = library();
    for kind in ["directed", "aggregation", "composition"] {
        for (from, to) in [(&l.member, &l.reserve), (&l.reserve, &l.member)] {
            let (reason, said) = refused(&mut s, "uml.association.add", json!({ "from": from, "to": to, "kind": kind }));
            assert_eq!(reason, rule(ParticipationRule::Plain), "{kind}");
            assert!(said.contains("no direction and no aggregation"), "{said}");
        }
    }
    let line = run(&mut s, "uml.association.add", json!({ "from": l.member, "to": l.reserve, "kind": "association" }));
    for end in [0, 1] {
        for (key, value) in [("navigable", json!(true)), ("aggregation", json!("shared")), ("aggregation", json!("composite"))] {
            let (reason, _) = refused(&mut s, "uml.association.set-end", json!({ "association": line, "end": end, key: value }));
            assert_eq!(reason, rule(ParticipationRule::Plain), "{key}");
        }
        let plain = json!({ "association": line, "end": end, "role": format!("role{end}"), "multiplicity": "0..3", "navigable": false, "aggregation": "none" });
        one_step(&mut s, "uml.association.set-end", plain);
    }
    let r = relationships(&mut s, &l.member).remove(0);
    for (end, role) in r["ends"].as_array().unwrap().iter().zip(["role0", "role1"]) {
        assert_eq!((&end["role"], &end["multiplicity"], &end["navigable"]), (&json!(role), &json!("0..3"), &json!(false)));
    }
}

#[test]
fn a_direction_that_a_file_gives_a_participation_stays_and_can_be_taken_away() {
    let (mut st, root) = rooted();
    let member = put(&mut st, root, HELD, u::ACTOR, "Member");
    let reserve = put(&mut st, root, HELD, u::USE_CASE, "Reserve a book");
    let line = join(&mut st, root, "", &[member, reserve]);
    let end = u::figures::member_ends(&st, line).unwrap()[1];
    st.push(line, u::association::NAVIGABLE_OWNED_END, Value::Ref(end)).unwrap();
    let line = id(&st, line);
    let mut s = over(reopened(&st));
    let navigable =
        |s: &S| u::figures::member_ends(s.doc(), obj(s.doc(), &line)).unwrap().map(|e| u::figures::navigable(s.doc(), obj(s.doc(), &line), e));
    one_step(&mut s, "uml.association.set-end", json!({ "association": line, "end": 1, "role": "goal", "navigable": true }));
    assert_eq!(navigable(&s), [false, true]);
    one_step(&mut s, "uml.association.set-end", json!({ "association": line, "end": 1, "navigable": false }));
    assert_eq!(navigable(&s), [false, false]);
}

#[test]
fn an_association_class_and_an_n_ary_association_take_neither_an_actor_nor_a_use_case() {
    let (mut s, l) = library();
    let [loan, copy] = ["Loan", "Copy"].map(|name| run(&mut s, "uml.class.add", json!({ "package": l.services, "name": name })));
    let nary = run(&mut s, "uml.association.add-nary", json!({ "classes": [l.book, loan, copy] }));
    let booking = run(&mut s, "uml.association-class.add", json!({ "name": "Booking", "from": l.book, "to": loan }));
    for (taker, kind) in [(&l.member, "actor"), (&l.reserve, "use case")] {
        let two_ends = [
            ("uml.association.add-nary", json!({ "classes": [l.book, loan, taker] })),
            ("uml.association.add-nary", json!({ "classes": [taker, loan, copy] })),
            ("uml.association.add-nary", json!({ "classes": [l.member, l.reserve, l.lend] })),
            ("uml.association.add-end", json!({ "association": nary, "class": taker })),
            ("uml.association.reconnect-end", json!({ "association": nary, "end": 1, "class": taker })),
        ];
        for (cmd, p) in two_ends {
            let (reason, said) = refused(&mut s, cmd, p);
            assert_eq!(reason, rule(ParticipationRule::TwoEnds), "{cmd}");
            assert!(said.contains("exactly two ends"), "{cmd}: {said}");
        }
        let classes_only = [
            ("uml.association-class.add", json!({ "from": taker, "to": loan })),
            ("uml.association-class.add", json!({ "from": loan, "to": taker })),
            ("uml.association-class.add", json!({ "from": l.member, "to": taker })),
            ("uml.relationship.reconnect", moved(&booking, "source", taker)),
            ("uml.relationship.reconnect", moved(&booking, "target", taker)),
        ];
        for (cmd, p) in classes_only {
            let (reason, said) = refused(&mut s, cmd, p);
            assert!(matches!(reason, Some(Reason::WrongEnd { relationship: "association class", .. })), "{cmd}: {reason:?}");
            assert!(said.contains("an association class joins only classes"), "{kind} {cmd}: {said}");
        }
    }
    let line = run(&mut s, "uml.association.add", pair(&l.member, &l.reserve));
    let (_, said) = refused(&mut s, "uml.association.add-end", json!({ "association": line, "class": loan }));
    assert!(said.contains("only on an n-ary association"), "{said}");
    let (_, said) = refused(&mut s, "uml.relationship.convert.preview", json!({ "relationship": line, "target_kind": "dependency" }));
    assert!(said.contains("is no dependency, package import or package merge"), "{said}");
}

struct Kept {
    s: S,
    lines: Vec<(&'static str, &'static str, String)>,
    ids: BTreeMap<&'static str, String>,
}

const KEPT: [(&str, &str); 9] = [
    ("actor", "class"),
    ("class", "actor"),
    ("actor", "component"),
    ("component", "actor"),
    ("goal", "class"),
    ("component", "goal"),
    ("goal", "other goal"),
    ("goal", "interface"),
    ("actor", "booking"),
];

fn kept() -> Kept {
    let (mut st, root) = rooted();
    let services = put(&mut st, root, HELD, u::PACKAGE, "Services");
    let kinds = [
        ("actor", u::ACTOR),
        ("other actor", u::ACTOR),
        ("goal", u::USE_CASE),
        ("other goal", u::USE_CASE),
        ("third goal", u::USE_CASE),
        ("class", u::CLASS),
        ("other class", u::CLASS),
        ("component", u::COMPONENT),
        ("other component", u::COMPONENT),
        ("interface", u::INTERFACE),
        ("other interface", u::INTERFACE),
        ("desk", u::CLASS),
        ("kiosk", u::CLASS),
    ];
    let mut all: BTreeMap<&str, Obj> = kinds.into_iter().map(|(name, class)| (name, put(&mut st, services, HELD, class, name))).collect();
    let booking = put(&mut st, services, HELD, u::ASSOCIATION_CLASS, "booking");
    all.insert("booking", booking);
    offer(&mut st, all["desk"], all["goal"]);
    offer(&mut st, all["kiosk"], all["other goal"]);
    let lines: Vec<(&str, &str, Obj)> =
        KEPT.into_iter().map(|(a, b)| (a, b, join(&mut st, services, &format!("{a} {b}"), &[all[a], all[b]]))).collect();
    let lines = lines.into_iter().map(|(a, b, line)| (a, b, id(&st, line))).collect();
    let ids = all.into_iter().map(|(name, o)| (name, id(&st, o))).collect();
    Kept { s: over(reopened(&st)), lines, ids }
}

impl Kept {
    fn types(&self, line: &str) -> [String; 2] {
        let st = self.s.doc();
        u::figures::member_ends(st, obj(st, line)).unwrap().map(|e| archforge_core::name_of(st, u::nary::end_type(st, e).unwrap()))
    }
}

#[test]
fn an_association_that_only_uml_allows_is_read_and_edited() {
    let Kept { mut s, lines, ids } = kept();
    for (a, b, line) in &lines {
        for listed_at in [a, b] {
            let r = relationships(&mut s, &ids[listed_at]).into_iter().find(|r| r["id"] == json!(line)).unwrap();
            assert_eq!((&r["kind"], &r["from"], &r["to"]), (&json!("association"), &json!(ids[a]), &json!(ids[b])), "{a} {b} at {listed_at}");
            assert_eq!(r["name"], json!(format!("{a} {b}")));
        }
        assert_eq!(participations::of(s.doc(), obj(s.doc(), line)), None, "{a} {b} is no participation");
        one_step(&mut s, "uml.relationship.rename", json!({ "relationship": line, "name": format!("{a} uses {b}") }));
        one_step(&mut s, "element.describe", json!({ "element": line, "text": "Drawn elsewhere." }));
        one_step(
            &mut s,
            "uml.association.set-end",
            json!({ "association": line, "end": 1, "role": "there", "multiplicity": "0..1", "navigable": true }),
        );
        one_step(&mut s, "uml.association.set-end", json!({ "association": line, "end": 0, "aggregation": "shared", "navigable": false }));
    }
    let before = saved(s.doc());
    let mut s = over(reopened(s.doc()));
    assert!(saved(s.doc()) == before, "opened again, every association is as it was saved");
    for (a, b, line) in &lines {
        let r = relationships(&mut s, &ids[b]).into_iter().find(|r| r["id"] == json!(line)).unwrap();
        assert_eq!((&r["name"], &r["description"]), (&json!(format!("{a} uses {b}")), &json!("Drawn elsewhere.")));
        assert_eq!((&r["ends"][1]["role"], &r["ends"][1]["multiplicity"]), (&json!("there"), &json!("0..1")));
    }
}

#[test]
fn an_end_of_a_kept_association_moves_onto_its_own_kind_only() {
    let mut kept = kept();
    let ids = kept.ids.clone();
    let onto = |name: &str| ids[name].clone();
    let lines = kept.lines.clone();
    let line = |a: &str, b: &str| lines.iter().find(|(x, y, _)| (*x, *y) == (a, b)).unwrap().2.clone();
    let fine = [
        (("actor", "class"), "source", "other actor"),
        (("actor", "class"), "target", "other class"),
        (("actor", "class"), "target", "component"),
        (("actor", "class"), "target", "booking"),
        (("class", "actor"), "source", "other component"),
        (("actor", "component"), "target", "class"),
        (("component", "actor"), "target", "other actor"),
        (("goal", "class"), "source", "third goal"),
        (("component", "goal"), "source", "other class"),
        (("goal", "other goal"), "target", "third goal"),
        (("goal", "other goal"), "source", "third goal"),
        (("goal", "interface"), "target", "other interface"),
    ];
    for ((a, b), end, to) in fine {
        let (moved_line, other) = (line(a, b), if end == "source" { b } else { a });
        one_step(&mut kept.s, "uml.relationship.reconnect", moved(&moved_line, end, &onto(to)));
        let [first, second] = kept.types(&moved_line);
        let (at, stays) = if end == "source" { (first, second) } else { (second, first) };
        assert_eq!((at.as_str(), stays.as_str()), (to, other), "{a} {b}");
        kept.s.undo().unwrap();
    }
    let no = [
        (("actor", "class"), "target", "goal", ParticipationRule::KeepsKind),
        (("actor", "class"), "target", "other actor", ParticipationRule::ActorPartner),
        (("actor", "class"), "target", "interface", ParticipationRule::ActorPartner),
        (("actor", "class"), "source", "other class", ParticipationRule::KeepsKind),
        (("actor", "class"), "source", "goal", ParticipationRule::OnlyActorWithGoal),
        (("goal", "class"), "target", "actor", ParticipationRule::KeepsKind),
        (("goal", "class"), "target", "other goal", ParticipationRule::OnlyActorWithGoal),
        (("goal", "class"), "target", "interface", ParticipationRule::OnlyActorWithGoal),
        (("goal", "class"), "source", "component", ParticipationRule::KeepsKind),
        (("goal", "other goal"), "target", "actor", ParticipationRule::KeepsKind),
        (("goal", "interface"), "source", "actor", ParticipationRule::ActorPartner),
        (("goal", "interface"), "target", "class", ParticipationRule::OnlyActorWithGoal),
    ];
    for ((a, b), end, to, why) in no {
        let (reason, said) = refused(&mut kept.s, "uml.relationship.reconnect", moved(&line(a, b), end, &onto(to)));
        assert_eq!(reason, rule(why), "{a} {b} with its {end} onto {to}: {said}");
    }
}

#[test]
fn a_kept_association_goes_with_either_end_and_comes_back() {
    for at in [0, 1] {
        let Kept { mut s, lines, ids } = kept();
        for (a, b, line) in &lines {
            let end = [a, b][at];
            let before = saved(s.doc());
            run(&mut s, "element.remove", json!({ "ids": [ids[end]] }));
            assert!(s.doc().by_uuid(Uuid::parse(line).unwrap()).is_none_or(|o| !s.doc().is_alive(o)), "{a} {b} without {end}");
            let other = [b, a][at];
            assert!(s.doc().is_alive(obj(s.doc(), &ids[other])), "{other} stays");
            s.undo().unwrap();
            assert!(saved(s.doc()) == before, "{a} {b} is back");
        }
    }
}

#[test]
fn the_effective_contents_of_a_package_have_its_participations_and_kept_associations() {
    use archforge_uml::effective::{End, Inspected, ResultContext, resolve};
    use archforge_uml::limits::{Budget, Limits};
    let Kept { mut s, lines, ids } = kept();
    let line = run(&mut s, "uml.association.add", pair(&ids["goal"], &ids["actor"]));
    let st = s.doc();
    let package = st.uuid(st.container(obj(st, &ids["goal"])).unwrap().unwrap().0).unwrap();
    let context = ResultContext { project: Uuid([1; 16]), inspected: Inspected::Working { history: 1, revision: 1 }, package };
    let result = resolve(st, &context, &Limits::DESIGN, &mut Budget::new()).unwrap();
    let all = lines.iter().map(|(a, b, line)| (*a, *b, line)).chain([("actor", "goal", &line)]);
    for (a, b, line) in all {
        let sources = [Uuid::parse(line).unwrap()];
        let found = result.relationships.iter().find(|r| r.key.sources() == sources).unwrap_or_else(|| panic!("{a} {b}"));
        let ends: Vec<Uuid> =
            found.ends.iter().map(|end| if let End::Result(key) = end { key.sources()[0] } else { panic!("{a} {b}: {end:?}") }).collect();
        assert_eq!(ends, [&ids[a], &ids[b]].map(|id| Uuid::parse(id).unwrap()), "{a} {b}");
    }
}

fn draw(st: &mut Store, diagram: &str, line: &str) {
    let (d, line) = (obj(st, diagram), obj(st, line));
    let (from, to) = u::figures::ends(st, line).unwrap();
    let nodes = [from, to].map(|element| u::nary::node_in(st, d, element).unwrap());
    let e = st.create(EDGE).unwrap();
    st.set(e, edge::ELEMENT, Value::Ref(line)).unwrap();
    st.set(e, edge::SOURCE, Value::Ref(nodes[0])).unwrap();
    st.set(e, edge::TARGET, Value::Ref(nodes[1])).unwrap();
    st.push(d, diagram::EDGE, Value::Ref(e)).unwrap();
}

fn drawn(st: &Store, d: &str) -> Vec<[String; 2]> {
    let named = |n: &Value| archforge_core::name_of(st, st.get(n.as_ref().unwrap(), node::ELEMENT).unwrap().as_ref().unwrap());
    let edges = st.list(obj(st, d), diagram::EDGE).unwrap().to_vec();
    edges.iter().filter_map(Value::as_ref).map(|e| [edge::SOURCE, edge::TARGET].map(|p| named(&st.get(e, p).unwrap()))).collect()
}

#[test]
fn either_end_moves_and_the_association_keeps_the_rest() {
    for goal_first in [false, true] {
        let (s, l) = library();
        let mut st = reopened(s.doc());
        let [member, reserve, services] = [&l.member, &l.reserve, &l.services].map(|o| obj(&st, o));
        let types = if goal_first { [reserve, member] } else { [member, reserve] };
        let line = join(&mut st, services, "reserves", &types);
        let line = id(&st, line);
        let mut s = over(st);
        let [all, few] =
            ["All", "Few"].map(|name| run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": l.services, "name": name })));
        for (diagram, element) in
            [(&all, &l.member), (&all, &l.reserve), (&all, &l.librarian), (&all, &l.lend), (&few, &l.member), (&few, &l.reserve)]
        {
            run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": element }));
        }
        let mut st = reopened(s.doc());
        for diagram in [&all, &few] {
            draw(&mut st, diagram, &line);
        }
        let mut s = over(st);
        let (actor_at, goal_at) = if goal_first { ("target", "source") } else { ("source", "target") };
        for (end, role) in [(0, "first"), (1, "second")] {
            run(&mut s, "uml.association.set-end", json!({ "association": line, "end": end, "role": role, "multiplicity": "1..*" }));
        }
        let whole = |s: &S| {
            let st = s.doc();
            let a = obj(st, &line);
            let said = u::figures::member_ends(st, a).unwrap().map(|e| (id(st, e), archforge_core::name_of(st, e), u::figures::multiplicity(st, e)));
            (archforge_core::name_of(st, a), st.container(a).unwrap(), said)
        };
        let before = whole(&s);
        let order = |actor: &str, goal: &str| if goal_first { [goal.to_string(), actor.to_string()] } else { [actor.to_string(), goal.to_string()] };
        let asked = json!({ "relationship": line, "end": actor_at, "class": l.librarian, "expected_revision": at(&s) });
        one_step(&mut s, "uml.relationship.reconnect", asked);
        assert_eq!(s.undo_label(), Some("Reconnect relationship"));
        assert_eq!(whole(&s), before, "only the end moved");
        assert_eq!(drawn(s.doc(), &all), [order("Librarian", "Reserve a book")], "the line follows where both ends are shown");
        assert!(drawn(s.doc(), &few).is_empty(), "and leaves the diagram that does not show the new end");
        one_step(&mut s, "uml.relationship.reconnect", moved(&line, goal_at, &l.lend));
        assert_eq!(whole(&s), before);
        assert_eq!(drawn(s.doc(), &all), [order("Librarian", "Lend a book")]);
        assert!(relationships(&mut s, &l.member).is_empty());
        assert_eq!(relationships(&mut s, &l.lend).len(), 1);
    }
}

#[test]
fn a_refused_move_leaves_the_association_where_it_was() {
    let (mut s, l) = library();
    let line = run(&mut s, "uml.association.add", pair(&l.member, &l.reserve));
    let lendable = run(&mut s, "uml.interface.add", json!({ "package": l.services, "name": "Lendable" }));
    let gone = run(&mut s, "uml.actor.add", json!({ "package": l.people, "name": "Gone" }));
    let stale = at(&s);
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let no = [
        ("source", &l.lend, ParticipationRule::OnlyActorWithGoal),
        ("source", &l.book, ParticipationRule::OnlyActorWithGoal),
        ("source", &lendable, ParticipationRule::OnlyActorWithGoal),
        ("target", &l.librarian, ParticipationRule::ActorPartner),
        ("target", &l.book, ParticipationRule::OnlyActorWithGoal),
        ("target", &lendable, ParticipationRule::ActorPartner),
    ];
    for (end, onto, why) in no {
        assert_eq!(refused(&mut s, "uml.relationship.reconnect", moved(&line, end, onto)).0, rule(why), "{end}");
    }
    let (reason, _) = refused(&mut s, "uml.relationship.reconnect", moved(&line, "source", &gone));
    assert_eq!(reason, Some(Reason::NoElement { id: gone.clone() }));
    assert!(refused(&mut s, "uml.relationship.reconnect", moved(&line, "target", &l.services)).1.contains("is a package"));
    let asked = json!({ "relationship": line, "end": "source", "class": l.librarian, "expected_revision": stale });
    assert!(matches!(refused(&mut s, "uml.relationship.reconnect", asked).0, Some(Reason::StaleRevision { .. })));
    s.set_read_only(true).unwrap();
    for (cmd, p) in [("uml.relationship.reconnect", moved(&line, "source", &l.librarian)), ("uml.association.add", pair(&l.librarian, &l.lend))] {
        assert!(matches!(s.execute(cmd, &p), Err(EngineError::ReadOnly)), "{cmd}");
    }
    s.set_read_only(false).unwrap();
    assert_eq!(ends(&mut s, &l.member, &line), (json!(l.member), json!(l.reserve)));
    one_step(&mut s, "uml.relationship.reconnect", moved(&line, "source", &l.librarian));
}

fn both(line: &str, end: &str, onto: &str, other: &str) -> Json {
    json!({ "relationship": line, "end": end, "class": onto, "other": other })
}

#[test]
fn both_ends_move_in_one_edit_and_only_the_new_pair_counts() {
    for goal_first in [false, true] {
        let (s, l) = library();
        let mut st = reopened(s.doc());
        let of = |st: &Store, o: &String| obj(st, o);
        let [member, librarian, reserve, lend, services] = [&l.member, &l.librarian, &l.reserve, &l.lend, &l.services].map(|o| of(&st, o));
        let types = if goal_first { [reserve, member] } else { [member, reserve] };
        let line = join(&mut st, services, "reserves", &types);
        join(&mut st, services, "", &[librarian, reserve]);
        join(&mut st, services, "", &[lend, member]);
        let line = id(&st, line);
        let mut s = over(reopened(&st));
        let all = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": l.services, "name": "All" }));
        for element in [&l.member, &l.librarian, &l.reserve, &l.lend] {
            run(&mut s, "diagram.place", json!({ "diagram": all, "element": element }));
        }
        let mut st = reopened(s.doc());
        draw(&mut st, &all, &line);
        let mut s = over(st);
        for (end, role) in [(0, "first"), (1, "second")] {
            run(&mut s, "uml.association.set-end", json!({ "association": line, "end": end, "role": role, "multiplicity": "1..*" }));
        }
        let (actor_at, goal_at) = if goal_first { ("target", "source") } else { ("source", "target") };
        for (end, onto) in [(actor_at, &l.librarian), (goal_at, &l.lend)] {
            assert_eq!(refused(&mut s, "uml.relationship.reconnect", moved(&line, end, onto)).0, AGAIN, "one end alone makes a pair that is there");
        }
        let order = |actor: &str, goal: &str| if goal_first { [goal.to_string(), actor.to_string()] } else { [actor.to_string(), goal.to_string()] };
        for asked in [both(&line, actor_at, &l.librarian, &l.lend), both(&line, goal_at, &l.lend, &l.librarian)] {
            one_step(&mut s, "uml.relationship.reconnect", asked);
            assert_eq!(s.undo_label(), Some("Reconnect relationship"));
            assert_eq!(s.view().selection, [obj(s.doc(), &line)]);
            assert_eq!(drawn(s.doc(), &all), [order("Librarian", "Lend a book")], "the line follows both ends");
            let r = relationships(&mut s, &l.lend).into_iter().find(|r| r["id"] == json!(line)).unwrap();
            assert_eq!(r["name"], json!("reserves"));
            for (end, role) in [(0, "first"), (1, "second")] {
                assert_eq!((&r["ends"][end]["role"], &r["ends"][end]["multiplicity"]), (&json!(role), &json!("1..*")));
            }
            s.undo().unwrap();
        }
        one_step(&mut s, "uml.relationship.reconnect", both(&line, actor_at, &l.member, &l.scan));
        assert_eq!(drawn(s.doc(), &all), Vec::<[String; 2]>::new(), "Scan the book is not on the diagram");
    }
}

#[test]
fn a_refused_move_of_both_ends_leaves_both_where_they_were() {
    let (mut s, l) = library();
    let line = run(&mut s, "uml.association.add", pair(&l.member, &l.reserve));
    run(&mut s, "uml.association.add", pair(&l.librarian, &l.lend));
    let gone = run(&mut s, "uml.use-case.add", json!({ "owner": l.services, "name": "Gone" }));
    let stale = at(&s);
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let no = [
        (&l.librarian, &l.lend, AGAIN, "class"),
        (&l.reserve, &l.member, rule(ParticipationRule::KeepsKind), "class"),
        (&l.book, &l.book, rule(ParticipationRule::KeepsKind), "class"),
        (&l.book, &l.lend, rule(ParticipationRule::OnlyActorWithGoal), "class"),
        (&l.lend, &l.scan, rule(ParticipationRule::OnlyActorWithGoal), "class"),
        (&l.librarian, &l.member, rule(ParticipationRule::ActorPartner), "other"),
        (&l.librarian, &l.book, rule(ParticipationRule::OnlyActorWithGoal), "other"),
        (&l.librarian, &gone, Some(Reason::NoElement { id: gone.clone() }), "other"),
    ];
    for (actor, goal, why, key) in no {
        let asked = both(&line, "source", actor, goal);
        assert_eq!(refused(&mut s, "uml.relationship.reconnect", asked.clone()).0, why, "{actor} {goal}");
        assert_eq!(at_fault(&mut s, "uml.relationship.reconnect", asked), key, "{actor} {goal}");
    }
    assert!(refused(&mut s, "uml.relationship.reconnect", both(&line, "source", &l.librarian, &l.services)).1.contains("is a package"));
    let mut asked = both(&line, "source", &l.librarian, &l.scan);
    asked["expected_revision"] = stale;
    assert!(matches!(refused(&mut s, "uml.relationship.reconnect", asked).0, Some(Reason::StaleRevision { .. })));
    assert_eq!(ends(&mut s, &l.member, &line), (json!(l.member), json!(l.reserve)));
}

#[test]
fn both_ends_of_an_association_between_other_kinds_move_by_the_same_rules() {
    let Kept { mut s, lines, ids } = kept();
    let line = |a: &str, b: &str| lines.iter().find(|(x, y, _)| (*x, *y) == (a, b)).unwrap().2.clone();
    let desk_goal = run(&mut s, "uml.use-case.add", json!({ "owner": ids["other class"], "name": "At the desk" }));
    run(&mut s, "uml.use-case.subject.add", subject(&desk_goal, &ids["desk"]));
    one_step(&mut s, "uml.relationship.reconnect", both(&line("goal", "other goal"), "source", &ids["other goal"], &ids["third goal"]));
    let (reason, _) = refused(&mut s, "uml.relationship.reconnect", both(&line("goal", "other goal"), "source", &ids["goal"], &desk_goal));
    assert_eq!(reason, in_common("goal", "At the desk", "desk"));
    let asked = both(&line("actor", "class"), "source", &ids["other actor"], &ids["goal"]);
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", asked.clone()).0, rule(ParticipationRule::KeepsKind));
    assert_eq!(at_fault(&mut s, "uml.relationship.reconnect", asked), "other", "the class became a use case");
    one_step(&mut s, "uml.relationship.reconnect", both(&line("actor", "class"), "target", &ids["component"], &ids["other actor"]));
    let classes = run(&mut s, "uml.association.add", pair(&ids["class"], &ids["other class"]));
    one_step(&mut s, "uml.relationship.reconnect", both(&classes, "source", &ids["interface"], &ids["desk"]));
    assert_eq!(ends(&mut s, &ids["desk"], &classes), (json!(ids["interface"]), json!(ids["desk"])));
    let (reason, _) = refused(&mut s, "uml.relationship.reconnect", both(&classes, "source", &ids["class"], &ids["actor"]));
    assert_eq!(reason, rule(ParticipationRule::OnlyActorWithGoal));
    let generalization = run(&mut s, "uml.generalization.add", json!({ "specific": ids["class"], "general": ids["other class"] }));
    let booking = run(&mut s, "uml.association-class.add", json!({ "name": "Loan", "from": ids["class"], "to": ids["desk"] }));
    for other_kind in [generalization, booking] {
        let (_, said) = refused(&mut s, "uml.relationship.reconnect", both(&other_kind, "source", &ids["desk"], &ids["kiosk"]));
        assert!(said.contains("only an association"), "{said}");
    }
}

#[test]
fn an_end_without_a_type_is_filled_to_an_actor_and_a_use_case_only() {
    let (s, l) = library();
    let mut st = reopened(s.doc());
    let [member, services] = [&l.member, &l.services].map(|o| obj(&st, o));
    let line = join(&mut st, services, "", &[member, member]);
    let open = u::figures::member_ends(&st, line).unwrap()[1];
    st.set(open, u::typed_element::TYPE, Value::Null).unwrap();
    let line = id(&st, line);
    let mut s = over(reopened(&st));
    let asked = both(&line, "source", &l.librarian, &l.book);
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", asked.clone()).0, rule(ParticipationRule::OnlyActorWithGoal));
    assert_eq!(at_fault(&mut s, "uml.relationship.reconnect", asked), "other");
    one_step(&mut s, "uml.relationship.reconnect", both(&line, "source", &l.librarian, &l.lend));
    assert_eq!(ends(&mut s, &l.lend, &line), (json!(l.librarian), json!(l.lend)));
}

#[test]
fn the_other_end_stays_while_a_link_gives_it_an_object() {
    let (mut s, l) = library();
    let [desk, kiosk] = ["Desk", "Kiosk"].map(|name| run(&mut s, "uml.class.add", json!({ "package": l.services, "name": name })));
    let line = run(&mut s, "uml.association.add", pair(&l.book, &desk));
    let [hamlet, front] = [("hamlet", &l.book), ("front", &desk)]
        .map(|(name, class)| run(&mut s, "uml.object.add", json!({ "package": l.services, "name": name, "classifiers": [class] })));
    run(&mut s, "uml.link.add", json!({ "association": line, "ends": [hamlet, front] }));
    let asked = both(&line, "source", &l.book, &kiosk);
    assert!(matches!(refused(&mut s, "uml.relationship.reconnect", asked.clone()).0, Some(Reason::ObjectsSet { .. })));
    assert_eq!(at_fault(&mut s, "uml.relationship.reconnect", asked), "other");
}

struct Offered {
    s: S,
    goals: [String; 3],
    desk: String,
    kiosk: String,
    line: String,
}

fn offered(change: impl FnOnce(&mut Store, [Obj; 3], [Obj; 2])) -> Offered {
    let (mut st, root) = rooted();
    let goals = ["Reserve a book", "Lend a book", "Pay a fine"].map(|name| put(&mut st, root, HELD, u::USE_CASE, name));
    let [desk, kiosk] = ["Desk", "Kiosk"].map(|name| put(&mut st, root, HELD, u::CLASS, name));
    offer(&mut st, desk, goals[0]);
    offer(&mut st, kiosk, goals[2]);
    let line = join(&mut st, root, "", &[goals[0], goals[1]]);
    change(&mut st, goals, [desk, kiosk]);
    let ids = |o: Obj| id(&st, o);
    let (goals, desk, kiosk, line) = (goals.map(ids), ids(desk), ids(kiosk), ids(line));
    Offered { s: over(reopened(&st)), goals, desk, kiosk, line }
}

fn subject(goal: &str, subject: &str) -> Json {
    json!({ "use_case": goal, "subject": subject })
}

#[test]
fn two_associated_use_cases_never_get_a_subject_in_common() {
    let Offered { mut s, goals: [reserve, lend, fine], desk, kiosk, line } = offered(|_, _, _| {});
    let (reason, said) = refused(&mut s, "uml.use-case.subject.add", subject(&lend, &desk));
    assert_eq!(reason, in_common("Lend a book", "Reserve a book", "Desk"));
    for word in ["UML", "Lend a book", "Reserve a book", "Desk", &desk, &lend, &reserve] {
        assert!(said.contains(word), "{word}: {said}");
    }
    one_step(&mut s, "uml.use-case.subject.add", subject(&lend, &kiosk));
    assert_eq!(refused(&mut s, "uml.use-case.subject.add", subject(&reserve, &kiosk)).0, in_common("Reserve a book", "Lend a book", "Kiosk"));
    let asked = moved(&line, "source", &fine);
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", asked.clone()).0, in_common("Pay a fine", "Lend a book", "Kiosk"));
    assert_eq!(refused(&mut s, "uml.association.add", pair(&fine, &lend)).0, in_common("Pay a fine", "Lend a book", "Kiosk"));
    assert_eq!(refused(&mut s, "uml.association.add", pair(&fine, &reserve)).0, rule(ParticipationRule::OnlyActorWithGoal));
    run(&mut s, "uml.use-case.subject.remove", subject(&lend, &kiosk));
    one_step(&mut s, "uml.relationship.reconnect", asked);
    one_step(&mut s, "uml.use-case.subject.add", subject(&lend, &desk));

    let Offered { s, goals: [_, lend, _], kiosk, .. } = offered(|st, [_, lend, _], _| {
        let root = st.container(lend).unwrap().unwrap().0;
        join(st, root, "", &[lend, lend]);
    });
    let itself = participations::subject_problem(s.doc(), obj(s.doc(), &lend), obj(s.doc(), &kiosk)).map(|p| p.reason(s.doc()));
    assert_eq!(itself, in_common("Lend a book", "Lend a book", "Kiosk"), "a file associates it with itself");
}

#[test]
fn every_system_is_offered_as_a_subject_with_what_stands_against_it() {
    use archforge_uml::participations::Problem;
    use archforge_uml::use_cases::{SubjectProblem, subject_candidates};
    let Offered { mut s, goals: [reserve, lend, fine], desk, kiosk, .. } = offered(|_, _, _| {});
    let package = id(s.doc(), s.doc().container(obj(s.doc(), &lend)).unwrap().unwrap().0);
    let shelf = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Shelf" }));
    let label = run(&mut s, "uml.nested.add", json!({ "owner": shelf, "kind": "class", "name": "Label" }));
    for (cmd, name) in [("uml.interface.add", "Opens"), ("uml.actor.add", "Member"), ("uml.data-type.add", "Money")] {
        run(&mut s, cmd, json!({ "package": package, "name": name }));
    }
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shelf, "name": "T", "kind": "class" }));
    let offers = |s: &S, goal: &str| {
        let st = s.doc();
        let all = subject_candidates(st, obj(st, goal)).into_iter().map(|(o, problem)| (id(st, o), problem));
        all.collect::<BTreeMap<String, Option<SubjectProblem>>>()
    };
    let shared = |s: &S, goal: &str, other: &str, subject: &str| {
        let [goal, other, subject] = [goal, other, subject].map(|o| obj(s.doc(), o));
        Some(SubjectProblem::Associated(Problem::CommonSubject { goal, other, subject }))
    };
    let all = offers(&s, &lend);
    assert_eq!(all.keys().collect::<HashSet<_>>(), HashSet::from([&desk, &kiosk, &shelf, &label]), "classes and components of the model's own");
    assert_eq!([&all[&desk], &all[&kiosk], &all[&shelf]], [&shared(&s, &lend, &reserve, &desk), &None, &None]);
    assert_eq!(offers(&s, &reserve)[&desk], Some(SubjectProblem::Already));
    let fine = offers(&s, &fine);
    assert_eq!([&fine[&kiosk], &fine[&desk], &fine[&label]], [&Some(SubjectProblem::Already), &None, &None], "no association stands against it");
    for (subject_id, problem) in all {
        let taken = s.execute("uml.use-case.subject.add", &subject(&lend, &subject_id));
        assert_eq!(taken.is_err(), problem.is_some(), "the command judges as the list does: {problem:?}");
    }
}

#[test]
fn use_cases_of_one_name_are_told_apart_where_they_would_share_a_subject() {
    let Offered { mut s, goals: [_, lend, _], desk, .. } = offered(|st, [_, lend, _], [_, kiosk]| {
        let (root, held) = st.container(lend).unwrap().unwrap();
        st.remove_value(root, held, &Value::Ref(lend)).unwrap();
        st.push(kiosk, u::classifier::OWNED_USE_CASE, Value::Ref(lend)).unwrap();
        st.set(lend, u::named_element::NAME, Value::str("reserve a book")).unwrap();
    });
    let (reason, _) = refused(&mut s, "uml.use-case.subject.add", subject(&lend, &desk));
    assert_eq!(reason, in_common("Library::Kiosk::reserve a book", "Library::Reserve a book", "Desk"));
}

#[test]
fn a_batch_that_would_give_a_common_subject_changes_nothing() {
    let Offered { mut s, goals: [reserve, lend, fine], desk, kiosk, line } = offered(|_, _, _| {});
    let package = id(s.doc(), s.doc().container(obj(s.doc(), &lend)).unwrap().unwrap().0);
    let d = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": package, "name": "Goals" }));
    let state = |s: &S| (saved(s.doc()), s.undo_label().map(str::to_string), s.revision());
    let before = state(&s);
    let place = |goal: &str| json!({ "diagram": d, "element": goal });
    let failed = s.batch("Place a use case", |b| {
        b.execute("diagram.place", &place(&lend))?;
        b.execute("uml.use-case.subject.add", &subject(&lend, &desk))?;
        Ok(())
    });
    assert!(matches!(failed, Err(EngineError::Failed { error, .. }) if error.reason == in_common("Lend a book", "Reserve a book", "Desk")));
    assert!(state(&s) == before, "no subject, no figure, no undo step");
    let swapped = s.batch("Swap", |b| {
        b.execute("uml.use-case.subject.remove", &subject(&reserve, &desk))?;
        b.execute("uml.use-case.subject.add", &subject(&lend, &desk))?;
        b.execute("uml.use-case.subject.add", &subject(&reserve, &kiosk))?;
        Ok(())
    });
    swapped.unwrap();
    let failed = s.batch("Move and offer", |b| {
        b.execute("uml.use-case.subject.remove", &subject(&reserve, &kiosk))?;
        b.execute("uml.relationship.reconnect", &moved(&line, "target", &fine))?;
        b.execute("uml.use-case.subject.add", &subject(&reserve, &kiosk))?;
        Ok(())
    });
    assert!(matches!(failed, Err(EngineError::Failed { error, .. }) if error.reason == in_common("Reserve a book", "Pay a fine", "Kiosk")));
}

fn broken() -> Offered {
    offered(|st, [_, lend, _], [desk, _]| offer(st, desk, lend))
}

#[test]
fn a_file_that_shares_a_subject_opens_and_can_be_repaired() {
    let Offered { mut s, goals: [reserve, lend, fine], desk, kiosk, line } = broken();
    let subjects = |s: &mut S| {
        let all = read(s, "uml.use-case.list", json!({}))["use_cases"].as_array().unwrap().clone();
        all.iter().map(|g| g["subjects"].as_array().unwrap().iter().map(|o| o["name"].clone()).collect()).collect::<Vec<Vec<Json>>>()
    };
    assert_eq!(subjects(&mut s), [vec![json!("Desk")], vec![json!("Desk")], vec![json!("Kiosk")]]);
    for (cmd, p) in [
        ("uml.use-case.rename", json!({ "use_case": reserve, "name": "Reserve" })),
        ("uml.relationship.rename", json!({ "relationship": line, "name": "follows" })),
        ("uml.association.set-end", json!({ "association": line, "end": 1, "role": "next", "multiplicity": "*" })),
        ("uml.use-case.subject.add", subject(&reserve, &kiosk)),
        ("uml.use-case.move", json!({ "use_case": lend, "owner": kiosk })),
        ("uml.class.rename", json!({ "class": desk, "name": "Front desk" })),
    ] {
        one_step(&mut s, cmd, p);
    }
    assert_eq!(refused(&mut s, "uml.use-case.subject.add", subject(&lend, &kiosk)).0, in_common("Lend a book", "Reserve", "Kiosk"));
    assert_eq!(refused(&mut s, "uml.relationship.reconnect", moved(&line, "target", &fine)).0, in_common("Pay a fine", "Reserve", "Kiosk"));
    let again = s.batch("Take it back", |b| {
        b.execute("uml.use-case.subject.remove", &subject(&reserve, &desk))?;
        b.execute("uml.use-case.subject.add", &subject(&reserve, &desk))?;
        Ok(())
    });
    assert!(again.is_err(), "the command refuses what is broken no longer");
    for (cmd, p) in [
        ("uml.use-case.subject.remove", subject(&lend, &desk)),
        ("uml.use-case.subject.remove", subject(&reserve, &desk)),
        ("element.remove", json!({ "ids": [line] })),
        ("element.remove", json!({ "ids": [desk] })),
        ("element.remove", json!({ "ids": [lend] })),
    ] {
        one_step(&mut s, cmd, p);
        s.undo().unwrap();
    }
    run(&mut s, "uml.relationship.reconnect", moved(&line, "target", &lend));
    run(&mut s, "element.remove", json!({ "ids": [line] }));
    run(&mut s, "uml.use-case.subject.add", subject(&lend, &kiosk));
}

#[test]
fn the_check_of_a_finished_edit_finds_a_common_subject_however_it_was_written() {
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
    let world = |shared: bool| {
        let o = if shared { broken() } else { offered(|_, _, _| {}) };
        let st = reopened(o.s.doc());
        let of = |id: &str| obj(&st, id);
        let found = (o.goals.each_ref().map(|g| of(g)), of(&o.desk), of(&o.kiosk), of(&o.line));
        (st, found)
    };
    let refused = in_common("Reserve a book", "Lend a book", "Desk");
    let (mut st, ([_, lend, _], desk, _, _)) = world(false);
    assert_eq!(
        checked(&mut st, |st| _ = st.push(desk, u::classifier::USE_CASE, Value::Ref(lend)).unwrap()),
        Err(refused.clone()),
        "from the system's side"
    );
    let (mut st, ([reserve, _, fine], desk, _, line)) = world(false);
    let ends = u::figures::member_ends(&st, line).unwrap();
    let retyped = checked(&mut st, |st| {
        st.set(ends[1], u::typed_element::TYPE, Value::Ref(fine)).unwrap();
        st.push(fine, u::use_case::SUBJECT, Value::Ref(desk)).unwrap();
    });
    assert_eq!(retyped, Err(in_common("Reserve a book", "Pay a fine", "Desk")));
    let (mut st, ([_, _, fine], desk, _, line)) = world(false);
    assert_eq!(checked(&mut st, |st| _ = st.push(fine, u::use_case::SUBJECT, Value::Ref(desk)).unwrap()), Ok(()));
    let end = u::figures::member_ends(&st, line).unwrap()[1];
    let retyped = checked(&mut st, |st| st.set(end, u::typed_element::TYPE, Value::Ref(fine)).unwrap());
    assert_eq!(retyped, Err(in_common("Reserve a book", "Pay a fine", "Desk")), "by another type at the end alone");
    let (mut st, ([reserve_too, _, fine], desk, _, _)) = world(false);
    assert_eq!(checked(&mut st, |st| _ = st.push(fine, u::use_case::SUBJECT, Value::Ref(desk)).unwrap()), Ok(()));
    let root = st.container(reserve_too).unwrap().unwrap().0;
    assert_eq!(checked(&mut st, |st| _ = join(st, root, "", &[fine, reserve_too])), Err(in_common("Pay a fine", "Reserve a book", "Desk")));
    assert_eq!(reserve, reserve_too);

    let (mut st, ([reserve, lend, _], desk, kiosk, line)) = world(true);
    let again = checked(&mut st, |st| {
        st.remove_value(lend, u::use_case::SUBJECT, &Value::Ref(desk)).unwrap();
        st.push(lend, u::use_case::SUBJECT, Value::Ref(desk)).unwrap();
    });
    assert_eq!(again, Ok(()), "what was shared before the edit stays");
    let ends = u::figures::member_ends(&st, line).unwrap();
    let crossed = checked(&mut st, |st| {
        st.set(ends[0], u::typed_element::TYPE, Value::Ref(lend)).unwrap();
        st.set(ends[1], u::typed_element::TYPE, Value::Ref(reserve)).unwrap();
    });
    assert_eq!(crossed, Ok(()), "the same two use cases, whichever end has which");
    assert_eq!(checked(&mut st, |st| _ = st.push(lend, u::use_case::SUBJECT, Value::Ref(kiosk)).unwrap()), Ok(()));
    let more = checked(&mut st, |st| _ = st.push(reserve, u::use_case::SUBJECT, Value::Ref(kiosk)).unwrap());
    assert!(matches!(more, Err(Some(Reason::CommonSubject(c))) if &*c.subject == "Kiosk"));
}

#[test]
fn a_participation_stays_where_it_is_when_its_ends_move_or_get_another_name() {
    let (mut s, l) = library();
    let line = run(&mut s, "uml.association.add", pair(&l.lend, &l.member));
    let whole = |s: &S| {
        let st = s.doc();
        let a = obj(st, &line);
        let p = participations::of(st, a).unwrap();
        (st.container(a).unwrap(), [p.actor, p.goal, p.actor_end, p.goal_end], s.doc().uuid(a).unwrap())
    };
    let before = whole(&s);
    for (cmd, p) in [
        ("uml.use-case.move", json!({ "use_case": l.lend, "owner": l.services })),
        ("uml.use-case.move", json!({ "use_case": l.lend, "owner": l.member })),
        ("uml.actor.move", json!({ "actor": l.member, "package": l.services })),
        ("uml.use-case.rename", json!({ "use_case": l.lend, "name": "Lend" })),
        ("uml.actor.rename", json!({ "actor": l.member, "name": "Reader" })),
    ] {
        one_step(&mut s, cmd, p);
        assert_eq!(whole(&s), before, "{cmd}");
    }
}

#[test]
fn a_participation_goes_with_its_actor_its_goal_and_the_owner_of_its_goal() {
    let (mut s, l) = library();
    let lines = [(&l.member, &l.reserve), (&l.member, &l.scan), (&l.librarian, &l.reserve), (&l.lend, &l.librarian)];
    let made = lines.map(|(a, b)| run(&mut s, "uml.association.add", pair(a, b)));
    let gone = |s: &S| made.iter().map(|m| !s.doc().is_alive(s.doc().by_uuid(Uuid::parse(m).unwrap()).unwrap_or(Obj(u32::MAX)))).collect::<Vec<_>>();
    for (removed, wanted) in [
        (&l.member, [true, true, false, false]),
        (&l.reserve, [true, false, true, false]),
        (&l.lend, [false, true, false, true]),
        (&l.book, [false, true, false, true]),
        (&l.scan, [false, true, false, false]),
    ] {
        let before = saved(s.doc());
        one_step(&mut s, "element.remove", json!({ "ids": [removed] }));
        assert_eq!(gone(&s), wanted);
        s.undo().unwrap();
        assert!(saved(s.doc()) == before);
    }
    let home = s.doc().container(obj(s.doc(), &made[0])).unwrap().unwrap().0;
    assert_eq!(archforge_core::name_of(s.doc(), home), "People");
    run(&mut s, "element.remove", json!({ "ids": [made[0]] }));
    assert!([&l.member, &l.reserve].iter().all(|o| s.doc().is_alive(obj(s.doc(), o))), "its ends stay");
}

#[test]
fn a_kept_association_stays_while_its_component_is_renamed_moved_described_and_handed_up() {
    let Kept { mut s, lines, ids } = kept();
    let with_it: Vec<&String> = lines.iter().filter(|(a, b, _)| [a, b].contains(&&"component")).map(|(.., line)| line).collect();
    assert_eq!(with_it.len(), 3);
    let whole = |s: &mut S| {
        let st = s.doc();
        let held: Vec<_> = with_it.iter().map(|line| (st.container(obj(st, line)).unwrap(), u::figures::member_ends(st, obj(st, line)))).collect();
        (held, relationships(s, &ids["component"]))
    };
    let (held, before) = whole(&mut s);
    assert_eq!(before.iter().map(|r| r["id"].clone()).collect::<Vec<_>>().len(), 3);
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let rooms = run(&mut s, "uml.package.add", json!({ "name": "Rooms", "parent": shop }));
    let component = &ids["component"];
    for (cmd, p) in [
        ("uml.component.rename", json!({ "component": component, "name": "Terminal" })),
        ("element.describe", json!({ "element": component, "text": "At the door." })),
        ("uml.component.move", json!({ "component": component, "package": rooms })),
        ("element.remove", json!({ "ids": [rooms] })),
        ("uml.use-case.move", json!({ "use_case": ids["goal"], "owner": component })),
        ("uml.use-case.move", json!({ "use_case": ids["goal"], "owner": shop })),
    ] {
        one_step(&mut s, cmd, p.clone());
        assert_eq!(whole(&mut s), (held.clone(), before.clone()), "{cmd} {p}");
    }
    let mut back = over(reopened(s.doc()));
    assert_eq!(relationships(&mut back, component), before);
    one_step(&mut s, "element.remove", json!({ "ids": [component] }));
    assert!(with_it.iter().all(|line| s.doc().by_uuid(Uuid::parse(line).unwrap()).is_none_or(|o| !s.doc().is_alive(o))), "they go with it");
    assert!(["actor", "goal"].iter().all(|end| s.doc().is_alive(obj(s.doc(), &ids[end]))), "their other ends stay");
}
