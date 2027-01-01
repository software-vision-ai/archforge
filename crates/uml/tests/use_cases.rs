#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, EngineError, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml::use_cases::{self, OwnerProblem, OwnerRemoval};
use archforge_uml::{
    self as u, ALONE, STRUCTURE_DIAGRAM, USE_CASE, USE_CASE_DIAGRAM, applications, constraints, contexts, members, nesting, registry,
};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), u::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(u::INDEX, Box::new(u::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    let mut n = start;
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

fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    over(st)
}

fn read(s: &mut S, cmd: &str, p: Json) -> Json {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    read(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

fn picture(st: &Store) -> Vec<String> {
    let universe = st.universe();
    let stored = |o: Obj| universe.info(st.class_of(o).unwrap()).unwrap().stored.clone();
    st.alive().map(|o| format!("{o:?} {:?}", stored(o).iter().map(|p| (st.list(o, *p).ok(), st.get(o, *p).ok())).collect::<Vec<_>>())).collect()
}

fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused by its own rules") };
    assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
    assert_eq!(s.undo_revision(), undo, "{cmd} {p} left the history as it was");
    error
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let id = run(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "one undo takes {cmd} back");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "one redo brings {cmd} back");
    id
}

fn schema() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(u::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(u::JUNCTIONS).copied().collect(),
    )
}

