#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, EngineError, Options, ParticipationRule, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml::{
    self as u, ALONE, STRUCTURE_DIAGRAM, USE_CASE, USE_CASE_DIAGRAM, applications, constraints, contexts, members, nesting, registry, use_cases,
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

fn put(st: &mut Store, owner: Obj, list: PropId, class: ClassId, name: &str) -> Obj {
    let o = st.create(class).unwrap();
    if !name.is_empty() {
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, list, Value::Ref(o)).unwrap();
    o
}

fn goals(s: &mut S, p: Json) -> Vec<Json> {
    read(s, "uml.use-case.list", p)["use_cases"].as_array().unwrap().clone()
}

fn names(rows: &Json) -> Vec<&str> {
    rows.as_array().unwrap().iter().map(|row| row["name"].as_str().unwrap()).collect()
}

fn components(s: &mut S, p: Json) -> Vec<Json> {
    read(s, "uml.component.list", p)["components"].as_array().unwrap().clone()
}

fn listed(s: &mut S, p: Json) -> Vec<String> {
    let said = |c: &Json| c["path"].as_array().unwrap().iter().chain([&c["name"]]).map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join("/");
    components(s, p).iter().map(said).collect()
}

fn component(s: &mut S, id: &str) -> Json {
    let all = components(s, json!({}));
    let found: Vec<&Json> = all.iter().filter(|c| c["id"] == json!(id)).collect();
    let [one] = found[..] else { panic!("{id} is listed once: {all:?}") };
    one.clone()
}

fn package(s: &mut S, name: &str, parent: &str) -> String {
    run(s, "uml.package.add", json!({ "name": name, "parent": parent }))
}

fn kiosk(s: &mut S, package: &str) -> String {
    run(s, "uml.component.add", json!({ "package": package, "name": "Kiosk" }))
}

const CLASSIFIERS: [(&str, &str, &str); 5] = [
    ("class", "class", "class"),
    ("interface", "interface", "interface"),
    ("enumeration", "enumeration", "enumeration"),
    ("data-type", "data_type", "data type"),
    ("primitive-type", "primitive_type", "primitive type"),
];

#[test]
fn a_component_is_added_to_a_package_and_listed_with_its_path() {
    let mut s = session();
    assert!(components(&mut s, json!({})).is_empty());
    assert!(s.execute("uml.component.add", &json!({ "name": "Kiosk" })).is_err(), "no package yet");
    let services = package(&mut s, "Services", "");
    let desk = package(&mut s, "Desk", &services);
    let before = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Before" }));
    let id = one_step(&mut s, "uml.component.add", json!({ "package": services, "name": "Kiosk" }));
    assert_eq!(s.undo_label(), Some("Add component"));
    let after = run(&mut s, "uml.class.add", json!({ "package": services, "name": "After" }));
    run(&mut s, "uml.use-case.add", json!({ "owner": services, "name": "Lend a book" }));
    let one = json!({
        "id": id, "name": "Kiosk", "description": "", "package": services, "path": ["Library", "Services"],
        "owned_use_cases": [], "offered_use_cases": [],
    });
    assert_eq!(components(&mut s, json!({ "package": services })), [one]);
    kiosk(&mut s, &desk);
    run(&mut s, "uml.component.add", json!({ "package": services, "name": "App" }));
    assert_eq!(listed(&mut s, json!({ "package": services })), ["Library/Services/Kiosk", "Library/Services/App"]);
    assert_eq!(listed(&mut s, json!({})), ["Library/Services/Kiosk", "Library/Services/App", "Library/Services/Desk/Kiosk"]);
    let packages = read(&mut s, "uml.package.list", json!({}));
    let counts: Vec<_> = packages["packages"].as_array().unwrap().iter().map(|p| (p["name"].clone(), p["components"].clone())).collect();
    assert_eq!(counts, [(json!("Library"), json!(0)), (json!("Services"), json!(2)), (json!("Desk"), json!(1))]);
    let st = s.doc();
    let order: Vec<String> = u::order::in_models(st, obj(st, &services)).into_iter().map(|o| archforge_core::name_of(st, o)).collect();
    assert_eq!(order, ["Desk", "Lend a book", "Before", "Kiosk", "After", "App"], "among the classes, in the order made");
    assert!(st.by_uuid(Uuid::parse(&before).unwrap()).is_some() && st.by_uuid(Uuid::parse(&after).unwrap()).is_some());
}

#[test]
fn only_a_package_of_the_models_own_takes_a_component() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let gone = package(&mut s, "Archive", "");
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let access = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let id = kiosk(&mut s, &services);
    let not = |name: &str| Some(Reason::NotA { kind: "package", name: name.into() });
    for (package, says, reason) in [
        (&book, format!("{book} is a class, not a package"), not("Book")),
        (&member, format!("{member} is an actor, not a package"), not("Member")),
        (&access, format!("{access} is a profile, not a package"), not("Access")),
        (&id, format!("{id} is a component, not a package"), not("Kiosk")),
        (&gone, String::new(), Some(Reason::NoElement { id: gone.clone() })),
    ] {
        for (cmd, p) in [
            ("uml.component.add", json!({ "package": package, "name": "App" })),
            ("uml.component.move", json!({ "component": id, "package": package })),
            ("uml.component.list", json!({ "package": package })),
        ] {
            let refused = refusal(&mut s, cmd, p);
            assert!(refused.message.starts_with(&says), "{cmd}: {}", refused.message);
            assert_eq!((refused.key.as_deref(), &refused.reason), (Some("package"), &reason), "{cmd}");
        }
    }
    for (cmd, p) in [
        ("uml.component.rename", json!({ "component": book, "name": "App" })),
        ("uml.component.move", json!({ "component": book, "package": services })),
    ] {
        let refused = refusal(&mut s, cmd, p);
        assert_eq!((refused.key.as_deref(), refused.message), (Some("component"), format!("{book} is a class, not a component")), "{cmd}");
    }
}

