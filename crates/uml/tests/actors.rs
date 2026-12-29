//! Actors through the engine (AR-1071, AR-1072, AR-1073): an actor added to a package, renamed, moved, described,
//! listed and removed, each change one undo step that keeps its id; its name told apart from the
//! package's other actors whatever the case, never from its classes, on a rename, on a move and when a
//! nested package hands it up; and refused, as an actor, wherever a type, a classifier, an owner, a constrained element, a skill's
//! subject or a stereotype's element is asked for, which offers it in no list. And its figures on use case
//! diagrams: the same actor on several, each figure with a place, a size and a look of its own.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::{ACTOR, ACTOR_SIZE, ALONE, PACKAGE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, applications, constraints, contexts, members, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// A store over the core, the diagrams and UML, its ids counted up from `start`.
fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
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

/// A session over a store with the project's Model, named Library, and no package yet.
fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Runs `cmd`, which must succeed, and gives its answer.
fn read(s: &mut S, cmd: &str, p: Json) -> Json {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    read(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

/// Every live object with its class and stored values.
fn picture(st: &Store) -> Vec<String> {
    let u = st.universe();
    let stored = |o: Obj| u.info(st.class_of(o).unwrap()).unwrap().stored.clone();
    st.alive().map(|o| format!("{o:?} {:?}", stored(o).iter().map(|p| (st.list(o, *p).ok(), st.get(o, *p).ok())).collect::<Vec<_>>())).collect()
}

/// The refusal of `cmd`, which changes neither the model nor its history.
fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused by its own rules") };
    assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
    assert_eq!(s.undo_revision(), undo, "{cmd} {p} left the history as it was");
    error
}

/// The element with the id `id`.
fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The actors `uml.actor.list` gives for `package`, or for the whole model, each as its path and name.
fn listed(s: &mut S, package: Option<&str>) -> Vec<String> {
    let p = package.map_or(json!({}), |package| json!({ "package": package }));
    let answer = read(s, "uml.actor.list", p);
    let word = |v: &Json| v.as_str().unwrap().to_string();
    let named = |a: &Json| a["path"].as_array().unwrap().iter().map(word).chain([word(&a["name"])]).collect::<Vec<_>>().join("/");
    answer["actors"].as_array().unwrap().iter().map(named).collect()
}

/// An actor of `name` is taken in the package: what a second one, a rename and a hand-up say.
fn taken(name: &str) -> Option<Reason> {
    Some(Reason::NameTaken { kind: "actor", name: name.into() })
}

/// An actor added is listed for its package with its id, name, package and path, and a package
/// counts its own; a package's list leaves out the actors of the packages it holds, which the list
/// without a package gives too.
#[test]
fn an_actor_is_added_to_a_package_and_listed_with_its_path() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    assert_eq!(s.undo_label(), Some("Add actor"));
    let one = json!({ "id": member, "name": "Member", "description": "", "package": services, "path": ["Library", "Services"] });
    assert_eq!(read(&mut s, "uml.actor.list", json!({ "package": services })), json!({ "actors": [one] }));
    run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Librarian" }));
    run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Courier" }));
    assert_eq!(listed(&mut s, Some(&services)), ["Library/Services/Member", "Library/Services/Courier"]);
    assert_eq!(listed(&mut s, None), ["Library/Services/Member", "Library/Services/Courier", "Library/Services/Desk/Librarian"]);
    let packages = read(&mut s, "uml.package.list", json!({}));
    let counts: Vec<_> = packages["packages"].as_array().unwrap().iter().map(|p| (p["name"].clone(), p["actors"].clone())).collect();
    assert_eq!(counts, [(json!("Library"), json!(0)), (json!("Services"), json!(2)), (json!("Desk"), json!(1))]);
}

/// A list that may be asked for the whole model is empty where the model holds nothing yet, as the list of
/// packages is, so an agent can ask before it adds anything. One asked for a package or a classifier that is
/// not there is refused, naming it.
#[test]
fn a_list_of_the_whole_model_is_empty_in_an_empty_model() {
    let mut s = session();
    let gone = Uuid::v7(1, [7; 10]).to_string();
    for (cmd, key, of) in [
        ("uml.actor.list", "actors", "package"),
        ("uml.link.list", "links", "package"),
        ("uml.generalization-set.list", "sets", "of"),
        ("uml.object.findings", "findings", "package"),
    ] {
        let answer = read(&mut s, cmd, json!({}));
        assert_eq!(answer[key], json!([]), "{cmd}: {answer}");
        assert!(answer.get("next_cursor").is_none_or(Json::is_null), "{cmd}: {answer}");
        let refused = refusal(&mut s, cmd, json!({ of: gone }));
        assert_eq!((refused.key.as_deref(), refused.reason), (Some(of), Some(Reason::NoElement { id: gone.clone() })), "{cmd}");
    }
}