fn reopened(s: &S) -> S {
    let (tables, junctions) = schema();
    let mut opened = store(1 << 40);
    rows::restore(&mut opened, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    over(opened)
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

fn integer(st: &Store) -> String {
    let types = members::types_package(st).unwrap();
    let found = u::commands::primitive_types(st, types).into_iter().find(|t| archforge_core::name_of(st, *t) == "Integer");
    id_of(st, found.unwrap())
}

fn add(s: &mut S, owner: &str, name: &str) -> String {
    run(s, "uml.use-case.add", json!({ "owner": owner, "name": name }))
}

fn goals(s: &mut S, p: Json) -> Vec<Json> {
    read(s, "uml.use-case.list", p)["use_cases"].as_array().unwrap().clone()
}

fn goal(s: &mut S, id: &str) -> Json {
    let all = goals(s, json!({}));
    let found: Vec<&Json> = all.iter().filter(|g| g["id"] == json!(id)).collect();
    let [one] = found[..] else { panic!("{id} is listed once: {all:?}") };
    one.clone()
}

fn said(g: &Json) -> String {
    let names = g["path"].as_array().unwrap().iter().chain([&g["name"]]);
    names.map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join("/")
}

fn listed(s: &mut S, p: Json) -> Vec<String> {
    goals(s, p).iter().map(said).collect()
}

fn taken(name: &str) -> Option<Reason> {
    Some(Reason::NameTaken { kind: "use case", name: name.into() })
}

fn classifiers(s: &mut S, package: &str) -> Vec<(&'static str, String)> {
    let mut made: Vec<(&str, String)> = [
        ("class", "uml.class.add"),
        ("interface", "uml.interface.add"),
        ("enumeration", "uml.enumeration.add"),
        ("data_type", "uml.data-type.add"),
        ("primitive_type", "uml.primitive-type.add"),
        ("actor", "uml.actor.add"),
    ]
    .into_iter()
    .map(|(kind, cmd)| (kind, run(s, cmd, json!({ "package": package, "name": format!("A {kind}") }))))
    .collect();
    let [desk, loan] = ["Desk", "Loan"].map(|name| run(s, "uml.class.add", json!({ "package": package, "name": name })));
    made.push(("association_class", run(s, "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan }))));
    let kiosk = made[0].1.clone();
    made.push(("class", run(s, "uml.nested.add", json!({ "owner": kiosk, "kind": "class", "name": "Drawer" }))));
    made.push(("use_case", add(s, package, "A use_case")));
    made
}

#[test]
fn a_use_case_is_added_to_a_package_and_to_every_kind_of_classifier() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let reserve = add(&mut s, &services, "Reserve a book");
    assert_eq!((s.undo_label(), s.view().selection.as_slice()), (Some("Add use case"), &[obj(s.doc(), &reserve)][..]));
    let one = json!({
        "id": reserve, "name": "Reserve a book", "description": "",
        "owner": { "id": services, "kind": "package", "name": "Services" }, "path": ["Library", "Services"],
        "subjects": [], "extension_points": [], "includes": [], "extends": [],
    });
    assert_eq!(goals(&mut s, json!({ "owner": services })), [one]);
    let owners = classifiers(&mut s, &desk);
    assert_eq!(owners.len(), 9);
    for (kind, owner) in &owners {
        let id = one_step(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": "Reserve a book" }));
        let g = goal(&mut s, &id);
        assert_eq!((g["owner"]["id"].as_str(), g["owner"]["kind"].as_str()), (Some(owner.as_str()), Some(*kind)));
        assert_eq!(goals(&mut s, json!({ "owner": owner })), [g], "{kind}");
        let st = s.doc();
        let container = st.container(obj(st, &id)).unwrap();
        assert_eq!(container, Some((obj(st, owner), u::classifier::OWNED_USE_CASE)), "{kind}");
        assert_eq!(nesting::home_package(st, obj(st, &id)), Some(obj(st, &desk)), "{kind}");
        assert!(!nesting::is_nested(st, obj(st, &id)), "{kind}: a use case is no nested classifier");
    }
    let drawer = &owners[7].1;
    assert_eq!(listed(&mut s, json!({ "owner": drawer })), ["Library/Services/Desk/A class/Drawer/Reserve a book"]);
    assert_eq!(goals(&mut s, json!({})).len(), 11);
    let packages = read(&mut s, "uml.package.list", json!({}));
    let counts: Vec<_> = packages["packages"].as_array().unwrap().iter().map(|p| (p["name"].clone(), p["use_cases"].clone())).collect();
    assert_eq!(counts, [(json!("Library"), json!(0)), (json!("Services"), json!(1)), (json!("Desk"), json!(1))]);
}

#[test]
fn a_component_owns_a_use_case_and_offers_one() {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let kiosk = put(&mut st, root, u::package::PACKAGED_ELEMENT, u::COMPONENT, "Kiosk");
    let (kiosk, root) = (id_of(&st, kiosk), id_of(&st, root));
    let mut s = over(st);
    let lend = add(&mut s, &kiosk, "Lend a book");
    run(&mut s, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": kiosk }));
    let g = goal(&mut s, &lend);
    let named = json!({ "id": kiosk, "kind": "component", "name": "Kiosk" });
    assert_eq!((&g["owner"], &g["subjects"]), (&named, &json!([named])));
    let class = run(&mut s, "uml.class.add", json!({ "package": root, "name": "Desk" }));
    let e = s.execute("uml.association.add", &json!({ "from": class, "to": kiosk })).unwrap_err();
    assert!(e.to_string().contains("a component"), "{e}");
    run(&mut s, "element.remove", json!({ "ids": [lend] }));
    assert!(goals(&mut s, json!({})).is_empty());
}

#[test]
fn an_agent_reads_the_kind_of_every_element_that_may_own_a_use_case() {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let may_own: Vec<ClassId> = st.universe().classes().filter(|c| use_cases::is_owning_classifier(&st, *c)).collect();
    let kinds: Vec<(ClassId, String)> = may_own
        .into_iter()
        .filter(|c| !st.universe().class(*c).unwrap().is_abstract)
        .map(|c| (c, archforge_diagram::class_words(&st, c).replace(' ', "_")))
        .collect();
    let owners: Vec<String> = kinds
        .iter()
        .map(|(class, kind)| {
            let owner = put(&mut st, root, u::package::PACKAGED_ELEMENT, *class, kind);
            id_of(&st, owner)
        })
        .collect();
    let mut s = over(st);
    let goals: Vec<String> = owners.iter().map(|owner| add(&mut s, owner, "Lend a book")).collect();
    let mut wanted: Vec<&str> = kinds.iter().map(|(_, kind)| kind.as_str()).collect();
    let owned: Vec<Json> = goals.iter().map(|g| goal(&mut s, g)["owner"]["kind"].clone()).collect();
    assert_eq!(owned, wanted);
    assert!(["component", "signal", "state_machine", "node", "association_class", "use_case"].iter().all(|k| wanted.contains(k)), "{wanted:?}");
    let offered = read(&mut s, "uml.use-case.owners", json!({ "use_case": goals[0] }))["owners"].clone();
    let mut offered: Vec<&str> = offered
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| owners.contains(&o["id"].as_str().unwrap().to_string()))
        .map(|o| o["kind"].as_str().unwrap())
        .collect();
    offered.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(offered, wanted);
}

#[test]
fn a_use_case_needs_an_owner_that_may_have_one() {
    let mut s = session();
    assert!(s.execute("uml.use-case.add", &json!({ "name": "Lend a book" })).is_err(), "no package yet");
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let gone = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Gone" }));
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let [book, loan] = ["Book", "Loan"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let attribute = run(&mut s, "uml.attribute.add", json!({ "class": book, "name": "pages", "type": "Integer" }));
    let line = run(&mut s, "uml.association.add", json!({ "from": book, "to": loan, "name": "lent by" }));
    let object = run(&mut s, "uml.object.add", json!({ "package": services, "name": "ada" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": loan, "name": "T" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": services, "name": "Goals" }));
    let note = run(&mut s, "diagram.note", json!({ "diagram": diagram, "text": "Ask Ann" }));
    let st = s.doc();
    let integer = integer(st);
    let element = id_of(st, u::templates::element_of(st, obj(st, &parameter)).unwrap());
    let metaclass = id_of(st, u::profiles::metaclass(st, "Class").unwrap());
    let library = id_of(st, u::profiles::library(st).unwrap());
    for (owner, says, reason) in [
        (&attribute, "pages is an attribute and owns no use cases", None),
        (&line, "lent by is an association and owns no use cases", None),
        (&object, "ada is an object and owns no use cases", None),
        (&profile, "Access is a profile and owns no use cases", None),
        (&entity, "Entity is a stereotype and owns no use cases", None),
        (&diagram, "Goals is a diagram and owns no use cases", None),
        (&note, " is a node and owns no use cases", None),
        (&integer, "Integer is a built-in type", Some(Reason::BuiltInKept { name: "Integer".into() })),
        (&element, "is the template parameter T of Loan", Some(Reason::ParameterElement { name: "T".into(), template: "Loan".into() })),
        (&metaclass, "is the UML metaclass Class", Some(Reason::UmlOwn { metaclass: Some("Class".into()) })),
        (&library, "it is the UML library", Some(Reason::UmlOwn { metaclass: None })),
        (&gone, "there is no element", Some(Reason::NoElement { id: gone.clone() })),
    ] {
        for (cmd, p) in [("uml.use-case.add", json!({ "owner": owner, "name": "Lend a book" })), ("uml.use-case.list", json!({ "owner": owner }))] {
            let refused = refusal(&mut s, cmd, p);
            assert!(refused.message.contains(says), "{cmd}: {}", refused.message);
            assert_eq!((refused.key.as_deref(), &refused.reason), (Some("owner"), &reason), "{cmd}: {}", refused.message);
        }
    }
    assert!(s.execute("uml.use-case.add", &json!({ "name": "Lend a book" })).is_err(), "no owner named");
    assert_eq!(refusal(&mut s, "uml.use-case.add", json!({ "owner": "", "name": "Lend a book" })).key.as_deref(), Some("owner"));
    assert!(goals(&mut s, json!({})).is_empty());
}

#[test]
fn a_use_cases_name_is_its_own_among_its_owners_use_cases() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let member = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Member" }));
    for owner in [&services, &member] {
        let lend = add(&mut s, owner, "Lend a book");
        let back = add(&mut s, owner, "Return a book");
        for name in ["", "   "] {
            let blank = (String::from("the name is empty"), Some(Reason::NameEmpty));
            let added = refusal(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": name }));
            assert_eq!((added.message, added.reason), blank, "{name:?}");
            let renamed = refusal(&mut s, "uml.use-case.rename", json!({ "use_case": back, "name": name }));
            assert_eq!((renamed.message, renamed.reason), blank, "{name:?}");
        }
        for name in ["Lend a book", "LEND A BOOK"] {
            let added = refusal(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": name }));
            assert!(added.message.ends_with(" has a use case named Lend a book already"), "{}", added.message);
            assert_eq!((added.key.as_deref(), added.reason), (Some("name"), taken("Lend a book")));
            let renamed = refusal(&mut s, "uml.use-case.rename", json!({ "use_case": back, "name": name }));
            assert_eq!((renamed.key.as_deref(), renamed.reason), (Some("name"), taken("Lend a book")));
        }
        one_step(&mut s, "uml.use-case.rename", json!({ "use_case": lend, "name": "LEND a book" }));
        assert_eq!((goal(&mut s, &lend)["name"].as_str(), s.undo_label()), (Some("LEND a book"), Some("Rename use case")));
    }
    let [a, b] = ["Before", "After"].map(|name| run(&mut s, "uml.package.add", json!({ "name": name })));
    add(&mut s, &a, "Member");
    for owner in [&a, &b] {
        run(&mut s, "uml.class.add", json!({ "package": owner, "name": "Member" }));
        run(&mut s, "uml.actor.add", json!({ "package": owner, "name": "Member" }));
        run(&mut s, "uml.package.add", json!({ "parent": owner, "name": "Member" }));
    }
    add(&mut s, &b, "Member");
    run(&mut s, "uml.nested.add", json!({ "owner": member, "kind": "class", "name": "Borrow" }));
    let borrow = add(&mut s, &member, "Borrow");
    let pay = add(&mut s, &member, "Pay");
    run(&mut s, "uml.nested.add", json!({ "owner": member, "kind": "class", "name": "Pay" }));
    assert_eq!((goal(&mut s, &borrow)["name"].as_str(), goal(&mut s, &pay)["name"].as_str()), (Some("Borrow"), Some("Pay")));
}

#[test]
fn a_use_case_is_described_like_any_element() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Kiosk" }));
    let lend = add(&mut s, &kiosk, "Lend a book");
    let about = "A member takes a book home.\n\nThe kiosk notes when it is due.";
    one_step(&mut s, "element.describe", json!({ "element": lend, "text": about }));
    assert_eq!(goal(&mut reopened(&s), &lend)["description"].as_str(), Some(about));
    let bare = s.doc().alive().count();
    run(&mut s, "element.remove", json!({ "ids": [lend] }));
    assert_eq!(s.doc().alive().count(), bare - 2, "its description went with it");
}

#[test]
fn a_use_case_types_nothing() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let class = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Lend" }));
    let [lend, inner] = [&services, &class].map(|owner| add(&mut s, owner, "Lend"));
    let types = read(&mut s, "uml.type.list", json!({}));
    assert_eq!(types["types"], json!([{ "id": class, "name": "Lend" }]));
    let of = run(&mut s, "uml.attribute.add", json!({ "class": class, "name": "of", "type": class }));
    let line = run(&mut s, "uml.association.add", json!({ "from": class, "to": class }));
    for goal in [&lend, &inner] {
        assert!(!members::is_type(s.doc(), obj(s.doc(), goal)));
        for (cmd, p, key) in [
            ("uml.attribute.add", json!({ "class": class, "name": "holder", "type": goal }), "type"),
            ("uml.attribute.set", json!({ "attribute": of, "type": goal }), "type"),
            ("uml.operation.add", json!({ "class": class, "name": "lend", "parameters": [{ "name": "to", "type": goal }] }), "parameters"),
            ("uml.operation.add", json!({ "class": class, "name": "holder", "returns": goal }), "returns"),
            ("uml.qualifier.add", json!({ "association": line, "end": 0, "name": "holder", "type": goal }), "type"),
        ] {
            let refused = refusal(&mut s, cmd, p);
            assert_eq!(refused.key.as_deref(), Some(key), "{cmd}: {}", refused.message);
            assert!(refused.message.contains("is a use case, which types nothing"), "{cmd}: {}", refused.message);
        }
    }
}

#[test]
fn a_use_case_is_refused_as_a_use_case_where_something_else_is_asked() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [book, loan, copy] = ["Book", "Loan", "Copy"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let contract = run(&mut s, "uml.interface.add", json!({ "package": services, "name": "Lendable" }));
    let goal = add(&mut s, &services, "Lend a book");
    let actor = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let object = run(&mut s, "uml.object.add", json!({ "package": services, "name": "ada" }));
    let rule = run(&mut s, "uml.constraint.add", json!({ "context": book, "expression": "due" }));
    let nary = run(&mut s, "uml.association.add-nary", json!({ "classes": [book, loan, copy] }));
    let general = run(&mut s, "uml.generalization.add", json!({ "specific": copy, "general": book }));
    let uses = run(&mut s, "uml.dependency.add", json!({ "client": book, "supplier": loan }));
    let realizes = run(&mut s, "uml.realization.add", json!({ "class": book, "interface": contract }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": loan, "name": "T" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class", "Package"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": services, "profile": profile }));
    let at = s.token();
    let at = json!({ "history": at.history, "revision": at.revision });
    let asked = [
        ("uml.object.add", json!({ "package": services, "name": "bo", "classifiers": [goal] })),
        ("uml.object.set", json!({ "object": object, "classifiers": [goal] })),
        ("uml.object.instances", json!({ "classifier": goal })),
        ("uml.template-parameter.add", json!({ "classifier": goal, "name": "T" })),
        ("uml.template-parameter.add", json!({ "classifier": loan, "name": "U", "constraint": goal })),
        ("uml.template-parameter.add", json!({ "classifier": loan, "name": "U", "default": goal })),
        ("uml.template-binding.add", json!({ "bound": goal, "template": loan })),
        ("uml.template-binding.add", json!({ "bound": copy, "template": loan, "arguments": { "T": goal } })),
        ("uml.constraint.add", json!({ "context": goal, "expression": "x" })),
        ("uml.constraint.add", json!({ "context": book, "expression": "x", "constrained": [goal] })),
        ("uml.constraint.set", json!({ "constraint": rule, "constrained": [book, goal] })),
        ("uml.nested.add", json!({ "owner": goal, "name": "Card" })),
        ("uml.nested.list", json!({ "owner": goal })),
        ("uml.classifier.set-owner", json!({ "classifier": goal, "owner": book })),
        ("uml.classifier.set-owner", json!({ "classifier": book, "owner": goal })),
        ("uml.classifier.owners", json!({ "classifier": goal })),
        ("uml.classifier.set", json!({ "classifier": goal, "visibility": "private", "expected_revision": at })),
        ("uml.generalization.add", json!({ "specific": goal, "general": book })),
        ("uml.generalization.add", json!({ "specific": book, "general": goal })),
        ("uml.association.add", json!({ "from": goal, "to": book })),
        ("uml.association.add", json!({ "from": book, "to": goal })),
        ("uml.association.add-nary", json!({ "classes": [book, loan, goal] })),
        ("uml.association.add-end", json!({ "association": nary, "class": goal })),
        ("uml.association.reconnect-end", json!({ "association": nary, "end": 0, "class": goal })),
        ("uml.association-class.add", json!({ "from": book, "to": goal })),
        ("uml.dependency.add", json!({ "client": goal, "supplier": book })),
        ("uml.dependency.add", json!({ "client": book, "supplier": goal })),
        ("uml.realization.add", json!({ "class": goal, "interface": contract })),
        ("uml.realization.add", json!({ "class": book, "interface": goal })),
        ("uml.relationship.reconnect", json!({ "relationship": general, "end": "target", "class": goal, "expected_revision": at })),
        ("uml.relationship.reconnect", json!({ "relationship": uses, "end": "source", "class": goal, "expected_revision": at })),
        ("uml.relationship.reconnect", json!({ "relationship": realizes, "end": "source", "class": goal, "expected_revision": at })),
        ("uml.relationship.list", json!({ "class": goal })),
        ("uml.generalization-set.list", json!({ "of": goal })),
        ("uml.generalization-set.add", json!({ "generalizations": [goal], "name": "by kind" })),
        ("uml.class.get", json!({ "class": goal })),
        ("uml.class.set", json!({ "class": goal, "abstract": true })),
        ("uml.class.rename", json!({ "class": goal, "name": "Reader" })),
        ("uml.class.move", json!({ "class": goal, "package": services })),
        ("uml.actor.rename", json!({ "actor": goal, "name": "Reader" })),
        ("uml.actor.move", json!({ "actor": goal, "package": services })),
        ("uml.actor.move", json!({ "actor": actor, "package": goal })),
        ("uml.actor.add", json!({ "package": goal, "name": "Reader" })),
        ("uml.package.move", json!({ "package": goal, "to": services })),
        ("uml.class.add", json!({ "package": goal, "name": "Reader" })),
        ("uml.stereotype.apply", json!({ "element": goal, "stereotype": entity })),
    ];
    for (cmd, p) in asked {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(refused.message.contains("is a use case"), "{cmd} {p}: {}", refused.message);
    }
    let refused = refusal(&mut s, "skill.add", json!({ "subject": goal, "name": "house-style", "body": "x" }));
    assert!(refused.message.contains("a skill cannot sit on UseCase"), "{}", refused.message);
    assert_eq!(read(&mut s, "uml.stereotype.applicable", json!({ "element": goal }))["takes"], json!(false));
    for (cmd, key) in
        [("uml.use-case.rename", "name"), ("uml.use-case.move", "owner"), ("uml.use-case.owners", "x"), ("uml.use-case.subject.add", "subject")]
    {
        let mut p = json!({ "use_case": actor });
        if key != "x" {
            p[key] = json!(book);
        }
        let refused = refusal(&mut s, cmd, p);
        assert_eq!((refused.key.as_deref(), refused.message), (Some("use_case"), format!("{actor} is an actor, not a use case")), "{cmd}");
    }
    let st = s.doc();
    let goal = obj(st, &goal);
    assert!(applications::element_problem(st, goal).unwrap().contains("Lend a book is a use case"));
    assert!(!constraints::is_context(st, goal) && !constraints::is_constrainable(st, goal));
    assert!(contexts::is_context(st, goal), "a use case is the context of a use case diagram");
}

#[test]
fn a_use_case_is_refused_as_a_use_case_before_there_is_a_class() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [a, b] = ["Lend a book", "Return a book"].map(|name| add(&mut s, &services, name));
    for (cmd, p) in [
        ("uml.class.get", json!({ "class": a })),
        ("uml.attribute.add", json!({ "class": a, "name": "id" })),
        ("uml.operation.add", json!({ "class": a, "name": "lend" })),
        ("uml.literal.add", json!({ "enumeration": a, "name": "Student" })),
        ("uml.association.add", json!({ "from": a, "to": b })),
        ("uml.generalization.add", json!({ "specific": b, "general": a })),
        ("uml.realization.add", json!({ "class": b, "interface": a })),
        ("uml.dependency.add", json!({ "client": a, "supplier": b })),
        ("uml.nested.add", json!({ "owner": a, "name": "Card" })),
        ("uml.classifier.set-owner", json!({ "classifier": a, "owner": services })),
        ("uml.classifier.owners", json!({ "classifier": a })),
        ("uml.template-parameter.add", json!({ "classifier": a, "name": "T" })),
        ("uml.object.add", json!({ "package": services, "name": "ada", "classifiers": [a] })),
        ("uml.constraint.add", json!({ "context": a, "expression": "x" })),
    ] {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(refused.message.contains("is a use case"), "{cmd} {p}: {}", refused.message);
    }
}

#[test]
fn a_subject_is_a_class_that_offers_the_use_case_and_never_its_owner() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [kiosk, app] = ["Kiosk", "App"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let kinds = classifiers(&mut s, &services);
    let lend = add(&mut s, &services, "Lend a book");
    let of = |subject: &str| json!({ "use_case": lend, "subject": subject });
    let owner = goal(&mut s, &lend)["owner"].clone();
    one_step(&mut s, "uml.use-case.subject.add", of(&kiosk));
    assert_eq!(s.undo_label(), Some("Add subject"));
    one_step(&mut s, "uml.use-case.subject.add", of(&app));
    let row = |id: &str, name: &str| json!({ "id": id, "kind": "class", "name": name });
    let both = json!([row(&app, "App"), row(&kiosk, "Kiosk")]);
    assert_eq!(goal(&mut s, &lend)["subjects"], both, "in the order of their names");
    let sides = |s: &S| {
        let st = s.doc();
        let offers = |c: &str| st.list(obj(st, c), u::classifier::USE_CASE).unwrap().to_vec();
        (offers(&kiosk), offers(&app))
    };
    let link = |s: &S| vec![Value::Ref(obj(s.doc(), &lend))];
    assert_eq!(sides(&s), (link(&s), link(&s)));
    let mut again = reopened(&s);
    assert_eq!(goal(&mut again, &lend)["subjects"], both);
    assert_eq!(sides(&again), (link(&again), link(&again)));
    let twice = refusal(&mut s, "uml.use-case.subject.add", of(&kiosk));
    assert_eq!((twice.key.as_deref(), twice.message.as_str()), (Some("subject"), "Kiosk is a subject of Lend a book already"));
    for (kind, id) in kinds.iter().filter(|(kind, _)| *kind != "class").chain([&("package", services.clone())]) {
        let refused = refusal(&mut s, "uml.use-case.subject.add", of(id));
        let says = format!(
            "is a{} {}, which offers no use cases",
            if "aeiou".contains(&kind[..1]) && *kind != "use_case" { "n" } else { "" },
            kind.replace('_', " ")
        );
        assert!(refused.message.contains(&says) && refused.key.as_deref() == Some("subject"), "{}", refused.message);
    }
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": app, "name": "T" }));
    let element = u::templates::element_of(s.doc(), obj(s.doc(), &parameter)).unwrap();
    let element = id_of(s.doc(), element);
    let refused = refusal(&mut s, "uml.use-case.subject.add", of(&element));
    assert_eq!(
        (refused.key.as_deref(), refused.reason),
        (Some("subject"), Some(Reason::ParameterElement { name: "T".into(), template: "App".into() }))
    );
    one_step(&mut s, "uml.use-case.subject.remove", of(&kiosk));
    assert_eq!(s.undo_label(), Some("Remove subject"));
    assert_eq!(goal(&mut s, &lend)["subjects"], json!([row(&app, "App")]));
    assert_eq!(sides(&s), (Vec::new(), link(&s)));
    let none = refusal(&mut s, "uml.use-case.subject.remove", of(&kiosk));
    assert_eq!((none.key.as_deref(), none.message.as_str()), (Some("subject"), "Kiosk is no subject of Lend a book"));
    assert_eq!(goal(&mut s, &lend)["owner"], owner, "its owner stayed");
}

#[test]
fn a_subject_removed_leaves_the_use_case_and_its_other_subjects() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [kiosk, app, desk] = ["Kiosk", "App", "Desk"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let lend = add(&mut s, &desk, "Lend a book");
    for subject in [&kiosk, &app] {
        run(&mut s, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": subject }));
    }
    let before = goal(&mut s, &lend);
    let was = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [kiosk] }));
    let after = goal(&mut s, &lend);
    assert_eq!((&after["owner"], after["subjects"].as_array().unwrap().len()), (&before["owner"], 1));
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), was, "undo brings the link back");
}

fn put(st: &mut Store, owner: Obj, list: PropId, class: ClassId, name: &str) -> Obj {
    let o = st.create(class).unwrap();
    if !name.is_empty() {
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, list, Value::Ref(o)).unwrap();
    o
}

struct Full {
    lend: String,
    kiosk: String,
    outer: String,
    services: String,
    beside: String,
}

fn full() -> (S, Full) {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let held = u::package::PACKAGED_ELEMENT;
    let services = put(&mut st, root, held, u::PACKAGE, "Services");
    let beside = put(&mut st, root, held, u::PACKAGE, "Beside");
    let kiosk = put(&mut st, services, held, u::CLASS, "Kiosk");
    let app = put(&mut st, beside, held, u::CLASS, "App");
    let [lend, outer, check, renew, fine, borrow] = [
        (services, held, "Lend a book"),
        (beside, held, "Run the library"),
        (services, held, "Check the card"),
        (services, held, "Renew a loan"),
        (beside, held, "Pay a fine"),
        (services, held, "Borrow anything"),
    ]
    .map(|(owner, list, name)| put(&mut st, owner, list, USE_CASE, name));
    for subject in [kiosk, app] {
        st.push(lend, u::use_case::SUBJECT, Value::Ref(subject)).unwrap();
    }
    let points = ["Card expired", "Too many books"].map(|name| put(&mut st, lend, u::use_case::EXTENSION_POINT, u::EXTENSION_POINT, name));
    let there = put(&mut st, renew, u::use_case::EXTENSION_POINT, u::EXTENSION_POINT, "Too late");
    for (from, to) in [(lend, check), (renew, lend)] {
        let i = put(&mut st, from, u::use_case::INCLUDE, u::INCLUDE, "");
        st.set(i, u::include::ADDITION, Value::Ref(to)).unwrap();
    }
    for (from, to, at) in [(fine, lend, points[1]), (lend, renew, there)] {
        let e = put(&mut st, from, u::use_case::EXTEND, u::EXTEND, "");
        st.set(e, u::extend::EXTENDED_CASE, Value::Ref(to)).unwrap();
        st.push(e, u::extend::EXTENSION_LOCATION, Value::Ref(at)).unwrap();
    }
    for (specific, general) in [(lend, borrow), (fine, lend)] {
        let g = put(&mut st, specific, u::classifier::GENERALIZATION, u::GENERALIZATION, "");
        st.set(g, u::generalization::GENERAL, Value::Ref(general)).unwrap();
    }
    let scan = put(&mut st, lend, u::classifier::OWNED_USE_CASE, USE_CASE, "Scan the book");
    put(&mut st, scan, u::classifier::OWNED_USE_CASE, USE_CASE, "Clean the scanner");
    u::descriptions::describe_element(&mut st, lend, "A member takes a book home.").unwrap();
    let ids = [lend, kiosk, outer, services, beside].map(|o| id_of(&st, o));
    let mut s = over(st);
    let [lend, kiosk, outer, services, beside] = ids;
    run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": lend, "name": "Lending" }));
    (s, Full { lend, kiosk, outer, services, beside })
}

fn around(st: &Store, goal: &str) -> Vec<String> {
    let g = obj(st, goal);
    let name = |o: Obj| format!("{} {} {}", st.uuid(o).unwrap(), st.universe().class_name(st.class_of(o).unwrap()), archforge_core::name_of(st, o));
    let mut out = Vec::new();
    for o in archforge_diagram::within(st, g).unwrap() {
        for p in &st.universe().info(st.class_of(o).unwrap()).unwrap().stored {
            let holds = st.container(g).unwrap().is_some_and(|(owner, _)| st.get(o, *p).ok().and_then(|v| v.as_ref()) == Some(owner));
            let values = st.list(o, *p).ok().map(|l| l.to_vec()).or_else(|| st.get(o, *p).ok().map(|v| vec![v])).unwrap_or_default();
            let values: Vec<String> = values.iter().map(|v| v.as_ref().map_or_else(|| format!("{v:?}"), name)).collect();
            if !(o == g && holds) {
                out.push(format!("{} {}: {values:?}", name(o), st.universe().prop_name(*p)));
            }
        }
        let mut from: Vec<String> =
            st.referrers(o).into_iter().map(|(r, p)| format!("{} is {} of {}", name(o), st.universe().prop_name(p), name(r))).collect();
        from.sort();
        out.extend(from);
    }
    out
}

fn subject_and_ends(s: &S, goal: &str) -> [usize; 9] {
    let st = s.doc();
    let g = obj(st, goal);
    let mine = |p| st.list(g, p).unwrap().len();
    let to = |p| st.referrers(g).into_iter().filter(|(_, by)| *by == p).count();
    [
        mine(u::use_case::SUBJECT),
        mine(u::use_case::EXTENSION_POINT),
        mine(u::use_case::INCLUDE),
        to(u::include::ADDITION),
        mine(u::use_case::EXTEND),
        to(u::extend::EXTENDED_CASE),
        mine(u::classifier::GENERALIZATION),
        to(u::generalization::GENERAL),
        nesting::held_within(st, g).len(),
    ]
}

#[test]
fn a_use_case_moves_between_owners_and_keeps_everything() {
    let (mut s, f) = full();
    let everything = [2, 2, 1, 1, 1, 1, 1, 1, 2];
    assert_eq!(subject_and_ends(&s, &f.lend), everything);
    let (before, start) = (around(s.doc(), &f.lend), picture(s.doc()));
    let read = goal(&mut s, &f.lend);
    let stays = ["id", "name", "description", "subjects", "extension_points", "includes", "extends"];
    let diagram = archforge_diagram::views_of(s.doc(), obj(s.doc(), &f.lend)).0[0];
    for (to, path) in [
        (&f.kiosk, "Library/Services/Kiosk/Lend a book"),
        (&f.outer, "Library/Beside/Run the library/Lend a book"),
        (&f.beside, "Library/Beside/Lend a book"),
        (&f.kiosk, "Library/Services/Kiosk/Lend a book"),
        (&f.services, "Library/Services/Lend a book"),
    ] {
        assert_eq!(one_step(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": to })), f.lend);
        let now = goal(&mut s, &f.lend);
        assert_eq!((said(&now).as_str(), now["owner"]["id"].as_str()), (path, Some(to.as_str())));
        for key in stays {
            assert_eq!(now[key], read[key], "{path}: {key}");
        }
        assert_eq!((around(s.doc(), &f.lend), subject_and_ends(&s, &f.lend)), (before.clone(), everything), "{path}");
        assert_eq!((s.undo_label(), s.view().selection.as_slice()), (Some("Move use case"), &[obj(s.doc(), &f.lend)][..]));
        assert_eq!(archforge_diagram::views_of(s.doc(), obj(s.doc(), &f.lend)).0, [diagram], "{path}: its diagram stays its own");
        let mut again = reopened(&s);
        assert_eq!((goal(&mut again, &f.lend), subject_and_ends(&again, &f.lend)), (now, everything), "{path}: saved and read again");
    }
    let mut end = picture(s.doc());
    let mut start = start;
    end.sort();
    start.sort();
    let differ = start.iter().zip(&end).filter(|(a, b)| a != b).count();
    assert!(differ <= 1, "back where it was, last in its package: {differ}");
    let st = s.doc();
    let names: Vec<String> = use_cases::owned(st, obj(st, &f.services)).into_iter().map(|g| archforge_core::name_of(st, g)).collect();
    assert_eq!(names, ["Check the card", "Renew a loan", "Borrow anything", "Lend a book"]);
}

#[test]
fn a_use_case_stays_where_it_is_when_an_owner_cannot_take_it() {
    let (mut s, f) = full();
    let gone = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let object = run(&mut s, "uml.object.add", json!({ "package": f.services, "name": "ada" }));
    run(&mut s, "uml.attribute.add", json!({ "class": f.kiosk, "name": "slots", "type": "Integer" }));
    let integer = integer(s.doc());
    let theirs = add(&mut s, &f.kiosk, "LEND A BOOK");
    let find = |s: &mut S, name: &str| goals(s, json!({})).iter().find(|g| g["name"] == json!(name)).unwrap()["id"].as_str().unwrap().to_string();
    let [scan, clean] = ["Scan the book", "Clean the scanner"].map(|name| find(&mut s, name));
    let to = |owner: &str| json!({ "use_case": f.lend, "owner": owner });
    for (owner, says, reason) in [
        (&f.lend, "Lend a book cannot own itself", None),
        (&scan, "Scan the book lies inside Lend a book: owning Lend a book would make a cycle", None),
        (&clean, "Clean the scanner lies inside Lend a book: owning Lend a book would make a cycle", None),
        (&f.kiosk, "Kiosk has a use case named LEND A BOOK already", taken("LEND A BOOK")),
        (&object, "ada is an object and owns no use cases", None),
        (&integer, "Integer is a built-in type", Some(Reason::BuiltInKept { name: "Integer".into() })),
        (&gone, "there is no element", Some(Reason::NoElement { id: gone.clone() })),
    ] {
        let refused = refusal(&mut s, "uml.use-case.move", to(owner));
        assert!(refused.message.starts_with(says), "{}", refused.message);
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("owner"), reason), "{says}");
    }
    assert!(s.execute("uml.use-case.move", &json!({ "use_case": f.lend })).is_err(), "no owner named");
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    run(&mut s, "uml.use-case.move", to(&f.services));
    assert_eq!((picture(s.doc()), s.undo_revision()), (before, undo), "it is there already");
    run(&mut s, "uml.use-case.rename", json!({ "use_case": theirs, "name": "Hand out a book" }));
    run(&mut s, "uml.use-case.move", to(&f.kiosk));
    assert_eq!(goal(&mut s, &f.lend)["owner"]["id"].as_str(), Some(f.kiosk.as_str()));
    run(&mut s, "element.remove", json!({ "ids": [f.lend] }));
    assert_eq!(refusal(&mut s, "uml.use-case.move", to(&f.services)).reason, Some(Reason::NoElement { id: f.lend }));
}

#[test]
fn a_move_that_strands_a_stereotype_inside_the_use_case_is_refused() {
    let (mut s, f) = full();
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let kind = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Special", "extends": ["Generalization"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": f.services, "profile": profile }));
    let general = s.doc().list(obj(s.doc(), &f.lend), u::classifier::GENERALIZATION).unwrap()[0].as_ref().unwrap();
    let general = id_of(s.doc(), general);
    run(&mut s, "uml.stereotype.apply", json!({ "element": general, "stereotype": kind }));
    let refused = refusal(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": f.beside }));
    assert_eq!(refused.key.as_deref(), Some("owner"));
    assert!(refused.message.contains("Special"), "{}", refused.message);
    let offered = read(&mut s, "uml.use-case.owners", json!({ "use_case": f.lend }));
    let beside = offered["owners"].as_array().unwrap().iter().find(|row| row["id"] == json!(f.beside)).unwrap();
    assert_eq!((&beside["allowed"], beside["reason"].as_str()), (&json!(false), Some(refused.message.as_str())), "the list says so too");
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": f.kiosk }));
    assert_eq!(u::profiles::applications_on(s.doc(), &[obj(s.doc(), &general)]).len(), 1, "the profile reaches Kiosk as well");
}

