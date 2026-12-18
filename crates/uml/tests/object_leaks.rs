//! Objects kept apart from what a model already keeps as an InstanceSpecification (AR-915): an
//! enumeration's literal (UML's EnumerationLiteral specializes InstanceSpecification) and a
//! stereotype application (one classified by a stereotype, at the project's top level, traced to
//! its element by a core Link). An object is never counted, shown or protected as either, and
//! neither is ever taken for an object.
//!
//! An object here is an InstanceSpecification in a package, classified by a user's class or, as a
//! file may hold, by a stereotype, with a Slot per attribute it sets (its definingFeature the
//! attribute) and an InstanceValue in a slot naming another object. The objects are put into the
//! store directly, as a file gives them, after the rest of the model is made by the commands. What an object depends on, its class, its slots' features and the literals they name, is kept
//! valid by AR-923; its tests are ignored until then, but for removing a classifier of an object, an
//! attribute an object sets or a literal its values name, and giving such an attribute another
//! type or bounds its values break, each refused naming the objects, an object's empty slot going
//! with its attribute (AR-948). A literal's slots, as a file may give a literal some, are kept the
//! same way, the literal named as a literal, and so are an association's end and a qualifier an
//! object sets, as an attribute is.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{EngineError, Instance, LiteralValued, ObjectsMisfit, ObjectsName, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, TypeRef, Uuid, Value, rows};
use archforge_uml::effective::{Inspected, ResultContext, Role, resolve};
use archforge_uml::limits::{Budget, Limits};
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, ENUMERATION_LITERAL, INSTANCE_SPECIFICATION, SLOT, applications, instance_specification, instance_value, named_element, package, profiles,
    registry, slot, typed_element,
};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// Ids counted up from `start`, so two stores never share one.
fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// A store over the core, the diagrams and UML.
fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids(start))
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    let tables = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    (tables, junctions)
}

fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// `s`'s model copied, as saving and reopening copies it.
fn reopened(s: &S, start: u64) -> Store {
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(start);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    st
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

/// Every live object with its class, container and stored values.
fn picture(st: &Store) -> Vec<String> {
    let u = st.universe();
    st.alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let values: Vec<String> = u
                .info(class)
                .unwrap()
                .stored
                .iter()
                .map(|p| format!("{:?}", st.list(o, *p).ok().or_else(|| st.get(o, *p).ok().map(|v| vec![v]))))
                .collect();
            format!("{o:?} {class:?} {:?} {values:?}", st.container(o).unwrap())
        })
        .collect()
}

/// The ids of the sample model.
struct World {
    commerce: String,
    person: String,
    employee: String,
    is_a: String,
    age: String,
    status_attr: String,
    nicknames: String,
    status: String,
    active: String,
    entity: String,
    table: String,
    /// Entity's application on Person.
    application: String,
    alice: String,
    bob: String,
    carol: String,
    /// An object in Commerce classified by the stereotype Entity, as a class may classify one.
    ghost: String,
}

/// An object named `name` in `package`, classified by `classifier`.
fn object(st: &mut Store, package: Obj, name: &str, classifier: Obj) -> Obj {
    let o = st.create(INSTANCE_SPECIFICATION).unwrap();
    st.set(o, named_element::NAME, Value::str(name)).unwrap();
    st.push(o, instance_specification::CLASSIFIER, Value::Ref(classifier)).unwrap();
    st.push(package, package::PACKAGED_ELEMENT, Value::Ref(o)).unwrap();
    o
}

/// A slot of `instance` for `feature` holding `given`, each typed by the feature's type, kept as a
/// stereotype's values are.
fn set_slot(st: &mut Store, instance: Obj, feature: Obj, given: &[Given]) -> Obj {
    let s = st.create(SLOT).unwrap();
    st.set(s, slot::DEFINING_FEATURE, Value::Ref(feature)).unwrap();
    let ty = st.get(feature, typed_element::TYPE).unwrap().as_ref();
    for v in given {
        let spec = values::make(st, v, ty).unwrap();
        st.push(s, slot::VALUE, Value::Ref(spec)).unwrap();
    }
    st.push(instance, instance_specification::SLOT, Value::Ref(s)).unwrap();
    s
}

/// The sample: package Commerce with class Person (name : String, age : Integer, status : Status,
/// nicknames : String [*], friend : Person [0..1]), class Employee specializing Person, enumeration
/// Status (Active, Retired); the profile Persistence in the root, applied to Commerce, with
/// stereotype Entity (extends Class, table : String) applied to Person with table = "people". Then,
/// in the store: alice : Person (name = "Alice", age = 42, status = Active, nicknames = "Al", "Ali",
/// friend = bob), bob : Person (age = 30), carol : Employee (age = 50, through Person's age) and
/// ghost : Entity (table = "ghosts").
fn world() -> (S, World) {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
    let mut s = session_over(st);
    let commerce = run(&mut s, "uml.package.add", json!({ "name": "Commerce" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": commerce, "name": "Person" }));
    let employee = run(&mut s, "uml.class.add", json!({ "package": commerce, "name": "Employee" }));
    let is_a = run(&mut s, "uml.generalization.add", json!({ "specific": employee, "general": person }));
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": commerce, "name": "Status" }));
    let active = run(&mut s, "uml.literal.add", json!({ "enumeration": status, "name": "Active" }));
    run(&mut s, "uml.literal.add", json!({ "enumeration": status, "name": "Retired" }));
    let name = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "name", "type": "String" }));
    let age = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
    let status_attr = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "status", "type": status }));
    let nicknames = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "nicknames", "type": "String", "multiplicity": "*" }));
    let friend = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "friend", "type": person, "multiplicity": "0..1" }));
    let persistence = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    let table = run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    run(&mut s, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": person, "stereotype": entity }));
    run(&mut s, "uml.stereotype.set-value", json!({ "element": person, "stereotype": entity, "property": "table", "values": ["people"] }));
    // The objects, which no command makes yet.
    let mut st = reopened(&s, 1 << 40);
    let o = |st: &Store, id: &str| obj(st, id);
    let (pkg, p, e, emp) = (o(&st, &commerce), o(&st, &person), o(&st, &entity), o(&st, &employee));
    let (name_a, age_a, status_a, nick_a, friend_a, table_a, active_l) =
        (o(&st, &name), o(&st, &age), o(&st, &status_attr), o(&st, &nicknames), o(&st, &friend), o(&st, &table), o(&st, &active));
    let bob = object(&mut st, pkg, "bob", p);
    set_slot(&mut st, bob, age_a, &[Given::Integer(30)]);
    let alice = object(&mut st, pkg, "alice", p);
    set_slot(&mut st, alice, name_a, &[Given::String("Alice".into())]);
    set_slot(&mut st, alice, age_a, &[Given::Integer(42)]);
    set_slot(&mut st, alice, status_a, &[Given::Literal(active_l)]);
    set_slot(&mut st, alice, nick_a, &[Given::String("Al".into()), Given::String("Ali".into())]);
    // An InstanceValue naming another object.
    set_slot(&mut st, alice, friend_a, &[Given::Instance(bob)]);
    let carol = object(&mut st, pkg, "carol", emp);
    set_slot(&mut st, carol, age_a, &[Given::Integer(50)]);
    let ghost = object(&mut st, pkg, "ghost", e);
    set_slot(&mut st, ghost, table_a, &[Given::String("ghosts".into())]);
    let world = World {
        commerce,
        person,
        employee,
        is_a,
        age,
        status_attr,
        nicknames,
        status,
        active,
        entity,
        table,
        application,
        alice: id_of(&st, alice),
        bob: id_of(&st, bob),
        carol: id_of(&st, carol),
        ghost: id_of(&st, ghost),
    };
    (session_over(st), world)
}

/// The world without the ghost, for the tests about objects of a user's class alone.
fn world_without_ghost() -> (S, World) {
    let (s, w) = world();
    let mut st = reopened(&s, 1 << 44);
    let ghost = obj(&st, &w.ghost);
    st.destroy(ghost).unwrap();
    (session_over(st), w)
}

/// The engine's refusal of `cmd`, which changes nothing; panics when it is carried out.
fn refusal(s: &mut S, cmd: &str, p: Json) -> archforge_engine::CommandError {
    let before = picture(s.doc());
    let out = s.execute(cmd, &p);
    match out {
        Err(EngineError::Failed { error, .. }) => {
            assert_eq!(picture(s.doc()), before, "{cmd} refused changes nothing");
            error
        }
        Err(other) => panic!("{cmd} {p}: not a refusal: {other}"),
        Ok(_) => panic!("{cmd} {p} was carried out; it should be refused"),
    }
}

/// Every slot of `st` with its definingFeature, its owning object and its number of values.
fn slots(st: &Store) -> Vec<(Obj, Option<Obj>, Option<Obj>, usize)> {
    st.alive()
        .filter(|o| st.class_of(*o).ok() == Some(SLOT))
        .map(|s| {
            let feature = st.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()).filter(|f| st.is_alive(*f));
            let owner = st.container(s).ok().flatten().map(|(o, _)| o);
            let n = st.list(s, slot::VALUE).map(|v| v.len()).unwrap_or(0);
            (s, feature, owner, n)
        })
        .collect()
}

// Objects taken for stereotype applications.

/// An object of a user's class is no stereotype application: it is not counted among the
/// stereotype's applications, carries none, is on no element, and the stereotypes on its class are
/// its class's alone. It takes no stereotype yet, and is never refused as an application.
#[test]
fn an_object_is_never_taken_for_a_stereotype_application() {
    let (mut s, w) = world_without_ghost();
    let st = s.doc();
    let (alice, person, entity) = (obj(st, &w.alice), obj(st, &w.person), obj(st, &w.entity));
    assert!(!applications::is_application(st, alice));
    assert_eq!(profiles::applications_of(st, entity).iter().map(|a| a.instance).collect::<Vec<_>>(), [obj(st, &w.application)]);
    assert!(applications::applied_to(st, alice).is_empty(), "alice carries no stereotype");
    assert_eq!(applications::applied_to(st, person), [(entity, obj(st, &w.application))], "Person's stereotypes are its own");
    assert_eq!(profiles::element_of(st, alice), None);
    assert_eq!(profiles::applications_on(st, &[obj(st, &w.commerce)]), [obj(st, &w.application)]);
    assert_eq!(profiles::stereotype_uses(st, entity).total(), 1);
    assert_eq!(profiles::values_set(st, obj(st, &w.table)), 1, "Person's table alone");
    let why = applications::element_problem(st, alice).expect("an object takes no stereotype yet");
    assert!(!why.contains("stereotype application"), "{why}");
    let applicable = s.execute("uml.stereotype.applicable", &json!({ "element": w.alice })).unwrap().value;
    assert_eq!(applicable["takes"], false);
    let listed = s.execute("uml.stereotype.list-applied", &json!({ "element": w.alice })).unwrap().value;
    assert_eq!(listed["applied"], json!([]), "{listed}");
}