/// An actor needs a package that is there: without one, in one that is gone and in what is no
/// package it is refused, and no root package is made for it.
#[test]
fn an_actor_needs_a_package() {
    let mut s = session();
    assert!(s.execute("uml.actor.add", &json!({ "name": "Member" })).is_err(), "no package yet");
    assert!(s.doc().alive().all(|o| s.doc().class_of(o).unwrap() != PACKAGE), "and none made");
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let without = |s: &mut S, cmd: &str| s.execute(cmd, &json!({ "name": "Member" })).unwrap_err().to_string().replace(cmd, "");
    let (actor, class) = (without(&mut s, "uml.actor.add"), without(&mut s, "uml.class.add"));
    assert!(actor.contains("package"), "{actor}");
    assert_eq!(actor, class, "said as for a class");
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let refused = refusal(&mut s, "uml.actor.add", json!({ "package": book, "name": "Member" }));
    assert_eq!((refused.key.as_deref(), refused.reason), (Some("package"), Some(Reason::NotA { kind: "package", name: "Book".into() })));
    run(&mut s, "element.remove", json!({ "ids": [services] }));
    let refused = refusal(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    assert_eq!((refused.key.as_deref(), refused.reason), (Some("package"), Some(Reason::NoElement { id: services })));
    assert_eq!(listed(&mut s, None), Vec::<String>::new());
}

/// Two actors of one package never share a name, whatever the case, and none is without one, when
/// they are added and when they are renamed; actors of two packages may, and so may an actor and a
/// class, in either order. A rename that changes only the case of the actor's own name is taken.
#[test]
fn an_actors_name_is_its_own_among_its_packages_actors() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let loans = run(&mut s, "uml.package.add", json!({ "name": "Loans" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let guest = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Guest" }));
    for name in ["", "   "] {
        let blank = (String::from("the name is empty"), Some(Reason::NameEmpty));
        let added = refusal(&mut s, "uml.actor.add", json!({ "package": services, "name": name }));
        assert_eq!((added.message, added.reason), blank, "{name:?}");
        let renamed = refusal(&mut s, "uml.actor.rename", json!({ "actor": guest, "name": name }));
        assert_eq!((renamed.message, renamed.reason), blank, "{name:?}");
    }
    for name in ["Member", "member"] {
        let added = refusal(&mut s, "uml.actor.add", json!({ "package": services, "name": name }));
        assert_eq!((added.message.as_str(), added.reason), ("there is an actor named Member already", taken("Member")));
        assert_eq!(refusal(&mut s, "uml.actor.rename", json!({ "actor": guest, "name": name })).reason, taken("Member"));
    }
    run(&mut s, "uml.actor.add", json!({ "package": loans, "name": "Member" }));
    run(&mut s, "uml.class.add", json!({ "package": services, "name": "Member" }));
    run(&mut s, "uml.class.add", json!({ "package": loans, "name": "Clerk" }));
    run(&mut s, "uml.actor.add", json!({ "package": loans, "name": "Clerk" }));
    run(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "MEMBER" }));
    assert_eq!(listed(&mut s, None), ["Library/Services/MEMBER", "Library/Services/Guest", "Library/Loans/Member", "Library/Loans/Clerk"]);
}

/// Adding, renaming and removing an actor are one undo step each; undone and redone it is the same
/// actor by its id, and so it is in the project saved and opened again.
#[test]
fn an_actor_keeps_its_id_through_undo_redo_and_reopening() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    run(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
    run(&mut s, "element.remove", json!({ "ids": [member] }));
    let now = |s: &mut S| {
        let actors = read(s, "uml.actor.list", json!({ "package": services }))["actors"].clone();
        actors
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["id"].as_str().unwrap().to_string(), a["name"].as_str().unwrap().to_string()))
            .collect::<Vec<_>>()
    };
    let named = |name: &str| vec![(member.clone(), name.to_string())];
    let steps = [named("Reader"), named("Member"), vec![]];
    for step in &steps {
        s.undo().unwrap();
        assert_eq!(&now(&mut s), step);
    }
    for step in steps.iter().rev().skip(1).chain([&vec![]]) {
        s.redo().unwrap();
        assert_eq!(&now(&mut s), step);
    }
    s.undo().unwrap();
    let opened = reopened(&s);
    let opened = opened.doc();
    let actor = obj(opened, &member);
    assert_eq!((opened.class_of(actor).unwrap(), archforge_core::name_of(opened, actor)), (ACTOR, "Reader".to_string()));
}

/// An actor that is gone is neither renamed nor removed, and an id of something else is no actor's.
#[test]
fn an_actor_that_is_gone_is_refused() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let book = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Book" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    run(&mut s, "element.remove", json!({ "ids": [member] }));
    let gone = Some(Reason::NoElement { id: member.clone() });
    assert_eq!(refusal(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "Reader" })).reason, gone);
    assert!(refusal(&mut s, "element.remove", json!({ "ids": [member] })).message.contains(&member));
    let refused = refusal(&mut s, "uml.actor.rename", json!({ "actor": book, "name": "Reader" }));
    assert_eq!(refused.message, format!("{book} is a class, not an actor"));
}

