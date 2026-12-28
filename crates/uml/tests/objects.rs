//! Objects through the engine (AR-962): an object added to a package, named or anonymous, and
//! classified by none, one or several of the model's classifiers, an abstract class and a built-in
//! type among them; renamed, moved and reclassified, each one undo step; listed; removed with its
//! slots by `element.remove`. A classifier no object takes, a name another object of the package
//! has whatever the case, and a value a reclassification would strand are refused, each with its
//! reason typed, changing nothing. A stereotype application stays out of reach. An object is placed
//! on a package's diagram as a card headed by its underlined title (AR-942), its value after it
//! (AR-926).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::figure::{CARD_HEADER, CARD_INSET, CardTitle, Text, TitleClassifier, Tone};
use archforge_diagram::rules::MAX_SIZE;
use archforge_diagram::{Notation, ProjectView};
use archforge_engine::{CommandError, EngineError, Instance, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, CLASSIFIERS, INSTANCE_SPECIFICATION, OBJECT_MIN_WIDTH, SLOT, STRUCTURE_DIAGRAM, UmlNotation, class, classifier, figures,
    instance_specification, objects, profiles, registry, slot, typed_element,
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

/// A session over `st`.
fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A session over a store with the project's Model, named Shop.
fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
    session_over(st)
}

/// `s`'s model copied, as saving and reopening copies it, for a test to give objects slots
/// straight in the store.
fn reopened(s: &S, start: u64) -> Store {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(start);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    st
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The refusal of `cmd`, which changes neither the model nor its history.
fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let (before, undo) = (picture(s.doc()), s.undo_label().map(str::to_string));
    match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => {
            assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
            assert_eq!(s.undo_label().map(str::to_string), undo, "{cmd} {p} left the history as it was");
            error
        }
        Err(other) => panic!("{cmd} {p}: not a refusal: {other}"),
        Ok(_) => panic!("{cmd} {p} was carried out; it should be refused"),
    }
}

/// The element with the id `id`.
fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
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

/// `cmd` changes the model as one undo step: undone it leaves the model as it was, redone as it
/// made it. Gives the id it made or named.
fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let id = run(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd}");
    id
}

/// The objects `uml.object.list` gives for `package`.
fn listed(s: &mut S, package: &str) -> Vec<Json> {
    let out = s.execute("uml.object.list", &json!({ "package": package })).unwrap();
    out.value["objects"].as_array().unwrap().clone()
}