/// An object in a package classified by a stereotype (a Stereotype is a Class, so a classifier
/// picker offering classes offers it, and a file may hold one) is still an object: never one of the
/// stereotype's applications, never counted as a use or a value set, so the stereotype and its
/// property are not held by it, and it is never refused as an application.
#[test]
fn an_object_classified_by_a_stereotype_is_never_its_application() {
    let (s, w) = world();
    let st = s.doc();
    let (ghost, entity, table) = (obj(st, &w.ghost), obj(st, &w.entity), obj(st, &w.table));
    let mut wrong = Vec::new();
    if applications::is_application(st, ghost) {
        wrong.push("ghost is_application".to_string());
    }
    let listed = profiles::applications_of(st, entity).len();
    if listed != 1 {
        wrong.push(format!("applications_of(Entity) lists {listed}, not 1"));
    }
    let uses = profiles::stereotype_uses(st, entity).total();
    if uses != 1 {
        wrong.push(format!("stereotype_uses(Entity) counts {uses}, not 1"));
    }
    let set = profiles::values_set(st, table);
    if set != 1 {
        wrong.push(format!("values_set(table) counts {set}, not 1"));
    }
    if let Some(why) = applications::element_problem(st, ghost).filter(|w| w.contains("stereotype application")) {
        wrong.push(format!("element_problem(ghost): {why}"));
    }
    assert!(wrong.is_empty(), "the ghost object is taken for an application: {wrong:#?}");
}

// What an object depends on: its class, its slots' features, the literals they name.

/// Removing an attribute an object sets never leaves a slot without its definingFeature: the
/// removal is refused, or the slots go with it.
#[test]
fn removing_an_attribute_an_object_sets_never_leaves_a_slot_without_its_feature() {
    let (mut s, w) = world_without_ghost();
    match s.execute("element.remove", &json!({ "ids": [w.age] })) {
        Err(EngineError::Failed { .. }) => {}
        Err(other) => panic!("not a refusal: {other}"),
        Ok(_) => {
            let st = s.doc();
            let bare: Vec<_> = slots(st).into_iter().filter(|(_, f, _, _)| f.is_none()).collect();
            assert!(bare.is_empty(), "a slot without its feature: {bare:?}");
            assert_eq!(st.first_problem(), None);
        }
    }
}

/// The refusal to remove an attribute an object sets names the objects that set it, as objects,
/// not as stereotype values on elements: by name, in store order, while at most two set it, else
/// counted, as a stereotype's uses are; carol : Employee sets age too, so it is named once she is
/// gone (AR-948).
#[test]
fn the_refusal_to_remove_an_attribute_an_object_sets_names_the_objects() {
    let (mut s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    st.destroy(obj(&st, &w.carol)).unwrap();
    let mut two = session_over(st);
    let refused = refusal(&mut two, "element.remove", json!({ "ids": [w.age] }));
    let reason = format!("{:?}", refused.reason);
    assert!(refused.message.contains("alice") && refused.message.contains("bob"), "the objects are named: {}", refused.message);
    assert!(!reason.contains("ValuesSet"), "not the stereotype values' reason: {reason}");
    assert_eq!(refused.message, "age is set on the objects bob and alice; clear it first");
    let named = Reason::ObjectsSet { name: "age".into(), objects: Box::new(["bob".into(), "alice".into()]), count: 2, kind: Instance::Object };
    assert_eq!(refused.reason, Some(named));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.age] }));
    assert_eq!(refused.message, "age is set on 3 objects; clear it first");
    assert_eq!(refused.reason, Some(Reason::ObjectsSet { name: "age".into(), objects: Box::new([]), count: 3, kind: Instance::Object }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.nicknames] }));
    assert_eq!(refused.message, "nicknames is set on the object alice; clear it first");
}

/// An object's empty slot holds no value to lose: removing nickname, of which alice has an empty
/// slot, takes the slot along in one step, which undo brings back with nickname. A slot holding a
/// value still refuses it, naming its object alone: with "Al" in alice's and bob's empty, alice is
/// named (AR-948).
#[test]
fn removing_an_attribute_takes_an_objects_empty_slot_along() {
    let (mut s, w) = world_without_ghost();
    let nickname = run(&mut s, "uml.attribute.add", json!({ "class": w.person, "name": "nickname", "type": "String", "multiplicity": "0..1" }));
    let mut st = reopened(&s, 1 << 46);
    let (alice, feature) = (obj(&st, &w.alice), obj(&st, &nickname));
    let empty = set_slot(&mut st, alice, feature, &[]);
    let mut s = session_over(st);
    let before = picture(s.doc());
    s.execute("element.remove", &json!({ "ids": [nickname] })).unwrap();
    let st = s.doc();
    assert!(!st.is_alive(feature) && !st.is_alive(empty), "nickname and alice's empty slot went");
    assert!(st.list(alice, instance_specification::SLOT).unwrap().iter().all(|v| v.as_ref() != Some(empty)));
    assert_eq!(st.first_problem(), None);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings back nickname and the empty slot");
    let mut st = reopened(&s, 1 << 47);
    let (alice, bob, feature) = (obj(&st, &w.alice), obj(&st, &w.bob), obj(&st, &nickname));
    let held = slots(&st).into_iter().find(|(_, f, o, _)| *f == Some(feature) && *o == Some(alice)).unwrap().0;
    st.destroy(held).unwrap();
    set_slot(&mut st, alice, feature, &[Given::String("Al".into())]);
    set_slot(&mut st, bob, feature, &[]);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [nickname] }));
    assert_eq!(refused.message, "nickname is set on the object alice; clear it first");
    assert_eq!(
        refused.reason,
        Some(Reason::ObjectsSet { name: "nickname".into(), objects: Box::new(["alice".into()]), count: 1, kind: Instance::Object })
    );
}

/// A class removed takes its attributes along, and an object's empty slot of one with them: once
/// alice and bob are gone and carol : Employee's slot of Person's age holds no value, removing
/// Person takes the slot along in one step, carol staying, which undo brings back with Person
/// (AR-948).
#[test]
fn removing_a_class_takes_an_objects_empty_slot_of_its_attribute_along() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    st.destroy(obj(&st, &w.alice)).unwrap();
    st.destroy(obj(&st, &w.bob)).unwrap();
    let (carol, age) = (obj(&st, &w.carol), obj(&st, &w.age));
    let held = slots(&st).into_iter().find(|(_, f, o, _)| *f == Some(age) && *o == Some(carol)).unwrap().0;
    for v in st.list(held, slot::VALUE).unwrap() {
        st.destroy(v.as_ref().unwrap()).unwrap();
    }
    let mut s = session_over(st);
    let before = picture(s.doc());
    s.execute("element.remove", &json!({ "ids": [w.person] })).unwrap();
    let st = s.doc();
    assert!(!st.is_alive(age) && !st.is_alive(held), "age and carol's empty slot went with Person");
    assert!(st.is_alive(carol) && slots(st).is_empty(), "carol stays, with no slot");
    assert_eq!(st.first_problem(), None);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings back Person and the empty slot");
}

/// Removing an attribute together with the objects that set it takes them along, their slots
/// first, in either order (AR-962); with the package that holds them at the project's top level,
/// the attribute, or its class, goes with that package, objects and all, in either order. Each
/// leaves a model that opens, never an untyped store error.
#[test]
fn removing_an_attribute_with_the_objects_that_set_it_takes_them_along() {
    let (s, w) = world_without_ghost();
    let mut with_objects = session_over(reopened(&s, 1 << 46));
    let going = [&w.age, &w.alice, &w.bob, &w.carol].map(|id| obj(with_objects.doc(), id));
    for ids in [[&w.age, &w.alice, &w.bob, &w.carol], [&w.carol, &w.bob, &w.alice, &w.age]] {
        run(&mut with_objects, "element.remove", json!({ "ids": ids }));
        let st = with_objects.doc();
        assert!(going.iter().all(|o| !st.is_alive(*o)), "{ids:?}");
        assert!(slots(st).iter().all(|(_, f, _, _)| *f != Some(going[0])), "no slot of age is left: {ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        with_objects.undo().unwrap();
    }
    let mut st = reopened(&s, 1 << 47);
    let commerce = obj(&st, &w.commerce);
    let (parent, prop) = st.container(commerce).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(commerce)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(commerce)).unwrap();
    let mut at_top = session_over(st);
    let (commerce, alice) = (obj(at_top.doc(), &w.commerce), obj(at_top.doc(), &w.alice));
    for ids in [[&w.age, &w.commerce], [&w.commerce, &w.age], [&w.person, &w.commerce], [&w.commerce, &w.person]] {
        run(&mut at_top, "element.remove", json!({ "ids": ids }));
        let st = at_top.doc();
        assert!(!st.is_alive(commerce) && !st.is_alive(alice), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        at_top.undo().unwrap();
    }
}

/// Removing a class that classifies objects is refused naming them, typed, or takes their slots
/// along (and their classifier) leaving a model that opens: never an untyped store error about a
/// required reference.
#[test]
fn removing_a_class_with_objects_is_refused_by_name_or_cleans_up() {
    let (mut s, w) = world_without_ghost();
    match s.execute("element.remove", &json!({ "ids": [w.person] })) {
        Err(EngineError::Failed { error, .. }) => {
            assert!(error.reason.is_some(), "a typed refusal, not a store error: {}", error.message);
            assert!(error.message.contains("alice"), "names the objects: {}", error.message);
        }
        Err(other) => panic!("not a refusal: {other}"),
        Ok(_) => {
            let st = s.doc();
            assert!(slots(st).iter().all(|(_, f, _, _)| f.is_some()), "every slot keeps its feature");
            assert_eq!(st.first_problem(), None);
        }
    }
}

/// Removing the generalization through which an object's slot reaches its feature (carol :
/// Employee sets Person's age) is refused naming the object, typed, changing nothing: never a slot
/// whose feature is no longer one of its object's classifier's (AR-940).
#[test]
fn removing_a_generalization_an_objects_slot_reaches_its_feature_through_is_refused() {
    let (mut s, w) = world_without_ghost();
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.is_a] }));
    assert_eq!(refused.message, "age is set on the object carol, which would no longer inherit it; clear it first");
    let set = Reason::ObjectsSet { name: "age".into(), objects: Box::new(["carol".into()]), count: 1, kind: Instance::Object };
    assert_eq!((refused.reason, refused.key.as_deref()), (Some(set), Some("ids")));
    let st = s.doc();
    let carol = obj(st, &w.carol);
    assert!(slots(st).into_iter().any(|(_, f, o, _)| o == Some(carol) && f == Some(obj(st, &w.age))), "carol still sets age");
    let _ = w.employee;
}

/// An attribute an object sets keeps a type its values read in: retyping it is refused, naming the
/// objects, as a stereotype property's is (AR-135); carol : Employee sets age too, so they are
/// counted until she is gone (AR-948).
#[test]
fn retyping_an_attribute_an_object_sets_is_refused() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    st.destroy(obj(&st, &w.carol)).unwrap();
    let mut two = session_over(st);
    let refused = refusal(&mut two, "uml.attribute.set", json!({ "attribute": w.age, "type": "String" }));
    assert!(refused.message.contains("alice"), "{}", refused.message);
    assert_eq!(refused.message, "age is set on the objects bob and alice; clear it first");
    let named = Reason::ObjectsSet { name: "age".into(), objects: Box::new(["bob".into(), "alice".into()]), count: 2, kind: Instance::Object };
    assert_eq!(refused.reason, Some(named));
    let mut three = session_over(reopened(&s, 1 << 47));
    let refused = refusal(&mut three, "uml.attribute.set", json!({ "attribute": w.age, "type": "String" }));
    assert_eq!(refused.reason, Some(Reason::ObjectsSet { name: "age".into(), objects: Box::new([]), count: 3, kind: Instance::Object }));
}