#[test]
fn the_owners_of_a_use_case_are_listed_with_what_stands_against_them() {
    let (mut s, f) = full();
    let theirs = add(&mut s, &f.kiosk, "Lend a book");
    let access = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": access, "name": "Entity", "extends": ["Class"] }));
    run(&mut s, "uml.attribute.add", json!({ "class": f.kiosk, "name": "slots", "type": "Integer" }));
    classifiers(&mut s, &f.beside);
    let all = read(&mut s, "uml.use-case.owners", json!({ "use_case": f.lend }));
    assert_eq!(all["owner"], json!({ "id": f.services, "kind": "package", "name": "Services" }));
    assert_eq!((all["use_case"].as_str(), &all["path"]), (Some(f.lend.as_str()), &json!(["Library", "Services"])));
    let rows = all["owners"].as_array().unwrap();
    let st = s.doc();
    let given: std::collections::BTreeSet<String> = rows.iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
    let inside = nesting::held_within(st, obj(st, &f.lend));
    let may = |o: Obj| {
        let class = st.class_of(o).unwrap();
        let kind = class == u::PACKAGE || class == u::ACTOR || class == USE_CASE || u::is_classifier(class);
        kind && !members::is_built_in(st, o) && !u::profiles::in_library(st, o) && !inside.contains(&o)
    };
    let expected: std::collections::BTreeSet<String> = st.alive().filter(|o| may(*o)).map(|o| id_of(st, o)).collect();
    assert_eq!((given.len(), &given), (rows.len(), &expected), "each once");
    assert!(!given.contains(&entity) && !given.contains(&access));
    let refused: Vec<(&str, &str)> =
        rows.iter().filter(|r| r["allowed"] == json!(false)).map(|r| (r["id"].as_str().unwrap(), r["reason"].as_str().unwrap())).collect();
    let mut wanted =
        [(f.lend.as_str(), "Lend a book cannot own itself"), (f.kiosk.as_str(), "Kiosk has a use case named Lend a book already")].to_vec();
    wanted.sort_by_key(|(id, _)| rows.iter().position(|r| r["id"].as_str() == Some(*id)));
    assert_eq!(refused, wanted);
    let current: Vec<&Json> = rows.iter().filter(|r| r["current"] == json!(true)).map(|r| &r["id"]).collect();
    assert_eq!(current, [&json!(f.services)]);
    let found = use_cases::owner_problem(st, Some(obj(st, &f.lend)), "Lend a book", obj(st, &f.kiosk));
    assert_eq!(found, Some(OwnerProblem::NameTaken(obj(st, &theirs))));
    let beside_them: Vec<(Obj, Option<OwnerProblem>)> = use_cases::candidates(st, obj(st, &f.lend));
    let further: Vec<Obj> = beside_them.iter().filter(|(_, p)| *p == Some(OwnerProblem::Inside)).map(|(o, _)| *o).collect();
    assert_eq!((beside_them.len(), further.iter().all(|o| inside.contains(o))), (rows.len() + inside.len(), true), "a person sees those inside it");
    let ids: Vec<String> = given.into_iter().collect();
    for id in ids {
        let allowed = !wanted.iter().any(|(refused, _)| *refused == id);
        let moved = s.execute("uml.use-case.move", &json!({ "use_case": f.lend, "owner": id })).is_ok();
        assert_eq!(moved, allowed, "{id}: the list says what the move does");
        run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": f.services }));
    }
}