#[test]
fn a_components_name_is_its_own_among_its_packages_classifiers() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let taken = |kind: &'static str, name: &str| (Some("name".to_string()), Some(Reason::NameTaken { kind, name: name.into() }));
    let ask = |s: &mut S, cmd: &str, p: Json, says: &str, why: (Option<String>, Option<Reason>)| {
        let refused = refusal(s, cmd, p);
        assert_eq!(refused.message, says, "{cmd}");
        assert_eq!((refused.key, refused.reason), why, "{cmd}");
    };
    let id = kiosk(&mut s, &services);
    let app = run(&mut s, "uml.component.add", json!({ "package": services, "name": "App" }));
    for name in ["", "   "] {
        let blank = (Some("name".to_string()), Some(Reason::NameEmpty));
        ask(&mut s, "uml.component.add", json!({ "package": services, "name": name }), "the name is empty", blank.clone());
        ask(&mut s, "uml.component.rename", json!({ "component": app, "name": name }), "the name is empty", blank);
    }
    for (cmd, p) in [
        ("uml.component.add", json!({ "package": services, "name": "KIOSK" })),
        ("uml.component.rename", json!({ "component": app, "name": "kiosk" })),
    ] {
        ask(&mut s, cmd, p, "there is a component named Kiosk already", taken("component", "Kiosk"));
    }
    for (kind, key, word) in CLASSIFIERS {
        let [there, elsewhere] = [format!("There {kind}"), format!("Elsewhere {kind}")];
        let home = package(&mut s, &elsewhere, "");
        let cmd = |verb: &str| format!("uml.{kind}.{verb}");
        let made = run(&mut s, &cmd("add"), json!({ "package": services, "name": there }));
        let other = run(&mut s, &cmd("add"), json!({ "package": home, "name": "kiosk" }));
        let stands = format!("there is {} {word} named {there} already", if "aeiou".contains(&word[..1]) { "an" } else { "a" });
        let here = "there is a component named Kiosk already";
        let loud = there.to_uppercase();
        ask(&mut s, "uml.component.add", json!({ "package": services, "name": loud }), &stands, taken(word, &there));
        ask(&mut s, "uml.component.rename", json!({ "component": id, "name": loud }), &stands, taken(word, &there));
        ask(&mut s, &cmd("add"), json!({ "package": services, "name": "kiosk" }), here, taken("component", "Kiosk"));
        ask(&mut s, &cmd("rename"), json!({ key: made, "name": "KIOSK" }), here, taken("component", "Kiosk"));
        ask(&mut s, &cmd("move"), json!({ key: other, "package": services }), here, taken("component", "Kiosk"));
        let says = format!("there is {} {word} named kiosk already", if "aeiou".contains(&word[..1]) { "an" } else { "a" });
        ask(&mut s, "uml.component.move", json!({ "component": id, "package": home }), &says, taken(word, "kiosk"));
    }
    let [from, to] = ["From", "To"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let here = "there is a component named Kiosk already";
    ask(&mut s, "uml.association-class.add", json!({ "from": from, "to": to, "name": "Kiosk" }), here, taken("component", "Kiosk"));
    let booking = run(&mut s, "uml.association-class.add", json!({ "from": from, "to": to, "name": "Booking" }));
    ask(&mut s, "uml.association-class.rename", json!({ "association_class": booking, "name": "Kiosk" }), here, taken("component", "Kiosk"));
    let says = "there is an association class named Booking already";
    ask(&mut s, "uml.component.rename", json!({ "component": id, "name": "booking" }), says, taken("association class", "Booking"));
    let nested = run(&mut s, "uml.nested.add", json!({ "owner": from, "kind": "class", "name": "Kiosk" }));
    let refused = refusal(&mut s, "uml.classifier.set-owner", json!({ "classifier": nested, "owner": services }));
    assert_eq!(refused.message, "Services has a component named Kiosk already");
    let owners = read(&mut s, "uml.classifier.owners", json!({ "classifier": nested }));
    let row = owners["owners"].as_array().unwrap().iter().find(|row| row["id"] == json!(services)).unwrap();
    assert_eq!((&row["allowed"], row["reason"].as_str()), (&json!(false), Some(refused.message.as_str())), "the list of owners says so too");
}

#[test]
fn an_actor_a_use_case_a_package_and_a_component_share_a_name() {
    let mut s = session();
    let [first, second] = ["First", "Second"].map(|name| package(&mut s, name, ""));
    kiosk(&mut s, &second);
    for owner in [&first, &second] {
        run(&mut s, "uml.actor.add", json!({ "package": owner, "name": "Kiosk" }));
        run(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": "Kiosk" }));
        package(&mut s, "Kiosk", owner);
        run(&mut s, "uml.object.add", json!({ "package": owner, "name": "Kiosk" }));
    }
    let id = kiosk(&mut s, &first);
    one_step(&mut s, "uml.component.rename", json!({ "component": id, "name": "KIOSK" }));
    assert_eq!(listed(&mut s, json!({})), ["Library/First/KIOSK", "Library/Second/Kiosk"]);
    assert_eq!(s.doc().first_problem_by(u::names::kind), None);
}

#[test]
fn a_component_never_takes_the_name_of_a_built_in_type_in_types() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let [id, app] = ["integer", "App"].map(|name| run(&mut s, "uml.component.add", json!({ "package": services, "name": name })));
    let refused = refusal(&mut s, "uml.package.rename", json!({ "package": services, "name": "Types" }));
    assert!(refused.message.contains("holds a component named integer"), "{}", refused.message);
    assert_eq!(refused.reason, Some(Reason::HoldsBuiltInName { kind: "component", name: "integer".into() }));
    run(&mut s, "uml.attribute.add", json!({ "class": book, "name": "pages", "type": "Integer" }));
    let types = id_of(s.doc(), u::members::types_package(s.doc()).unwrap());
    let reserved = |name: &str| Some(Reason::NameReserved { name: name.into() });
    for (cmd, p, key) in [
        ("uml.component.add", json!({ "package": types, "name": "integer" }), "name"),
        ("uml.component.move", json!({ "component": id, "package": types }), "package"),
    ] {
        let refused = refusal(&mut s, cmd, p);
        assert_eq!((refused.key.as_deref(), refused.reason), (Some(key), reserved("integer")), "{cmd}: {}", refused.message);
    }
    run(&mut s, "uml.component.move", json!({ "component": app, "package": types }));
    assert_eq!(refusal(&mut s, "uml.component.rename", json!({ "component": app, "name": "Real" })).reason, reserved("Real"));
    let inner = package(&mut s, "Inner", &types);
    run(&mut s, "uml.component.move", json!({ "component": id, "package": inner }));
    assert_eq!(refusal(&mut s, "element.remove", json!({ "ids": [inner] })).reason, reserved("integer"));
}