/// An attribute's multiplicity never drops below the values an object sets: narrowing nicknames
/// from * to 0..1 while alice holds two is refused, naming her, as is making them unique again while
/// she holds one twice, said as a repeat; bounds her values fit are taken, and so is an edit that
/// keeps them unique.
#[test]
fn narrowing_an_attribute_below_the_values_an_object_sets_is_refused() {
    let (mut s, w) = world_without_ghost();
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": w.nicknames, "multiplicity": "0..1" }));
    assert!(refused.message.contains("alice"), "{}", refused.message);
    assert_eq!(refused.message, "the values set on the object alice do not fit nicknames [0..1]; change them first");
    let misfit =
        ObjectsMisfit { name: "nicknames".into(), objects: Box::new(["alice".into()]), count: 1, bounds: "0..1".into(), kind: Instance::Object };
    assert_eq!(refused.reason, Some(Reason::ObjectsMisfit(Box::new(misfit))));
    run(&mut s, "uml.attribute.set", json!({ "attribute": w.nicknames, "multiplicity": "1..2" }));
    let mut st = reopened(&s, 1 << 46);
    let (alice, nicknames) = (obj(&st, &w.alice), obj(&st, &w.nicknames));
    let held = st.list(alice, instance_specification::SLOT).unwrap();
    let slot = held.iter().filter_map(Value::as_ref).find(|s| st.get(*s, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(nicknames)).unwrap();
    let ty = st.get(nicknames, typed_element::TYPE).unwrap().as_ref();
    let again = values::make(&mut st, &Given::String("Al".into()), ty).unwrap();
    st.push(slot, slot::VALUE, Value::Ref(again)).unwrap();
    let mut twice = session_over(st);
    run(&mut twice, "uml.attribute.set", json!({ "attribute": w.nicknames, "multiplicity": "*", "unique": true }));
    run(&mut twice, "uml.attribute.set", json!({ "attribute": w.nicknames, "unique": false }));
    let refused = refusal(&mut twice, "uml.attribute.set", json!({ "attribute": w.nicknames, "unique": true }));
    assert_eq!(refused.message, "the object alice sets nicknames to one value twice; remove the repeats first");
    assert_eq!(
        refused.reason,
        Some(Reason::ObjectsRepeat { name: "nicknames".into(), objects: Box::new(["alice".into()]), count: 1, kind: Instance::Object })
    );
}

/// A unique property tells an object's values apart by what they are: two objects both named bob,
/// in different packages, are two friends of alice, so making friends unique is taken; the same bob
/// named twice is one, so it is refused naming alice, as a repeat under unique, never as values that
/// do not fit friends [*], which two do (AR-948).
#[test]
fn making_values_unique_tells_objects_apart_by_identity_never_by_name() {
    let (mut s, w) = world_without_ghost();
    let other = run(&mut s, "uml.package.add", json!({ "name": "Other" }));
    let friends = json!({ "class": w.person, "name": "friends", "type": w.person, "multiplicity": "*", "unique": false });
    let friends = run(&mut s, "uml.attribute.add", friends);
    let mut st = reopened(&s, 1 << 46);
    let (alice, bob, feature) = (obj(&st, &w.alice), obj(&st, &w.bob), obj(&st, &friends));
    let (other, person) = (obj(&st, &other), obj(&st, &w.person));
    let namesake = object(&mut st, other, "bob", person);
    set_slot(&mut st, alice, feature, &[Given::Instance(bob), Given::Instance(namesake)]);
    let mut s = session_over(st);
    run(&mut s, "uml.attribute.set", json!({ "attribute": friends, "unique": true }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": friends, "unique": false }));
    let mut st = reopened(&s, 1 << 47);
    let (alice, bob, feature) = (obj(&st, &w.alice), obj(&st, &w.bob), obj(&st, &friends));
    let slot = slots(&st).into_iter().find(|(_, f, o, _)| *f == Some(feature) && *o == Some(alice)).unwrap().0;
    let ty = st.get(feature, typed_element::TYPE).unwrap().as_ref();
    let again = values::make(&mut st, &Given::Instance(bob), ty).unwrap();
    st.push(slot, slot::VALUE, Value::Ref(again)).unwrap();
    let mut s = session_over(st);
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": friends, "unique": true }));
    assert_eq!(refused.message, "the object alice sets friends to one value twice; remove the repeats first");
    let repeat = Reason::ObjectsRepeat { name: "friends".into(), objects: Box::new(["alice".into()]), count: 1, kind: Instance::Object };
    assert_eq!((refused.reason, refused.key.as_deref()), (Some(repeat), Some("unique")));
}

/// Values that break the bounds are said before values that repeat one: with friends [*] not
/// unique, alice naming bob twice and bob naming alice three times, making friends unique [0..2] is
/// refused as bob's values not fitting, alice's two fitting; making it unique [*] then names both as
/// repeats (AR-948).
#[test]
fn values_breaking_the_bounds_are_said_before_values_repeated() {
    let (mut s, w) = world_without_ghost();
    let friends = json!({ "class": w.person, "name": "friends", "type": w.person, "multiplicity": "*", "unique": false });
    let friends = run(&mut s, "uml.attribute.add", friends);
    let mut st = reopened(&s, 1 << 46);
    let (alice, bob, feature) = (obj(&st, &w.alice), obj(&st, &w.bob), obj(&st, &friends));
    set_slot(&mut st, alice, feature, &[Given::Instance(bob), Given::Instance(bob)]);
    set_slot(&mut st, bob, feature, &[Given::Instance(alice), Given::Instance(alice), Given::Instance(alice)]);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": friends, "multiplicity": "0..2", "unique": true }));
    assert_eq!(refused.message, "the values set on the object bob do not fit friends [0..2]; change them first");
    let misfit = ObjectsMisfit { name: "friends".into(), objects: Box::new(["bob".into()]), count: 1, bounds: "0..2".into(), kind: Instance::Object };
    assert_eq!((refused.reason, refused.key.as_deref()), (Some(Reason::ObjectsMisfit(Box::new(misfit))), Some("multiplicity")));
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": friends, "unique": true }));
    assert_eq!(refused.message, "the objects bob and alice set friends to one value twice; remove the repeats first");
    let repeat =
        Reason::ObjectsRepeat { name: "friends".into(), objects: Box::new(["bob".into(), "alice".into()]), count: 2, kind: Instance::Object };
    assert_eq!((refused.reason, refused.key.as_deref()), (Some(repeat), Some("unique")));
}

/// Bounds that take more values than objects set are refused as values that do not fit, never as
/// values to clear: raising age's lower bound to 2, where bob, alice and carol set one each, is
/// refused counting them, typed as a misfit with the bounds asked for (AR-948).
#[test]
fn raising_the_lower_bound_above_the_values_objects_set_is_refused_as_a_misfit() {
    let (mut s, w) = world_without_ghost();
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": w.age, "multiplicity": "2..3" }));
    assert_eq!(refused.message, "the values set on 3 objects do not fit age [2..3]; change them first");
    let misfit = ObjectsMisfit { name: "age".into(), objects: Box::new([]), count: 3, bounds: "2..3".into(), kind: Instance::Object };
    assert_eq!(refused.reason, Some(Reason::ObjectsMisfit(Box::new(misfit))));
}

/// An object's empty slot sets no value of its property, which bounds taking one break: with an
/// empty slot of nickname [0..1] on alice, making nickname [1] is refused naming her, while bob,
/// with no slot of it, is never named. Bounds that take none are taken, and so is another type, as
/// the slot has no value it would read (AR-948).
#[test]
fn raising_the_lower_bound_above_an_objects_empty_slot_is_refused() {
    let (mut s, w) = world_without_ghost();
    let nickname = run(&mut s, "uml.attribute.add", json!({ "class": w.person, "name": "nickname", "type": "String", "multiplicity": "0..1" }));
    let mut st = reopened(&s, 1 << 46);
    let (alice, feature) = (obj(&st, &w.alice), obj(&st, &nickname));
    set_slot(&mut st, alice, feature, &[]);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "multiplicity": "1..1" }));
    assert_eq!(refused.message, "the values set on the object alice do not fit nickname [1]; change them first");
    let misfit = ObjectsMisfit { name: "nickname".into(), objects: Box::new(["alice".into()]), count: 1, bounds: "1".into(), kind: Instance::Object };
    assert_eq!(refused.reason, Some(Reason::ObjectsMisfit(Box::new(misfit))));
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "multiplicity": "0..2" }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "type": "Integer" }));
}

/// An edit that leaves a property's bounds and uniqueness as they are is never refused for values
/// that already break them, as a file may hold them, and each bound is checked only when it
/// tightens: alice's empty slot of nickname [1] lets it be renamed, made 1..*, then 1..2, as her
/// slot breaks only the lower bound kept, and made optional.
#[test]
fn an_edit_that_keeps_the_bounds_is_never_refused_for_values_that_break_them() {
    let (mut s, w) = world_without_ghost();
    let nickname = run(&mut s, "uml.attribute.add", json!({ "class": w.person, "name": "nickname", "type": "String", "multiplicity": "1" }));
    let mut st = reopened(&s, 1 << 46);
    let (alice, feature) = (obj(&st, &w.alice), obj(&st, &nickname));
    set_slot(&mut st, alice, feature, &[]);
    let mut s = session_over(st);
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "name": "alias" }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "multiplicity": "1..*" }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "multiplicity": "1..2" }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": nickname, "multiplicity": "0..1" }));
}

/// A stereotype's property that only an object classified by the stereotype sets, as a file may
/// hold one, keeps its type all the same: ghost : Entity is the only one with a table once Person's
/// is cleared, and retyping table is refused naming it (AR-948), until its value is cleared (AR-952).
#[test]
fn retyping_a_stereotype_property_only_an_object_sets_is_refused() {
    let (mut s, w) = world();
    run(&mut s, "uml.stereotype.set-value", json!({ "element": w.person, "stereotype": w.entity, "property": "table", "values": [] }));
    assert_eq!(profiles::values_set(s.doc(), obj(s.doc(), &w.table)), 0, "Person's table is cleared");
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": w.table, "type": "Integer" }));
    assert_eq!(refused.message, "table is set on the object ghost; clear it first");
    assert_eq!(
        refused.reason,
        Some(Reason::ObjectsSet { name: "table".into(), objects: Box::new(["ghost".into()]), count: 1, kind: Instance::Object })
    );
    run(&mut s, "uml.slot.clear", json!({ "object": w.ghost, "feature": "table" }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": w.table, "type": "Integer" }));
}

/// A stereotype whose only use is classifying an object, as a file may hold one, stays while the
/// object does: removing it, or its profile, is refused naming ghost, typed, never an untyped store
/// error about the slot's feature (AR-948).
#[test]
fn removing_a_stereotype_only_an_object_is_classified_by_is_refused() {
    let (mut s, w) = world();
    run(&mut s, "uml.stereotype.unapply", json!({ "element": w.person, "stereotype": w.entity }));
    assert!(profiles::applications_of(s.doc(), obj(s.doc(), &w.entity)).is_empty(), "Entity is applied to nothing");
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.entity] }));
    assert_eq!(refused.message, "Entity classifies the object ghost; remove it or change its classifiers first");
    assert_eq!(
        refused.reason,
        Some(Reason::ObjectsClassified { name: "Entity".into(), objects: Box::new(["ghost".into()]), count: 1, kind: Instance::Object })
    );
    let persistence = id_of(s.doc(), profiles::profile_of(s.doc(), obj(s.doc(), &w.entity)).unwrap());
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [persistence] }));
    assert!(matches!(refused.reason, Some(Reason::ObjectsClassified { count: 1, .. })), "{}", refused.message);
}