/// A nested package removed moves its actors up to the package around it, undone with it. It stays
/// while that package has an actor of the same name, or another package removed with it hands one
/// up, and the refusal names the actor; a class of that name is in nobody's way. A package with no
/// parent takes its actors along.
#[test]
fn a_package_removed_hands_its_actors_up() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let branch = run(&mut s, "uml.package.add", json!({ "name": "Branch", "parent": services }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    run(&mut s, "uml.class.add", json!({ "package": services, "name": "Member" }));
    let above = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "member" }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [desk] }));
    assert_eq!(
        (refused.message.as_str(), refused.reason),
        ("its contents cannot move up: Services has an actor named member already", taken("member"))
    );
    run(&mut s, "element.remove", json!({ "ids": [above] }));
    run(&mut s, "uml.actor.add", json!({ "package": branch, "name": "MEMBER" }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [desk, branch] }));
    assert!(refused.message.contains("an actor named Member and an actor named MEMBER"), "{}", refused.message);
    assert_eq!(refused.reason, taken("Member"));
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [desk] }));
    assert_eq!(listed(&mut s, Some(&services)), ["Library/Services/Member"]);
    assert_eq!(s.doc().uuid(archforge_uml::actors::actors(s.doc(), obj(s.doc(), &services))[0]).unwrap().to_string(), member);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings the package and its actor back");
}

/// What the project saves of the model of `s`, opened again in a session of its own.
fn reopened(s: &S) -> S {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut opened = store(1_000);
    rows::restore(&mut opened, &saved, &tables, &junctions).unwrap();
    Session::with_view(registry().unwrap(), opened, 1, Options::default(), ProjectView::new(ALONE))
}

/// The actor `id` as `uml.actor.list` gives it: its package, its name and its description.
fn actor(s: &mut S, id: &str) -> [String; 3] {
    let all = read(s, "uml.actor.list", json!({}))["actors"].clone();
    let found: Vec<&Json> = all.as_array().unwrap().iter().filter(|a| a["id"] == json!(id)).collect();
    let [one] = found[..] else { panic!("{id} is listed once: {all}") };
    ["package", "name", "description"].map(|key| one[key].as_str().unwrap().to_string())
}

/// `case:owner-changed`: a move puts the actor into the other package, however deep, under the id, the
/// name and the description it had, and changes nothing else; one undo step, there after reopening, and
/// selected. The other package may hold a class and a package of its name. A move into the package it is
/// in changes nothing and keeps no step.
#[test]
fn an_actor_moves_to_another_package_and_stays_the_same_actor() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let night = run(&mut s, "uml.package.add", json!({ "name": "Night", "parent": desk }));
    run(&mut s, "uml.class.add", json!({ "package": night, "name": "Member" }));
    run(&mut s, "uml.package.add", json!({ "name": "Member", "parent": night }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Courier" }));
    let about = "A reader with a library account.\nBorrows books.";
    run(&mut s, "element.describe", json!({ "element": member, "text": about }));
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": services }));
    assert_eq!((picture(s.doc()), s.undo_revision()), (before.clone(), undo), "it is there already");
    assert_eq!(run(&mut s, "uml.actor.move", json!({ "actor": member, "package": night })), member);
    let moved = [night.clone(), "Member".to_string(), about.to_string()];
    assert_eq!((actor(&mut s, &member), s.undo_label()), (moved.clone(), Some("Move actor")));
    assert_eq!(listed(&mut s, None), ["Library/Services/Courier", "Library/Services/Desk/Night/Member"]);
    assert_eq!(s.view().selection, [obj(s.doc(), &member)]);
    let after = picture(s.doc());
    let differ = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert_eq!((before.len(), after.len(), differ), (before.len(), before.len(), 2), "the two packages' lists alone");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
    s.redo().unwrap();
    assert_eq!(actor(&mut reopened(&s), &member), moved);
}

/// `case:owner-has-the-name`, `case:owner-removed` and what is no package: the move is refused, names the
/// package's own actor, says what the id is of, or that nothing has it, and the actor stays. An actor that
/// is gone moves nowhere, and one renamed in the way of the clash moves.
#[test]
fn an_actor_stays_where_it_is_when_a_package_cannot_take_it() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let loans = run(&mut s, "uml.package.add", json!({ "name": "Loans" }));
    let gone = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    let book = run(&mut s, "uml.class.add", json!({ "package": loans, "name": "Book" }));
    let access = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let theirs = run(&mut s, "uml.actor.add", json!({ "package": loans, "name": "MEMBER" }));
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let to = |package: &str| json!({ "actor": member, "package": package });
    let refused = refusal(&mut s, "uml.actor.move", to(&loans));
    assert_eq!((refused.message.as_str(), refused.reason), ("there is an actor named MEMBER already", taken("MEMBER")));
    let not = |name: &str| Some(Reason::NotA { kind: "package", name: name.into() });
    let none = Some(Reason::NoElement { id: gone.clone() });
    for (package, says, reason) in [
        (&book, format!("{book} is a class, not a package"), not("Book")),
        (&access, format!("{access} is a profile, not a package"), not("Access")),
        (&theirs, format!("{theirs} is an actor, not a package"), not("MEMBER")),
        (&member, format!("{member} is an actor, not a package"), not("Member")),
        (&gone, String::new(), none.clone()),
    ] {
        let refused = refusal(&mut s, "uml.actor.move", to(package));
        assert!(refused.message.starts_with(&says), "{}", refused.message);
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("package"), reason));
    }
    let refused = refusal(&mut s, "uml.actor.move", json!({ "actor": book, "package": services }));
    assert_eq!((refused.key.as_deref(), refused.message), (Some("actor"), format!("{book} is a class, not an actor")));
    assert!(s.execute("uml.actor.move", &json!({ "actor": member })).is_err(), "no package named");
    assert_eq!(actor(&mut s, &member)[0], services);
    run(&mut s, "uml.actor.rename", json!({ "actor": theirs, "name": "Lender" }));
    run(&mut s, "uml.actor.move", to(&loans));
    assert_eq!(listed(&mut s, Some(&loans)), ["Library/Loans/Lender", "Library/Loans/Member"]);
    run(&mut s, "element.remove", json!({ "ids": [member] }));
    assert_eq!(refusal(&mut s, "uml.actor.move", to(&services)).reason, Some(Reason::NoElement { id: member }));
}