/// The ids of the classifiers the object `object` of `package` is listed with.
fn classifiers(s: &mut S, package: &str, object: &str) -> Vec<String> {
    let listed = listed(s, package);
    let it = listed.iter().find(|o| o["id"] == json!(object)).unwrap();
    it["classifiers"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()
}

/// A slot of `instance` for `feature` holding `given`, each typed by the feature's type, as a file
/// may give one.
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

/// The slots `instance` holds, each with its feature and its number of values.
fn slots(st: &Store, instance: Obj) -> Vec<(Obj, Obj, usize)> {
    st.list(instance, instance_specification::SLOT)
        .unwrap()
        .iter()
        .filter_map(|v| v.as_ref())
        .map(|s| (s, st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref().unwrap(), st.list(s, slot::VALUE).unwrap().len()))
        .collect()
}

/// A model with the packages Sales and Billing; in Sales the abstract class Person (name : String,
/// age : Integer, friend : Person [0..1]), Customer specializing it (loyalty : Integer) and Order,
/// the interface Payable, the data type Money, the enumeration Status, the primitive type Code, the
/// association places from Customer to Order and the association class Line between Order and
/// Customer; the built-in Integer; the profile Persistence with the stereotype Entity, extending
/// Class.
struct Shop {
    sales: String,
    billing: String,
    person: String,
    customer: String,
    order: String,
    payable: String,
    money: String,
    status: String,
    code: String,
    integer: String,
    places: String,
    line: String,
    persistence: String,
    entity: String,
    name: String,
    age: String,
    friend: String,
    loyalty: String,
}

fn shop(s: &mut S) -> Shop {
    let sales = run(s, "uml.package.add", json!({ "name": "Sales" }));
    let billing = run(s, "uml.package.add", json!({ "name": "Billing" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": sales, "name": name }));
    let (person, customer, order) = (class(s, "Person"), class(s, "Customer"), class(s, "Order"));
    run(s, "uml.class.set", json!({ "class": person, "abstract": true }));
    run(s, "uml.generalization.add", json!({ "specific": customer, "general": person }));
    let attribute = |s: &mut S, class: &str, name: &str, ty: &str, m: &str| {
        run(s, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": m }))
    };
    let name = attribute(s, &person, "name", "String", "");
    let age = attribute(s, &person, "age", "Integer", "");
    let friend = attribute(s, &person, "friend", &person, "0..1");
    let loyalty = attribute(s, &customer, "loyalty", "Integer", "");
    let payable = run(s, "uml.interface.add", json!({ "package": sales, "name": "Payable" }));
    let money = run(s, "uml.data-type.add", json!({ "package": sales, "name": "Money" }));
    let status = run(s, "uml.enumeration.add", json!({ "package": sales, "name": "Status" }));
    let code = run(s, "uml.primitive-type.add", json!({ "package": sales, "name": "Code" }));
    let types = s.execute("uml.type.list", &json!({})).unwrap().value["types"].clone();
    let integer = types.as_array().unwrap().iter().find(|t| t["name"] == "Integer").unwrap()["id"].as_str().unwrap().to_string();
    let places = run(s, "uml.association.add", json!({ "from": customer, "to": order, "name": "places" }));
    let line = run(s, "uml.association-class.add", json!({ "from": order, "to": customer, "name": "Line" }));
    let persistence = run(s, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = run(s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    Shop {
        sales,
        billing,
        person,
        customer,
        order,
        payable,
        money,
        status,
        code,
        integer,
        places,
        line,
        persistence,
        entity,
        name,
        age,
        friend,
        loyalty,
    }
}

/// An object is added anonymous, with no classifier, or named, with one or two; the new one is
/// selected, and the list gives the package's objects in its order, each with its name and its
/// classifiers as `{id, name}`.
#[test]
fn an_object_is_added_named_or_anonymous_with_no_one_or_two_classifiers_and_listed() {
    let mut s = session();
    let w = shop(&mut s);
    let nobody = run(&mut s, "uml.object.add", json!({ "package": w.sales }));
    assert_eq!(s.view().selection, vec![obj(s.doc(), &nobody)], "the new object is selected");
    let don = one_step(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    let eve = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "eve", "classifiers": [w.customer, w.payable] }));
    let customer = json!({ "id": w.customer, "name": "Customer" });
    let expected = vec![
        json!({ "id": nobody, "name": "", "classifiers": [], "specification": null }),
        json!({ "id": don, "name": "don", "classifiers": [customer], "specification": null }),
        json!({ "id": eve, "name": "eve", "classifiers": [customer, { "id": w.payable, "name": "Payable" }], "specification": null }),
    ];
    assert_eq!(listed(&mut s, &w.sales), expected);
    assert!(listed(&mut s, &w.billing).is_empty(), "Billing holds none");
    let st = s.doc();
    assert!([&nobody, &don, &eve].iter().all(|o| objects::is_object(st, obj(st, o))), "each is an object");
}

/// Every kind of classifier the model has classifies an object, an abstract class and a built-in
/// type among them, in the order given; the classifiers as the list gives them, `{id, name}`, are
/// taken back as they are.
#[test]
fn every_kind_of_classifier_classifies_an_object_an_abstract_class_and_a_built_in_type_among_them() {
    let mut s = session();
    let w = shop(&mut s);
    let all = [&w.person, &w.customer, &w.payable, &w.money, &w.status, &w.code, &w.integer, &w.line];
    let o = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "any", "classifiers": all }));
    assert_eq!(classifiers(&mut s, &w.sales, &o), all.map(String::clone));
    let read = listed(&mut s, &w.sales)[0]["classifiers"].as_array().unwrap().iter().rev().cloned().collect::<Vec<_>>();
    one_step(&mut s, "uml.object.set", json!({ "object": o, "classifiers": read }));
    let reversed: Vec<String> = all.iter().rev().map(|c| c.to_string()).collect();
    assert_eq!(classifiers(&mut s, &w.sales, &o), reversed);
}

/// Every classifier refused, by `uml.object.add` and by `uml.object.set` alike, carries its reason
/// typed beside the English, under `classifiers`, changing nothing: a stereotype, which is applied
/// and classifies no object; an association, alone or beside a class, as a link is not made yet;
/// another kind of element; one named twice; more than 32; an id malformed, of nothing, or of an
/// element gone; an empty id; an item that is no id; an item with a key other than `id` and `name`;
/// a template parameter's own classifier; and a UML metaclass.
#[test]
fn every_classifier_refused_carries_its_reason_typed() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    let gone = run(&mut s, "uml.class.add", json!({ "package": w.billing, "name": "Gone" }));
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let t = s.execute("uml.template-parameter.add", &json!({ "classifier": w.order, "name": "T" })).unwrap().value["element"].clone();
    let metaclass = profiles::metaclasses_of(s.doc(), obj(s.doc(), &w.persistence))[0];
    let metaclass = s.doc().uuid(metaclass).unwrap().to_string();
    let many: Vec<String> = (0..=32).map(|i| run(&mut s, "uml.class.add", json!({ "package": w.billing, "name": format!("C{i}") }))).collect();
    let not_one = |name: &str, kind| Reason::ClassifiesNoObject { name: name.into(), kind };
    for (given, reason, english) in [
        (json!([w.entity]), not_one("Entity", "stereotype"), "Entity is a stereotype"),
        (json!([w.places]), not_one("places", "association"), "places is an association; an object of it is a link"),
        (json!([w.customer, w.places]), not_one("places", "association"), "places is an association"),
        (json!([w.sales]), not_one("Sales", "package"), "is a package; an object's classifiers are classes"),
        (json!([w.customer, w.customer]), Reason::NamedTwice { kind: "classifier", name: w.customer.clone() }, "is named twice"),
        (json!(many), Reason::TooMany { kind: "classifier", max: 32 }, "an object has at most 32 classifiers; 33 were given"),
        (json!(["nope"]), Reason::NoElement { id: "nope".into() }, "\"nope\" is not an id"),
        (json!([gone]), Reason::NoElement { id: gone.clone() }, "there is no element"),
        (json!([""]), Reason::IdEmpty { kind: "classifier" }, "an item gives no id"),
        (json!([7]), Reason::IdsExpected { kind: "classifier" }, "7 is not a classifier's id"),
        (json!([{ "id": w.customer, "kind": "class" }]), Reason::NotAnItemKey { key: "kind".into() }, "kind is not a key"),
        (json!([t]), Reason::ParameterElement { name: "T".into(), template: "Order".into() }, "is the template parameter T of Order"),
        (json!([metaclass]), Reason::UmlOwn { metaclass: Some("Class".into()) }, "is the UML metaclass Class"),
    ] {
        let add = json!({ "package": w.sales, "name": "x", "classifiers": given });
        let set = json!({ "object": don, "classifiers": given });
        for (cmd, p) in [("uml.object.add", add), ("uml.object.set", set)] {
            let e = refusal(&mut s, cmd, p.clone());
            assert_eq!((e.reason, e.key.as_deref()), (Some(reason.clone()), Some("classifiers")), "{cmd} {p}: {}", e.message);
            assert!(e.message.contains(english), "{cmd} {p}: {}", e.message);
        }
    }
}

/// An object's name is told apart, whatever the case, from the other objects of its package by
/// `uml.object.add`, `uml.object.rename` and `uml.object.move`, typed as a name an object has; it
/// may be a class's, and objects without a name never clash. Renamed in another case it keeps its
/// place; renamed to nothing it is anonymous, its name free again.
#[test]
fn an_objects_name_is_told_apart_from_its_packages_objects_whatever_the_case_never_from_a_class() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don" }));
    run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "Customer" }));
    let nobody = run(&mut s, "uml.object.add", json!({ "package": w.sales }));
    run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "" }));
    let other = run(&mut s, "uml.object.add", json!({ "package": w.billing, "name": "DON" }));
    let taken = Reason::NameTaken { kind: "object", name: "don".into() };
    for (cmd, p) in [
        ("uml.object.add", json!({ "package": w.sales, "name": "Don" })),
        ("uml.object.rename", json!({ "object": nobody, "name": "DON" })),
        ("uml.object.move", json!({ "object": other, "package": w.sales })),
    ] {
        let e = refusal(&mut s, cmd, p.clone());
        assert_eq!((e.reason, e.key.as_deref()), (Some(taken.clone()), Some("name")), "{cmd} {p}");
        assert_eq!(e.message, "there is an object named don already", "{cmd} {p}");
    }
    let e = refusal(&mut s, "uml.object.rename", json!({ "object": don, "name": " don" }));
    assert_eq!(e.reason, Some(Reason::EdgeSpace), "{}", e.message);
    one_step(&mut s, "uml.object.rename", json!({ "object": don, "name": "Don" }));
    assert_eq!(listed(&mut s, &w.sales)[0]["name"], "Don", "renamed in place");
    one_step(&mut s, "uml.object.rename", json!({ "object": don, "name": "" }));
    assert_eq!(listed(&mut s, &w.sales)[0]["name"], "", "anonymous");
    run(&mut s, "uml.object.move", json!({ "object": other, "package": w.sales }));
}