/// Removing a class is refused naming the objects it classifies, in store order; named in the same
/// removal, they go along with it (AR-962), and an object of a specializing class that sets its
/// attribute refuses it, as the attribute would go with it.
#[test]
fn removing_a_class_names_the_objects_that_depend_on_it() {
    let (s, w) = world_without_ghost();
    let mut alone = session_over(reopened(&s, 1 << 46));
    let refused = refusal(&mut alone, "element.remove", json!({ "ids": [w.person] }));
    assert_eq!(refused.message, "Person classifies the objects bob and alice; remove them or change their classifiers first");
    let named =
        Reason::ObjectsClassified { name: "Person".into(), objects: Box::new(["bob".into(), "alice".into()]), count: 2, kind: Instance::Object };
    assert_eq!(refused.reason, Some(named));
    let refused = refusal(&mut alone, "element.remove", json!({ "ids": [w.person, w.alice, w.bob] }));
    assert_eq!(refused.message, "age is set on the object carol; clear it first");
    assert_eq!(
        refused.reason,
        Some(Reason::ObjectsSet { name: "age".into(), objects: Box::new(["carol".into()]), count: 1, kind: Instance::Object })
    );
}

/// The model's root package named with a class objects use is refused as the root, in either
/// order: the objects are looked for only once every element named passes its own checks (AR-948).
#[test]
fn removing_the_root_with_a_class_objects_use_is_refused_as_the_root() {
    let (mut s, w) = world();
    let root = id_of(s.doc(), archforge_uml::commands::root_package(s.doc()).unwrap());
    for ids in [[&w.person, &root], [&root, &w.person]] {
        let refused = refusal(&mut s, "element.remove", json!({ "ids": ids }));
        assert_eq!(refused.message, "the model's root package holds the whole model and stays", "{ids:?}");
    }
}

/// A package with no parent that holds both the classes and their objects goes with all of them in
/// one step, leaving a model that opens: the objects go along rather than refuse it.
#[test]
fn removing_a_package_with_no_parent_takes_its_objects_along() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 47);
    let commerce = obj(&st, &w.commerce);
    let (parent, prop) = st.container(commerce).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(commerce)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(commerce)).unwrap();
    let mut at_top = session_over(st);
    at_top.execute("element.remove", &json!({ "ids": [w.commerce] })).unwrap();
    let st = at_top.doc();
    for id in [&w.person, &w.alice, &w.bob, &w.carol] {
        assert!(st.by_uuid(Uuid::parse(id).unwrap()).is_none_or(|o| !st.is_alive(o)), "{id} went with Commerce");
    }
    assert!(slots(st).is_empty());
    assert_eq!(st.first_problem(), None);
}

/// A stereotype application that nothing holds, as a project made before may keep one, is still an
/// application: listed, its values counted, and its property kept from removal and a new type.
#[test]
fn an_application_nothing_holds_still_counts() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    let app = obj(&st, &w.application);
    let (model, prop) = st.container(app).unwrap().unwrap();
    st.remove_value(model, prop, &Value::Ref(app)).unwrap();
    let mut s = session_over(reopened(&session_over(st), 1 << 47));
    let st = s.doc();
    assert_eq!(st.container(app).unwrap(), None, "nothing holds it, once saved and reopened");
    let (entity, table) = (obj(st, &w.entity), obj(st, &w.table));
    assert!(applications::is_application(st, app));
    assert_eq!(profiles::applications_of(st, entity).iter().map(|a| a.instance).collect::<Vec<_>>(), [app]);
    assert_eq!(profiles::values_set(st, table), 1);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.table] }));
    assert_eq!(refused.reason, Some(Reason::ValuesSet { name: "table".into(), elements: 1 }));
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": w.table, "type": "Integer" }));
    assert_eq!(refused.reason, Some(Reason::ValuesSet { name: "table".into(), elements: 1 }));
}

/// The world with no object but dave : Person, setting age to `age` and status to Retired, held by
/// no package, as a file may hold one: by the Model at its top level when `top`, else by nothing.
fn world_with_dave(top: bool, age: &[Given]) -> (S, World) {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    for gone in [&w.alice, &w.bob, &w.carol] {
        st.destroy(obj(&st, gone)).unwrap();
    }
    let (person, age_a, status_a) = (obj(&st, &w.person), obj(&st, &w.age), obj(&st, &w.status_attr));
    let retired = archforge_uml::commands::literals(&st, obj(&st, &w.status))[1];
    let dave = st.create(INSTANCE_SPECIFICATION).unwrap();
    st.set(dave, named_element::NAME, Value::str("dave")).unwrap();
    st.push(dave, instance_specification::CLASSIFIER, Value::Ref(person)).unwrap();
    if top {
        let model = archforge_uml::commands::model(&st).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(dave)).unwrap();
    }
    set_slot(&mut st, dave, age_a, age);
    set_slot(&mut st, dave, status_a, &[Given::Literal(retired)]);
    (session_over(st), w)
}

/// An instance no package holds is said before a literal as an object is: dave, at the Model's top
/// level, setting status to Retired is named, though Active set next to Retired before him.
#[test]
fn removing_a_literal_names_an_instance_no_package_holds_before_a_literal() {
    let (s, w) = world_with_dave(true, &[]);
    let mut st = reopened(&s, 1 << 47);
    let (status, active, status_a) = (obj(&st, &w.status), obj(&st, &w.active), obj(&st, &w.status_attr));
    let retired = archforge_uml::commands::literals(&st, status)[1];
    let dave = st.referrers(status_a).into_iter().find_map(|(sl, _)| st.container(sl).ok().flatten().map(|(o, _)| o)).unwrap();
    let held: Vec<Obj> = st.list(dave, instance_specification::SLOT).unwrap().iter().filter_map(Value::as_ref).collect();
    let status_slots: Vec<Obj> = held.into_iter().filter(|sl| st.get(*sl, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(status_a)).collect();
    for sl in status_slots {
        archforge_core::destroy_with_links(&mut st, sl).unwrap();
    }
    let next = st.create(archforge_uml::PROPERTY).unwrap();
    st.set(next, named_element::NAME, Value::str("next")).unwrap();
    st.set(next, typed_element::TYPE, Value::Ref(status)).unwrap();
    st.push(status, archforge_uml::data_type::OWNED_ATTRIBUTE, Value::Ref(next)).unwrap();
    set_slot(&mut st, active, next, &[Given::Literal(retired)]);
    set_slot(&mut st, dave, status_a, &[Given::Literal(retired)]);
    let retired = id_of(&st, retired);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [retired] }));
    assert_eq!(refused.message, "the object dave sets status to Retired; change it in the file first");
}

/// An InstanceSpecification no package holds that is no stereotype application, at the Model's top
/// level or in nothing, is guarded as an object is, its values never counted as a stereotype's:
/// while dave : Person sets age, removing age or Person, retyping age, and removing Retired, which
/// he sets status to, are each refused naming him; with his slot of age empty, removing age takes
/// the slot along, which undo brings back (AR-948).
#[test]
fn an_instance_no_package_holds_is_guarded_as_an_object_is() {
    for top in [true, false] {
        let (mut s, w) = world_with_dave(top, &[Given::Integer(60)]);
        let st = s.doc();
        let retired = id_of(st, archforge_uml::commands::literals(st, obj(st, &w.status))[1]);
        assert_eq!(profiles::values_set(st, obj(st, &w.age)), 0, "top {top}: never a stereotype's value");
        let set = Some(Reason::ObjectsSet { name: "age".into(), objects: Box::new(["dave".into()]), count: 1, kind: Instance::Object });
        let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.age] }));
        assert_eq!(refused.message, "age is set on the object dave; change it in the file first", "top {top}");
        assert_eq!(refused.reason, set, "top {top}");
        let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": w.age, "type": "String" }));
        assert_eq!(refused.reason, set, "top {top}: {}", refused.message);
        let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.person] }));
        let classified = Reason::ObjectsClassified { name: "Person".into(), objects: Box::new(["dave".into()]), count: 1, kind: Instance::Object };
        assert_eq!(refused.reason, Some(classified), "top {top}: {}", refused.message);
        let refused = refusal(&mut s, "element.remove", json!({ "ids": [retired] }));
        assert_eq!(refused.reason, Some(naming("Retired", "status", &["dave"], 1)), "top {top}: {}", refused.message);
        let (mut s, w) = world_with_dave(top, &[]);
        let (before, age) = (picture(s.doc()), obj(s.doc(), &w.age));
        let (held, dave) = slots(s.doc()).into_iter().find(|(_, f, _, _)| *f == Some(age)).map(|(h, _, o, _)| (h, o.unwrap())).unwrap();
        s.execute("element.remove", &json!({ "ids": [w.age] })).unwrap_or_else(|e| panic!("top {top}: {e}"));
        let st = s.doc();
        assert!(!st.is_alive(age) && !st.is_alive(held), "top {top}: the empty slot went with age");
        assert!(st.is_alive(dave) && slots(st).iter().any(|(_, _, o, _)| *o == Some(dave)), "top {top}: dave stays with his status");
        assert_eq!(st.first_problem(), None, "top {top}");
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "top {top}: undo brings back age and the empty slot");
    }
}

/// The world without the ghost, with the enumeration Status holding the attributes code : Integer
/// and next : Status, as a file may give an enumeration attributes though no command does, and its
/// literal Active setting code to `code`, as a file may give a literal slots: UML makes a literal an
/// InstanceSpecification. The ids of code and next.
fn world_with_coded_literal(code: &[Given]) -> (S, World, String, String) {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    let (status, active) = (obj(&st, &w.status), obj(&st, &w.active));
    let integer = st.get(obj(&st, &w.age), typed_element::TYPE).unwrap().as_ref().unwrap();
    let mut attribute = |name: &str, ty: Obj| {
        let a = st.create(archforge_uml::PROPERTY).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        st.set(a, typed_element::TYPE, Value::Ref(ty)).unwrap();
        st.push(status, archforge_uml::data_type::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
        a
    };
    let (code_attr, next) = (attribute("code", integer), attribute("next", status));
    set_slot(&mut st, active, code_attr, code);
    let ids = (id_of(&st, code_attr), id_of(&st, next));
    (session_over(st), w, ids.0, ids.1)
}

/// A literal's slots are guarded as an object's are, the literal named as a literal, never counted
/// as an object or a stereotype's value: while Active sets code, an attribute of its enumeration,
/// removing code, giving it another type or bounds its value breaks is each refused naming the
/// literal; with its slot of code empty, removing code takes the slot along, which undo brings back
/// (AR-948).
#[test]
fn a_literals_slots_are_guarded_as_an_objects_are_naming_it_as_a_literal() {
    let (mut s, w, code, _) = world_with_coded_literal(&[Given::Integer(7)]);
    let st = s.doc();
    let active = obj(st, &w.active);
    assert!(
        !archforge_uml::objects::is_object(st, active) && !applications::is_application(st, active),
        "a literal, neither an object nor an application"
    );
    assert_eq!(profiles::values_set(st, obj(st, &code)), 0, "never a stereotype's value");
    let set = Some(Reason::ObjectsSet { name: "code".into(), objects: Box::new(["Active".into()]), count: 1, kind: Instance::Literal });
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [code] }));
    assert_eq!(refused.message, "code is set on the literal Active; change it in the file first");
    assert_eq!(refused.reason, set);
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": code, "type": "String" }));
    assert_eq!((refused.reason, refused.key.as_deref()), (set, Some("type")), "{}", refused.message);
    let refused = refusal(&mut s, "uml.attribute.set", json!({ "attribute": code, "multiplicity": "2" }));
    assert_eq!(refused.message, "the values set on the literal Active do not fit code [2]; change it in the file first");
    let misfit = ObjectsMisfit { name: "code".into(), objects: Box::new(["Active".into()]), count: 1, bounds: "2".into(), kind: Instance::Literal };
    assert_eq!(refused.reason, Some(Reason::ObjectsMisfit(Box::new(misfit))));
    let (mut s, w, code, _) = world_with_coded_literal(&[]);
    let (before, feature, active) = (picture(s.doc()), obj(s.doc(), &code), obj(s.doc(), &w.active));
    let held = slots(s.doc()).into_iter().find(|(_, f, _, _)| *f == Some(feature)).map(|(h, _, _, _)| h).unwrap();
    s.execute("element.remove", &json!({ "ids": [code] })).unwrap();
    let st = s.doc();
    assert!(!st.is_alive(feature) && !st.is_alive(held), "the empty slot went with code");
    assert!(st.is_alive(active));
    assert_eq!(st.first_problem(), None);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings back code and the empty slot");
}