/// `case:actor-description`: an actor is described as a class is, in several lines, changed, emptied and
/// undone, each one step, and has its words after reopening; one that is no description is refused and the
/// old one stays. It goes up with its actor when the package around it is removed, and goes with the actor.
#[test]
fn an_actor_is_described_and_keeps_its_words_wherever_it_goes() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    let bare = s.doc().alive().count();
    let describe = |text: &str| json!({ "element": member, "text": text });
    let about = "A reader with a library account.\n\nBorrows \u{201c}books\u{201d}, returns them.";
    run(&mut s, "element.describe", describe("A reader"));
    run(&mut s, "element.describe", describe(about));
    for wrong in [" A reader", "A\u{7}reader", "x".repeat(4097).as_str()] {
        assert_eq!(refusal(&mut s, "element.describe", describe(wrong)).key.as_deref(), Some("text"));
    }
    assert_eq!(actor(&mut reopened(&s), &member)[2], about);
    s.undo().unwrap();
    assert_eq!(actor(&mut s, &member)[2], "A reader");
    s.redo().unwrap();
    run(&mut s, "element.remove", json!({ "ids": [desk] }));
    assert_eq!(actor(&mut s, &member), [services.clone(), "Member".to_string(), about.to_string()]);
    run(&mut s, "element.describe", describe(""));
    assert_eq!((actor(&mut s, &member)[2].as_str(), s.doc().alive().count()), ("", bare - 1), "no comment is left, and Desk went");
    s.undo().unwrap();
    assert_eq!(actor(&mut s, &member)[2], about);
    run(&mut s, "element.remove", json!({ "ids": [member] }));
    assert_eq!(s.doc().alive().count(), bare - 2, "its description went with it");
}

/// An actor is no type: `uml.type.list` leaves it out, and an attribute, a parameter, a return value
/// and a qualifier refuse it, saying that an actor types nothing; the class beside it that has its
/// name stays one.
#[test]
fn an_actor_types_nothing() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let class = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Member" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let types = read(&mut s, "uml.type.list", json!({}));
    assert_eq!(types["types"], json!([{ "id": class, "name": "Member" }]));
    assert!(!members::is_type(s.doc(), obj(s.doc(), &member)));
    let of = run(&mut s, "uml.attribute.add", json!({ "class": class, "name": "of", "type": class }));
    let line = run(&mut s, "uml.association.add", json!({ "from": class, "to": class }));
    let asked = [
        ("uml.attribute.add", json!({ "class": class, "name": "holder", "type": member }), "type"),
        ("uml.attribute.set", json!({ "attribute": of, "type": member }), "type"),
        ("uml.operation.add", json!({ "class": class, "name": "lend", "parameters": [{ "name": "to", "type": member }] }), "parameters"),
        ("uml.operation.add", json!({ "class": class, "name": "holder", "returns": member }), "returns"),
        ("uml.qualifier.add", json!({ "association": line, "end": 0, "name": "holder", "type": member }), "type"),
    ];
    for (cmd, p, key) in asked {
        let refused = refusal(&mut s, cmd, p);
        assert_eq!(refused.key.as_deref(), Some(key), "{cmd}: {}", refused.message);
        assert!(refused.message.contains("is an actor, which types nothing"), "{cmd}: {}", refused.message);
    }
}