/// An object moves into another package keeping its id, name and classifiers, as one undo step,
/// selected; into its own package it changes nothing. An id that names no object is refused for
/// what it names: a class as no object, a stereotype application as one.
#[test]
fn an_object_moves_to_another_package_keeping_its_name_and_classifiers() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    run(&mut s, "uml.object.add", json!({ "package": w.billing, "name": "eve" }));
    let undo = s.undo_label().map(str::to_string);
    run(&mut s, "uml.object.move", json!({ "object": don, "package": w.sales }));
    assert_eq!(s.undo_label().map(str::to_string), undo, "a move into its own package keeps no step");
    one_step(&mut s, "uml.object.move", json!({ "object": don, "package": w.billing }));
    assert!(listed(&mut s, &w.sales).is_empty());
    let moved = listed(&mut s, &w.billing);
    assert_eq!(moved[1], json!({ "id": don, "name": "don", "classifiers": [{ "id": w.customer, "name": "Customer" }], "specification": null }));
    assert_eq!(s.view().selection, vec![obj(s.doc(), &don)], "the moved object is selected");
    let e = refusal(&mut s, "uml.object.move", json!({ "object": w.customer, "package": w.sales }));
    assert_eq!(e.message, format!("{} is a class, not an object", w.customer));
    run(&mut s, "uml.profile.apply", json!({ "package": w.sales, "profile": w.persistence }));
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": w.customer, "stereotype": w.entity }));
    for (cmd, p) in [
        ("uml.object.rename", json!({ "object": application, "name": "x" })),
        ("uml.object.move", json!({ "object": application, "package": w.billing })),
        ("uml.object.set", json!({ "object": application, "classifiers": [] })),
    ] {
        assert_eq!(refusal(&mut s, cmd, p).reason, Some(Reason::IsApplication), "{cmd}");
    }
}

/// `uml.object.set` replaces an object's classifiers, as one undo step; left out, they are kept
/// and nothing changes. A slot a new classifier still has, owned or inherited, stays; one only the
/// classifiers it had have goes with them when empty, and refuses the change while it holds a value,
/// typed as a property set on the object; a slot none of the classifiers it had has is no change of
/// this one's and stays.
#[test]
fn set_replaces_the_classifiers_keeps_them_left_out_and_never_strands_a_value() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    let carol = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "carol", "classifiers": [w.customer] }));
    let odd = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "odd", "classifiers": [w.payable] }));
    let undo = s.undo_label().map(str::to_string);
    run(&mut s, "uml.object.set", json!({ "object": don }));
    run(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.customer] }));
    assert_eq!(s.undo_label().map(str::to_string), undo, "the classifiers it has are no change");
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.payable, w.money] }));
    assert_eq!(classifiers(&mut s, &w.sales, &don), [w.payable.clone(), w.money.clone()]);
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [] }));
    assert!(classifiers(&mut s, &w.sales, &don).is_empty());
    run(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.customer] }));
    // Slots, as a file gives them: don's age (Person's, inherited) and loyalty (Customer's) set and
    // name empty; carol's loyalty empty; odd's loyalty set, though Payable has none.
    let mut st = reopened(&s, 1 << 40);
    let o = |st: &Store, id: &str| obj(st, id);
    let (age, loyalty, name) = (o(&st, &w.age), o(&st, &w.loyalty), o(&st, &w.name));
    let (d, c, x) = (o(&st, &don), o(&st, &carol), o(&st, &odd));
    set_slot(&mut st, d, age, &[Given::Integer(30)]);
    set_slot(&mut st, d, loyalty, &[Given::Integer(7)]);
    set_slot(&mut st, d, name, &[]);
    let idle = set_slot(&mut st, c, loyalty, &[]);
    set_slot(&mut st, x, loyalty, &[Given::Integer(1)]);
    let mut s = session_over(st);
    let held = slots(s.doc(), d);
    let stranded = |name: &str| Reason::ObjectsSet { name: name.into(), objects: Box::new(["don".into()]), count: 1, kind: Instance::Object };
    let e = refusal(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.person] }));
    assert_eq!((e.reason, e.key.as_deref()), (Some(stranded("loyalty")), Some("classifiers")));
    assert_eq!(e.message, "loyalty is set on the object don, and no classifier given has loyalty; clear it first");
    let e = refusal(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.payable] }));
    assert_eq!(e.reason, Some(stranded("age")), "the first slot stranded with a value: {}", e.message);
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.payable, w.customer] }));
    assert_eq!(slots(s.doc(), d), held, "Customer has every slot don holds, inherited ones among them");
    one_step(&mut s, "uml.object.set", json!({ "object": carol, "classifiers": [w.person] }));
    assert!(slots(s.doc(), c).is_empty() && !s.doc().is_alive(idle), "the empty slot went with Customer");
    s.undo().unwrap();
    assert_eq!(slots(s.doc(), c), [(idle, loyalty, 0)], "undo brings it back");
    one_step(&mut s, "uml.object.set", json!({ "object": odd, "classifiers": [w.money] }));
    assert_eq!(slots(s.doc(), x).len(), 1, "a slot Payable did not have either is no change of this one's");
}