/// One refusal names one kind of instance, the objects before the literals: while bob, alice and
/// carol set age and the literal Active sets it too, as a file may have it, removing age counts the
/// three objects alone; once they are gone, it names the literal (AR-948).
#[test]
fn a_refusal_names_the_objects_before_the_literals() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    let (active, age) = (obj(&st, &w.active), obj(&st, &w.age));
    set_slot(&mut st, active, age, &[Given::Integer(7)]);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.age] }));
    assert_eq!(refused.message, "age is set on 3 objects; clear it first");
    assert_eq!(refused.reason, Some(Reason::ObjectsSet { name: "age".into(), objects: Box::new([]), count: 3, kind: Instance::Object }));
    let mut st = reopened(&s, 1 << 47);
    for gone in [&w.alice, &w.bob, &w.carol] {
        st.destroy(obj(&st, gone)).unwrap();
    }
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.age] }));
    assert_eq!(refused.message, "age is set on the literal Active; change it in the file first");
}

/// A literal a value in another literal's slot names stays while that literal does, which is named
/// as a literal: while Active sets next to Retired, removing Retired is refused naming Active
/// (AR-948).
#[test]
fn removing_a_literal_a_literals_slot_names_is_refused_naming_it_as_a_literal() {
    let (s, w, _, next) = world_with_coded_literal(&[Given::Integer(7)]);
    let mut st = reopened(&s, 1 << 47);
    let (active, feature) = (obj(&st, &w.active), obj(&st, &next));
    let retired = archforge_uml::commands::literals(&st, obj(&st, &w.status))[1];
    set_slot(&mut st, active, feature, &[Given::Literal(retired)]);
    let retired = id_of(&st, retired);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [retired] }));
    assert_eq!(refused.message, "the literal Active sets next to Retired; change it in the file first");
    let objects = Box::new(["Active".into()]);
    let named = ObjectsName { named: "Retired".into(), property: "next".into(), objects, count: 1, kind: Instance::Literal };
    assert_eq!(refused.reason, Some(Reason::ObjectsName(Box::new(named))));
}

/// A literal whose slot names another goes with it when both are removed in one step, whichever is
/// named first, once no object names either, as nothing that stays is left naming them.
#[test]
fn removing_a_literal_with_the_literal_its_slot_names_takes_both() {
    for first in [true, false] {
        let (s, w, _, next) = world_with_coded_literal(&[Given::Integer(7)]);
        let mut st = reopened(&s, 1 << 47);
        let (active, feature) = (obj(&st, &w.active), obj(&st, &next));
        let retired = archforge_uml::commands::literals(&st, obj(&st, &w.status))[1];
        set_slot(&mut st, active, feature, &[Given::Literal(retired)]);
        let status_attr = obj(&st, &w.status_attr);
        for o in [&w.alice, &w.bob, &w.carol].map(|o| obj(&st, o)) {
            let slots: Vec<Obj> = st.list(o, instance_specification::SLOT).unwrap().iter().filter_map(Value::as_ref).collect();
            let status_slots: Vec<Obj> =
                slots.into_iter().filter(|sl| st.get(*sl, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(status_attr)).collect();
            for sl in status_slots {
                archforge_core::destroy_with_links(&mut st, sl).unwrap();
            }
        }
        let (active, retired) = (id_of(&st, active), id_of(&st, retired));
        let ids = if first { [active.clone(), retired.clone()] } else { [retired.clone(), active.clone()] };
        let mut s = session_over(st);
        run(&mut s, "element.remove", json!({ "ids": ids }));
        let st = s.doc();
        let left = archforge_uml::commands::literals(st, obj(st, &w.status));
        assert!(left.iter().all(|l| ![&active, &retired].contains(&&id_of(st, *l))), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
    }
}

/// A literal an object names is said before one only a literal names: alice setting status to
/// Retired is named, not Active setting next to it.
#[test]
fn removing_a_literal_names_the_object_before_the_literal_naming_it() {
    let (s, w, _, next) = world_with_coded_literal(&[Given::Integer(7)]);
    let mut st = reopened(&s, 1 << 47);
    let (active, feature) = (obj(&st, &w.active), obj(&st, &next));
    let retired = archforge_uml::commands::literals(&st, obj(&st, &w.status))[1];
    set_slot(&mut st, active, feature, &[Given::Literal(retired)]);
    let (alice, status_attr) = (obj(&st, &w.alice), obj(&st, &w.status_attr));
    let slots: Vec<Obj> = st.list(alice, instance_specification::SLOT).unwrap().iter().filter_map(Value::as_ref).collect();
    let status_slots: Vec<Obj> = slots.into_iter().filter(|sl| st.get(*sl, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(status_attr)).collect();
    for sl in status_slots {
        archforge_core::destroy_with_links(&mut st, sl).unwrap();
    }
    set_slot(&mut st, alice, status_attr, &[Given::Literal(retired)]);
    let retired = id_of(&st, retired);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [retired] }));
    assert_eq!(refused.message, "the object alice sets status to Retired; clear it first");
}

/// A package with no parent goes with all it holds, associations included: alice setting
/// Employment's and Staffing's ends to carol, all in a top-level Commerce, removing Commerce takes
/// them all, as the associations that go with its classes are checked as part of it.
#[test]
fn removing_a_top_level_package_takes_its_associations_and_the_objects_setting_their_ends() {
    let (s, w, links) = world_with_links(true);
    let mut st = reopened(&s, 1 << 47);
    let commerce = obj(&st, &w.commerce);
    let (parent, prop) = st.container(commerce).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(commerce)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(commerce)).unwrap();
    let (alice, employment) = (obj(&st, &w.alice), obj(&st, &links.employment));
    let mut s = session_over(st);
    run(&mut s, "element.remove", json!({ "ids": [w.commerce] }));
    let st = s.doc();
    assert!(!st.is_alive(commerce) && !st.is_alive(alice) && !st.is_alive(employment));
    assert_eq!(st.first_problem(), None);
}

/// The links of [`world_with_links`].
struct Links {
    shop: String,
    staffing: String,
    employment: String,
    badge: String,
}

/// The world without the ghost, with links alice sets, as a file may hold them: the n-ary
/// association Staffing joining Person, Employee and Shop, a new class, its end at Employee the role
/// employee, and the association Employment from Person to Employee, its end at Employee the role
/// staff holding the qualifier badge : Integer. Alice sets employee and staff to carol and badge to
/// 7 when `set`, and holds an empty slot of each otherwise.
fn world_with_links(set: bool) -> (S, World, Links) {
    let (mut s, w) = world_without_ghost();
    let shop = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Shop" }));
    let staffing = s.execute("uml.association.add-nary", &json!({ "classes": [w.person, w.employee, shop], "name": "Staffing" })).unwrap().value;
    let employment = s.execute("uml.association.add", &json!({ "from": w.person, "to": w.employee, "name": "Employment" })).unwrap().value;
    let (staffing_id, employment_id) = (staffing["id"].as_str().unwrap().to_string(), employment["id"].as_str().unwrap().to_string());
    run(&mut s, "uml.association.set-end", json!({ "association": employment_id, "end": 1, "role": "staff" }));
    let badge = run(&mut s, "uml.qualifier.add", json!({ "association": employment_id, "end": 1, "name": "badge", "type": "Integer" }));
    let mut st = reopened(&s, 1 << 46);
    let (alice, carol) = (obj(&st, &w.alice), obj(&st, &w.carol));
    let given = |v: Given| if set { vec![v] } else { Vec::new() };
    for end in [&staffing["ends"][1], &employment["ends"][1]] {
        let end = obj(&st, end.as_str().unwrap());
        set_slot(&mut st, alice, end, &given(Given::Instance(carol)));
    }
    let feature = obj(&st, &badge);
    set_slot(&mut st, alice, feature, &given(Given::Integer(7)));
    (session_over(st), w, Links { shop, staffing: staffing_id, employment: employment_id, badge })
}

/// An association's end and a qualifier an object sets are properties its slots need, as an
/// attribute is: while alice sets them, removing an n-ary association's end, moving it or a binary
/// association's end onto another class, giving either end bounds her values break and giving the
/// qualifier another type are each refused naming her, under the parameter each changes; her empty
/// slot of the n-ary end goes with it, which undo brings back (AR-948).
#[test]
fn an_association_end_or_qualifier_an_object_sets_is_guarded_as_an_attribute_is() {
    let (mut s, _, links) = world_with_links(true);
    let set = |name: &str| Some(Reason::ObjectsSet { name: name.into(), objects: Box::new(["alice".into()]), count: 1, kind: Instance::Object });
    let cases = [
        ("uml.association.remove-end", json!({ "association": links.staffing, "end": 1, "binary": true }), "end", "employee"),
        ("uml.association.reconnect-end", json!({ "association": links.staffing, "end": 1, "class": links.shop }), "class", "employee"),
        ("uml.relationship.reconnect", json!({ "relationship": links.employment, "end": "target", "class": links.shop }), "class", "staff"),
        ("uml.qualifier.set", json!({ "qualifier": links.badge, "type": "String" }), "type", "badge"),
    ];
    for (cmd, p, key, name) in cases {
        let refused = refusal(&mut s, cmd, p);
        assert_eq!(refused.message, format!("{name} is set on the object alice; clear it first"), "{cmd}");
        assert_eq!((refused.reason, refused.key.as_deref()), (set(name), Some(key)), "{cmd}");
    }
    for (association, name) in [(&links.staffing, "employee"), (&links.employment, "staff")] {
        let refused = refusal(&mut s, "uml.association.set-end", json!({ "association": association, "end": 1, "multiplicity": "2..3" }));
        let misfit =
            ObjectsMisfit { name: name.into(), objects: Box::new(["alice".into()]), count: 1, bounds: "2..3".into(), kind: Instance::Object };
        assert_eq!((refused.reason, refused.key.as_deref()), (Some(Reason::ObjectsMisfit(Box::new(misfit))), Some("multiplicity")), "{name}");
    }
    let (mut s, _, links) = world_with_links(false);
    let before = picture(s.doc());
    let staffing = obj(s.doc(), &links.staffing);
    let end = archforge_uml::nary::ends(s.doc(), staffing)[1];
    let held = slots(s.doc()).into_iter().find(|(_, f, _, _)| *f == Some(end)).map(|(h, _, _, _)| h).unwrap();
    s.execute("uml.association.remove-end", &json!({ "association": links.staffing, "end": 1, "binary": true })).unwrap();
    let st = s.doc();
    assert!(!st.is_alive(end) && !st.is_alive(held), "the empty slot went with the end");
    assert_eq!(st.first_problem(), None);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings back the end and the empty slot");
}