/// Every command that asks for a classifier, or for what else an actor is not, refuses one and says
/// that it is an actor, and changes nothing; what the pickers ask before they offer an element says
/// no as well.
#[test]
fn an_actor_is_refused_as_an_actor_where_something_else_is_asked() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [book, loan, copy] = ["Book", "Loan", "Copy"].map(|name| run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    let contract = run(&mut s, "uml.interface.add", json!({ "package": services, "name": "Lendable" }));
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
        ("uml.object.add", json!({ "package": services, "name": "bo", "classifiers": [actor] })),
        ("uml.object.set", json!({ "object": object, "classifiers": [actor] })),
        ("uml.object.instances", json!({ "classifier": actor })),
        ("uml.template-parameter.add", json!({ "classifier": actor, "name": "T" })),
        ("uml.template-parameter.add", json!({ "classifier": loan, "name": "U", "constraint": actor })),
        ("uml.template-parameter.add", json!({ "classifier": loan, "name": "U", "default": actor })),
        ("uml.template-binding.add", json!({ "bound": actor, "template": loan })),
        ("uml.template-binding.add", json!({ "bound": copy, "template": loan, "arguments": { "T": actor } })),
        ("uml.constraint.add", json!({ "context": actor, "expression": "x" })),
        ("uml.constraint.add", json!({ "context": book, "expression": "x", "constrained": [actor] })),
        ("uml.constraint.set", json!({ "constraint": rule, "constrained": [book, actor] })),
        ("uml.nested.add", json!({ "owner": actor, "name": "Card" })),
        ("uml.classifier.set-owner", json!({ "classifier": actor, "owner": book })),
        ("uml.classifier.set-owner", json!({ "classifier": book, "owner": actor })),
        ("uml.classifier.set", json!({ "classifier": actor, "visibility": "private", "expected_revision": at })),
        ("uml.generalization.add", json!({ "specific": actor, "general": book })),
        ("uml.generalization.add", json!({ "specific": book, "general": actor })),
        ("uml.association.add", json!({ "from": actor, "to": book })),
        ("uml.association.add", json!({ "from": book, "to": actor })),
        ("uml.association.add-nary", json!({ "classes": [book, loan, actor] })),
        ("uml.association.add-end", json!({ "association": nary, "class": actor })),
        ("uml.association.reconnect-end", json!({ "association": nary, "end": 0, "class": actor })),
        ("uml.association-class.add", json!({ "from": book, "to": actor })),
        ("uml.dependency.add", json!({ "client": actor, "supplier": book })),
        ("uml.dependency.add", json!({ "client": book, "supplier": actor })),
        ("uml.realization.add", json!({ "class": actor, "interface": contract })),
        ("uml.realization.add", json!({ "class": book, "interface": actor })),
        ("uml.relationship.reconnect", json!({ "relationship": general, "end": "target", "class": actor, "expected_revision": at })),
        ("uml.relationship.reconnect", json!({ "relationship": uses, "end": "source", "class": actor, "expected_revision": at })),
        ("uml.relationship.reconnect", json!({ "relationship": realizes, "end": "source", "class": actor, "expected_revision": at })),
        ("uml.relationship.list", json!({ "class": actor })),
        ("uml.generalization-set.list", json!({ "of": actor })),
        ("uml.generalization-set.add", json!({ "generalizations": [actor], "name": "by kind" })),
        ("uml.class.get", json!({ "class": actor })),
        ("uml.class.set", json!({ "class": actor, "abstract": true })),
        ("uml.class.rename", json!({ "class": actor, "name": "Reader" })),
        ("uml.stereotype.apply", json!({ "element": actor, "stereotype": entity })),
    ];
    for (cmd, p) in asked {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(refused.message.contains("is an actor"), "{cmd} {p}: {}", refused.message);
    }
    let refused = refusal(&mut s, "skill.add", json!({ "subject": actor, "name": "house-style", "body": "x" }));
    assert!(refused.message.contains("a skill cannot sit on Actor"), "{}", refused.message);
    let applicable = read(&mut s, "uml.stereotype.applicable", json!({ "element": actor }));
    assert_eq!(applicable["takes"], json!(false));
    let st = s.doc();
    let actor = obj(st, &actor);
    assert!(applications::element_problem(st, actor).unwrap().contains("Member is an actor"));
    assert!(!constraints::is_context(st, actor) && !constraints::is_constrainable(st, actor));
    assert!(contexts::problem(st, actor).is_some(), "an actor is no context of a use case diagram");
}

/// In a model that has actors and nothing else yet, a command that asks for a classifier still refuses
/// an actor as the actor it is, and not with what the model lacks. Before the first actor it says what
/// the model lacks.
#[test]
fn an_actor_is_refused_as_an_actor_before_there_is_a_class() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let asked = |a: &str, b: &str, at: &Json| {
        [
            ("uml.class.set", json!({ "class": a, "abstract": true })),
            ("uml.class.get", json!({ "class": a })),
            ("uml.attribute.add", json!({ "class": a, "name": "id" })),
            ("uml.operation.add", json!({ "class": a, "name": "lend" })),
            ("uml.literal.add", json!({ "enumeration": a, "name": "Student" })),
            ("uml.classifier.set", json!({ "classifier": a, "visibility": "private", "expected_revision": at })),
            ("uml.association.add", json!({ "from": a, "to": b })),
            ("uml.association.add-nary", json!({ "classes": [a, b, a] })),
            ("uml.association-class.add", json!({ "from": a, "to": b })),
            ("uml.generalization.add", json!({ "specific": b, "general": a })),
            ("uml.realization.add", json!({ "class": b, "interface": a })),
            ("uml.nested.add", json!({ "owner": a, "name": "Card" })),
            ("uml.nested.list", json!({ "owner": a })),
            ("uml.classifier.set-owner", json!({ "classifier": a, "owner": b })),
            ("uml.classifier.owners", json!({ "classifier": a })),
            ("uml.template-parameter.add", json!({ "classifier": a, "name": "T" })),
        ]
    };
    let revision = |s: &S| json!({ "history": s.token().history, "revision": s.token().revision });
    let at = revision(&s);
    for (cmd, p) in asked(&services, &services, &at) {
        let refused = s.execute(cmd, &p).unwrap_err();
        assert!(matches!(refused, EngineError::Disabled { .. }), "{cmd} {p}: {refused}");
    }
    let [member, student] = ["Member", "Student member"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": services, "name": name })));
    let at = revision(&s);
    let packaged = [
        ("uml.dependency.add", json!({ "client": student, "supplier": member })),
        ("uml.relationship.list", json!({ "class": member })),
        ("uml.generalization-set.list", json!({ "of": member })),
        ("uml.object.add", json!({ "package": services, "name": "ada", "classifiers": [member] })),
        ("uml.constraint.add", json!({ "context": member, "expression": "x" })),
    ];
    for (cmd, p) in asked(&member, &student, &at).into_iter().chain(packaged) {
        let refused = refusal(&mut s, cmd, p.clone());
        assert!(refused.message.contains("is an actor"), "{cmd} {p}: {}", refused.message);
    }
}