/// `element.remove` removes an object with its slots and their values, as one undo step; with the
/// class that classifies it, or the attribute it sets, it goes in the same step. A stereotype
/// application's instance stays out of reach, as UML does not remove it on its own.
#[test]
fn element_remove_takes_an_object_with_its_slots_and_never_an_application() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    let eve = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "eve", "classifiers": [w.customer] }));
    let fay = run(&mut s, "uml.object.add", json!({ "package": w.billing, "name": "fay", "classifiers": [w.customer] }));
    let mut st = reopened(&s, 1 << 40);
    let (d, e, f) = (obj(&st, &don), obj(&st, &eve), obj(&st, &fay));
    let (age, friend, loyalty) = (obj(&st, &w.age), obj(&st, &w.friend), obj(&st, &w.loyalty));
    set_slot(&mut st, d, age, &[Given::Integer(30)]);
    set_slot(&mut st, e, friend, &[Given::Instance(d)]);
    set_slot(&mut st, f, loyalty, &[Given::Integer(3)]);
    let mut s = session_over(st);
    let before = picture(s.doc());
    s.execute("element.remove", &json!({ "ids": [eve, don] })).unwrap();
    let st = s.doc();
    assert!(!st.is_alive(d) && !st.is_alive(e), "both went");
    assert!(st.alive().all(|o| st.class_of(o).ok() != Some(SLOT) || st.container(o).unwrap().map(|(h, _)| h) == Some(f)), "with their slots");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo brings them back with their slots and values");
    s.redo().unwrap();
    // An attribute goes with the object that sets it, and a classifier with the object it
    // classifies, each in one step.
    run(&mut s, "element.remove", json!({ "ids": [w.loyalty, fay] }));
    assert!(!s.doc().is_alive(f) && !s.doc().is_alive(loyalty));
    let gil = run(&mut s, "uml.object.add", json!({ "package": w.billing, "name": "gil", "classifiers": [w.money] }));
    run(&mut s, "element.remove", json!({ "ids": [w.money, gil] }));
    // A stereotype application's instance is no object to remove.
    run(&mut s, "uml.profile.apply", json!({ "package": w.sales, "profile": w.persistence }));
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": w.order, "stereotype": w.entity }));
    let e = refusal(&mut s, "element.remove", json!({ "ids": [application] }));
    assert!(matches!(e.reason, Some(Reason::ElementNotRemovable { .. })), "{}", e.message);
}

/// An object's header names it, then its classifiers in their order (AR-969): `don : Customer`,
/// `eve : Customer, Payable`; anonymous, `: Customer`, or `:` with no classifier; named and
/// unclassified, its name alone. A slot reads its feature, then its values as a card writes them,
/// in their order, a String's in quotes, an instance's by its name; an empty one ends at `=`. Each
/// slot is found with its object, a stereotype application's with none.
#[test]
fn an_objects_header_and_its_slots_read_as_its_row_and_card_say_them() {
    let mut s = session();
    let w = shop(&mut s);
    let add = |s: &mut S, name: &str, classifiers: &[&str]| {
        run(s, "uml.object.add", json!({ "package": w.sales, "name": name, "classifiers": classifiers }))
    };
    let don = add(&mut s, "don", &[&w.customer]);
    let eve = add(&mut s, "eve", &[&w.customer, &w.payable]);
    let someone = add(&mut s, "", &[&w.customer]);
    let nothing = add(&mut s, "", &[]);
    let bare = add(&mut s, "bare", &[]);
    let st = s.doc();
    let header = |id: &str| objects::header(st, obj(st, id));
    assert_eq!(header(&don), "don : Customer");
    assert_eq!(header(&eve), "eve : Customer, Payable");
    assert_eq!(header(&someone), ": Customer");
    assert_eq!(header(&nothing), ":");
    assert_eq!(header(&bare), "bare");
    let mut st = reopened(&s, 1 << 41);
    let (d, e) = (obj(&st, &don), obj(&st, &eve));
    let (name, age, friend, loyalty) = (obj(&st, &w.name), obj(&st, &w.age), obj(&st, &w.friend), obj(&st, &w.loyalty));
    let named = set_slot(&mut st, d, name, &[Given::String("Don \"the Don\"".into())]);
    let aged = set_slot(&mut st, d, age, &[Given::Integer(30), Given::Integer(31)]);
    let friendly = set_slot(&mut st, e, friend, &[Given::Instance(d)]);
    let empty = set_slot(&mut st, d, loyalty, &[]);
    assert_eq!(objects::slots(&st, d), vec![named, aged, empty], "in the object's order");
    assert_eq!(objects::slot_text(&st, named), r#"name = "Don \"the Don\"""#);
    assert_eq!(objects::slot_text(&st, aged), "age = 30, 31");
    assert_eq!(objects::slot_text(&st, friendly), "friend = don");
    assert_eq!(objects::slot_text(&st, empty), "loyalty =");
    assert_eq!([named, friendly].map(|x| objects::object_of(&st, x)), [Some(d), Some(e)]);
    let mut s = session_over(st);
    run(&mut s, "uml.profile.apply", json!({ "package": w.sales, "profile": w.persistence }));
    run(&mut s, "uml.attribute.add", json!({ "class": w.entity, "name": "table", "type": "String" }));
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": w.order, "stereotype": w.entity }));
    run(&mut s, "uml.stereotype.set-value", json!({ "element": w.order, "stereotype": w.entity, "property": "table", "values": ["orders"] }));
    let st = s.doc();
    let held = objects::slots(st, obj(st, &application));
    assert_eq!(held.len(), 1, "the application holds its value's slot");
    assert_eq!(objects::object_of(st, held[0]), None, "an application's slot is no object's");
}

/// An object's title slants the names of its abstract classifiers alone, whatever their kind: UML
/// keeps a class's and an association class's abstractness in one property and every other kind's
/// in another.
#[test]
fn an_objects_title_slants_the_abstract_classifiers_of_every_kind() {
    let mut s = session();
    let w = shop(&mut s);
    let kinds = [&w.customer, &w.payable, &w.status, &w.money, &w.code, &w.line];
    let o = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "any", "classifiers": kinds }));
    let slanted = |st: &Store| match objects::title(st, obj(st, &o)) {
        CardTitle::Instance { classifiers, .. } => classifiers.into_iter().map(|c| c.slanted).collect::<Vec<_>>(),
        CardTitle::Named(name) => panic!("an object's title, not the name {name}"),
    };
    assert_eq!(slanted(s.doc()), [false; 6]);
    let mut st = reopened(&s, 1 << 41);
    for (i, kind) in kinds.iter().enumerate() {
        let c = obj(&st, kind);
        let class = st.class_of(c).unwrap();
        assert_eq!(class, CLASSIFIERS[i], "every kind, in their order");
        let own = [class::IS_ABSTRACT, classifier::IS_ABSTRACT].into_iter().find(|p| st.universe().has(class, *p)).unwrap();
        st.set(c, own, Value::Bool(true)).unwrap();
        assert_eq!(slanted(&st), std::array::from_fn::<bool, 6, _>(|at| at <= i), "{class:?}");
    }
}