#[test]
fn a_built_in_type_says_which_component_stands_where_it_is_kept() {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let held = u::package::PACKAGED_ELEMENT;
    let types = put(&mut st, root, held, u::PACKAGE, "Types");
    put(&mut st, types, held, u::COMPONENT, "integer");
    let root = id_of(&st, root);
    let mut s = over(st);
    let [book, stock] = ["Book", "Stock"].map(|name| run(&mut s, "uml.class.add", json!({ "package": root, "name": name })));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": stock, "name": "T", "kind": "primitive-type" }));
    let why = Some(Reason::BuiltInTaken { kind: "component", name: "integer".into() });
    for (cmd, p) in [
        ("uml.attribute.add", json!({ "class": book, "name": "pages", "type": "Integer" })),
        ("uml.template-binding.add", json!({ "bound": book, "template": stock, "arguments": { "T": "Integer" } })),
    ] {
        let refused = refusal(&mut s, cmd, p);
        assert!(refused.message.contains("holds a component named integer"), "{cmd}: {}", refused.message);
        assert_eq!(refused.reason, why, "{cmd}");
    }
}

#[test]
fn a_component_is_renamed_and_described_and_keeps_its_id() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let id = kiosk(&mut s, &services);
    let about = "Stands at the door.\n\nLends \u{201c}books\u{201d} at night.";
    one_step(&mut s, "element.describe", json!({ "element": id, "text": about }));
    one_step(&mut s, "uml.component.rename", json!({ "component": id, "name": "Night kiosk" }));
    assert_eq!(s.undo_label(), Some("Rename component"));
    let now = component(&mut s, &id);
    assert_eq!((now["name"].as_str(), now["description"].as_str()), (Some("Night kiosk"), Some(about)));
    let mut again = reopened(&s);
    assert_eq!(component(&mut again, &id), now, "saved and read again");
    let bare = s.doc().alive().count();
    run(&mut s, "element.remove", json!({ "ids": [id] }));
    assert_eq!(s.doc().alive().count(), bare - 2, "its description went with it");
}

struct Shown {
    services: String,
    rooms: String,
    kiosk: String,
    lend: String,
    scan: String,
    back: String,
    diagram: String,
}