/// A use case diagram named `name` of `of`.
fn use_case_diagram(s: &mut S, of: &str, name: &str) -> String {
    run(s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }))
}

/// The nodes of the diagram `d` as `diagram.get` gives them, by the id of the element each shows, a note
/// by its text.
fn nodes(s: &mut S, d: &str) -> std::collections::BTreeMap<String, Json> {
    let got = read(s, "diagram.get", json!({ "diagram": d }));
    let key = |n: &Json| n["element"].as_str().or(n["text"].as_str()).unwrap_or_default().to_string();
    got["nodes"].as_array().unwrap().iter().map(|n| (key(n), n.clone())).collect()
}

/// Where a node of [`nodes`] is and how large.
fn bounds(n: &Json) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|k| n[k].as_f64().unwrap())
}

/// `case:actor-placed-from-models`, `case:actor-on-second-diagram`, `case:actor-from-another-package`:
/// one actor is placed on several use case diagrams, one of another package, of a class and of the
/// project's root among them, each in one undo step. Each diagram gives a node with the actor's id and
/// its name as the title, and the model keeps its one actor in its package.
#[test]
fn an_actor_is_placed_on_several_diagrams_and_stays_one_actor() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let loan = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Loan" }));
    let root = read(&mut s, "uml.package.list", json!({}))["packages"][0]["id"].as_str().unwrap().to_string();
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let before = read(&mut s, "uml.actor.list", json!({}));
    for (i, of) in [&services, &services, &desk, &loan, &root].into_iter().enumerate() {
        let d = use_case_diagram(&mut s, of, &format!("Goals {i}"));
        let empty = picture(s.doc());
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": member, "x": 40 * i, "y": 20 }));
        assert_eq!(s.undo_label(), Some("Place element"));
        let shown = nodes(&mut s, &d);
        let n = &shown[&member];
        assert_eq!((n["id"].as_str(), n["title"].as_str(), shown.len()), (Some(node.as_str()), Some("Member"), 1), "{of}");
        assert_eq!(bounds(n), [40.0 * i as f64, 20.0, ACTOR_SIZE.0, ACTOR_SIZE.1], "{of}: the design's size");
        assert_eq!(read(&mut s, "uml.actor.list", json!({})), before, "{of}: one actor, where it was");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), empty, "{of}: taken back in one step");
        s.redo().unwrap();
        assert_eq!(nodes(&mut s, &d), shown, "{of}: and brought back");
    }
    assert!(s.view().drawn_as_card(s.doc(), obj(s.doc(), &member)), "a figure of its own, not one drawn by a line");
    let mut again = reopened(&s);
    assert_eq!(read(&mut again, "uml.actor.list", json!({})), before);
    assert_eq!(archforge_diagram::views_of(again.doc(), obj(again.doc(), &member)).2.len(), 5, "saved and read again");
}

/// A new figure has its full size over a name of any length: its node is a line taller for each further
/// line the name takes, up to three, in Latin and in Japanese. A renamed actor's figures keep their size,
/// as it belongs to each diagram.
#[test]
fn a_new_actors_node_has_room_for_the_lines_of_its_name() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let d = use_case_diagram(&mut s, &services, "Goals");
    let named = [
        ("Member", 1),
        ("Member of the reading club", 2),
        ("Member of the reading club for the children of the northern district", 3),
        (&"Wm".repeat(64), 3),
        ("図書館の会員", 1),
        ("図書館の会員図書館の会員図書館の会員", 2),
        (&"会".repeat(120), 3),
    ];
    for (name, lines) in named {
        let actor = run(&mut s, "uml.actor.add", json!({ "package": services, "name": name }));
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": actor }));
        let placed = nodes(&mut s, &d)[&actor].clone();
        assert_eq!(bounds(&placed)[2..], [ACTOR_SIZE.0, ACTOR_SIZE.1 + 21.0 * f64::from(lines - 1)], "{name}");
        run(&mut s, "uml.actor.rename", json!({ "actor": actor, "name": "Someone else" }));
        assert_eq!(bounds(&nodes(&mut s, &d)[&actor]), bounds(&placed), "{name}: renamed");
        run(&mut s, "element.remove", json!({ "ids": [actor] }));
    }
}