#[test]
fn a_classifier_takes_its_use_cases_along_wherever_it_goes() {
    let (mut s, f) = full();
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": f.kiosk }));
    let before = around(s.doc(), &f.lend);
    let desk = run(&mut s, "uml.class.add", json!({ "package": f.beside, "name": "Desk" }));
    run(&mut s, "uml.class.move", json!({ "class": f.kiosk, "package": f.beside }));
    assert_eq!(said(&goal(&mut s, &f.lend)), "Library/Beside/Kiosk/Lend a book");
    run(&mut s, "uml.classifier.set-owner", json!({ "classifier": f.kiosk, "owner": desk }));
    assert_eq!(said(&goal(&mut s, &f.lend)), "Library/Beside/Desk/Kiosk/Lend a book");
    assert_eq!(around(s.doc(), &f.lend), before);
    let member = run(&mut s, "uml.actor.add", json!({ "package": f.beside, "name": "Member" }));
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": member }));
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": f.services }));
    assert_eq!(said(&goal(&mut s, &f.lend)), "Library/Services/Member/Lend a book");
    run(&mut s, "uml.package.move", json!({ "package": f.services, "to": f.beside }));
    assert_eq!(said(&goal(&mut s, &f.lend)), "Library/Beside/Services/Member/Lend a book");
    assert_eq!(around(s.doc(), &f.lend), before);
}