/// A literal an object's slot names is not removed unseen, alone or with its enumeration: refused,
/// naming the object and the attribute, as one a stereotype value names is (AR-135).
#[test]
fn removing_a_literal_an_objects_slot_names_is_refused() {
    let (s, w) = world_without_ghost();
    let mut failures = Vec::new();
    for (what, gone) in [("the literal", &w.active), ("its enumeration", &w.status)] {
        let mut s = session_over(reopened(&s, 1 << 46));
        let before = picture(s.doc());
        match s.execute("element.remove", &json!({ "ids": [gone] })) {
            Err(EngineError::Failed { error, .. }) => {
                if !(error.message.contains("alice") && error.message.contains("status")) {
                    failures.push(format!("{what}: refused without naming alice's status: {}", error.message));
                }
                assert_eq!(picture(s.doc()), before);
            }
            Err(other) => panic!("{what}: not a refusal: {other}"),
            Ok(_) => {
                let st = s.doc();
                let alice = obj(st, &w.alice);
                let status = obj(st, &w.status_attr);
                let left = slots(st).into_iter().find(|(_, f, o, _)| *o == Some(alice) && *f == Some(status)).map(|(_, _, _, n)| n);
                failures.push(format!("{what}: removed; alice's status slot left with {left:?} values"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The reason a removal is refused for `objects` whose values of `property` name `literal`.
fn naming(literal: &str, property: &str, objects: &[&str], count: usize) -> Reason {
    let objects = objects.iter().map(|o| o.to_string()).collect();
    Reason::ObjectsName(Box::new(ObjectsName { named: literal.into(), property: property.into(), objects, count, kind: Instance::Object }))
}

/// A literal a value in an object's slot names stays while the object does, whatever classifies
/// it: alice : Person sets status to Active, and ghost : Entity, classified by a stereotype, is the
/// only one to name Retired, as its state. Removing either literal is refused naming the objects
/// and the property, typed, never as a stereotype's value; once bob sets status to Active too, both
/// are named (AR-948).
#[test]
fn removing_a_literal_an_object_names_is_refused_whatever_classifies_it() {
    let (mut s, w) = world();
    let state = run(&mut s, "uml.attribute.add", json!({ "class": w.entity, "name": "state", "type": w.status, "multiplicity": "0..1" }));
    let mut st = reopened(&s, 1 << 46);
    let retired = archforge_uml::commands::literals(&st, obj(&st, &w.status))[1];
    let (ghost, feature) = (obj(&st, &w.ghost), obj(&st, &state));
    set_slot(&mut st, ghost, feature, &[Given::Literal(retired)]);
    let retired = id_of(&st, retired);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [retired] }));
    assert_eq!(refused.message, "the object ghost sets state to Retired; clear it first");
    assert_eq!(refused.reason, Some(naming("Retired", "state", &["ghost"], 1)));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.active] }));
    assert_eq!(refused.message, "the object alice sets status to Active; clear it first");
    assert_eq!(refused.reason, Some(naming("Active", "status", &["alice"], 1)));
    let mut st = reopened(&s, 1 << 47);
    let (bob, status, active) = (obj(&st, &w.bob), obj(&st, &w.status_attr), obj(&st, &w.active));
    set_slot(&mut st, bob, status, &[Given::Literal(active)]);
    let mut s = session_over(st);
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.active] }));
    assert_eq!(refused.message, "the objects bob and alice set status to Active; clear it first");
    assert_eq!(refused.reason, Some(naming("Active", "status", &["bob", "alice"], 2)));
}

/// A literal a stereotype's value names is refused as before, by the application's own reason,
/// though an object names it too (AR-135, AR-948).
#[test]
fn a_literal_a_stereotype_value_names_is_still_refused_as_the_applications() {
    let (mut s, w) = world();
    run(&mut s, "uml.attribute.add", json!({ "class": w.entity, "name": "state", "type": w.status, "multiplicity": "0..1" }));
    run(&mut s, "uml.stereotype.set-value", json!({ "element": w.person, "stereotype": w.entity, "property": "state", "values": ["Active"] }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [w.active] }));
    let valued = LiteralValued { literal: "Active".into(), property: "state".into(), stereotype: "Entity".into(), element: "Person".into() };
    assert_eq!(refused.reason, Some(Reason::LiteralValued(Box::new(valued))), "{}", refused.message);
}

// Literals and applications swept up by what handles objects.

/// What handles literals never sweeps up an object: an enumeration lists its literals alone. A
/// kind-of test for InstanceSpecification would match every literal, as UML makes them
/// InstanceSpecifications: what lists objects tests the metaclass itself.
#[test]
fn what_handles_literals_never_sweeps_up_an_object() {
    let (mut s, w) = world_without_ghost();
    let listed = s.execute("uml.enumeration.list", &json!({ "package": w.commerce })).unwrap().value;
    assert_eq!(listed["enumerations"][0]["literals"], json!(["Active", "Retired"]));
    let st = s.doc();
    assert!(st.universe().conforms(ENUMERATION_LITERAL, TypeRef::Class(INSTANCE_SPECIFICATION)), "the trap: a literal is an InstanceSpecification");
    // The package's objects, by the metaclass itself: never a literal, never an application.
    let held = st.list(obj(st, &w.commerce), package::PACKAGED_ELEMENT).unwrap();
    let held = held.iter().filter_map(Value::as_ref).filter(|o| st.class_of(*o).ok() == Some(INSTANCE_SPECIFICATION));
    let names: Vec<String> = held.map(|o| archforge_core::name_of(st, o)).collect();
    assert_eq!(names, ["bob", "alice", "carol"]);
}

/// A package's effective contents list its objects as elements, its enumeration's literals as
/// members, and never a stereotype application, which sits at the project's top level.
#[test]
fn effective_contents_list_objects_never_a_literal_or_an_application_as_one() {
    let (s, w) = world_without_ghost();
    let st = s.doc();
    let context = ResultContext {
        project: Uuid([1; 16]),
        inspected: Inspected::Working { history: 1, revision: 1 },
        package: Uuid::parse(&w.commerce).unwrap(),
    };
    let result = resolve(st, &context, &Limits::DESIGN, &mut Budget::new()).unwrap();
    let of = |metatype| result.elements.iter().filter(move |e| e.key.metatype() == metatype).map(|e| e.names.join("/")).collect::<Vec<_>>();
    let mut objects = of(INSTANCE_SPECIFICATION);
    objects.sort();
    assert_eq!(objects, ["alice", "bob", "carol"]);
    let literals: Vec<_> =
        result.members.iter().filter(|m| m.key.metatype() == ENUMERATION_LITERAL).map(|m| (m.key.role(), m.names.join("/"))).collect();
    assert_eq!(literals, [(Role::Member, "Active".to_string()), (Role::Member, "Retired".to_string())]);
    let application = Uuid::parse(&w.application).unwrap();
    assert!(result.elements.iter().chain(&result.members).all(|r| !r.key.sources().contains(&application)));
}

/// The listings by kind list neither an object nor an application: a package's classes are its
/// classes, and the types are types (an InstanceSpecification is no Type).
#[test]
fn listings_never_list_an_object_or_an_application() {
    let (mut s, w) = world();
    let classes = s.execute("uml.class.list", &json!({ "package": w.commerce })).unwrap().value;
    let names: Vec<&str> = classes["classes"].as_array().unwrap().iter().filter_map(|c| c["name"].as_str()).collect();
    assert_eq!(names, ["Person", "Employee"]);
    let types = s.execute("uml.type.list", &json!({})).unwrap().value;
    let named: Vec<&str> = types["types"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
    for o in ["alice", "bob", "carol", "ghost", "Active", "Retired", ""] {
        assert!(!named.contains(&o), "{o:?} among the types {named:?}");
    }
}

// Names, and saving.

/// An object is told apart from a class by its kind, as UML has it: alice may be named as a class
/// beside it is, and a class Person beside an object Person; two objects of one name, whatever the
/// case, clash as two classes do.
#[test]
fn an_object_shares_a_name_with_a_class_but_never_with_another_object() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 47);
    let (pkg, person) = (obj(&st, &w.commerce), obj(&st, &w.person));
    object(&mut st, pkg, "Person", person);
    assert_eq!(st.first_problem_by(archforge_uml::names::kind), None, "an object Person beside the class Person");
    assert!(archforge_uml::names::clash(&st, pkg, archforge_uml::CLASS, "alice", None).is_none(), "a class may be named alice");
    let clash = archforge_uml::names::clash(&st, pkg, INSTANCE_SPECIFICATION, "ALICE", None);
    assert_eq!(clash, Some(obj(&st, &w.alice)), "two objects named alike clash");
}

/// Objects, their slots and values, and the stereotype application come back from saving as they
/// were, still apart: the objects in their package, the application at the top level.
#[test]
fn objects_and_applications_come_back_from_saving_apart() {
    let (s, w) = world_without_ghost();
    let st = reopened(&s, 1 << 48);
    assert_eq!(picture(&st).len(), picture(s.doc()).len());
    assert_eq!(st.first_problem_by(archforge_uml::names::kind), None);
    let (alice, app) = (obj(&st, &w.alice), obj(&st, &w.application));
    assert!(!applications::is_application(&st, alice) && applications::is_application(&st, app));
    assert_eq!(st.container(alice).unwrap().map(|(c, _)| c), Some(obj(&st, &w.commerce)));
    assert_eq!(st.container(app).unwrap().map(|(c, _)| c), Some(archforge_uml::commands::model(&st).unwrap()));
    assert_eq!(slots(&st).len(), slots(s.doc()).len());
}

/// A stereotype extending InstanceSpecification sees objects alone: alice, of a user's class, and
/// ghost, classified by a stereotype, are of that metaclass; the literal Active, which UML makes an
/// InstanceSpecification, and Entity's application on Person are not.
#[test]
fn only_an_object_is_of_the_metaclass_instance_specification() {
    let (s, w) = world();
    let st = s.doc();
    let of_kind = |id: &str| profiles::is_kind(st, obj(st, id), INSTANCE_SPECIFICATION);
    assert_eq!([&w.alice, &w.ghost, &w.active, &w.application].map(|id| of_kind(id)), [true, true, false, false]);
}