/// `case:actor-on-structure-diagram`, `case:actor-placed-twice-by-agent`: a structure diagram refuses an
/// actor as an actor and a use case diagram a second figure of one, with nothing added.
/// `case:agent-adds-and-places`: added and placed in one batch, both are one undo step, and a place
/// refused leaves no actor. An association and an enumeration are named with their article too.
#[test]
fn an_actor_is_placed_once_and_on_use_case_diagrams_alone() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let goals = use_case_diagram(&mut s, &services, "Goals");
    let classes = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": services, "name": "Classes" }));
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": classes, "element": member }));
    assert_eq!(refused.reason, Some(Reason::NotShown { name: "Member".into() }));
    assert!(refused.message.contains("does not show an actor"), "{}", refused.message);
    let of_actor = refusal(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": member, "name": "Member" }));
    assert!(of_actor.message.contains("is not of an actor"), "{}", of_actor.message);
    let kind = run(&mut s, "uml.enumeration.add", json!({ "package": services, "name": "Kind" }));
    let shown = refusal(&mut s, "diagram.place", json!({ "diagram": goals, "element": kind }));
    assert!(shown.message.contains("does not show an enumeration"), "{}", shown.message);
    run(&mut s, "diagram.place", json!({ "diagram": goals, "element": member }));
    let twice = refusal(&mut s, "diagram.place", json!({ "diagram": goals, "element": member, "x": 400 }));
    assert_eq!(twice.reason, Some(Reason::ShownAlready { name: "Member".into() }));
    let mut both = |d: &str| {
        s.batch("Add and place", |b| {
            let made = b.execute("uml.actor.add", &json!({ "package": services, "name": "Courier" }))?;
            b.execute("diagram.place", &json!({ "diagram": d, "element": made["id"] })).map(|_| ())
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
    };
    assert!(both(&classes).unwrap_err().contains("does not show an actor"));
    both(&goals).unwrap();
    assert_eq!(listed(&mut s, None), ["Library/Services/Member", "Library/Services/Courier"], "the refused batch made none");
    assert_eq!(nodes(&mut s, &goals).len(), 2);
    s.undo().unwrap();
    assert_eq!((listed(&mut s, None).len(), nodes(&mut s, &goals).len()), (1, 1), "one undo takes both back");
}

/// `case:owner-changed`, `case:rename-shows-everywhere`, `case:move-changes-one-view`,
/// `case:actor-figure-resized`, `case:actor-figure-appearance`: what is said of the actor shows on every
/// diagram and leaves each figure's place, size and look; what is done to a figure changes that figure
/// alone, not the actor and no other diagram. Every step is taken back whole, and all of it is there
/// after saving and reading again.
#[test]
fn a_figure_belongs_to_its_diagram_and_the_rest_to_the_actor() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": services }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let [first, second] = ["Lending", "Returns"].map(|name| {
        let d = use_case_diagram(&mut s, &services, name);
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": member, "x": 100, "y": 60 }));
        (d, node)
    });
    let looks = |s: &mut S| [&first.0, &second.0].map(|d| nodes(s, d)[&member].clone());
    let own = |s: &mut S| read(s, "uml.actor.list", json!({}))["actors"][0].clone();
    // On the actor: every figure stays where it is and as it looks, its title the name.
    for (cmd, p, title) in [
        ("uml.actor.rename", json!({ "actor": member, "name": "Reader" }), "Reader"),
        ("uml.actor.move", json!({ "actor": member, "package": desk }), "Reader"),
        ("element.describe", json!({ "element": member, "text": "Borrows books." }), "Reader"),
    ] {
        let before = looks(&mut s);
        let was = picture(s.doc());
        read(&mut s, cmd, p);
        let after = looks(&mut s);
        for (b, a) in before.iter().zip(&after) {
            assert_eq!((bounds(a), &a["style"], &a["id"], a["title"].as_str()), (bounds(b), &b["style"], &b["id"], Some(title)), "{cmd}");
        }
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), was, "{cmd} taken back");
        s.redo().unwrap();
        assert_eq!(looks(&mut s), after, "{cmd} brought back");
    }
    let id = own(&mut s);
    assert_eq!((id["id"].as_str(), id["package"].as_str()), (Some(member.as_str()), Some(desk.as_str())), "the same actor");
    // On a figure: this one alone.
    for (cmd, p) in [
        ("diagram.move", json!({ "nodes": [first.1], "dx": 35, "dy": -20 })),
        ("diagram.resize", json!({ "node": first.1, "width": 300, "height": 400 })),
        ("diagram.resize", json!({ "node": first.1, "width": 20, "height": 20 })),
        ("diagram.style", json!({ "ids": [first.1], "fill": "#EAF5F0", "stroke": "#27816D", "line": 3, "text": "#345EDB" })),
    ] {
        let (before, was) = (looks(&mut s), picture(s.doc()));
        read(&mut s, cmd, p);
        let after = looks(&mut s);
        assert_ne!(after[0], before[0], "{cmd} changes its figure");
        assert_eq!((&after[1], own(&mut s)), (&before[1], id.clone()), "{cmd} changes no other and not the actor");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), was, "{cmd} taken back");
        s.redo().unwrap();
        assert_eq!(looks(&mut s), after, "{cmd} brought back");
    }
    let kept = looks(&mut s);
    assert_eq!(looks(&mut reopened(&s)), kept, "saved and read again");
}