#[test]
fn a_classifier_removed_takes_its_use_cases_along_at_any_depth() {
    let (mut s, f) = full();
    let member = run(&mut s, "uml.actor.add", json!({ "package": f.services, "name": "Member" }));
    let drawer = run(&mut s, "uml.nested.add", json!({ "owner": f.kiosk, "kind": "class", "name": "Drawer" }));
    let [desk, loan] = ["Desk", "Loan"].map(|name| run(&mut s, "uml.class.add", json!({ "package": f.services, "name": name })));
    let booking = run(&mut s, "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan }));
    let all = goals(&mut s, json!({})).len();
    for (owner, removed) in
        [(&f.kiosk, &f.kiosk), (&drawer, &f.kiosk), (&member, &member), (&f.outer, &f.outer), (&booking, &booking), (&booking, &desk)]
    {
        run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": owner }));
        let before = picture(s.doc());
        let along = u::commands::going_along(s.doc(), &[obj(s.doc(), removed)]);
        let ends = [u::INCLUDE, u::EXTEND, u::GENERALIZATION].map(|k| along.iter().filter(|o| s.doc().class_of(**o).unwrap() == k).count());
        assert_eq!(ends, [2, 2, 2], "every relationship at it goes along");
        run(&mut s, "element.remove", json!({ "ids": [removed] }));
        let left = goals(&mut s, json!({}));
        assert_eq!(left.len(), all - 3 - usize::from(removed == &f.outer), "it and the two inside it");
        let st = s.doc();
        let kinds = |k: ClassId| st.alive().filter(|o| st.class_of(*o).unwrap() == k).count();
        assert_eq!([u::INCLUDE, u::EXTEND, u::GENERALIZATION, archforge_diagram::DIAGRAM].map(kinds), [0; 4], "and its diagram");
        assert_eq!(kinds(u::EXTENSION_POINT), 1, "Renew a loan keeps its own");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "undo brings back all, what others said of it included");
    }
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [f.lend, member, f.kiosk] }));
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
}