/// The ids `uml.object.instances` gives for `classifier`, in its order.
fn instances(s: &mut S, classifier: &str) -> Vec<String> {
    let out = s.execute("uml.object.instances", &json!({ "classifier": classifier })).unwrap();
    out.value["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap().to_string()).collect()
}

/// A classifier's instances are the objects that name it among their classifiers (AR-970): an
/// object of two classifiers under each, a subclass's object under the subclass alone, a literal,
/// a stereotype application and an instance no package holds never. They come by package, in Models' order, then in each
/// package's order, whatever order they were made or moved in; each is said with its id, its name,
/// its header and its package. A reclassification takes one away as one undo step.
#[test]
fn a_classifiers_instances_are_the_objects_it_classifies_itself_by_package_then_in_its_order() {
    let mut s = session();
    let w = shop(&mut s);
    let add = |s: &mut S, package: &str, name: &str, classifiers: &[&str]| {
        run(s, "uml.object.add", json!({ "package": package, "name": name, "classifiers": classifiers }))
    };
    let fay = add(&mut s, &w.billing, "fay", &[&w.customer]);
    let don = add(&mut s, &w.sales, "don", &[&w.customer]);
    let eve = add(&mut s, &w.sales, "eve", &[&w.customer, &w.payable]);
    let odd = add(&mut s, &w.sales, "", &[&w.payable]);
    let gil = add(&mut s, &w.billing, "gil", &[&w.customer]);
    run(&mut s, "uml.object.move", json!({ "object": gil, "package": w.sales }));
    let st = add(&mut s, &w.sales, "st", &[&w.status]);
    run(&mut s, "uml.literal.add", json!({ "enumeration": w.status, "name": "Active" }));
    run(&mut s, "uml.profile.apply", json!({ "package": w.sales, "profile": w.persistence }));
    run(&mut s, "uml.stereotype.apply", json!({ "element": w.customer, "stereotype": w.entity }));
    assert_eq!(
        instances(&mut s, &w.customer),
        [don.as_str(), eve.as_str(), gil.as_str(), fay.as_str()],
        "Sales before Billing, gil moved to Sales' end"
    );
    assert_eq!(instances(&mut s, &w.payable), [eve.as_str(), odd.as_str()], "eve under each of her classifiers");
    assert!(instances(&mut s, &w.person).is_empty(), "Customer's objects are not Person's");
    assert_eq!(instances(&mut s, &w.status), [st.as_str()], "a literal is no instance");
    let store = s.doc();
    let ids = |found: Vec<Obj>| found.into_iter().map(|o| store.uuid(o).unwrap().to_string()).collect::<Vec<_>>();
    assert!(objects::instances_of(store, obj(store, &w.entity)).is_empty(), "the application is no object");
    assert_eq!(
        ids(objects::instances_of(store, obj(store, &w.customer))),
        [don.as_str(), eve.as_str(), gil.as_str(), fay.as_str()],
        "the command lists what the model reads"
    );
    let said = s.execute("uml.object.instances", &json!({ "classifier": w.payable })).unwrap().value;
    let expected = json!({ "objects": [
        { "id": eve, "name": "eve", "header": "eve : Customer, Payable", "package": { "id": w.sales, "name": "Sales" } },
        { "id": odd, "name": "", "header": ": Payable", "package": { "id": w.sales, "name": "Sales" } },
    ] });
    assert_eq!(said, expected);
    let undo = s.undo_label().map(str::to_string);
    instances(&mut s, &w.customer);
    assert_eq!(s.undo_label().map(str::to_string), undo, "a read keeps no step");
    run(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.payable] }));
    assert_eq!(instances(&mut s, &w.customer), [eve.as_str(), gil.as_str(), fay.as_str()]);
    assert_eq!(instances(&mut s, &w.payable), [don.as_str(), eve.as_str(), odd.as_str()]);
    s.undo().unwrap();
    assert_eq!(instances(&mut s, &w.customer), [don.as_str(), eve.as_str(), gil.as_str(), fay.as_str()], "undo gives don back");
    // An instance no package holds, as a file may keep one, is no object.
    let mut st = reopened(&s, 1 << 42);
    let stray = st.create(INSTANCE_SPECIFICATION).unwrap();
    st.push(stray, instance_specification::CLASSIFIER, Value::Ref(obj(&st, &w.customer))).unwrap();
    assert!(!objects::instances_of(&st, obj(&st, &w.customer)).contains(&stray), "the stray instance is left out");
    assert_eq!(objects::instances_of(&st, obj(&st, &w.customer)).len(), 4);
}

/// `uml.object.instances` answers for every kind of classifier an object may have, a built-in
/// type and an association class among them, and refuses anything else under `classifier` with
/// its reason typed, as a classifier list does: a package, a stereotype, an association, an id
/// that is none or names nothing.
#[test]
fn instances_are_asked_of_a_classifier_and_anything_else_is_refused_typed() {
    let mut s = session();
    let w = shop(&mut s);
    let any = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "any", "classifiers": [w.integer, w.line, w.money, w.code] }));
    for c in [&w.integer, &w.line, &w.money, &w.code] {
        assert_eq!(instances(&mut s, c), [any.as_str()], "{c}");
    }
    let not_one = |name: &str, kind| Reason::ClassifiesNoObject { name: name.into(), kind };
    for (given, reason, english) in [
        (w.sales.clone(), not_one("Sales", "package"), "Sales is a package"),
        (w.entity.clone(), not_one("Entity", "stereotype"), "Entity is a stereotype"),
        (w.places.clone(), not_one("places", "association"), "places is an association"),
        ("nope".to_string(), Reason::NoElement { id: "nope".into() }, "\"nope\" is not an id"),
    ] {
        let e = refusal(&mut s, "uml.object.instances", json!({ "classifier": given }));
        assert_eq!((e.reason, e.key.as_deref()), (Some(reason), Some("classifier")), "{given}: {}", e.message);
        assert!(e.message.contains(english), "{given}: {}", e.message);
    }
}

/// The nodes `diagram.get` gives for the diagram `d`.
fn nodes(s: &mut S, d: &str) -> Vec<Json> {
    s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"].as_array().unwrap().clone()
}

/// A structure diagram of `package`.
fn diagram(s: &mut S, package: &str) -> String {
    run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": package, "name": "Objects" }))
}