fn shown() -> (S, Shown) {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let rooms = package(&mut s, "Rooms", &services);
    let kiosk = kiosk(&mut s, &services);
    let lend = run(&mut s, "uml.use-case.add", json!({ "owner": kiosk, "name": "Lend a book" }));
    let scan = run(&mut s, "uml.use-case.add", json!({ "owner": lend, "name": "Scan the book" }));
    let back = run(&mut s, "uml.use-case.add", json!({ "owner": services, "name": "Return a book" }));
    for goal in [&lend, &back] {
        run(&mut s, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": kiosk }));
    }
    run(&mut s, "element.describe", json!({ "element": kiosk, "text": "Stands at the door." }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": kiosk, "name": "Kiosk goals" }));
    for goal in [&lend, &scan, &back] {
        run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": goal }));
    }
    (s, Shown { services, rooms, kiosk, lend, scan, back, diagram })
}

#[test]
fn a_component_moves_with_all_it_owns_and_offers() {
    let (mut s, f) = shown();
    let before = component(&mut s, &f.kiosk);
    assert_eq!(before["owned_use_cases"], json!([{ "id": f.lend, "name": "Lend a book" }]));
    assert_eq!(names(&before["offered_use_cases"]), ["Lend a book", "Return a book"]);
    let (start, undo) = (picture(s.doc()), s.undo_revision());
    assert_eq!(run(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": f.services })), f.kiosk);
    assert_eq!((picture(s.doc()), s.undo_revision()), (start.clone(), undo), "it is there already");
    one_step(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": f.rooms }));
    assert_eq!((s.undo_label(), s.view().selection.as_slice()), (Some("Move component"), &[obj(s.doc(), &f.kiosk)][..]));
    let after = component(&mut s, &f.kiosk);
    for key in ["id", "name", "description", "owned_use_cases", "offered_use_cases"] {
        assert_eq!(after[key], before[key], "{key}");
    }
    assert_eq!((&after["package"], &after["path"]), (&json!(f.rooms), &json!(["Library", "Services", "Rooms"])));
    let differ = start.iter().zip(&picture(s.doc())).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 2, "the two packages' lists alone");
    let scan = goals(&mut s, json!({ "owner": f.lend }));
    assert_eq!(scan[0]["path"], json!(["Library", "Services", "Rooms", "Kiosk", "Lend a book"]));
    let st = s.doc();
    assert_eq!(archforge_diagram::views_of(st, obj(st, &f.kiosk)).0, [obj(st, &f.diagram)], "its diagram stays its own");
    assert!(u::contexts::is_context(st, obj(st, &f.kiosk)));
    let mut again = reopened(&s);
    assert_eq!(component(&mut again, &f.kiosk), after, "saved and read again");
    assert_eq!(s.doc().first_problem_by(u::names::kind), None);
}

#[test]
fn a_component_goes_with_the_use_cases_it_owns_and_leaves_those_it_offers() {
    let (mut s, f) = shown();
    let note = run(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": f.services, "name": "Services" }));
    for goal in [&f.lend, &f.back] {
        run(&mut s, "diagram.place", json!({ "diagram": note, "element": goal }));
    }
    let along = use_cases::owner_removal(s.doc(), obj(s.doc(), &f.lend), obj(s.doc(), &f.kiosk));
    assert_eq!(along, use_cases::OwnerRemoval::TakesItAlong);
    one_step(&mut s, "element.remove", json!({ "ids": [f.kiosk] }));
    let st = s.doc();
    let left = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).filter(|o| st.is_alive(*o));
    assert_eq!([&f.kiosk, &f.lend, &f.scan, &f.diagram].map(|id| left(id)), [None; 4]);
    assert_eq!(archforge_diagram::views_of(st, obj(st, &f.back)).2.len(), 1, "its figure on the other diagram stays");
    let all = goals(&mut s, json!({}));
    assert_eq!((all.len(), &all[0]["id"], &all[0]["subjects"]), (1, &json!(f.back), &json!([])));
}

#[test]
fn a_package_removed_hands_its_components_up() {
    let (mut s, f) = shown();
    run(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": f.rooms }));
    let taker = run(&mut s, "uml.class.add", json!({ "package": f.services, "name": "kiosk" }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [f.rooms] }));
    assert_eq!(refused.message, "its contents cannot move up: Services has a class named kiosk already");
    assert_eq!(refused.reason, Some(Reason::NameTaken { kind: "class", name: "kiosk".into() }));
    run(&mut s, "element.remove", json!({ "ids": [taker] }));
    let halls = package(&mut s, "Halls", &f.services);
    run(&mut s, "uml.interface.add", json!({ "package": halls, "name": "KIOSK" }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [f.rooms, halls] }));
    assert!(refused.message.contains("a component named Kiosk and an interface named KIOSK"), "{}", refused.message);
    run(&mut s, "uml.actor.add", json!({ "package": f.services, "name": "Kiosk" }));
    let before = component(&mut s, &f.kiosk);
    one_step(&mut s, "element.remove", json!({ "ids": [f.rooms] }));
    let after = component(&mut s, &f.kiosk);
    assert_eq!(after["package"], json!(f.services));
    for key in ["id", "name", "description", "owned_use_cases", "offered_use_cases"] {
        assert_eq!(after[key], before[key], "{key}");
    }
}

#[test]
fn the_use_cases_a_component_offers_are_listed_by_name() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let id = kiosk(&mut s, &services);
    let owners = ["One", "Two", "Three"].map(|name| package(&mut s, name, ""));
    for (owner, name) in owners.iter().zip(["lend", "Return", "Lend"]) {
        let goal = run(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": name }));
        one_step(&mut s, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": id }));
        assert_eq!(goals(&mut s, json!({ "owner": owner }))[0]["subjects"], json!([{ "id": id, "kind": "component", "name": "Kiosk" }]));
    }
    let offered = component(&mut s, &id)["offered_use_cases"].clone();
    assert_eq!(names(&offered), ["lend", "Lend", "Return"]);
    let rows = use_cases::offered(s.doc(), obj(s.doc(), &id));
    let agree = |st: &Store| rows.iter().all(|g| use_cases::subjects(st, *g) == [obj(st, &id)]);
    assert!(agree(s.doc()), "both sides say the same");
    let first = offered[0]["id"].clone();
    one_step(&mut s, "uml.use-case.subject.remove", json!({ "use_case": first, "subject": id }));
    assert_eq!(names(&component(&mut s, &id)["offered_use_cases"]), ["Lend", "Return"]);
}

struct Packaged {
    services: String,
    kiosk: String,
    renew: String,
    inner: String,
}

fn packaged() -> (S, Packaged) {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let services = put(&mut st, root, u::package::PACKAGED_ELEMENT, u::PACKAGE, "Services");
    let kiosk = put(&mut st, services, u::package::PACKAGED_ELEMENT, u::COMPONENT, "Kiosk");
    let renew = put(&mut st, kiosk, u::component::PACKAGED_ELEMENT, USE_CASE, "Renew a loan");
    put(&mut st, kiosk, u::classifier::OWNED_USE_CASE, USE_CASE, "Lend a book");
    let inner = put(&mut st, renew, u::classifier::OWNED_USE_CASE, USE_CASE, "Check the card");
    st.push(renew, u::use_case::SUBJECT, Value::Ref(kiosk)).unwrap();
    let [services, kiosk, renew, inner] = [services, kiosk, renew, inner].map(|o| id_of(&st, o));
    (over(st), Packaged { services, kiosk, renew, inner })
}

#[test]
fn a_use_case_in_a_components_own_contents_is_owned_like_any_other() {
    let (mut s, f) = packaged();
    let owned = |s: &mut S| goals(s, json!({ "owner": f.kiosk })).iter().map(|g| g["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(owned(&mut s), ["Lend a book", "Renew a loan"]);
    assert_eq!(goals(&mut s, json!({})).len(), 3);
    let find = |s: &mut S, id: &str| goals(s, json!({})).into_iter().find(|g| g["id"] == json!(id)).unwrap();
    let renew = find(&mut s, &f.renew);
    assert_eq!(renew["owner"], json!({ "id": f.kiosk, "kind": "component", "name": "Kiosk" }));
    assert_eq!(renew["path"], json!(["Library", "Services", "Kiosk"]));
    assert_eq!(find(&mut s, &f.inner)["path"], json!(["Library", "Services", "Kiosk", "Renew a loan"]));
    assert_eq!(names(&component(&mut s, &f.kiosk)["owned_use_cases"]), ["Lend a book", "Renew a loan"]);
    let st = s.doc();
    let [services, kiosk, goal, inner] = [&f.services, &f.kiosk, &f.renew, &f.inner].map(|id| obj(st, id));
    assert_eq!(
        (nesting::owner_of(st, goal), nesting::home_package(st, goal), nesting::home_package(st, inner)),
        (Some(kiosk), Some(services), Some(services))
    );
    assert_eq!(nesting::owner_chain(st, inner), [kiosk, goal]);
    assert_eq!(nesting::held_within(st, kiosk).len(), 3);
    assert!(use_cases::candidates(st, inner).iter().any(|(o, problem)| *o == goal && problem.is_none()), "it may own others");
    let taken = Some(Reason::NameTaken { kind: "use case", name: "Renew a loan".into() });
    let add = refusal(&mut s, "uml.use-case.add", json!({ "owner": f.kiosk, "name": "renew a loan" }));
    assert_eq!((add.message.as_str(), add.reason), ("Kiosk has a use case named Renew a loan already", taken.clone()));
    let lend = goals(&mut s, json!({ "owner": f.kiosk }))[0]["id"].clone();
    assert_eq!(refusal(&mut s, "uml.use-case.rename", json!({ "use_case": lend, "name": "RENEW A LOAN" })).reason, taken);
    let back = refusal(&mut s, "uml.use-case.rename", json!({ "use_case": f.renew, "name": "lend a book" }));
    assert_eq!(back.reason, Some(Reason::NameTaken { kind: "use case", name: "Lend a book".into() }));
    one_step(&mut s, "uml.use-case.rename", json!({ "use_case": f.renew, "name": "Renew" }));
    assert_eq!(owned(&mut s), ["Lend a book", "Renew"]);
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    run(&mut s, "uml.use-case.move", json!({ "use_case": f.renew, "owner": f.kiosk }));
    assert_eq!((picture(s.doc()), s.undo_revision()), (before, undo), "it is owned by it already");
    let rows = read(&mut s, "uml.use-case.owners", json!({ "use_case": f.renew }));
    assert_eq!(rows["owner"]["id"], json!(f.kiosk));
}

#[test]
fn a_use_case_leaves_a_components_own_contents_and_comes_back_as_owned() {
    let (mut s, f) = packaged();
    let list = |s: &S| s.doc().container(obj(s.doc(), &f.renew)).unwrap().unwrap().1;
    assert_eq!(list(&s), u::component::PACKAGED_ELEMENT);
    one_step(&mut s, "uml.use-case.move", json!({ "use_case": f.renew, "owner": f.services }));
    assert_eq!(goals(&mut s, json!({ "owner": f.kiosk })).len(), 1);
    one_step(&mut s, "uml.use-case.move", json!({ "use_case": f.renew, "owner": f.kiosk }));
    assert_eq!(list(&s), u::classifier::OWNED_USE_CASE, "where a use case made here goes");
    let (mut s, f) = packaged();
    let root = id_of(s.doc(), u::commands::root_package(s.doc()).unwrap());
    run(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": root }));
    assert_eq!(goals(&mut s, json!({ "owner": f.kiosk })).len(), 2, "they go along");
    let removal = |s: &S| use_cases::owner_removal(s.doc(), obj(s.doc(), &f.renew), obj(s.doc(), &f.kiosk));
    assert_eq!(removal(&s), use_cases::OwnerRemoval::TakesItAlong);
    one_step(&mut s, "element.remove", json!({ "ids": [f.renew] }));
    assert_eq!(goals(&mut s, json!({})).len(), 1);
    s.undo().unwrap();
    one_step(&mut s, "element.remove", json!({ "ids": [f.kiosk] }));
    assert!(goals(&mut s, json!({})).is_empty());
}

#[test]
fn a_structure_diagram_shows_no_component_and_one_of_use_cases_is_of_it() {
    let (mut s, f) = shown();
    let classes = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": f.services, "name": "Classes" }));
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": classes, "element": f.kiosk }));
    assert_eq!(refused.reason, Some(Reason::NotShown { name: "Kiosk".into() }));
    assert_eq!(refused.message, "a uml.structure diagram does not show a component");
    let refused = refusal(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": f.kiosk, "name": "Kiosk" }));
    assert!(refused.message.contains("is not of a component"), "{}", refused.message);
    run(&mut s, "uml.component.rename", json!({ "component": f.kiosk, "name": "Night kiosk" }));
    run(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": f.rooms }));
    let listed = read(&mut s, "diagram.list", json!({ "element": f.kiosk }));
    assert_eq!(names(&listed), ["Kiosk goals"], "its diagram survives both");
}

#[test]
fn a_component_types_nothing_and_is_no_class_to_any_reader() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let id = kiosk(&mut s, &services);
    assert_eq!(read(&mut s, "uml.type.list", json!({}))["types"], json!([{ "id": book, "name": "Book" }]));
    assert_eq!(names(&read(&mut s, "uml.class.list", json!({ "package": services }))["classes"]), ["Book"]);
    let refused = refusal(&mut s, "uml.attribute.add", json!({ "class": book, "name": "at", "type": id }));
    assert!(refused.message.contains("is a component, which types nothing; it is a system or a part of one"), "{}", refused.message);
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let offered = read(&mut s, "uml.stereotype.applicable", json!({ "element": id }));
    assert_eq!((&offered["takes"], &offered["stereotypes"]), (&json!(false), &json!([])));
    let st = s.doc();
    let o = obj(st, &id);
    assert!(!u::is_classifier(u::COMPONENT) && !members::is_type(st, o));
    assert!(applications::element_problem(st, o).unwrap().contains("Kiosk is a component, which takes no stereotype"));
    assert_eq!(u::profiles::metaclass_name(st, o), "");
    assert!(!constraints::is_context(st, o) && !constraints::is_constrainable(st, o));
    assert!(!u::commands::classifiers(st, obj(st, &services)).contains(&o));
    assert!(contexts::is_context(st, o), "a component is the context of a use case diagram");
}

#[test]
fn a_command_for_a_class_names_the_component_also_where_there_is_no_class() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let id = kiosk(&mut s, &services);
    for (cmd, p) in [
        ("uml.attribute.add", json!({ "class": id, "name": "at" })),
        ("uml.nested.add", json!({ "owner": id, "kind": "class", "name": "Slot" })),
        ("uml.template-parameter.add", json!({ "classifier": id, "name": "T" })),
    ] {
        let refused = refusal(&mut s, cmd, p);
        assert!(refused.message.contains("is a component, not a class"), "{cmd}: {}", refused.message);
    }
}

#[test]
fn a_skill_for_every_class_aims_at_no_component() {
    let mut s = session();
    let services = package(&mut s, "Services", "");
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let id = kiosk(&mut s, &services);
    for (name, aims) in [("Classes", "class"), ("Everything", "")] {
        run(&mut s, "skill.add", json!({ "subject": services, "name": name, "applies_to": aims, "body": "x" }));
    }
    let mut reaching = |element: &str| {
        let found = read(&mut s, "skill.effective", json!({ "element": element }));
        names(&found["skills"]).into_iter().map(String::from).collect::<Vec<_>>()
    };
    assert_eq!((reaching(&book), reaching(&id)), (vec!["Everything".to_string(), "Classes".into()], vec!["Everything".to_string()]));
}

fn revision(s: &S) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

fn one_of_each() -> (S, String, Vec<(&'static str, String)>) {
    let mut s = session();
    let [services, shop] = ["Services", "Shop"].map(|name| package(&mut s, name, ""));
    let [book, loan, copy, stock, free] =
        ["Book", "Loan", "Copy", "Stock", "Free"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let mut made: Vec<(&'static str, String)> = CLASSIFIERS
        .into_iter()
        .skip(1)
        .map(|(kind, key, _)| (key, run(&mut s, &format!("uml.{kind}.add"), json!({ "package": services, "name": format!("A {kind}") }))))
        .collect();
    let id = kiosk(&mut s, &services);
    let mut put = |key: &'static str, cmd: &str, p: Json| {
        let made_now = run(&mut s, cmd, p);
        made.push((key, made_now.clone()));
        made_now
    };
    put("actor", "uml.actor.add", json!({ "package": services, "name": "Member" }));
    put("use_case", "uml.use-case.add", json!({ "owner": services, "name": "Lend a book" }));
    let kinds = put("kinds", "uml.enumeration.add", json!({ "package": services, "name": "Kinds" }));
    put("literal", "uml.literal.add", json!({ "enumeration": kinds, "name": "Novel" }));
    put("attribute", "uml.attribute.add", json!({ "class": book, "name": "next", "type": book }));
    put("operation", "uml.operation.add", json!({ "class": book, "name": "lend" }));
    let line = put("line", "uml.association.add", json!({ "from": book, "to": loan }));
    put("association", "uml.association.add-nary", json!({ "classes": [book, loan, copy] }));
    put("association_class", "uml.association-class.add", json!({ "name": "Booking", "from": book, "to": loan }));
    put("qualifier", "uml.qualifier.add", json!({ "association": line, "end": 0, "name": "shelf" }));
    let general = put("generalizations", "uml.generalization.add", json!({ "specific": copy, "general": book }));
    put("set", "uml.generalization-set.add", json!({ "generalizations": [general], "name": "by kind" }));
    put("relationship", "uml.dependency.add", json!({ "client": book, "supplier": loan }));
    put("constraint", "uml.constraint.add", json!({ "context": book, "expression": "due" }));
    put("parameter", "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
    put("binding", "uml.template-binding.add", json!({ "bound": free, "template": stock, "arguments": { "T": book } }));
    let profile = put("profile", "uml.profile.add", json!({ "name": "Access" }));
    let entity = put("stereotype", "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class", "Package"] }));
    put("property", "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    let ada = put("object", "uml.object.add", json!({ "package": services, "name": "ada", "classifiers": [book] }));
    let due = put("other", "uml.object.add", json!({ "package": services, "name": "due", "classifiers": [loan] }));
    let eve = put("next", "uml.object.add", json!({ "package": services, "name": "eve", "classifiers": [book] }));
    put("depends", "uml.dependency.add", json!({ "client": services, "supplier": shop }));
    put("link", "uml.link.add", json!({ "association": line, "ends": [ada, due] }));
    put("skill", "skill.add", json!({ "subject": book, "name": "house-style", "body": "x" }));
    let diagram = put("diagram", "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": services, "name": "Classes" }));
    put("node", "diagram.place", json!({ "diagram": diagram, "element": book }));
    put("shown", "diagram.place", json!({ "diagram": diagram, "element": ada }));
    run(&mut s, "uml.slot.set", json!({ "object": ada, "feature": "next", "values": [eve] }));
    let at = revision(&s);
    let import = json!({ "importing_package": services, "imported_package": shop, "visibility": "public", "expected_revision": at });
    run(&mut s, "uml.package-import.add", import);
    run(&mut s, "uml.profile.apply", json!({ "package": services, "profile": profile }));
    run(&mut s, "uml.stereotype.apply", json!({ "element": book, "stereotype": entity }));
    for (keys, id) in [
        (&["package", "parent", "importing_package", "receiving_package"][..], &services),
        (&["imported_package", "merged_package"], &shop),
        (&["class", "from", "client", "general", "classifier", "context", "element", "subject", "type", "of"], &book),
        (&["to", "specific", "bound", "owner", "class_2"], &loan),
        (&["supplier"], &copy),
        (&["template"], &stock),
    ] {
        made.extend(keys.iter().map(|key| (*key, id.clone())));
    }
    made.push(("component", id.clone()));
    (s, id, made)
}

const TAKE_A_COMPONENT: [(&str, &str); 13] = [
    ("view.select", "ids"),
    ("element.remove", "ids"),
    ("element.describe", "element"),
    ("uml.component.rename", "component"),
    ("uml.component.move", "component"),
    ("uml.use-case.add", "owner"),
    ("uml.use-case.move", "owner"),
    ("uml.use-case.list", "owner"),
    ("uml.use-case.subject.add", "subject"),
    ("uml.relationship.list", "class"),
    ("uml.stereotype.applicable", "element"),
    ("uml.stereotype.list-applied", "element"),
    ("skill.effective", "element"),
];

fn beside(s: &mut S, cmd: &str, key: &str, made: &[(&'static str, String)], component: &str) -> Json {
    let of = |key: &str| made.iter().find(|(k, _)| *k == key).unwrap().1.clone();
    match (cmd, key) {
        ("uml.package.move", "package") => json!({ "to": of("imported_package") }),
        ("uml.dependency.add" | "uml.package-import.add" | "uml.package-merge.add", "source" | "target") => {
            json!({ "diagram": of("diagram"), "source": of("node"), "target": of("node"), key: component })
        }
        ("uml.relationship.convert.preview", "survivor") => {
            json!({ "relationship": of("depends"), "target_kind": "package_import", "visibility": "public" })
        }
        ("uml.relationship.convert.apply", "relationship") => {
            let ask = json!({ "relationship": of("depends"), "target_kind": "package_merge" });
            let token = read(s, "uml.relationship.convert.preview", ask)["token"].clone();
            json!({ "target_kind": "package_merge", "token": token })
        }
        ("uml.relationship.reconnect", "other") => json!({ "relationship": of("line") }),
        ("uml.include.add", "included") => json!({ "including": of("use_case") }),
        ("uml.qualifier.add", "type") => json!({ "association": of("line") }),
        ("uml.association.add-nary", "classes") => json!({ "classes": [of("class"), of("to"), component] }),
        ("uml.stereotype.set-value", _) => json!({ "values": ["x"] }),
        ("uml.slot.set", "values") => json!({ "feature": of("attribute"), "values": [component] }),
        ("uml.slot.show-type" | "uml.slot.show-path", "value") => json!({ "feature": of("attribute") }),
        ("uml.link.add", "ends") => json!({ "association": of("line"), "ends": [of("object"), component] }),
        ("uml.link.add", "package") => json!({ "association": of("line"), "ends": [of("object"), of("other")] }),
        ("diagram.add", "element") => json!({ "kind": STRUCTURE_DIAGRAM }),
        ("diagram.connect", "target") => json!({ "source": of("node") }),
        ("diagram.connect", "element") => json!({ "source": of("node"), "target": of("shown") }),
        ("diagram.resize", _) => json!({ "width": 200, "height": 200 }),
        _ => json!({}),
    }
}

#[test]
fn every_command_takes_a_component_for_what_it_is() {
    let (s, _, _) = one_of_each();
    let mut taken = Vec::new();
    let (mut asked, mut elsewhere) = (0, Vec::new());
    for info in s.registry().infos(&s.facts()) {
        let names_an_id = |meaning: &str| meaning.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word == "id" || word == "ids");
        for tried in info.params.iter().filter(|d| ["string", "array"].contains(&d.kind) && names_an_id(&d.meaning)) {
            let (mut s, id, made) = one_of_each();
            let of = |key: &str| made.iter().find(|(k, _)| *k == key).map(|(_, id)| id.clone());
            let mut p = json!({});
            for d in &info.params {
                let needed = d.default.is_none() && !d.optional;
                let wrapped = |id: String| if d.kind == "array" { json!([id]) } else { json!(id) };
                let given = match (d.key.as_str(), of(&d.key)) {
                    (key, _) if key == tried.key => wrapped(id.clone()),
                    ("expected_revision", _) => revision(&s),
                    _ if !needed => continue,
                    (_, Some(id)) => wrapped(id),
                    _ => match d.kind {
                        "string" => json!(d.choices.first().map_or("Fresh", String::as_str)),
                        "array" => json!([]),
                        "object" => json!({}),
                        "bool" => json!(false),
                        _ => json!(0),
                    },
                };
                p[&d.key] = given;
            }
            for (key, value) in beside(&mut s, info.id, &tried.key, &made, &id).as_object().unwrap() {
                p[key] = value.clone();
            }
            asked += 1;
            match s.execute(info.id, &p) {
                Ok(_) => taken.push((info.id, tried.key.clone())),
                Err(e) => {
                    let said = e.to_string();
                    let names_it = [id.as_str(), "Kiosk", "a component"].iter().any(|word| said.contains(word));
                    if !names_it {
                        elsewhere.push(format!("{} {}: {said}", info.id, tried.key));
                    }
                }
            }
        }
    }
    assert!(elsewhere.is_empty(), "refused for something else:\n{}", elsewhere.join("\n"));
    let mut wanted = TAKE_A_COMPONENT.map(|(cmd, key)| (cmd, key.to_string()));
    taken.sort();
    wanted.sort();
    assert_eq!(taken, wanted);
    assert!(asked > 150, "{asked}");
}

#[test]
fn no_relationship_is_made_with_a_component_and_each_refusal_gives_one_true_reason() {
    let (mut s, id, made) = one_of_each();
    let of = |key: &str| made.iter().find(|(k, _)| *k == key).unwrap().1.clone();
    let [actor, goal, book, line, nary] = ["actor", "use_case", "class", "line", "association"].map(of);
    let other = run(&mut s, "uml.component.add", json!({ "package": of("package"), "name": "Scanner" }));
    let takes_part = run(&mut s, "uml.association.add", json!({ "from": actor, "to": goal }));
    let moved = |relationship: &str, end: &str| json!({ "relationship": relationship, "end": end, "class": id });
    let only_an_actor_with_a_goal = Some(Reason::Participation(ParticipationRule::OnlyActorWithGoal));
    let mut asked = vec![("uml.relationship.reconnect", moved(&takes_part, "source")), ("uml.relationship.reconnect", moved(&takes_part, "target"))];
    for end in [&actor, &goal] {
        for kind in ["association", "directed", "composition"] {
            asked.push(("uml.association.add", json!({ "from": end, "to": id, "kind": kind })));
            asked.push(("uml.association.add", json!({ "from": id, "to": end, "kind": kind })));
        }
    }
    for (cmd, p) in asked {
        let refused = refusal(&mut s, cmd, p.clone());
        assert_eq!(refused.reason, only_an_actor_with_a_goal, "{cmd} {p}");
        assert!(refused.message.contains(&format!("{id} is a component")), "{}", refused.message);
        assert!(
            refused.message.contains("UML allows their association, but Archforge associates an actor only with a use case"),
            "{}",
            refused.message
        );
    }
    for (cmd, p) in [
        ("uml.association.add", json!({ "from": id, "to": book })),
        ("uml.association.add", json!({ "from": book, "to": id })),
        ("uml.association.add", json!({ "from": id, "to": other })),
        ("uml.relationship.reconnect", moved(&line, "source")),
        ("uml.relationship.reconnect", moved(&line, "target")),
        ("uml.association.add-end", json!({ "association": nary, "class": id })),
        ("uml.association.reconnect-end", json!({ "association": nary, "end": 0, "class": id })),
    ] {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(refused.message.contains(&format!("{id} is a component, not a class")), "{cmd} {p}: {}", refused.message);
    }
    let booking = of("association_class");
    for (cmd, p) in [
        ("uml.association-class.add", json!({ "from": id, "to": book })),
        ("uml.association-class.add", json!({ "from": actor, "to": id })),
        ("uml.association-class.add", json!({ "from": id, "to": goal })),
        ("uml.relationship.reconnect", moved(&booking, "source")),
        ("uml.relationship.reconnect", moved(&booking, "target")),
    ] {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(matches!(refused.reason, Some(Reason::WrongEnd { relationship: "association class", .. })), "{cmd} {p}: {:?}", refused.reason);
    }
}

#[test]
fn an_actor_takes_part_in_the_use_cases_of_a_component() {
    let (mut s, f) = shown();
    let member = run(&mut s, "uml.actor.add", json!({ "package": f.rooms, "name": "Member" }));
    let lines = [&f.lend, &f.scan].map(|goal| one_step(&mut s, "uml.association.add", json!({ "from": goal, "to": member })));
    let offered = one_step(&mut s, "uml.association.add", json!({ "from": member, "to": f.back }));
    let home = |s: &S, line: &str| s.doc().container(obj(s.doc(), line)).unwrap().unwrap().0;
    assert_eq!(lines.each_ref().map(|line| home(&s, line)), [obj(s.doc(), &f.services); 2], "the package around the component");
    let whole = |s: &mut S| read(s, "uml.relationship.list", json!({ "class": member }))["relationships"].clone();
    let before = whole(&mut s);
    one_step(&mut s, "uml.component.move", json!({ "component": f.kiosk, "package": f.rooms }));
    one_step(&mut s, "uml.component.rename", json!({ "component": f.kiosk, "name": "Terminal" }));
    assert_eq!(whole(&mut s), before, "a component moved and renamed changes nothing about them");
    one_step(&mut s, "element.remove", json!({ "ids": [f.kiosk] }));
    let left: Vec<Json> = whole(&mut s).as_array().unwrap().iter().map(|r| r["id"].clone()).collect();
    assert_eq!(left, [json!(offered)], "those of the use cases it owned go with it");
}

#[test]
fn what_has_no_relationships_is_told_all_that_has() {
    let (mut s, f) = shown();
    for class in [&f.kiosk, &f.lend] {
        read(&mut s, "uml.relationship.list", json!({ "class": class }));
    }
    let object = run(&mut s, "uml.object.add", json!({ "package": f.services, "name": "don" }));
    let taken = "a class, an interface, an enumeration, a data type, a primitive type, an association class, an actor, a use case or a component";
    for (other, is) in [(&object, "an object"), (&f.services, "a package")] {
        let refused = s.execute("uml.relationship.list", &json!({ "class": other })).unwrap_err().to_string();
        assert!(refused.contains(&format!("{other} is {is}, not {taken}")), "{refused}");
    }
}

#[test]
fn every_text_names_all_the_kinds_that_share_a_packages_names() {
    let s = session();
    let list = "(classes, interfaces, enumerations, data types, primitive types, association classes and components)";
    let texts: Vec<(&str, String)> =
        s.registry().infos(&s.facts()).into_iter().flat_map(|info| info.params.into_iter().map(move |d| (info.id, d.meaning))).collect();
    let naming: Vec<_> = texts.iter().filter(|(_, text)| text.contains("classifiers (classes")).collect();
    assert!(naming.len() > 18, "{}", naming.len());
    for (cmd, text) in naming {
        assert!(text.contains(&format!("classifiers {list}")), "{cmd}: {text}");
    }
}