#[test]
fn a_package_removed_hands_its_use_cases_up() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Kiosk" }));
    let lend = add(&mut s, &desk, "Lend a book");
    let theirs = add(&mut s, &kiosk, "Lend a book");
    let above = add(&mut s, &services, "lend a book");
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [desk] }));
    assert_eq!(
        (refused.message.as_str(), refused.reason),
        ("its contents cannot move up: Services has a use case named lend a book already", taken("lend a book"))
    );
    run(&mut s, "element.remove", json!({ "ids": [above] }));
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [desk] }));
    assert_eq!(said(&goal(&mut s, &lend)), "Library/Services/Lend a book");
    assert_eq!(said(&goal(&mut s, &theirs)), "Library/Services/Kiosk/Lend a book");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings the package and its use case back");
}

#[test]
fn what_deleting_an_owner_does_to_its_use_case_is_known_before() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": desk }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Kiosk" }));
    run(&mut s, "uml.attribute.add", json!({ "class": kiosk, "name": "slots", "type": "Integer" }));
    let drawer = run(&mut s, "uml.nested.add", json!({ "owner": kiosk, "kind": "class", "name": "Kiosk" }));
    let made = classifiers(&mut s, &inner);
    let root = u::commands::root_package(s.doc()).unwrap();
    let types = members::types_package(s.doc()).unwrap();
    let [root, types] = [root, types].map(|p| id_of(s.doc(), p));
    let outer = add(&mut s, &services, "Run the desk");
    let lend = add(&mut s, &outer, "Lend a book");
    let scan = add(&mut s, &lend, "Scan a card");
    let clash = add(&mut s, &desk, "lend a book");
    let mut owners: Vec<(&str, Option<&str>)> = vec![(&kiosk, None), (&drawer, None), (&outer, None), (&root, None), (&types, None)];
    owners.extend(made.iter().map(|(_, id)| (id.as_str(), None)));
    owners.extend([(services.as_str(), Some(root.as_str())), (&inner, Some(&desk))]);
    for (owner, up) in owners {
        let [goal, place] = [&lend, owner].map(|id| obj(s.doc(), id));
        let expected = use_cases::owner_removal(s.doc(), goal, place);
        let start = picture(s.doc());
        run(&mut s, "uml.use-case.move", json!({ "use_case": lend, "owner": owner }));
        assert_eq!(use_cases::owner_removal(s.doc(), goal, place), expected, "the move changes nothing about it");
        let deleted = s.execute("element.remove", &json!({ "ids": [owner] }));
        let now = |s: &S, id: &str| s.doc().by_uuid(Uuid::parse(id).unwrap()).filter(|o| s.doc().is_alive(*o));
        let held = |s: &S| now(s, &lend).and_then(|g| nesting::owner_of(s.doc(), g)).map(|o| id_of(s.doc(), o));
        match expected {
            OwnerRemoval::Never => {
                let Err(EngineError::Failed { error, .. }) = deleted else { panic!("{owner} stays") };
                assert!(matches!(error.reason, Some(Reason::RootPackageKept | Reason::TypesPackageKept)), "{error:?}");
                assert!([&root, &types].contains(&&owner.to_string()));
            }
            OwnerRemoval::TakesItAlong => {
                deleted.unwrap();
                assert_eq!((now(&s, &lend), now(&s, &scan), up), (None, None, None), "{owner} takes it and what is inside it along");
            }
            OwnerRemoval::MovesItUp(to) => {
                deleted.unwrap();
                assert_eq!((held(&s), Some(id_of(s.doc(), to)).as_deref()), (up.map(String::from), up), "{owner} hands it up");
            }
            OwnerRemoval::NameTakenAbove(to) => {
                let Err(EngineError::Failed { error, .. }) = deleted else { panic!("{owner} stays") };
                assert_eq!((error.reason, up), (taken("lend a book"), Some(id_of(s.doc(), to).as_str())));
                assert!(now(&s, &clash).is_some() && owner == inner);
            }
        }
        while picture(s.doc()) != start {
            s.undo().unwrap();
        }
    }
    let found = |s: &S, owner: &str| use_cases::owner_removal(s.doc(), obj(s.doc(), &lend), obj(s.doc(), owner));
    assert_eq!(found(&s, &inner), OwnerRemoval::NameTakenAbove(obj(s.doc(), &desk)));
    run(&mut s, "element.remove", json!({ "ids": [clash] }));
    assert_eq!(found(&s, &inner), OwnerRemoval::MovesItUp(obj(s.doc(), &desk)));
    run(&mut s, "uml.use-case.move", json!({ "use_case": lend, "owner": desk }));
    assert_eq!(found(&s, &inner), OwnerRemoval::MovesItUp(obj(s.doc(), &desk)), "its own name above is no other's");
}