/// An object placed on a package's diagram is one step: undone its node is gone, redone the same
/// node stands again. The diagram lists the card by the object's header, the title it draws.
#[test]
fn an_object_is_placed_on_a_packages_diagram_and_listed_by_its_header() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.customer] }));
    let someone = run(&mut s, "uml.object.add", json!({ "package": w.sales, "classifiers": [w.person] }));
    let d = diagram(&mut s, &w.sales);
    let node = one_step(&mut s, "diagram.place", json!({ "diagram": d, "element": don, "x": 40, "y": 60 }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": someone }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": w.customer }));
    run(&mut s, "diagram.note", json!({ "diagram": d, "text": "why" }));
    let listed = nodes(&mut s, &d);
    let titles: Vec<&Json> = listed.iter().map(|n| &n["title"]).collect();
    assert_eq!(titles, [&json!("don : Customer"), &json!(": Person"), &json!("Customer"), &Json::Null], "a note draws no card");
    assert_eq!((&listed[0]["id"], &listed[0]["element"]), (&json!(node), &json!(don)));
    assert_eq!((&listed[0]["x"], &listed[0]["y"]), (&json!(40.0), &json!(60.0)));
    run(&mut s, "uml.object.rename", json!({ "object": don, "name": "josh" }));
    assert_eq!(nodes(&mut s, &d)[0]["title"], "josh : Customer", "read from the model, never kept on the node");
    assert_eq!(refusal(&mut s, "diagram.place", json!({ "diagram": d, "element": don })).reason, Some(Reason::ShownAlready { name: "josh".into() }));
    s.execute("element.remove", &json!({ "ids": [don] })).unwrap();
    assert_eq!(nodes(&mut s, &d).len(), 3, "its node goes with it");
}

/// An object's card: Object over its title, with no compartment and so no taller than its header;
/// an outsider's says whose it is.
#[test]
fn an_objects_card_is_its_header_alone() {
    let mut s = session();
    let w = shop(&mut s);
    let don = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "don", "classifiers": [w.person] }));
    let (here, away) = (diagram(&mut s, &w.sales), diagram(&mut s, &w.billing));
    let st = s.doc();
    let card = |d: &str| figures::card(st, obj(st, &don), obj(st, d)).unwrap();
    assert_eq!((card(&here).eyebrow, card(&here).elsewhere), (Text::said("Object"), false));
    let outside = Text::Said("Object · {package}", vec![("package", "Sales".into())]);
    assert_eq!((card(&away).eyebrow, card(&away).elsewhere), (outside, true));
    let person = TitleClassifier { name: "Person".into(), slanted: true };
    assert_eq!(card(&here).title, CardTitle::Instance { name: "don".into(), classifiers: vec![person], value: None });
    assert_eq!((card(&here).compartments, card(&here).height()), (Vec::new(), CARD_HEADER));
    assert_eq!((card(&here).tone, card(&here).slanted, card(&here).braces), (Tone::Plain, false, None));
}

/// A structure diagram shows an InstanceSpecification as an object alone: a link and a
/// stereotype's application are outside every diagram, an enumeration's literal is of a kind no
/// diagram shows, and a profile's diagram shows no object. None of them draws a card.
#[test]
fn only_an_object_is_placed_and_never_on_a_profiles_diagram() {
    let mut s = session();
    let w = shop(&mut s);
    let object = |s: &mut S, name: &str, c: &str| run(s, "uml.object.add", json!({ "package": w.sales, "name": name, "classifiers": [c] }));
    let (don, basket) = (object(&mut s, "don", &w.customer), object(&mut s, "basket", &w.order));
    let link = run(&mut s, "uml.link.add", json!({ "association": w.places, "ends": [don, basket] }));
    run(&mut s, "uml.profile.apply", json!({ "package": w.sales, "profile": w.persistence }));
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": w.order, "stereotype": w.entity }));
    let literal = run(&mut s, "uml.literal.add", json!({ "enumeration": w.status, "name": "open" }));
    let d = diagram(&mut s, &w.sales);
    for id in [&link, &application] {
        let refused = refusal(&mut s, "diagram.place", json!({ "diagram": d, "element": id }));
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("element"), Some(Reason::OutsideDiagram { name: id.clone() })));
    }
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": d, "element": literal }));
    assert_eq!(refused.reason, Some(Reason::NotShown { name: "open".into() }));
    let profiles = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.persistence, "name": "Persistence" }));
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": profiles, "element": don }));
    assert_eq!(refused.reason, Some(Reason::OutsideDiagram { name: "don".into() }));
    let st = s.doc();
    let drawn = |id: &str| {
        let card = figures::card(st, obj(st, id), obj(st, &d)).is_some();
        assert_eq!(UmlNotation.drawn_as_card(st, obj(st, id)), card, "{id}: drawn as a card when it draws one");
        card
    };
    assert_eq!([&don, &link, &application, &literal].map(|id| drawn(id)), [true, false, false, false]);
}

/// A new object's card is a quarter wider than its header, never narrower than 120 nor wider than a
/// node may be, and as tall as its header; a width and a height named still win, and a longer name
/// later leaves the card as it was placed.
#[test]
fn a_new_objects_card_is_sized_by_its_header() {
    let mut s = session();
    let w = shop(&mut s);
    let d = diagram(&mut s, &w.sales);
    let wide: Vec<String> =
        (0..5).map(|i| run(&mut s, "uml.class.add", json!({ "package": w.sales, "name": format!("{i}{}", "W".repeat(120)) }))).collect();
    let mut placed = |name: &str, classifiers: &[&str], size: Json| {
        let o = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": name, "classifiers": classifiers }));
        let mut p = json!({ "diagram": d, "element": o });
        p.as_object_mut().unwrap().extend(size.as_object().unwrap().clone());
        run(&mut s, "diagram.place", p);
        let node = nodes(&mut s, &d).pop().unwrap();
        let needs = objects::title(s.doc(), obj(s.doc(), &o)).width() * 1.25 + 2.0 * CARD_INSET;
        (node["width"].as_f64().unwrap(), node["height"].as_f64().unwrap(), f64::from(needs), o)
    };
    let (width, height, needs, object) = placed("theCustomerOfTheYear", &[&w.customer, &w.payable], json!({}));
    assert_eq!((width, height), (needs.ceil(), f64::from(CARD_HEADER)));
    assert!((400.0..600.0).contains(&width), "{width}");
    assert_eq!(placed("", &[], json!({})).0, OBJECT_MIN_WIDTH);
    assert_eq!(placed("", &wide.iter().map(String::as_str).collect::<Vec<_>>(), json!({})).0, MAX_SIZE);
    let (width, height, ..) = placed("wide", &[&w.customer], json!({ "width": 300, "height": 90 }));
    assert_eq!((width, height), (300.0, 90.0));
    run(&mut s, "uml.object.rename", json!({ "object": object, "name": "theCustomerOfTheDecade" }));
    assert_eq!(nodes(&mut s, &d)[0]["width"], json!(needs.ceil()), "a rename keeps the card's size");
}