/// `case:actor-figures-arranged`: Arrange lays the figures and notes of one use case diagram out so that
/// none covers another, long names, a small and a large figure among them, and a linked note beside; one
/// undo step that changes no other diagram. Arranged again, nothing moves.
#[test]
fn figures_are_arranged_so_that_none_covers_another() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let [d, other] = ["Goals", "More goals"].map(|name| use_case_diagram(&mut s, &services, name));
    let long = "Member of the reading club for the children of the northern district";
    for (i, name) in ["Member", long, "Librarian", "Courier", "会員", "Notification service", "Guest"].into_iter().enumerate() {
        let actor = run(&mut s, "uml.actor.add", json!({ "package": services, "name": name }));
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": actor, "x": i, "y": i }));
        run(&mut s, "diagram.place", json!({ "diagram": other, "element": actor, "x": i, "y": i }));
        match i {
            0 => _ = read(&mut s, "diagram.resize", json!({ "node": node, "width": 20, "height": 20 })),
            1 => _ = read(&mut s, "diagram.resize", json!({ "node": node, "width": 500, "height": 700 })),
            _ => {}
        }
        if i % 3 == 0 {
            let note = run(&mut s, "diagram.note", json!({ "diagram": d, "text": format!("Note {i}"), "x": 5, "y": 5 }));
            run(&mut s, "diagram.link-note", json!({ "diagram": d, "note": note, "target": node }));
        }
    }
    let (was, beside) = (nodes(&mut s, &d), nodes(&mut s, &other));
    read(&mut s, "diagram.arrange", json!({ "diagram": d }));
    let laid = nodes(&mut s, &d);
    let boxes: Vec<(&String, [f64; 4])> = laid.iter().map(|(k, n)| (k, bounds(n))).collect();
    assert_eq!(boxes.len(), 10);
    for (i, (a, [ax, ay, aw, ah])) in boxes.iter().enumerate() {
        assert_eq!(bounds(&was[*a])[2..], [*aw, *ah], "{a} keeps its size");
        for (b, [bx, by, bw, bh]) in boxes.iter().skip(i + 1) {
            assert!(ax + aw <= *bx || bx + bw <= *ax || ay + ah <= *by || by + bh <= *ay, "{a} and {b} overlap: {boxes:?}");
        }
    }
    assert_eq!(nodes(&mut s, &other), beside, "the other diagram stays");
    s.undo().unwrap();
    assert_eq!(nodes(&mut s, &d), was, "one undo step");
    s.redo().unwrap();
    read(&mut s, "diagram.arrange", json!({ "diagram": d }));
    assert_eq!(nodes(&mut s, &d), laid, "arranged already");
}

/// `case:note-linked-to-actor`, `case:remove-from-diagram`, `case:delete-shown-actor`,
/// `case:delete-several-actors`, `case:diagram-removed-keeps-actor`: a note is linked to a figure and stays
/// when the figure goes, from the diagram or with its actor; a figure taken away leaves the actor and its
/// other figures, and so does a diagram removed, or gone with the class it is of. An actor removed goes
/// from every diagram. Undo brings each back exactly.
#[test]
fn a_figure_goes_without_its_actor_and_never_stays_without_it() {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let loan = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Loan" }));
    let [member, courier] = ["Member", "Courier"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": services, "name": name })));
    let [first, second] = [&services, &loan].map(|of| use_case_diagram(&mut s, of, "Goals"));
    let mut node = String::new();
    for (d, actor) in [(&second, &member), (&second, &courier), (&first, &courier), (&first, &member)] {
        node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": actor }));
    }
    let note = run(&mut s, "diagram.note", json!({ "diagram": first, "text": "Ask sales" }));
    run(&mut s, "diagram.link-note", json!({ "diagram": first, "note": note, "target": node }));
    let figures = |s: &S, a: &str| s.doc().by_uuid(Uuid::parse(a).unwrap()).map(|o| archforge_diagram::views_of(s.doc(), o).2.len());
    let links = |s: &mut S| read(s, "diagram.get", json!({ "diagram": first }))["edges"].as_array().unwrap().len();
    assert_eq!((figures(&s, &member), figures(&s, &courier), links(&mut s)), (Some(2), Some(2), 1));
    let before = picture(s.doc());
    for (cmd, p, left, linked) in [
        ("diagram.unplace", json!({ "nodes": [node] }), [Some(1), Some(2)], 0),
        ("diagram.remove", json!({ "diagram": second }), [Some(1), Some(1)], 1),
        ("element.remove", json!({ "ids": [loan] }), [Some(1), Some(1)], 1),
        ("element.remove", json!({ "ids": [member] }), [None, Some(2)], 0),
        ("element.remove", json!({ "ids": [courier, member] }), [None, None], 0),
    ] {
        read(&mut s, cmd, p.clone());
        assert_eq!([figures(&s, &member), figures(&s, &courier)], left, "{cmd} {p}");
        assert!(nodes(&mut s, &first).contains_key("Ask sales"), "{cmd} {p}: the note stays");
        assert_eq!(links(&mut s), linked, "{cmd} {p}");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "{cmd} {p} taken back");
    }
}