#[test]
fn whatever_keeps_an_owner_is_known_before_the_use_case_moves_there() {
    let (mut s, f) = full();
    let package = |s: &mut S, parent: &str, name: &str| run(s, "uml.package.add", json!({ "parent": parent, "name": name }));
    let class = |s: &mut S, package: &str, name: &str| run(s, "uml.class.add", json!({ "package": package, "name": name }));
    let [rooms, labs, halls, _, shop, yard] = ["Rooms", "Labs", "Halls", "Plain", "Shop", "Yard"].map(|name| package(&mut s, &f.services, name));
    for (within, name) in [(&f.services, "Desk"), (&rooms, "desk")] {
        class(&mut s, within, name);
    }
    let (probe, stock, paper) = (class(&mut s, &labs, "Probe"), class(&mut s, &f.services, "Stock"), class(&mut s, &f.services, "Paper"));
    let copy = class(&mut s, &f.services, "Copy");
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
    run(&mut s, "uml.template-binding.add", json!({ "bound": copy, "template": stock, "arguments": { "T": paper } }));
    run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": halls, "name": "Halls" }));
    let plain = add(&mut s, &f.services, "Ask");
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": shop }));
    let general = s.doc().list(obj(s.doc(), &f.lend), u::classifier::GENERALIZATION).unwrap()[0].as_ref().unwrap();
    let general = id_of(s.doc(), general);
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let kind = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Public", "extends": ["Class", "Generalization"] }));
    for package in [&labs, &shop, &yard] {
        run(&mut s, "uml.profile.apply", json!({ "package": package, "profile": profile }));
    }
    for element in [&probe, &general] {
        run(&mut s, "uml.stereotype.apply", json!({ "element": element, "stereotype": kind }));
    }
    let start = picture(s.doc());
    let (mut kept, mut stranded, mut free) = (Vec::new(), 0, 0);
    for goal in [&plain, &f.lend] {
        for (owner, problem) in use_cases::candidates(s.doc(), obj(s.doc(), goal)) {
            let (st, g) = (s.doc(), obj(s.doc(), goal));
            let (called, id) = (archforge_core::name_of(st, owner), id_of(st, owner));
            assert_eq!(use_cases::owner_problem(st, Some(g), &archforge_core::name_of(st, g), owner), problem, "{called}");
            let (removal, others) = (use_cases::owner_removal(st, g, owner), use_cases::owner_kept_by_others(st, g, owner));
            let moved = s.execute("uml.use-case.move", &json!({ "use_case": goal, "owner": id }));
            assert_eq!(moved.is_ok(), problem.is_none(), "{goal} to {called}: {moved:?}");
            if problem.is_none() {
                let gone = s.execute("element.remove", &json!({ "ids": [id] }));
                let stays = others || matches!(removal, OwnerRemoval::Never | OwnerRemoval::NameTakenAbove(_));
                assert_eq!(gone.is_err(), stays, "{goal} to {called}: {gone:?}");
                free += usize::from(gone.is_ok());
                if others {
                    kept.push(called);
                }
            }
            stranded += usize::from(problem == Some(OwnerProblem::Strands));
            while picture(s.doc()) != start {
                s.undo().unwrap();
            }
        }
    }
    kept.sort();
    assert_eq!(kept, ["Halls", "Labs", "Labs", "Paper", "Rooms", "Shop", "Shop", "Yard"]);
    assert!(free > 4 && stranded > 4, "{free} free, {stranded} stranded");
}

#[test]
fn an_owner_is_kept_too_by_what_keeps_the_use_case_itself() {
    let (mut s, f) = full();
    let [stock, paper, copy] = ["Stock", "Paper", "Copy"].map(|name| run(&mut s, "uml.class.add", json!({ "package": f.services, "name": name })));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
    run(&mut s, "uml.template-binding.add", json!({ "bound": copy, "template": stock, "arguments": { "T": paper } }));
    let (tables, junctions) = schema();
    let mut st = store(1 << 40);
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let goal = obj(&st, &f.lend);
    let given = st.alive().find(|o| st.class_of(*o) == Ok(u::TEMPLATE_PARAMETER_SUBSTITUTION)).unwrap();
    st.set(given, u::template_parameter_substitution::ACTUAL, Value::Ref(goal)).unwrap();
    let mut s = over(st);
    assert!(use_cases::owner_kept_by_others(s.doc(), goal, obj(s.doc(), &f.kiosk)));
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.lend, "owner": f.kiosk }));
    refusal(&mut s, "element.remove", json!({ "ids": [f.kiosk] }));
}

#[test]
fn a_use_case_keeps_its_id_through_undo_redo_and_reopening() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Kiosk" }));
    let lend = add(&mut s, &services, "Lend");
    run(&mut s, "uml.use-case.rename", json!({ "use_case": lend, "name": "Lend a book" }));
    run(&mut s, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": kiosk }));
    run(&mut s, "uml.use-case.move", json!({ "use_case": lend, "owner": kiosk }));
    run(&mut s, "element.remove", json!({ "ids": [lend] }));
    let mut seen = vec![goals(&mut s, json!({}))];
    for _ in 0..5 {
        s.undo().unwrap();
        seen.push(goals(&mut s, json!({})));
    }
    let short: Vec<Vec<String>> =
        seen.iter().map(|gs| gs.iter().map(|g| format!("{} {}", said(g), g["subjects"].as_array().unwrap().len())).collect()).collect();
    let at = |path: &str| vec![path.to_string()];
    assert_eq!(
        short,
        [
            vec![],
            at("Library/Services/Kiosk/Lend a book 1"),
            at("Library/Services/Lend a book 1"),
            at("Library/Services/Lend a book 0"),
            at("Library/Services/Lend 0"),
            vec![]
        ]
    );
    assert!(seen.iter().flatten().all(|g| g["id"] == json!(lend)), "always the same use case");
    for step in seen.iter().rev().skip(1) {
        s.redo().unwrap();
        assert_eq!(&goals(&mut s, json!({})), step);
    }
}

fn use_case_diagram(s: &mut S, of: &str, name: &str) -> String {
    run(s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }))
}

fn nodes(s: &mut S, d: &str) -> std::collections::BTreeMap<String, Json> {
    let got = read(s, "diagram.get", json!({ "diagram": d }));
    let key = |n: &Json| n["element"].as_str().or(n["text"].as_str()).unwrap_or_default().to_string();
    got["nodes"].as_array().unwrap().iter().map(|n| (key(n), n.clone())).collect()
}

fn note_links(s: &mut S, d: &str) -> Vec<Json> {
    read(s, "diagram.get", json!({ "diagram": d }))["edges"].as_array().unwrap().clone()
}

fn bounds(n: &Json) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|k| n[k].as_f64().unwrap())
}

fn figures(s: &S, goal: &str) -> Option<usize> {
    s.doc().by_uuid(Uuid::parse(goal).unwrap()).map(|o| archforge_diagram::views_of(s.doc(), o).2.len())
}