/// The id of the built-in type `name`, which an attribute of Order typed by it makes when there is none.
fn built_in(s: &mut S, w: &Shop, name: &str) -> String {
    run(s, "uml.attribute.add", json!({ "class": w.order, "name": format!("a{name}"), "type": name }));
    let types = s.execute("uml.type.list", &json!({})).unwrap().value["types"].clone();
    types.as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()["id"].as_str().unwrap().to_string()
}

/// What the object `o` specifies, as it is kept: its value read back, the name of its type and its
/// metaclass; none for none.
fn specified(s: &S, o: &str) -> Option<(Given, String, ClassId)> {
    let st = s.doc();
    let v = objects::specification(st, obj(st, o))?;
    let ty = st.get(v, typed_element::TYPE).unwrap().as_ref().map(|t| archforge_core::name_of(st, t)).unwrap_or_default();
    Some((values::stored(st, v).unwrap(), ty, st.class_of(v).unwrap()))
}

/// The specification `uml.object.list` gives for the object `o` of `package`.
fn listed_value(s: &mut S, package: &str, o: &str) -> Json {
    listed(s, package).into_iter().find(|it| it["id"] == json!(o)).unwrap()["specification"].clone()
}

/// An object's value (UML 2.5.1 §9.9.9.5, AR-926) is set, read back and cleared, each one undo step:
/// kept in its own specification, read by the first of its classifiers whose type reads it and typed
/// by that one, a String's text needing no quotes, an enumeration's literal by its name, any other
/// classifier's, and an unclassified object's, as an expression's text. Written again, the same value
/// specification keeps it; the card writes it after `=` (Fig 9.28), and the list gives it as typed.
#[test]
fn an_objects_value_is_set_read_back_and_cleared() {
    let mut s = session();
    let w = shop(&mut s);
    let (string, boolean) = (built_in(&mut s, &w, "String"), built_in(&mut s, &w, "Boolean"));
    run(&mut s, "uml.literal.add", json!({ "enumeration": w.status, "name": "open" }));
    let object = |s: &mut S, name: &str, classifiers: &[&str]| {
        run(s, "uml.object.add", json!({ "package": w.sales, "name": name, "classifiers": classifiers }))
    };
    let street = object(&mut s, "streetName", &[&string]);
    let d = diagram(&mut s, &w.sales);
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": street }));
    let set = |s: &mut S, o: &str, typed: &str| one_step(s, "uml.object.set", json!({ "object": o, "specification": typed }));
    set(&mut s, &street, "S. Crown Street");
    let text = |t: &str| Given::String(t.into());
    assert_eq!(specified(&s, &street), Some((text("S. Crown Street"), "String".into(), archforge_uml::LITERAL_STRING)));
    assert_eq!(listed_value(&mut s, &w.sales, &street), json!("S. Crown Street"));
    assert_eq!(nodes(&mut s, &d)[0]["title"], json!("streetName : String = \"S. Crown Street\""), "Fig 9.28");
    let kept = objects::specification(s.doc(), obj(s.doc(), &street));
    set(&mut s, &street, "Main Street");
    assert_eq!(objects::specification(s.doc(), obj(s.doc(), &street)), kept, "written in place");
    run(&mut s, "uml.object.rename", json!({ "object": street, "name": "road" }));
    run(&mut s, "uml.object.set", json!({ "object": street, "classifiers": [string] }));
    assert_eq!(specified(&s, &street).map(|v| v.0), Some(text("Main Street")), "left out, kept");
    set(&mut s, &street, "  ");
    assert_eq!((specified(&s, &street), listed_value(&mut s, &w.sales, &street)), (None, Json::Null), "an empty text clears it");
    assert_eq!(kept.map(|v| s.doc().is_alive(v)), Some(false));
    assert_eq!(nodes(&mut s, &d)[0]["title"], json!("road : String"));
    let cases = [
        (vec![w.integer.as_str()], "42", Given::Integer(42), "Integer", archforge_uml::LITERAL_INTEGER),
        (vec![boolean.as_str()], "TRUE", Given::Boolean(true), "Boolean", archforge_uml::LITERAL_BOOLEAN),
        (vec![w.integer.as_str(), string.as_str()], "abc", text("abc"), "String", archforge_uml::LITERAL_STRING),
        (vec![w.integer.as_str(), string.as_str()], "7", Given::Integer(7), "Integer", archforge_uml::LITERAL_INTEGER),
        (vec![w.person.as_str()], "Person(\"don\")", Given::Opaque("Person(\"don\")".into()), "Person", archforge_uml::OPAQUE_EXPRESSION),
        (vec![], "x + 1", Given::Opaque("x + 1".into()), "", archforge_uml::OPAQUE_EXPRESSION),
    ];
    for (i, (classifiers, typed, value, ty, metaclass)) in cases.into_iter().enumerate() {
        let o = object(&mut s, &format!("o{i}"), &classifiers);
        set(&mut s, &o, typed);
        assert_eq!(specified(&s, &o), Some((value, ty.to_string(), metaclass)), "{typed} for {classifiers:?}");
        assert_eq!(listed_value(&mut s, &w.sales, &o), json!(if typed == "TRUE" { "true" } else { typed }), "read back as typed");
    }
    let status = object(&mut s, "state", &[&w.status]);
    set(&mut s, &status, "Open");
    let st = s.doc();
    let open = archforge_uml::commands::literals(st, obj(st, &w.status))[0];
    assert_eq!(specified(&s, &status), Some((Given::Literal(open), "Status".into(), archforge_uml::INSTANCE_VALUE)));
    assert_eq!(listed_value(&mut s, &w.sales, &status), json!("open"));
}