/// Removing a package with no parent together with the many classes it holds, named before it, each
/// class classifying an object beside it, takes them all in one step: 60,000 classes and their
/// objects in 300 packages, more than one request's ids hold, leaving a model that opens (AR-948).
#[test]
fn removing_a_package_with_many_classes_and_their_objects_takes_them_all() {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    let top = st.create(archforge_uml::PACKAGE).unwrap();
    st.set(top, named_element::NAME, Value::str("Catalog")).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(top)).unwrap();
    let mut named = Vec::new();
    for i in 0..300 {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(p, named_element::NAME, Value::str(&format!("P{i}"))).unwrap();
        st.push(top, package::PACKAGED_ELEMENT, Value::Ref(p)).unwrap();
        for k in 0..200 {
            let c = st.create(archforge_uml::CLASS).unwrap();
            st.set(c, named_element::NAME, Value::str(&format!("C{k}"))).unwrap();
            st.push(p, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
            object(&mut st, p, &format!("o{k}"), c);
            named.push(c);
        }
    }
    named.push(top);
    archforge_uml::commands::remove_elements(&mut st, &named).unwrap();
    let st = reopened(&session_over(st), 1 << 40);
    assert_eq!(st.first_problem(), None);
    assert_eq!(st.alive().count(), 1, "the model alone stays");
}

/// An object a removal takes along takes the value naming it in an object that stays, and the slot
/// the value alone set (AR-955). dave in a top-level Archive, carol in Commerce setting friend to
/// dave: removing Archive leaves carol without a friend and a model that opens, never an untyped
/// store error.
#[test]
fn removing_an_object_takes_the_value_another_names_it_in_along() {
    let (mut s, w) = world_without_ghost();
    let archive = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    let mut st = reopened(&s, 1 << 47);
    let pkg = obj(&st, &archive);
    let (parent, prop) = st.container(pkg).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(pkg)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(pkg)).unwrap();
    let person = obj(&st, &w.person);
    let dave = object(&mut st, pkg, "dave", person);
    let alice = obj(&st, &w.alice);
    let friend = st
        .list(alice, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(|s| st.get(s.as_ref()?, slot::DEFINING_FEATURE).ok()?.as_ref())
        .find(|a| st.get(*a, named_element::NAME).unwrap().as_str() == Some("friend"))
        .unwrap();
    let carol = obj(&st, &w.carol);
    let had = st.list(carol, instance_specification::SLOT).unwrap();
    set_slot(&mut st, carol, friend, &[Given::Instance(dave)]);
    let mut s = session_over(st);
    run(&mut s, "element.remove", json!({ "ids": [archive] }));
    let st = s.doc();
    assert!(!st.is_alive(dave));
    assert_eq!(st.list(carol, instance_specification::SLOT).unwrap(), had, "her other slots stay");
    assert_eq!(st.first_problem(), None);
}

/// A slot no instance holds, as a hand-edited file may keep one, is no object's: it goes with its
/// property, values and all, leaving a model that opens, never an untyped store error about the
/// feature it needs.
#[test]
fn removing_an_attribute_takes_a_slot_no_instance_holds_along() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 47);
    let (alice, nicknames) = (obj(&st, &w.alice), obj(&st, &w.nicknames));
    let detached = st
        .list(alice, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(Value::as_ref)
        .find(|s| st.get(*s, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(nicknames))
        .unwrap();
    st.remove_value(alice, instance_specification::SLOT, &Value::Ref(detached)).unwrap();
    assert!(st.is_alive(detached) && st.container(detached).unwrap().is_none(), "the slot stays, held by nothing");
    let mut s = session_over(st);
    run(&mut s, "element.remove", json!({ "ids": [w.nicknames] }));
    let st = s.doc();
    assert!(!st.is_alive(nicknames) && !st.is_alive(detached));
    assert_eq!(st.first_problem(), None);
}

/// A property's default that names an object goes with the object, as one naming a literal goes
/// with the literal: dave in a top-level Archive, Person's friend defaulting to dave, removing
/// Archive leaves friend with no default and a model that opens, never an untyped store error.
#[test]
fn removing_an_object_takes_a_default_naming_it_along() {
    let (mut s, w) = world_without_ghost();
    let archive = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    let mut st = reopened(&s, 1 << 47);
    let pkg = obj(&st, &archive);
    let (parent, prop) = st.container(pkg).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(pkg)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(pkg)).unwrap();
    let person = obj(&st, &w.person);
    let dave = object(&mut st, pkg, "dave", person);
    let alice = obj(&st, &w.alice);
    let friend = st
        .list(alice, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(|s| st.get(s.as_ref()?, slot::DEFINING_FEATURE).ok()?.as_ref())
        .find(|a| st.get(*a, named_element::NAME).unwrap().as_str() == Some("friend"))
        .unwrap();
    let ty = st.get(friend, typed_element::TYPE).unwrap().as_ref();
    let default = values::make(&mut st, &Given::Instance(dave), ty).unwrap();
    st.set(friend, archforge_uml::property::DEFAULT_VALUE, Value::Ref(default)).unwrap();
    let mut s = session_over(st);
    run(&mut s, "element.remove", json!({ "ids": [archive] }));
    let st = s.doc();
    assert!(!st.is_alive(dave) && !st.is_alive(default));
    assert_eq!(st.get(friend, archforge_uml::property::DEFAULT_VALUE).unwrap(), Value::Null);
    assert_eq!(st.first_problem(), None);
}

/// Two top-level packages removed in one step, an object in one naming an object in the other: both
/// go, the value naming it first, in either order they are named, leaving a model that opens, never
/// an untyped store error. dave in Archive, erin in Annex setting friend to dave.
#[test]
fn removing_two_packages_whose_objects_name_each_other_takes_both_in_either_order() {
    let (mut s, w) = world_without_ghost();
    let archive = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    let annex = run(&mut s, "uml.package.add", json!({ "name": "Annex" }));
    let mut st = reopened(&s, 1 << 47);
    let model = archforge_uml::commands::model(&st).unwrap();
    let (pkg, other) = (obj(&st, &archive), obj(&st, &annex));
    for p in [pkg, other] {
        let (parent, prop) = st.container(p).unwrap().unwrap();
        st.remove_value(parent, prop, &Value::Ref(p)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    }
    let person = obj(&st, &w.person);
    let dave = object(&mut st, pkg, "dave", person);
    let erin = object(&mut st, other, "erin", person);
    let alice = obj(&st, &w.alice);
    let friend = st
        .list(alice, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(|s| st.get(s.as_ref()?, slot::DEFINING_FEATURE).ok()?.as_ref())
        .find(|a| st.get(*a, named_element::NAME).unwrap().as_str() == Some("friend"))
        .unwrap();
    set_slot(&mut st, erin, friend, &[Given::Instance(dave)]);
    let mut s = session_over(st);
    for ids in [[&archive, &annex], [&annex, &archive]] {
        run(&mut s, "element.remove", json!({ "ids": ids }));
        let st = s.doc();
        assert!(!st.is_alive(dave) && !st.is_alive(erin), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        s.undo().unwrap();
    }
}

/// A nested package removed hands its objects up, and a value naming one of them stays with it:
/// dave in Sub inside Commerce, carol setting friend to dave, removing Sub leaves dave in Commerce
/// and carol's value naming him.
#[test]
fn removing_a_nested_package_keeps_the_values_naming_its_objects() {
    let (mut s, w) = world_without_ghost();
    let sub = run(&mut s, "uml.package.add", json!({ "name": "Sub", "parent": w.commerce }));
    let mut st = reopened(&s, 1 << 47);
    let (pkg, commerce) = (obj(&st, &sub), obj(&st, &w.commerce));
    assert_eq!(st.container(pkg).unwrap().map(|(h, _)| h), Some(commerce), "Sub sits in Commerce");
    let person = obj(&st, &w.person);
    let dave = object(&mut st, pkg, "dave", person);
    let alice = obj(&st, &w.alice);
    let friend = st
        .list(alice, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(|s| st.get(s.as_ref()?, slot::DEFINING_FEATURE).ok()?.as_ref())
        .find(|a| st.get(*a, named_element::NAME).unwrap().as_str() == Some("friend"))
        .unwrap();
    let carol = obj(&st, &w.carol);
    let slot = set_slot(&mut st, carol, friend, &[Given::Instance(dave)]);
    let value = st.list(slot, slot::VALUE).unwrap()[0].as_ref().unwrap();
    let mut s = session_over(st);
    run(&mut s, "element.remove", json!({ "ids": [sub] }));
    let st = s.doc();
    assert!(!st.is_alive(pkg));
    assert_eq!(st.container(dave).unwrap().map(|(h, _)| h), Some(commerce), "dave handed up to Commerce");
    assert!(st.is_alive(value), "carol's value naming dave stays");
    assert_eq!(st.get(value, instance_value::INSTANCE).unwrap().as_ref(), Some(dave));
    assert_eq!(st.first_problem(), None);
}

/// Two top-level packages removed in one step, a class in one specializing a class in the other:
/// the generalization goes before either class, in either order they are named, leaving a model
/// that opens, never an untyped store error. Commerce holding Person, Annex holding Contractor,
/// which specializes Person.
#[test]
fn removing_two_packages_a_generalization_crosses_takes_both_in_either_order() {
    let (mut s, w) = world_without_ghost();
    let annex = run(&mut s, "uml.package.add", json!({ "name": "Annex" }));
    let contractor = run(&mut s, "uml.class.add", json!({ "package": annex, "name": "Contractor" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": contractor, "general": w.person }));
    let mut st = reopened(&s, 1 << 47);
    let model = archforge_uml::commands::model(&st).unwrap();
    let (commerce, other) = (obj(&st, &w.commerce), obj(&st, &annex));
    for p in [commerce, other] {
        let (parent, prop) = st.container(p).unwrap().unwrap();
        if parent != model || prop != archforge_core::model::MEMBER {
            st.remove_value(parent, prop, &Value::Ref(p)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        }
    }
    let mut s = session_over(st);
    for ids in [[&w.commerce, &annex], [&annex, &w.commerce]] {
        run(&mut s, "element.remove", json!({ "ids": ids }));
        let st = s.doc();
        assert!(!st.is_alive(commerce) && !st.is_alive(other), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        s.undo().unwrap();
    }
}

/// Two top-level packages removed in one step, each holding an association of its own classes and
/// an object setting one of its ends: each takes its own whole, in either order they are named,
/// never refused for the other's objects. Commerce with Employment, alice setting its end to carol;
/// Annex with Robot, Pairing between robots, r1 setting its end to r2.
#[test]
fn removing_two_packages_each_with_its_own_association_and_objects_takes_both() {
    let (mut s, w, _) = world_with_links(true);
    let annex = run(&mut s, "uml.package.add", json!({ "name": "Annex" }));
    let robot = run(&mut s, "uml.class.add", json!({ "package": annex, "name": "Robot" }));
    let pairing = s.execute("uml.association.add", &json!({ "from": robot, "to": robot, "name": "Pairing" })).unwrap().value;
    let mut st = reopened(&s, 1 << 47);
    let model = archforge_uml::commands::model(&st).unwrap();
    let (commerce, other) = (obj(&st, &w.commerce), obj(&st, &annex));
    for p in [commerce, other] {
        let (parent, prop) = st.container(p).unwrap().unwrap();
        st.remove_value(parent, prop, &Value::Ref(p)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    }
    let robot = obj(&st, &robot);
    let (r1, r2) = (object(&mut st, other, "r1", robot), object(&mut st, other, "r2", robot));
    let end = obj(&st, pairing["ends"][1].as_str().unwrap());
    assert!(st.contains(other, end), "Pairing's end sits in Annex");
    set_slot(&mut st, r1, end, &[Given::Instance(r2)]);
    let mut s = session_over(st);
    for ids in [[&w.commerce, &annex], [&annex, &w.commerce]] {
        run(&mut s, "element.remove", json!({ "ids": ids }));
        let st = s.doc();
        assert!(!st.is_alive(commerce) && !st.is_alive(other) && !st.is_alive(r1), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        s.undo().unwrap();
    }
}

/// Two top-level packages removed in one step, an association class in one joining a class of each,
/// and a class beside it depending on it: the association class goes before either package, and so
/// does what relates it, in either order they are named, leaving a model that opens. Annex holding
/// Pupil, Classroom joining Pupil to Commerce's Person, and Seminar depending on Classroom.
#[test]
fn removing_two_packages_an_association_class_crosses_takes_what_relates_it_first() {
    let (mut s, w) = world_without_ghost();
    let annex = run(&mut s, "uml.package.add", json!({ "name": "Annex" }));
    let pupil = run(&mut s, "uml.class.add", json!({ "package": annex, "name": "Pupil" }));
    let classroom = run(&mut s, "uml.association-class.add", json!({ "from": pupil, "to": w.person, "name": "Classroom" }));
    let seminar = run(&mut s, "uml.class.add", json!({ "package": annex, "name": "Seminar" }));
    let depends = run(&mut s, "uml.dependency.add", json!({ "client": seminar, "supplier": classroom }));
    let mut st = reopened(&s, 1 << 47);
    let model = archforge_uml::commands::model(&st).unwrap();
    let (commerce, other, ac) = (obj(&st, &w.commerce), obj(&st, &annex), obj(&st, &classroom));
    assert!(st.contains(other, ac) && st.contains(other, obj(&st, &depends)), "Classroom and the dependency sit in Annex");
    for p in [commerce, other] {
        let (parent, prop) = st.container(p).unwrap().unwrap();
        if parent != model || prop != archforge_core::model::MEMBER {
            st.remove_value(parent, prop, &Value::Ref(p)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        }
    }
    let mut s = session_over(st);
    for ids in [[&w.commerce, &annex], [&annex, &w.commerce]] {
        run(&mut s, "element.remove", json!({ "ids": ids }));
        let st = s.doc();
        assert!(!st.is_alive(commerce) && !st.is_alive(other) && !st.is_alive(ac), "{ids:?}");
        assert_eq!(st.first_problem(), None, "{ids:?}");
        s.undo().unwrap();
    }
}

/// Association classes that go only because what they join goes are taken apart in their turn,
/// never along with one another: Review and Audit, each joining Shop to Person in Commerce, Audit
/// specializing Review as a file may have it, removing Shop takes both and the generalization
/// between them, whichever goes first, leaving a model that opens, never an untyped store error.
#[test]
fn removing_a_class_takes_association_classes_that_specialize_one_another() {
    let (mut s, w) = world_without_ghost();
    let shop = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Shop" }));
    let review = run(&mut s, "uml.association-class.add", json!({ "from": shop, "to": w.person, "name": "Review" }));
    let audit = run(&mut s, "uml.association-class.add", json!({ "from": shop, "to": w.person, "name": "Audit" }));
    for (k, flip) in [(47, false), (48, true)] {
        let mut st = reopened(&s, 1 << k);
        let (review, audit) = (obj(&st, &review), obj(&st, &audit));
        let (specific, general) = if flip { (review, audit) } else { (audit, review) };
        let g = st.create(archforge_uml::GENERALIZATION).unwrap();
        st.set(g, archforge_uml::generalization::GENERAL, Value::Ref(general)).unwrap();
        st.push(specific, archforge_uml::classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        let mut s = session_over(st);
        run(&mut s, "element.remove", json!({ "ids": [shop] }));
        let st = s.doc();
        assert!(!st.is_alive(review) && !st.is_alive(audit) && !st.is_alive(g), "flip {flip}");
        assert_eq!(st.first_problem(), None, "flip {flip}");
    }
}

/// Removing a generalization takes along an object's empty slot of the feature it reached through
/// it, in one step that undo brings back, the object staying: carol's slot of Person's age, emptied,
/// goes with Employee's generalization of Person.
#[test]
fn removing_a_generalization_takes_an_objects_empty_slot_it_reaches_its_feature_through_along() {
    let (s, w) = world_without_ghost();
    let mut st = reopened(&s, 1 << 46);
    let (carol, age, is_a) = (obj(&st, &w.carol), obj(&st, &w.age), obj(&st, &w.is_a));
    let held = slots(&st).into_iter().find(|(_, f, o, _)| *f == Some(age) && *o == Some(carol)).unwrap().0;
    for v in st.list(held, slot::VALUE).unwrap() {
        st.destroy(v.as_ref().unwrap()).unwrap();
    }
    let mut s = session_over(st);
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [w.is_a] }));
    let st = s.doc();
    assert!(!st.is_alive(is_a) && !st.is_alive(held), "the generalization and carol's empty slot went");
    assert!(st.is_alive(carol) && st.list(carol, instance_specification::SLOT).unwrap().is_empty(), "carol stays, with no slot");
    assert_eq!(st.first_problem(), None);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings back the generalization and the empty slot");
}

/// A generalization goes while an object still inherits its feature another way: with Employee
/// specializing Person through Manager too, Employee's own generalization of Person goes, carol
/// keeping her age; Manager, the way left, is then refused for her, as its generalizations go with
/// it, and goes once she goes with it.
#[test]
fn a_generalization_goes_while_an_object_inherits_its_feature_another_way() {
    let (mut s, w) = world_without_ghost();
    let manager = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Manager" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": w.employee, "general": manager }));
    run(&mut s, "uml.generalization.add", json!({ "specific": manager, "general": w.person }));
    run(&mut s, "element.remove", json!({ "ids": [w.is_a] }));
    let (carol, age) = (obj(s.doc(), &w.carol), obj(s.doc(), &w.age));
    assert!(slots(s.doc()).into_iter().any(|(_, f, o, n)| o == Some(carol) && f == Some(age) && n == 1), "carol keeps her age");
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [manager] }));
    assert_eq!(refused.message, "age is set on the object carol, which would no longer inherit it; clear it first");
    let set = Reason::ObjectsSet { name: "age".into(), objects: Box::new(["carol".into()]), count: 1, kind: Instance::Object };
    assert_eq!(refused.reason, Some(set));
    run(&mut s, "element.remove", json!({ "ids": [manager, w.carol] }));
    assert_eq!(s.doc().first_problem(), None);
}

/// A class an object is classified by and sets nothing of stays while the object does: removing
/// Visitor is refused naming don : Visitor, typed, with what to do first, and an anonymous object
/// by its header; reclassified or removed with it, they stand in the way no more (AR-940).
#[test]
fn removing_a_class_only_objects_are_classified_by_names_them() {
    let (mut s, w) = world_without_ghost();
    let visitor = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Visitor" }));
    let don = run(&mut s, "uml.object.add", json!({ "package": w.commerce, "name": "don", "classifiers": [visitor] }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [visitor] }));
    assert_eq!(refused.message, "Visitor classifies the object don; remove it or change its classifiers first");
    let named = |objects: &[&str]| {
        let objects = objects.iter().map(|o| o.to_string()).collect();
        Some(Reason::ObjectsClassified { name: "Visitor".into(), objects, count: 1, kind: Instance::Object })
    };
    assert_eq!(refused.reason, named(&["don"]));
    let anonymous = run(&mut s, "uml.object.add", json!({ "package": w.commerce, "name": "", "classifiers": [visitor] }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [visitor] }));
    assert_eq!(refused.message, "Visitor classifies the objects don and : Visitor; remove them or change their classifiers first");
    run(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [] }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [visitor] }));
    assert_eq!(refused.reason, named(&[": Visitor"]));
    let (don, gone) = (obj(s.doc(), &don), obj(s.doc(), &anonymous));
    run(&mut s, "element.remove", json!({ "ids": [visitor, anonymous] }));
    let anonymous = gone;
    let st = s.doc();
    assert!(st.is_alive(don) && !st.is_alive(anonymous), "don stays, unclassified");
    assert_eq!(st.first_problem(), None);
}