#[test]
fn a_use_case_of_any_owner_is_placed_on_several_diagrams_and_stays_one_use_case() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let rooms = run(&mut s, "uml.package.add", json!({ "name": "Rooms", "parent": services }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": rooms, "name": "Kiosk" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let lend = add(&mut s, &services, "Lend a book");
    let of_kiosk = add(&mut s, &kiosk, "Scan the book");
    let of_actor = add(&mut s, &member, "Ask");
    let inside = add(&mut s, &lend, "Read the code");
    for goal in [&lend, &of_kiosk] {
        read(&mut s, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": kiosk }));
    }
    let of = [&services, &rooms, &kiosk, &lend];
    let diagrams: Vec<String> = of.into_iter().enumerate().map(|(i, of)| use_case_diagram(&mut s, of, &format!("Goals {i}"))).collect();
    let before = goals(&mut s, json!({}));
    for (goal, title) in [(&lend, "Lend a book"), (&of_kiosk, "Scan the book"), (&of_actor, "Ask"), (&inside, "Read the code")] {
        for (i, d) in diagrams.iter().enumerate() {
            let node = one_step(&mut s, "diagram.place", json!({ "diagram": d, "element": goal, "x": 40 * i, "y": 20 }));
            let shown = nodes(&mut s, d);
            let n = &shown[goal];
            assert_eq!((n["id"].as_str(), n["title"].as_str()), (Some(node.as_str()), Some(title)));
            assert_eq!(bounds(n), [40.0 * i as f64, 20.0, 240.0, 92.0], "{title}: the design's size");
            let twice = refusal(&mut s, "diagram.place", json!({ "diagram": d, "element": goal, "x": 400 }));
            assert_eq!(twice.reason, Some(Reason::ShownAlready { name: title.into() }));
        }
        assert_eq!(goals(&mut s, json!({})), before, "{title}: its owner and its subjects stay");
        assert!(s.view().drawn_as_card(s.doc(), obj(s.doc(), goal)), "a figure of its own, not one drawn by a line");
    }
    let mut again = reopened(&s);
    assert_eq!(goals(&mut again, json!({})), before);
    assert_eq!(figures(&again, &inside), Some(4), "saved and read again");
}

#[test]
fn a_structure_diagram_shows_no_use_case() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Kiosk" }));
    let classes = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": services, "name": "Classes" }));
    for owner in [&services, &kiosk] {
        let lend = add(&mut s, owner, "Lend a book");
        let refused = refusal(&mut s, "diagram.place", json!({ "diagram": classes, "element": lend }));
        assert_eq!(refused.reason, Some(Reason::NotShown { name: "Lend a book".into() }));
        assert!(refused.message.contains("a uml.structure diagram does not show a use case"), "{}", refused.message);
    }
    let made = s.batch("Add and place", |b| {
        let made = b.execute("uml.use-case.add", &json!({ "owner": services, "name": "Pay a fine" }))?;
        b.execute("diagram.place", &json!({ "diagram": classes, "element": made["id"] })).map(|_| ())
    });
    assert!(made.unwrap_err().to_string().contains("does not show a use case"));
    assert_eq!(goals(&mut s, json!({})).len(), 2, "the refused batch made none");
}

#[test]
fn an_ellipse_belongs_to_its_diagram_and_the_rest_to_the_use_case() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Kiosk" }));
    let other = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Desk" }));
    let rooms = run(&mut s, "uml.package.add", json!({ "name": "Rooms", "parent": services }));
    let lend = add(&mut s, &kiosk, "Lend a book");
    let [first, second] = ["Lending", "Returns"].map(|name| {
        let d = use_case_diagram(&mut s, &services, name);
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": lend, "x": 100, "y": 60 }));
        let note = run(&mut s, "diagram.note", json!({ "diagram": d, "text": "Ask sales", "x": 500 }));
        run(&mut s, "diagram.link-note", json!({ "diagram": d, "note": note, "target": node }));
        (d, node)
    });
    read(&mut s, "diagram.style", json!({ "ids": [second.1], "fill": "#EAF5F0", "stroke": "#27816D", "line": 3, "text": "#345EDB" }));
    let looks = |s: &mut S| [&first.0, &second.0].map(|d| (nodes(s, d)[&lend].clone(), note_links(s, d)));
    for (cmd, p, title) in [
        ("uml.use-case.rename", json!({ "use_case": lend, "name": "Reserve a book" }), "Reserve a book"),
        ("uml.class.move", json!({ "class": kiosk, "package": rooms }), "Reserve a book"),
        ("uml.use-case.move", json!({ "use_case": lend, "owner": other }), "Reserve a book"),
        ("uml.use-case.move", json!({ "use_case": lend, "owner": services }), "Reserve a book"),
        ("uml.use-case.subject.add", json!({ "use_case": lend, "subject": kiosk }), "Reserve a book"),
        ("element.describe", json!({ "element": lend, "text": "Holds a book for a member." }), "Reserve a book"),
    ] {
        let (before, was) = (looks(&mut s), picture(s.doc()));
        read(&mut s, cmd, p);
        let after = looks(&mut s);
        for ((b, links), (a, links_after)) in before.iter().zip(&after) {
            assert_eq!((bounds(a), &a["style"], &a["id"], a["title"].as_str()), (bounds(b), &b["style"], &b["id"], Some(title)), "{cmd}");
            assert_eq!(links_after, links, "{cmd}: the note's link stays");
        }
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), was, "{cmd} taken back");
        s.redo().unwrap();
        assert_eq!(looks(&mut s), after, "{cmd} brought back");
    }
    let own = goal(&mut s, &lend);
    for (cmd, p) in [
        ("diagram.move", json!({ "nodes": [first.1], "dx": 35, "dy": -20 })),
        ("diagram.resize", json!({ "node": first.1, "width": 300, "height": 400 })),
        ("diagram.resize", json!({ "node": first.1, "width": 20, "height": 20 })),
        ("diagram.style", json!({ "ids": [first.1], "fill": "#112233", "stroke": "#27816D", "line": 3, "text": "#345EDB" })),
    ] {
        let (before, was) = (looks(&mut s), picture(s.doc()));
        read(&mut s, cmd, p);
        let after = looks(&mut s);
        assert_ne!(after[0], before[0], "{cmd} changes its figure");
        assert_eq!((&after[1], goal(&mut s, &lend)), (&before[1], own.clone()), "{cmd} changes no other and not the use case");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), was, "{cmd} taken back");
        s.redo().unwrap();
        assert_eq!(looks(&mut s), after, "{cmd} brought back");
    }
    let kept = looks(&mut s);
    assert_eq!(looks(&mut reopened(&s)), kept, "saved and read again");
}

#[test]
fn an_ellipse_goes_without_its_use_case_and_never_stays_without_it() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Kiosk" }));
    let lend = add(&mut s, &services, "Lend a book");
    let scan = add(&mut s, &kiosk, "Scan the book");
    let inside = add(&mut s, &scan, "Read the code");
    let [first, second] = ["Goals", "More goals"].map(|name| use_case_diagram(&mut s, &services, name));
    let mut node = String::new();
    for d in [&second, &first] {
        for goal in [&lend, &inside, &scan] {
            node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal }));
        }
    }
    let note = run(&mut s, "diagram.note", json!({ "diagram": first, "text": "Ask sales" }));
    run(&mut s, "diagram.link-note", json!({ "diagram": first, "note": note, "target": node }));
    let left = |s: &mut S| ([&lend, &scan, &inside].map(|g| figures(s, g)), note_links(s, &first).len());
    assert_eq!(left(&mut s), ([Some(2), Some(2), Some(2)], 1));
    let before = picture(s.doc());
    for (cmd, p, wanted) in [
        ("diagram.unplace", json!({ "nodes": [node] }), ([Some(2), Some(1), Some(2)], 0)),
        ("diagram.remove", json!({ "diagram": second }), ([Some(1), Some(1), Some(1)], 1)),
        ("element.remove", json!({ "ids": [lend] }), ([None, Some(2), Some(2)], 1)),
        ("element.remove", json!({ "ids": [scan] }), ([Some(2), None, None], 0)),
        ("element.remove", json!({ "ids": [kiosk] }), ([Some(2), None, None], 0)),
    ] {
        read(&mut s, cmd, p.clone());
        assert_eq!(left(&mut s), wanted, "{cmd} {p}");
        let after = picture(s.doc());
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "{cmd} {p} taken back");
        s.redo().unwrap();
        assert_eq!(picture(s.doc()), after, "{cmd} {p} brought back");
        s.undo().unwrap();
    }
}

#[test]
fn ellipses_and_stick_figures_are_arranged_so_that_none_covers_another() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let d = use_case_diagram(&mut s, &services, "Goals");
    for i in 0..9 {
        let element = match i % 3 {
            0 => run(&mut s, "uml.actor.add", json!({ "package": services, "name": format!("Member {i}") })),
            _ => add(&mut s, &services, &format!("Lend the book {i}")),
        };
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": element, "x": i, "y": i }));
        if i == 4 {
            read(&mut s, "diagram.resize", json!({ "node": node, "width": 500, "height": 700 }));
        }
        if i % 4 == 0 {
            let note = run(&mut s, "diagram.note", json!({ "diagram": d, "text": format!("Note {i}"), "x": 5, "y": 5 }));
            run(&mut s, "diagram.link-note", json!({ "diagram": d, "note": note, "target": node }));
        }
    }
    let was = nodes(&mut s, &d);
    read(&mut s, "diagram.arrange", json!({ "diagram": d }));
    let laid = nodes(&mut s, &d);
    let boxes: Vec<(&String, [f64; 4])> = laid.iter().map(|(k, n)| (k, bounds(n))).collect();
    assert_eq!(boxes.len(), 12);
    for (i, (a, [ax, ay, aw, ah])) in boxes.iter().enumerate() {
        assert_eq!(bounds(&was[*a])[2..], [*aw, *ah], "{a} keeps its size");
        for (b, [bx, by, bw, bh]) in boxes.iter().skip(i + 1) {
            assert!(ax + aw <= *bx || bx + bw <= *ax || ay + ah <= *by || by + bh <= *ay, "{a} and {b} overlap: {boxes:?}");
        }
    }
    s.undo().unwrap();
    assert_eq!(nodes(&mut s, &d), was, "one undo step");
}

#[test]
fn a_place_beside_the_curve_belongs_to_what_lies_there() {
    use archforge_diagram::{Grid, Hit};
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let lend = add(&mut s, &services, "Lend a book");
    let d = use_case_diagram(&mut s, &services, "Goals");
    let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": lend, "x": 100, "y": 100 }));
    let hit = |s: &S, x: f64, y: f64| Grid::build_drawn(s.doc(), s.view(), obj(s.doc(), &d)).hit(x, y);
    let ellipse = Some(Hit::Node(obj(s.doc(), &node)));
    let (corner, inside) = ((104.0, 104.0), (120.0, 130.0));
    assert_eq!((hit(&s, corner.0, corner.1), hit(&s, inside.0, inside.1)), (None, ellipse));
    let note = run(&mut s, "diagram.note", json!({ "diagram": d, "text": "Ask sales", "x": 40, "y": 60, "width": 90, "height": 90 }));
    let on_note = Some(Hit::Node(obj(s.doc(), &note)));
    assert_eq!(hit(&s, corner.0, corner.1), on_note);
    read(&mut s, "diagram.unplace", json!({ "nodes": [node] }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": lend, "x": 100, "y": 100 }));
    let again = nodes(&mut s, &d)[&lend]["id"].as_str().map(|n| Hit::Node(obj(s.doc(), n)));
    assert_eq!((hit(&s, corner.0, corner.1), hit(&s, inside.0, inside.1)), (on_note, again), "under the ellipse, seen through its corner");
}