/// A value no classifier of the object reads, so of a type that conforms to none of them (UML 2.5.1
/// §9.8.3), is refused under `specification` with its reason typed, naming its classifiers, and so is
/// one too long or past a whole number's limit; each changes nothing.
#[test]
fn a_value_of_none_of_the_objects_classifiers_is_refused_typed() {
    let mut s = session();
    let w = shop(&mut s);
    let boolean = built_in(&mut s, &w, "Boolean");
    let string = built_in(&mut s, &w, "String");
    let object = |s: &mut S, classifiers: &[&str]| run(s, "uml.object.add", json!({ "package": w.sales, "classifiers": classifiers }));
    let (count, flag, name) = (object(&mut s, &[&w.integer]), object(&mut s, &[&w.integer, &boolean]), object(&mut s, &[&string]));
    let unfit = |value: &str, classifiers: &[&str]| Reason::SpecificationUnfit {
        value: value.into(),
        classifiers: classifiers.iter().map(|c| c.to_string()).collect(),
        kept: false,
    };
    for (o, typed, reason) in [
        (&count, "abc", unfit("abc", &["Integer"])),
        (&flag, "maybe", unfit("maybe", &["Integer", "Boolean"])),
        (
            &count,
            "99999999999999999999",
            Reason::Values(Box::new(archforge_engine::Values {
                property: "specification".into(),
                misfit: archforge_engine::ValueMisfit::PastLimit {
                    value: "99999999999999999999".into(),
                    limit: archforge_engine::WholeLimit::IntegerMax { max: i64::MAX },
                },
            })),
        ),
        (
            &name,
            &"x".repeat(values::MAX_TEXT + 1),
            Reason::Values(Box::new(archforge_engine::Values {
                property: "specification".into(),
                misfit: archforge_engine::ValueMisfit::TooLong { max: values::MAX_TEXT },
            })),
        ),
    ] {
        let e = refusal(&mut s, "uml.object.set", json!({ "object": o, "specification": typed }));
        assert_eq!((e.key.as_deref(), e.reason), (Some("specification"), Some(reason)), "{}", e.message);
    }
    let e = refusal(&mut s, "uml.object.set", json!({ "object": count, "specification": "abc" }));
    assert_eq!(e.message, "\"abc\" is no value of any of the object's classifiers, Integer");
    let e = refusal(&mut s, "uml.object.set", json!({ "object": count, "classifiers": [boolean], "specification": "7" }));
    assert_eq!(e.reason, Some(unfit("7", &["Boolean"])), "read in the classifiers given with it");
}

/// Reclassified, an object keeps its value while its type is, or specializes, one of the new
/// classifiers, or none is given; else the value is read again in theirs and retyped, in place where
/// it reads the same, and where none
/// reads it the change is refused, typed, naming the value kept and those classifiers.
#[test]
fn a_reclassified_object_keeps_a_value_that_conforms_and_refuses_one_that_fits_none() {
    let mut s = session();
    let w = shop(&mut s);
    let string = built_in(&mut s, &w, "String");
    let object = |s: &mut S, classifiers: &[&str], typed: &str| {
        let o = run(s, "uml.object.add", json!({ "package": w.sales, "classifiers": classifiers }));
        run(s, "uml.object.set", json!({ "object": o, "specification": typed }));
        o
    };
    let don = object(&mut s, &[&w.customer], "Customer(\"don\")");
    let kept = objects::specification(s.doc(), obj(s.doc(), &don));
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.person] }));
    assert_eq!(objects::specification(s.doc(), obj(s.doc(), &don)), kept, "a Customer is a Person");
    assert_eq!(specified(&s, &don).map(|v| v.1), Some("Customer".into()), "its type kept");
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [] }));
    assert_eq!(specified(&s, &don).map(|v| v.1), Some("Customer".into()), "kept by an object of no classifier");
    one_step(&mut s, "uml.object.set", json!({ "object": don, "classifiers": [w.order] }));
    assert_eq!(objects::specification(s.doc(), obj(s.doc(), &don)), kept, "the same text, written in place");
    assert_eq!(specified(&s, &don).map(|v| v.1), Some("Order".into()), "and typed by the classifier that read it");
    let answer = object(&mut s, &[&string], "42");
    one_step(&mut s, "uml.object.set", json!({ "object": answer, "classifiers": [w.integer] }));
    assert_eq!(specified(&s, &answer), Some((Given::Integer(42), "Integer".into(), archforge_uml::LITERAL_INTEGER)), "read again and retyped");
    one_step(&mut s, "uml.object.set", json!({ "object": answer, "classifiers": [w.order] }));
    assert_eq!(specified(&s, &answer), Some((Given::Opaque("42".into()), "Order".into(), archforge_uml::OPAQUE_EXPRESSION)));
    let name = object(&mut s, &[&string], "abc");
    let e = refusal(&mut s, "uml.object.set", json!({ "object": name, "classifiers": [w.integer] }));
    let reason = Reason::SpecificationUnfit { value: "abc".into(), classifiers: Box::new(["Integer".into()]), kept: true };
    assert_eq!((e.key.as_deref(), e.reason), (Some("specification"), Some(reason)));
    assert_eq!(e.message, "the object's value \"abc\" is of none of Integer; change or clear the value first");
    one_step(&mut s, "uml.object.set", json!({ "object": name, "classifiers": [w.integer], "specification": "" }));
    assert_eq!(specified(&s, &name), None, "cleared with the change");
}

/// A new object's card is wide enough for its title and its value whole: Fig 9.28's
/// `streetName : String = "S. Crown Street"` about 440 units, as its design was drawn; a value longer
/// than a row is cut in the title, as a row is.
#[test]
fn a_new_objects_card_fits_its_title_and_its_value() {
    let mut s = session();
    let w = shop(&mut s);
    let string = built_in(&mut s, &w, "String");
    let d = diagram(&mut s, &w.sales);
    let street = run(&mut s, "uml.object.add", json!({ "package": w.sales, "name": "streetName", "classifiers": [string] }));
    run(&mut s, "uml.object.set", json!({ "object": street, "specification": "S. Crown Street" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": street }));
    let width = nodes(&mut s, &d)[0]["width"].as_f64().unwrap();
    let st = s.doc();
    let title = figures::card(st, obj(st, &street), obj(st, &d)).unwrap().title;
    assert_eq!(title.value(), Some("\"S. Crown Street\""));
    assert_eq!(width, f64::from(title.width() * 1.25 + 2.0 * CARD_INSET).ceil());
    assert!((420.0..=460.0).contains(&width), "Fig 9.28 is drawn about 440 wide: {width}");
    let bare = objects::title(st, obj(st, &street)).width() * 1.25 + 2.0 * CARD_INSET;
    assert!(width > f64::from(bare) + 100.0, "the value widens it: {width} beside {bare}");
    run(&mut s, "uml.object.set", json!({ "object": street, "specification": "S".repeat(500) }));
    let st = s.doc();
    let long = figures::card(st, obj(st, &street), obj(st, &d)).unwrap().title;
    let value = long.value().unwrap();
    assert!(value.chars().count() == 200 && value.starts_with("\"SSS") && value.ends_with('…'), "{value}");
}