/// No removal strands an object or reaches the user as the store's own error: every element of a
/// model with objects, their slots and values, links of a binary and an n-ary association, a
/// literal set and an attribute inherited one way or two, ivy : Intern having age only through
/// Manager, removed alone, is either refused, never with the store's "is required by", or goes
/// leaving every object's slot with a feature the object still has, every value with what it names
/// and a model that opens, each removal undone before the next (AR-940).
#[test]
fn no_removal_strands_an_object_or_reaches_the_user_as_a_store_error() {
    let (mut s, w) = world_without_ghost();
    let manager = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Manager" }));
    let intern = run(&mut s, "uml.class.add", json!({ "package": w.commerce, "name": "Intern" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": w.employee, "general": manager }));
    run(&mut s, "uml.generalization.add", json!({ "specific": manager, "general": w.person }));
    run(&mut s, "uml.generalization.add", json!({ "specific": intern, "general": manager }));
    let ivy = run(&mut s, "uml.object.add", json!({ "package": w.commerce, "name": "ivy", "classifiers": [intern] }));
    run(&mut s, "uml.slot.set", json!({ "object": ivy, "feature": w.age, "values": ["20"] }));
    let parenthood = run(&mut s, "uml.association.add", json!({ "from": w.person, "to": w.person, "name": "parenthood" }));
    let walk = run(&mut s, "uml.association.add-nary", json!({ "classes": [w.person, w.person, w.employee], "name": "walk" }));
    run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": [w.alice, w.bob] }));
    run(&mut s, "uml.link.add", json!({ "association": walk, "ends": [w.alice, w.bob, w.carol] }));
    let st = s.doc();
    let slottable = |st: &Store, s: Obj| {
        let holder = st.container(s).unwrap().map(|(o, _)| o).filter(|o| archforge_uml::objects::is_object(st, *o));
        let feature = st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref();
        holder.zip(feature).map(|(o, f)| archforge_uml::slots::slottable_features(st, &archforge_uml::objects::classifiers_of(st, o)).contains(&f))
    };
    let had: Vec<(Obj, bool)> = slots(st).into_iter().filter_map(|(sl, _, _, _)| slottable(st, sl).map(|ok| (sl, ok))).collect();
    let all: Vec<String> = st.alive().map(|o| id_of(st, o)).collect();
    let (mut refused, mut removed) = (0, 0);
    for id in &all {
        match s.execute("element.remove", &json!({ "ids": [id] })) {
            Err(EngineError::Failed { error, .. }) => {
                assert!(!error.message.contains("is required by"), "{id}: the store's own error: {}", error.message);
                refused += 1;
            }
            Err(other) => panic!("{id}: not a refusal: {other}"),
            Ok(_) => {
                let st = s.doc();
                assert_eq!(st.first_problem(), None, "{id}");
                for (sl, was) in &had {
                    if *was && st.is_alive(*sl) {
                        assert_eq!(slottable(st, *sl), Some(true), "{id}: a slot its object no longer has a feature for");
                    }
                }
                let values = st.alive().filter(|v| st.class_of(*v).ok() == Some(archforge_uml::INSTANCE_VALUE));
                assert!(values.into_iter().all(|v| st.get(v, instance_value::INSTANCE).unwrap().as_ref().is_some_and(|i| st.is_alive(i))), "{id}");
                s.undo().unwrap();
                removed += 1;
            }
        }
    }
    assert!(refused > 0 && removed > 0, "{refused} refused, {removed} removed");
}
