//! What objects and links have provably wrong against their class model (AR-939), read from the one
//! findings source and through `uml.object.findings`: a value of another type, values past an upper
//! bound, a unique value repeated, a slot of a feature no classifier has, two slots of one feature, an
//! object at a link's end of another type, and more links at an object than the end across allows. A
//! value whose type the model cannot tell is unresolved, and an example that says only part of what it
//! could, or uses a subclass or a class realizing an interface, has nothing wrong.
//!
//! Values and links that no longer fit come from an edit to the class model, which goes through. What
//! no command makes is put into the store, as a file gives it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::findings::{CONTRIBUTORS, collect, shared};
use archforge_uml::object_findings::{RULES, SLOT_TYPE};
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, EXPRESSION, INSTANCE_SPECIFICATION, OPAQUE_EXPRESSION, PROPERTY, SLOT, SUBSTITUTION, classifier, data_type, instance_specification,
    multiplicity_element, named_element, objects, opaque_expression, registry, slot, substitution, typed_element,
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

/// A store over the core, the diagrams and UML, its ids counted up from `start`.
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

fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// `s`'s model as saving and reopening it gives it, new ids counted up from `start`.
fn reopened(s: &S, start: u64) -> Store {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let mut st = store(start);
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    st
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The model made by the commands, in the project named Model: the package Shop with the class Person
/// (name : String, age : Integer [0..1], tags : String [*], friend : Person [0..1]), Employee
/// specializing it and Dog.
struct Shop {
    s: S,
    shop: String,
    person: String,
    employee: String,
    dog: String,
    name: String,
    age: String,
    tags: String,
    friend: String,
}

fn shop() -> Shop {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Model")).unwrap();
    let mut s = session_over(st);
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let mut class = |name: &str| run(&mut s, "uml.class.add", json!({ "package": shop, "name": name }));
    let (person, employee, dog) = (class("Person"), class("Employee"), class("Dog"));
    run(&mut s, "uml.generalization.add", json!({ "specific": employee, "general": person }));
    let [name, age, tags, friend] = [const { String::new() }; 4];
    let mut f = Shop { s, shop, person: person.clone(), employee, dog, name, age, tags, friend };
    f.name = f.attribute(&person, "name", "String", "1");
    f.age = f.attribute(&person, "age", "Integer", "0..1");
    f.tags = f.attribute(&person, "tags", "String", "*");
    f.friend = f.attribute(&person, "friend", &person, "0..1");
    f
}

impl Shop {
    fn attribute(&mut self, class: &str, name: &str, ty: &str, multiplicity: &str) -> String {
        run(&mut self.s, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": multiplicity }))
    }

    fn object(&mut self, name: &str, classifiers: &[&str]) -> String {
        run(&mut self.s, "uml.object.add", json!({ "package": self.shop, "name": name, "classifiers": classifiers }))
    }

    fn set(&mut self, object: &str, feature: &str, values: Json) {
        run(&mut self.s, "uml.slot.set", json!({ "object": object, "feature": feature, "values": values }));
    }

    /// Gives the attribute `attribute` the fields of `to`, as `uml.attribute.set` takes them.
    fn change(&mut self, attribute: &str, to: Json) {
        let mut p = json!({ "attribute": attribute });
        p.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
        run(&mut self.s, "uml.attribute.set", p);
    }

    /// A binary association named `name` from Person, at the end `owner`, to Dog, at the end `pet`, each
    /// end with its multiplicity and whether it is unique.
    fn owns(&mut self, name: &str, owner: (&str, bool), pet: (&str, bool)) -> String {
        let a = run(&mut self.s, "uml.association.add", json!({ "from": self.person, "to": self.dog, "name": name }));
        for (end, role, (multiplicity, unique)) in [(0, "owner", owner), (1, "pet", pet)] {
            let p = json!({ "association": a, "end": end, "role": role, "multiplicity": multiplicity, "unique": unique });
            run(&mut self.s, "uml.association.set-end", p);
        }
        a
    }

    fn link(&mut self, association: &str, ends: &[&str]) -> String {
        run(&mut self.s, "uml.link.add", json!({ "association": association, "ends": ends }))
    }

    /// Changes the model as a file may hold it, past what the commands allow.
    fn as_a_file(&mut self, change: impl FnOnce(&mut Store)) {
        let mut st = reopened(&self.s, (1 << 40) + (self.s.doc().alive().count() as u64) * (1 << 20));
        change(&mut st);
        self.s = session_over(st);
    }

    /// What the objects' rules find, in the findings' order, each as its rule, its status unless it is a
    /// violation, and its paths.
    fn found(&self) -> Vec<String> {
        said(self.s.doc(), &self.s)
    }
}

fn said(st: &Store, s: &S) -> Vec<String> {
    let found = collect(st, &s.token().into(), CONTRIBUTORS);
    let line = |f: &archforge_uml::findings::Finding| {
        let paths: Vec<String> = f.paths.iter().map(ToString::to_string).collect();
        let status = if f.status.word() == "violation" { String::new() } else { format!(" {}", f.status.word()) };
        format!("{}{status}: {}", f.rule, paths.join(" | "))
    };
    found.iter().filter(|f| RULES.contains(&f.rule)).map(line).collect()
}

/// A new slot of `o` for `feature` holding `held`, values made already.
fn slot_of(st: &mut Store, o: Obj, feature: Obj, held: &[Obj]) -> Obj {
    let s = st.create(SLOT).unwrap();
    st.set(s, slot::DEFINING_FEATURE, Value::Ref(feature)).unwrap();
    for v in held {
        st.push(s, slot::VALUE, Value::Ref(*v)).unwrap();
    }
    st.push(o, instance_specification::SLOT, Value::Ref(s)).unwrap();
    s
}

fn value(st: &mut Store, given: &Given) -> Obj {
    values::make(st, given, None).unwrap()
}

const NOTHING: [&str; 0] = [];

// What is reported.

/// A value that is none of its attribute's type is a violation, one for each, said by the object, the
/// slot, the attribute, the value and what the value names, each in full from its package: a whole
/// number of an attribute now a String, and an object of an attribute now typed by another class.
#[test]
fn a_value_of_another_type_is_a_violation_said_by_its_paths() {
    let mut f = shop();
    let (don, jim) = (f.object("don", &[&f.person.clone()]), f.object("jim", &[&f.employee.clone()]));
    f.set(&don, "age", json!(["42"]));
    f.set(&don, "friend", json!([jim]));
    assert_eq!(f.found(), NOTHING);
    f.change(&f.age.clone(), json!({ "type": "String" }));
    f.change(&f.friend.clone(), json!({ "type": f.dog }));
    assert_eq!(
        f.found(),
        [
            "object.slot.type: Model::Shop::don | Model::Shop::don::age | Model::Shop::Person::age | Model::Shop::don::age::42",
            "object.slot.type: Model::Shop::don | Model::Shop::don::friend | Model::Shop::Person::friend | Model::Shop::don::friend::jim | Model::Shop::jim",
        ]
    );
}

/// More values than the attribute's upper bound takes are one violation of the slot.
#[test]
fn more_values_than_the_upper_bound_are_a_violation() {
    let mut f = shop();
    let don = f.object("don", &[&f.person.clone()]);
    f.set(&don, "tags", json!(["a", "b", "c"]));
    f.change(&f.tags.clone(), json!({ "multiplicity": "0..2" }));
    assert_eq!(f.found(), ["object.slot.upper: Model::Shop::don | Model::Shop::don::tags | Model::Shop::Person::tags"]);
    f.change(&f.tags.clone(), json!({ "multiplicity": "0..3" }));
    assert_eq!(f.found(), NOTHING);
}

/// An expression may give no value or several (UML 2.5.1 §8.6.22), so one in a slot of a bounded
/// attribute leaves the bound unresolved, alone in it too; a slot whose other values pass the bound is a
/// violation, and one of an attribute without a bound is neither.
#[test]
fn an_expression_leaves_an_upper_bound_unresolved() {
    let mut f = shop();
    let [don, jim, ann] = ["don", "jim", "ann"].map(|name| f.object(name, &[&f.person.clone()]));
    let (tags, name) = (f.tags.clone(), f.name.clone());
    f.as_a_file(|st| {
        let text = |t: &str| Given::String(t.into());
        for (o, held) in [(&don, vec![text("a"), Given::Opaque("x".into())]), (&jim, vec![text("a"), text("b"), Given::Opaque("x".into())])] {
            let held: Vec<Obj> = held.iter().map(|given| value(st, given)).collect();
            slot_of(st, obj(st, o), obj(st, &tags), &held);
        }
        let alone = value(st, &Given::Opaque("x".into()));
        slot_of(st, obj(st, &ann), obj(st, &name), &[alone]);
    });
    let upper = |f: &Shop| f.found().into_iter().filter(|line| line.starts_with("object.slot.upper")).collect::<Vec<String>>();
    let about = |o: &str, at: &str| format!("Model::Shop::{o} | Model::Shop::{o}::{at} | Model::Shop::Person::{at}");
    let anns = format!("object.slot.upper unresolved: {}", about("ann", "name"));
    assert_eq!(upper(&f), std::slice::from_ref(&anns));
    f.change(&tags, json!({ "multiplicity": "0..1" }));
    let mut all = [format!("object.slot.upper unresolved: {}", about("don", "tags")), format!("object.slot.upper: {}", about("jim", "tags")), anns];
    let mut found = upper(&f);
    all.sort();
    found.sort();
    assert_eq!(found, all);
}

/// One value several times in a unique attribute is one violation of the slot, about the first value
/// that comes again.
#[test]
fn a_value_repeated_in_a_unique_attribute_is_one_violation() {
    let mut f = shop();
    f.change(&f.tags.clone(), json!({ "unique": false }));
    let don = f.object("don", &[&f.person.clone()]);
    f.set(&don, "tags", json!(["a", "b", "b", "a", "b"]));
    assert_eq!(f.found(), NOTHING, "not unique");
    f.change(&f.tags.clone(), json!({ "unique": true }));
    assert_eq!(
        f.found(),
        ["object.slot.unique: Model::Shop::don | Model::Shop::don::tags | Model::Shop::Person::tags | Model::Shop::don::tags::\"b\""]
    );
}

/// A slot of an attribute none of the object's classifiers has is a violation: Dog's breed on a Person,
/// and anything on an object of no classifier.
#[test]
fn a_slot_of_an_attribute_no_classifier_has_is_a_violation() {
    let mut f = shop();
    let breed = f.attribute(&f.dog.clone(), "breed", "String", "1");
    let (don, loose) = (f.object("don", &[&f.person.clone()]), f.object("loose", &[]));
    let age = f.age.clone();
    f.as_a_file(|st| {
        let (hound, seven) = (value(st, &Given::String("hound".into())), value(st, &Given::Integer(7)));
        slot_of(st, obj(st, &don), obj(st, &breed), &[hound]);
        slot_of(st, obj(st, &loose), obj(st, &age), &[seven]);
    });
    assert_eq!(
        f.found(),
        [
            "object.slot.feature: Model::Shop::don | Model::Shop::don::breed | Model::Shop::Dog::breed",
            "object.slot.feature: Model::Shop::loose | Model::Shop::loose::age | Model::Shop::Person::age",
        ]
    );
}

/// A slot of an inherited attribute is a violation once the object's class redefines that attribute: jim
/// of Employee names himself by Person's name, then Employee has one of its own in its place.
#[test]
fn a_slot_of_an_attribute_its_class_redefines_is_a_violation() {
    let mut f = shop();
    let (employee, name) = (f.employee.clone(), f.name.clone());
    let jim = f.object("jim", &[&employee]);
    f.set(&jim, "name", json!(["Jim"]));
    assert_eq!(f.found(), NOTHING);
    let own = f.attribute(&employee, "name", "String", "1");
    f.change(&own, json!({ "redefines": [name] }));
    assert_eq!(f.found(), ["object.slot.feature: Model::Shop::jim | Model::Shop::jim::name | Model::Shop::Person::name"]);
}

/// So is one of an attribute that a file gives an enumeration, once the object's enumeration, which
/// specializes it, redefines that attribute.
#[test]
fn a_slot_of_an_attribute_its_enumeration_redefines_is_a_violation() {
    let mut f = shop();
    let [general, special] = ["Code", "Short"].map(|name| run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": name })));
    let odd = f.object("odd", &[]);
    let mut own = None;
    f.as_a_file(|st| {
        let is_a = st.create(archforge_uml::GENERALIZATION).unwrap();
        st.set(is_a, archforge_uml::generalization::GENERAL, Value::Ref(obj(st, &general))).unwrap();
        st.push(obj(st, &special), classifier::GENERALIZATION, Value::Ref(is_a)).unwrap();
        let [inherited, redefining] = [(&general, "code"), (&special, "short")].map(|(owner, name)| {
            let p = st.create(PROPERTY).unwrap();
            st.set(p, named_element::NAME, Value::str(name)).unwrap();
            st.push(obj(st, owner), data_type::OWNED_ATTRIBUTE, Value::Ref(p)).unwrap();
            p
        });
        own = Some([inherited, redefining].map(|p| st.uuid(p).unwrap()));
        st.push(obj(st, &odd), instance_specification::CLASSIFIER, Value::Ref(obj(st, &special))).unwrap();
        slot_of(st, obj(st, &odd), inherited, &[]);
    });
    assert_eq!(f.found(), NOTHING);
    f.as_a_file(|st| {
        let [inherited, redefining] = own.unwrap().map(|id| st.by_uuid(id).unwrap());
        st.push(redefining, archforge_uml::property::REDEFINED_PROPERTY, Value::Ref(inherited)).unwrap();
    });
    assert_eq!(f.found(), ["object.slot.feature: Model::Shop::odd | Model::Shop::odd::code | Model::Shop::Code::code"]);
}

/// Several slots of one attribute are one violation naming every slot.
#[test]
fn two_slots_of_one_attribute_are_one_violation_naming_both() {
    let mut f = shop();
    let don = f.object("don", &[&f.person.clone()]);
    f.set(&don, "age", json!(["42"]));
    let age = f.age.clone();
    f.as_a_file(|st| {
        let other = value(st, &Given::Integer(43));
        slot_of(st, obj(st, &don), obj(st, &age), &[other]);
    });
    assert_eq!(f.found(), ["object.slot.repeated: Model::Shop::don | Model::Shop::Person::age | Model::Shop::don::age | Model::Shop::don::age"]);
    let found = shared(f.s.doc(), f.s.token());
    let slots: Vec<Uuid> = objects::slots(f.s.doc(), obj(f.s.doc(), &don)).into_iter().map(|s| f.s.doc().uuid(s).unwrap()).collect();
    assert_eq!(found[0].subjects[2..], slots, "each slot is named");
}

/// Two slots that break one rule on one attribute are two findings, as each names its slot.
#[test]
fn each_of_two_slots_gets_its_own_finding() {
    let mut f = shop();
    let don = f.object("don", &[&f.person.clone()]);
    let age = f.age.clone();
    f.as_a_file(|st| {
        for n in [1, 2] {
            let held = [value(st, &Given::Integer(n)), value(st, &Given::Integer(n + 10))];
            slot_of(st, obj(st, &don), obj(st, &age), &held);
        }
    });
    let upper = f.found().into_iter().filter(|line| line.starts_with("object.slot.upper")).count();
    assert_eq!(upper, 2, "{:#?}", f.found());
}

/// An object at a link's end that is no instance of the end's type is a violation, said by the link as
/// its row in Models has it: rex, no Dog once his classifier is gone from the file and Person in its
/// place.
#[test]
fn an_object_of_another_class_at_a_links_end_is_a_violation() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("*", true));
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    assert_eq!(f.found(), NOTHING);
    let (dog, person) = (f.dog.clone(), f.person.clone());
    f.as_a_file(|st| {
        let (rex, dog, person) = (obj(st, &rex), obj(st, &dog), obj(st, &person));
        st.remove_value(rex, instance_specification::CLASSIFIER, &Value::Ref(dog)).unwrap();
        st.push(rex, instance_specification::CLASSIFIER, Value::Ref(person)).unwrap();
    });
    let link = "Model::Shop::don —owner/pet— rex";
    assert_eq!(
        f.found(),
        [format!("link.end.type: {link} | {link}::pet | Model::Shop::owns::pet | {link}::pet::rex | Model::Shop::rex")],
        "owned by the association, the end is qualified by it"
    );
}

/// More links at an object than the upper bound of the end across are a violation about the object,
/// the end and the links: don has three dogs where an owner has two at most, and rex, once jim owns him
/// too, has two owners where a dog has one.
#[test]
fn more_links_at_an_object_than_the_end_across_allows_are_a_violation() {
    let mut f = shop();
    let owns = f.owns("owns", ("1", true), ("0..2", true));
    let don = f.object("don", &[&f.person.clone()]);
    for dog in ["rex", "max", "ace"] {
        let dog = f.object(dog, &[&f.dog.clone()]);
        f.link(&owns, &[&don, &dog]);
    }
    let links = ["rex", "max", "ace"].map(|dog| format!("Model::Shop::don —owner/pet— {dog}"));
    assert_eq!(f.found(), [format!("link.end.upper: Model::Shop::don | Model::Shop::owns::pet | {}", links.join(" | "))]);
    let jim = f.object("jim", &[&f.person.clone()]);
    let rex = objects::objects(f.s.doc(), obj(f.s.doc(), &f.shop))[1];
    let rex = f.s.doc().uuid(rex).unwrap().to_string();
    f.link(&owns, &[&jim, &rex]);
    let about_rex =
        "link.end.upper: Model::Shop::rex | Model::Shop::owns::owner | Model::Shop::don —owner/pet— rex | Model::Shop::jim —owner/pet— rex";
    assert_eq!(f.found()[1], about_rex, "one owner at most");
}

/// An n-ary association's end bounds the links that join one object at each of the other ends (UML
/// 2.5.1 §11.5.3.1): two visits of don and rex to different vets pass a bound of one vet, two of don
/// with different dogs do not.
#[test]
fn an_nary_end_bounds_the_links_of_the_same_objects_at_all_the_others() {
    let mut f = shop();
    let vet = run(&mut f.s, "uml.class.add", json!({ "package": f.shop, "name": "Vet" }));
    let visit = run(&mut f.s, "uml.association.add-nary", json!({ "classes": [f.person, f.dog, vet], "name": "visit" }));
    run(&mut f.s, "uml.association.set-end", json!({ "association": visit, "end": 2, "multiplicity": "0..1" }));
    let don = f.object("don", &[&f.person.clone()]);
    let (rex, max) = (f.object("rex", &[&f.dog.clone()]), f.object("max", &[&f.dog.clone()]));
    let (ann, eve) = (f.object("ann", &[&vet]), f.object("eve", &[&vet]));
    f.link(&visit, &[&don, &rex, &ann]);
    f.link(&visit, &[&don, &max, &ann]);
    assert_eq!(f.found(), NOTHING);
    f.link(&visit, &[&don, &rex, &eve]);
    assert_eq!(
        f.found(),
        [
            "link.end.upper: Model::Shop::don | Model::Shop::rex | Model::Shop::visit::vet | Model::Shop::visit(don, rex, ann) | Model::Shop::visit(don, rex, eve)"
        ]
    );
}

/// What a literal's slot, or that of an instance no package holds, has wrong is reported as an object's
/// is, as a file may hold either; an attribute a file gives an enumeration is one its literals and an
/// object of it may set.
#[test]
fn a_literal_and_an_instance_no_package_holds_are_checked_too() {
    let mut f = shop();
    let status = run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": "Status" }));
    let active = run(&mut f.s, "uml.literal.add", json!({ "enumeration": status, "name": "Active" }));
    let any = f.object("any", &[&status]);
    let (person, age) = (f.person.clone(), f.age.clone());
    f.as_a_file(|st| {
        let code = st.create(PROPERTY).unwrap();
        st.set(code, named_element::NAME, Value::str("code")).unwrap();
        let integer = st.get(obj(st, &age), typed_element::TYPE).unwrap();
        st.set(code, typed_element::TYPE, integer).unwrap();
        st.push(obj(st, &status), data_type::OWNED_ATTRIBUTE, Value::Ref(code)).unwrap();
        let held = [value(st, &Given::Integer(7)), value(st, &Given::String("seven".into()))];
        slot_of(st, obj(st, &active), code, &held);
        let held = [value(st, &Given::Integer(8))];
        slot_of(st, obj(st, &any), code, &held);
        let dave = st.create(INSTANCE_SPECIFICATION).unwrap();
        st.set(dave, named_element::NAME, Value::str("dave")).unwrap();
        st.push(dave, instance_specification::CLASSIFIER, Value::Ref(obj(st, &person))).unwrap();
        let held = [value(st, &Given::Boolean(true))];
        slot_of(st, dave, obj(st, &age), &held);
    });
    assert_eq!(
        f.found(),
        [
            "object.slot.upper: Model::Shop::Status::Active | Model::Shop::Status::Active::code | Model::Shop::Status::code",
            "object.slot.type: Model::Shop::Status::Active | Model::Shop::Status::Active::code | Model::Shop::Status::code | Model::Shop::Status::Active::code::\"seven\"",
            "object.slot.type: dave | dave::age | Model::Shop::Person::age | dave::age::true",
        ]
    );
}

/// The id of the type that types the attribute `attribute`.
fn type_of(f: &Shop, attribute: &str) -> String {
    let st = f.s.doc();
    let ty = st.get(obj(st, attribute), typed_element::TYPE).unwrap().as_ref().unwrap();
    st.uuid(ty).unwrap().to_string()
}

/// An object's own value (AR-926) that is of none of its classifiers, which `uml.object.set` refuses and
/// a file may hold, is a violation said by the object, the value and what the value names: a text for an
/// Integer, and rex, a Dog, for a Person. What the command writes is right: a whole number for an
/// Integer, a text for an Integer and a String, and a literal's value is its own; an expression for a
/// class cannot be told, and a value of an object of no classifier has no type to fit.
#[test]
fn an_objects_value_of_none_of_its_classifiers_is_a_violation() {
    let mut f = shop();
    let (integer, string, person, dog) = (type_of(&f, &f.age), type_of(&f, &f.name), f.person.clone(), f.dog.clone());
    let status = run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": "Status" }));
    let active = run(&mut f.s, "uml.literal.add", json!({ "enumeration": status, "name": "Active" }));
    let given: [(&str, Vec<&str>, &str); 4] =
        [("n", vec![&integer], "42"), ("s", vec![&integer, &string], "abc"), ("don", vec![&person], "the founder"), ("free", vec![], "x")];
    let mut made = Vec::new();
    for (name, classifiers, specification) in given {
        let o = f.object(name, &classifiers);
        run(&mut f.s, "uml.object.set", json!({ "object": o, "specification": specification }));
        made.push(o);
    }
    let rex = f.object("rex", &[&dog]);
    assert_eq!(f.found(), ["object.value.type unresolved: Model::Shop::don | Model::Shop::don::the founder"]);
    let (n, don) = (made[0].clone(), made[2].clone());
    f.as_a_file(|st| {
        for (o, given) in [(&n, Given::String("many".into())), (&don, Given::Instance(obj(st, &rex))), (&active, Given::Integer(1))] {
            let o = obj(st, o);
            if let Some(had) = objects::specification(st, o) {
                st.destroy(had).unwrap();
            }
            let v = value(st, &given);
            st.set(o, instance_specification::SPECIFICATION, Value::Ref(v)).unwrap();
        }
    });
    assert_eq!(
        f.found(),
        [
            "object.value.type: Model::Shop::don | Model::Shop::don::rex | Model::Shop::rex",
            "object.value.type: Model::Shop::n | Model::Shop::n::\"many\"",
        ]
    );
}

/// An object without a name is said by its classifier, never by an id, and a long value is cut short.
#[test]
fn an_object_without_a_name_and_a_long_value_read_plainly() {
    let mut f = shop();
    let anyone = f.object("", &[&f.person.clone()]);
    f.set(&anyone, "name", json!(["A name far longer than anyone would read in a path"]));
    f.change(&f.name.clone(), json!({ "type": "Integer" }));
    assert_eq!(
        f.found(),
        [
            "object.slot.type: Model::Shop::: Person | Model::Shop::: Person::name | Model::Shop::Person::name | Model::Shop::: Person::name::\"A name far longer than anyone would re…"
        ]
    );
}

/// Which kind of value is of which type: `.` fits, `x` is a violation and `?` cannot be told. A number is
/// of every type that has it, however it was typed: 4 an Integer, a Real and an UnlimitedNatural, -1 and
/// -4.0 no UnlimitedNatural, 4.5 a Real alone, and `*` an UnlimitedNatural alone.
#[test]
fn each_kind_of_value_fits_the_types_that_have_it() {
    let mut f = shop();
    let status = run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": "Status" }));
    let open = run(&mut f.s, "uml.literal.add", json!({ "enumeration": status, "name": "Open" }));
    let money = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Money" }));
    let email = run(&mut f.s, "uml.primitive-type.add", json!({ "package": f.shop, "name": "Email" }));
    let (person, dog) = (f.person.clone(), f.dog.clone());
    let (don, rex) = (f.object("don", &[&person]), f.object("rex", &[&dog]));
    let types = [
        ("Integer", "Integer"),
        ("Real", "Real"),
        ("Boolean", "Boolean"),
        ("String", "String"),
        ("UnlimitedNatural", "UnlimitedNatural"),
        ("enumeration", &status),
        ("class", &dog),
        ("data type", &money),
        ("own primitive", &email),
    ];
    let features = types.map(|(kind, ty)| f.attribute(&person, kind, ty, "*"));
    let mut rows = Vec::new();
    f.as_a_file(|st| {
        for feature in &features {
            let (open, rex) = (obj(st, &open), obj(st, &rex));
            let given = [
                Given::Integer(4),
                Given::Integer(-1),
                Given::Real(4.0),
                Given::Real(-4.0),
                Given::Real(4.5),
                Given::Boolean(true),
                Given::String("a".into()),
                Given::Unlimited(Some(7)),
                Given::Unlimited(None),
                Given::Literal(open),
                Given::Instance(rex),
                Given::Opaque("x".into()),
                Given::Null,
            ];
            let held = given.map(|v| value(st, &v));
            slot_of(st, obj(st, &don), obj(st, feature), &held);
            rows.push(held.map(|v| st.uuid(v).unwrap()));
        }
    });
    let found = shared(f.s.doc(), f.s.token());
    let mark = |v: &Uuid| match found.iter().find(|x| x.rule == SLOT_TYPE && x.subjects[3] == *v).map(|x| x.status.word()) {
        None => ".",
        Some("violation") => "x",
        Some("unresolved") => "?",
        Some(other) => panic!("{other}"),
    };
    let table: Vec<String> = types.iter().zip(&rows).map(|((kind, _), row)| format!("{kind:16} {}", row.each_ref().map(mark).join("    "))).collect();
    assert_eq!(
        table,
        [
            //                4    -1   4.0  -4.0 4.5  true "a"  7    *    Open rex  expr null
            "Integer          .    .    .    .    x    x    x    .    x    x    x    ?    .",
            "Real             .    .    .    .    .    x    x    .    x    x    x    ?    .",
            "Boolean          x    x    x    x    x    .    x    x    x    x    x    ?    .",
            "String           x    x    x    x    x    x    .    x    x    x    x    ?    .",
            "UnlimitedNatural .    x    .    x    x    x    x    .    .    x    x    ?    .",
            "enumeration      x    x    x    x    x    x    x    x    x    .    x    ?    .",
            "class            x    x    x    x    x    x    x    x    x    x    .    ?    .",
            "data type        ?    ?    ?    ?    ?    ?    ?    ?    ?    x    x    ?    .",
            "own primitive    ?    ?    ?    ?    ?    ?    ?    ?    ?    x    x    ?    .",
        ]
    );
}

// What the model cannot tell.

/// A value the model cannot check against its type is unresolved, never a violation: text of a data
/// type and of a primitive type of the model's own, an expression of any type, and an object of no
/// classifier.
#[test]
fn a_value_whose_type_the_model_cannot_tell_is_unresolved() {
    let mut f = shop();
    let money = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Money" }));
    let email = run(&mut f.s, "uml.primitive-type.add", json!({ "package": f.shop, "name": "Email" }));
    let person = f.person.clone();
    f.attribute(&person, "salary", &money, "1");
    f.attribute(&person, "mail", &email, "1");
    let (don, loose) = (f.object("don", &[&person]), f.object("loose", &[]));
    f.set(&don, "salary", json!(["10 EUR"]));
    f.set(&don, "mail", json!(["don@example.com"]));
    let (age, friend) = (f.age.clone(), f.friend.clone());
    f.as_a_file(|st| {
        let held = [st.create(EXPRESSION).unwrap()];
        slot_of(st, obj(st, &don), obj(st, &age), &held);
        let held = [value(st, &Given::Instance(obj(st, &loose)))];
        slot_of(st, obj(st, &don), obj(st, &friend), &held);
    });
    let (of_type, others): (Vec<String>, Vec<String>) = f.found().into_iter().partition(|line| line.starts_with("object.slot.type unresolved: "));
    let slots = |lines: &[String]| lines.iter().map(|l| l.split(" | ").nth(1).unwrap().replace("Model::Shop::don::", "")).collect::<Vec<_>>();
    assert_eq!(slots(&of_type), ["salary", "mail", "age", "friend"]);
    assert_eq!(slots(&others), ["salary", "mail", "age"], "an expression leaves the bound open too, an object does not");
    assert!(others.iter().all(|line| line.starts_with("object.slot.upper unresolved: ")), "{others:#?}");
}

/// A value typed by a template's parameter or by a UML metaclass is unresolved, as neither says what
/// an instance of it is.
#[test]
fn a_type_that_stands_for_another_is_unresolved() {
    let mut f = shop();
    let p = json!({ "classifier": f.dog, "name": "T", "kind": "class" });
    let t = f.s.execute("uml.template-parameter.add", &p).unwrap().value["element"].as_str().unwrap().to_string();
    let profile = run(&mut f.s, "uml.profile.add", json!({ "name": "Persistence" }));
    run(&mut f.s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let class = archforge_uml::profiles::metaclass(f.s.doc(), "Class").unwrap();
    let class = f.s.doc().uuid(class).unwrap().to_string();
    let friend = f.friend.clone();
    let (don, jim) = (f.object("don", &[&f.person.clone()]), f.object("jim", &[&f.person.clone()]));
    f.set(&don, "friend", json!([jim]));
    for ty in [t, class] {
        f.as_a_file(|st| st.set(obj(st, &friend), typed_element::TYPE, Value::Ref(obj(st, &ty))).unwrap());
        assert_eq!(f.found().len(), 1, "{:#?}", f.found());
        assert!(f.found()[0].starts_with("object.slot.type unresolved: "), "{:#?}", f.found());
    }
}

/// Two expressions are one value repeated when everything they say is the same, every body with its
/// language, in order, and the behavior: the same text in two languages is not, nor are two expressions
/// that share only their first body.
#[test]
fn expressions_are_one_value_repeated_when_all_they_say_is_the_same() {
    let repeated = |expressions: [&[(&str, &str)]; 2], behaves: bool| {
        let mut f = shop();
        let money = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Money" }));
        let prices = f.attribute(&f.person.clone(), "prices", &money, "*");
        let don = f.object("don", &[&f.person.clone()]);
        f.as_a_file(|st| {
            let held = expressions.map(|bodies| {
                let v = st.create(OPAQUE_EXPRESSION).unwrap();
                for (language, body) in bodies {
                    st.push(v, opaque_expression::BODY, Value::str(body)).unwrap();
                    if !language.is_empty() {
                        st.push(v, opaque_expression::LANGUAGE, Value::str(language)).unwrap();
                    }
                }
                v
            });
            if behaves {
                let behavior = st.create(archforge_uml::OPAQUE_BEHAVIOR).unwrap();
                st.set(held[0], opaque_expression::BEHAVIOR, Value::Ref(behavior)).unwrap();
            }
            slot_of(st, obj(st, &don), obj(st, &prices), &held);
        });
        f.found().iter().filter(|line| line.starts_with("object.slot.unique unresolved: ")).count() == 1
    };
    assert!(repeated([&[("", "x")], &[("", "x")]], false), "one text");
    assert!(repeated([&[("OCL", "x")], &[("OCL", "x")]], false), "one text in one language");
    assert!(repeated([&[("OCL", "x"), ("Java", "y")], &[("OCL", "x"), ("Java", "y")]], false), "the same two bodies");
    assert!(!repeated([&[("OCL", "x")], &[("Java", "x")]], false), "another language");
    assert!(!repeated([&[("OCL", "x")], &[("", "x")]], false), "no language");
    assert!(!repeated([&[("OCL", "x"), ("Java", "y")], &[("OCL", "x"), ("Java", "z")]], false), "another second body");
    assert!(!repeated([&[("OCL", "x"), ("Java", "y")], &[("Java", "y"), ("OCL", "x")]], false), "another order");
    assert!(!repeated([&[("", "x")], &[("", "x")]], true), "a behavior gives one of them");
}

/// A repeat only expressions make is unresolved, as two alike may give two values; a value that surely
/// comes again is a violation, and the slot's one finding, whatever comes before it.
#[test]
fn a_repeat_of_expressions_alone_is_unresolved() {
    let mut f = shop();
    let (don, jim) = (f.object("don", &[&f.person.clone()]), f.object("jim", &[&f.person.clone()]));
    let x = || Given::Opaque("x".into());
    let b = || Given::String("b".into());
    let tags = f.tags.clone();
    f.as_a_file(|st| {
        for (o, held) in [(&don, vec![x(), x()]), (&jim, vec![x(), x(), b(), b()])] {
            let held: Vec<Obj> = held.iter().map(|given| value(st, given)).collect();
            slot_of(st, obj(st, o), obj(st, &tags), &held);
        }
    });
    let found: Vec<String> = f.found().into_iter().filter(|line| line.starts_with("object.slot.unique")).collect();
    let about = |o: &str, v: &str| format!("Model::Shop::{o} | Model::Shop::{o}::tags | Model::Shop::Person::tags | Model::Shop::{o}::tags::{v}");
    assert_eq!(found, [format!("object.slot.unique unresolved: {}", about("don", "x")), format!("object.slot.unique: {}", about("jim", "\"b\""))]);
}

/// An object of an association class may have a slot for each of its ends, as a file gives it one, and
/// so may one of an association class specializing it, a private end's among them.
#[test]
fn an_association_classs_object_has_slots_for_its_ends() {
    let mut f = shop();
    let p = json!({ "name": "Ownership", "from": f.person, "to": f.dog });
    let ownership = run(&mut f.s, "uml.association-class.add", p);
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    let lease = run(&mut f.s, "uml.association-class.add", json!({ "name": "Lease", "from": f.person, "to": f.dog }));
    let deeds = [f.object("deed", &[&ownership]), f.object("let", &[&lease])];
    f.as_a_file(|st| {
        let ends = archforge_uml::nary::ends(st, obj(st, &ownership));
        assert_eq!(ends.len(), 2);
        st.set(ends[1], named_element::VISIBILITY, Value::Enum(archforge_uml::VisibilityKind::Private.index())).unwrap();
        let specializes = st.create(archforge_uml::GENERALIZATION).unwrap();
        st.set(specializes, archforge_uml::generalization::GENERAL, Value::Ref(obj(st, &ownership))).unwrap();
        st.push(obj(st, &lease), classifier::GENERALIZATION, Value::Ref(specializes)).unwrap();
        for deed in &deeds {
            for (end, o) in ends.iter().zip([&don, &rex]) {
                let held = value(st, &Given::Instance(obj(st, o)));
                slot_of(st, obj(st, deed), *end, &[held]);
            }
        }
    });
    assert_eq!(f.found(), NOTHING);
}

/// A whole number is one value of a type of numbers whichever kind of literal a file gives it, told to
/// its last digit, and two values of a type that is none.
#[test]
fn a_number_given_by_two_kinds_of_literal_is_one_value_repeated() {
    let repeated = |ty: &str, held: [Given; 2]| {
        let mut f = shop();
        let money = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Money" }));
        let ty = if ty == "Money" { money.as_str() } else { ty };
        let sizes = f.attribute(&f.person.clone(), "sizes", ty, "*");
        let don = f.object("don", &[&f.person.clone()]);
        f.as_a_file(|st| {
            let held = held.map(|given| value(st, &given));
            slot_of(st, obj(st, &don), obj(st, &sizes), &held);
        });
        f.found().iter().any(|line| line.starts_with("object.slot.unique: "))
    };
    for ty in ["Integer", "Real", "UnlimitedNatural"] {
        assert!(repeated(ty, [Given::Integer(4), Given::Real(4.0)]), "{ty}");
        assert!(repeated(ty, [Given::Unlimited(Some(4)), Given::Real(4.0)]), "{ty}");
        assert!(!repeated(ty, [Given::Integer(4), Given::Real(5.0)]), "{ty}");
    }
    assert!(!repeated("Real", [Given::Integer(4), Given::Real(4.5)]));
    let shown_rounded = 1_000_000_000_000_000_128;
    assert!(repeated("Real", [Given::Integer(shown_rounded), Given::Real(1_000_000_000_000_000_128.0)]), "its every digit");
    assert!(!repeated("Real", [Given::Integer(1_000_000_000_000_000_100), Given::Real(1_000_000_000_000_000_128.0)]), "its shortest form");
    assert!(repeated("Real", [Given::Unlimited(Some(1 << 63)), Given::Real(9_223_372_036_854_775_808.0)]), "past the largest Integer");
    let big = 1 << 53;
    assert!(!repeated("Real", [Given::Integer(big + 1), Given::Integer(big)]), "two numbers one Real apart");
    assert!(!repeated("Money", [Given::Integer(4), Given::Real(4.0)]), "nothing says how Money writes its values");
}

// What is never reported.

/// An example that says only part of what it could has nothing wrong: no slot of an attribute, fewer
/// values than the lower bound, null in place of a value, no link where one is needed.
#[test]
fn a_partial_example_has_nothing_wrong() {
    let mut f = shop();
    f.owns("owns", ("1", true), ("1..*", true));
    f.change(&f.tags.clone(), json!({ "multiplicity": "3..4" }));
    let don = f.object("don", &[&f.person.clone()]);
    f.object("rex", &[&f.dog.clone()]);
    f.set(&don, "tags", json!(["one"]));
    f.set(&don, "age", json!([null]));
    assert_eq!(f.found(), NOTHING);
}

/// Nulls are no values: as many as a file holds neither pass an upper bound nor repeat one another.
#[test]
fn nulls_are_neither_counted_nor_repeated() {
    let mut f = shop();
    let don = f.object("don", &[&f.person.clone()]);
    let age = f.age.clone();
    f.as_a_file(|st| {
        let held = [Given::Null, Given::Integer(42), Given::Null].map(|v| value(st, &v));
        slot_of(st, obj(st, &don), obj(st, &age), &held);
    });
    assert_eq!(f.found(), NOTHING);
}

/// An object of a subclass, and of a class realizing the interface, is an instance of the type, in a
/// slot and at a link's end.
#[test]
fn an_object_of_a_subclass_or_of_a_realizing_class_fits() {
    let mut f = shop();
    let pet = run(&mut f.s, "uml.interface.add", json!({ "package": f.shop, "name": "Pet" }));
    run(&mut f.s, "uml.realization.add", json!({ "class": f.dog, "interface": pet }));
    let person = f.person.clone();
    f.attribute(&person, "pet", &pet, "0..1");
    let keeps = run(&mut f.s, "uml.association.add", json!({ "from": person, "to": pet, "name": "keeps" }));
    let (don, jim, rex) = (f.object("don", &[&person]), f.object("jim", &[&f.employee.clone()]), f.object("rex", &[&f.dog.clone()]));
    f.set(&don, "friend", json!([jim]));
    f.set(&jim, "pet", json!([rex]));
    f.set(&jim, "age", json!(["30"]));
    f.link(&keeps, &[&jim, &rex]);
    assert_eq!(f.found(), NOTHING);
}

/// A literal is a value of every enumeration that inherits it (UML 2.5.1 §10.2.3): Open of Base stays
/// right once its attribute takes Extended, which specializes Base. An object does not: jim, a Person, is
/// no Employee.
#[test]
fn a_literal_fits_an_enumeration_that_inherits_it() {
    let mut f = shop();
    let [base, extended] = ["Base", "Extended"].map(|name| run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": name })));
    run(&mut f.s, "uml.literal.add", json!({ "enumeration": base, "name": "Open" }));
    run(&mut f.s, "uml.generalization.add", json!({ "specific": extended, "general": base }));
    let (person, employee) = (f.person.clone(), f.employee.clone());
    let state = f.attribute(&person, "state", &base, "1");
    let (don, jim) = (f.object("don", &[&person]), f.object("jim", &[&person]));
    f.set(&don, "state", json!(["Open"]));
    f.set(&don, "friend", json!([jim]));
    f.change(&state, json!({ "type": extended }));
    assert_eq!(f.found(), NOTHING);
    f.change(&f.friend.clone(), json!({ "type": employee }));
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].ends_with(" | Model::Shop::jim"), "{:#?}", f.found());
}

/// An instance of a classifier that substitutes for the type is right where the type is expected (UML
/// 2.5.1 §9.9.22), in a slot and at a link's end, and so are those of a classifier specializing it; not
/// the other way round. The commands take them there too.
#[test]
fn an_object_of_a_substituting_class_fits() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("*", true));
    let (person, employee, dog) = (f.person.clone(), f.employee.clone(), f.dog.clone());
    let pet = f.attribute(&dog, "pet", &dog, "0..1");
    let (don, jim, rex) = (f.object("don", &[&person]), f.object("jim", &[&employee]), f.object("rex", &[&dog]));
    let substitutes = person.clone();
    f.as_a_file(|st| {
        let s = st.create(SUBSTITUTION).unwrap();
        st.set(s, substitution::CONTRACT, Value::Ref(obj(st, &dog))).unwrap();
        st.push(obj(st, &substitutes), classifier::SUBSTITUTION, Value::Ref(s)).unwrap();
    });
    f.set(&rex, "pet", json!([jim]));
    f.link(&owns, &[&don, &don]);
    assert_eq!(f.found(), NOTHING);
    f.set(&rex, "pet", json!([rex]));
    f.change(&pet, json!({ "type": person }));
    assert_eq!(f.found().len(), 1, "Dog does not substitute for Person: {:#?}", f.found());
}

/// A link has a slot for each end of its association, an end a class owns and an inherited one, as a
/// file may hold them, among them; and how many values the slot holds is never asked of the end's
/// bounds, which count links: a second object there is the end's shape (`link.end.shape`).
#[test]
fn a_links_slot_fits_every_end_of_its_association_whatever_it_holds() {
    let mut f = shop();
    let (owns, breeds) = (f.owns("owns", ("*", true), ("0..1", true)), f.owns("breeds", ("*", true), ("*", true)));
    let (don, rex, max) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]), f.object("max", &[&f.dog.clone()]));
    let (first, second) = (f.link(&owns, &[&don, &rex]), f.link(&breeds, &[&don, &max]));
    let person = f.person.clone();
    f.as_a_file(|st| {
        let pet = archforge_uml::nary::ends(st, obj(st, &owns))[1];
        let (holder, prop) = st.container(pet).unwrap().unwrap();
        st.remove_value(holder, prop, &Value::Ref(pet)).unwrap();
        st.push(obj(st, &person), archforge_uml::class::OWNED_ATTRIBUTE, Value::Ref(pet)).unwrap();
        st.push(obj(st, &owns), archforge_uml::association::MEMBER_END, Value::Ref(pet)).unwrap();
        let at_pet = objects::slots(st, obj(st, &first))[1];
        let also = value(st, &Given::Instance(obj(st, &max)));
        st.push(at_pet, slot::VALUE, Value::Ref(also)).unwrap();
        let is_a = st.create(archforge_uml::GENERALIZATION).unwrap();
        st.set(is_a, archforge_uml::generalization::GENERAL, Value::Ref(obj(st, &owns))).unwrap();
        st.push(obj(st, &breeds), archforge_uml::classifier::GENERALIZATION, Value::Ref(is_a)).unwrap();
        let held = [value(st, &Given::Instance(obj(st, &rex)))];
        slot_of(st, obj(st, &second), pet, &held);
    });
    assert_eq!(f.found(), ["link.end.shape: Model::Shop::don —owner/pet— ? | Model::Shop::Person::pet"]);
}

/// A link's slot of an inherited end is a violation once its own association redefines that end, as one
/// of an attribute is.
#[test]
fn a_links_slot_of_an_end_its_association_redefines_is_a_violation() {
    let mut f = shop();
    let (owns, breeds) = (f.owns("owns", ("*", true), ("*", true)), f.owns("breeds", ("*", true), ("*", true)));
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    let link = f.link(&breeds, &[&don, &rex]);
    f.as_a_file(|st| {
        let is_a = st.create(archforge_uml::GENERALIZATION).unwrap();
        st.set(is_a, archforge_uml::generalization::GENERAL, Value::Ref(obj(st, &owns))).unwrap();
        st.push(obj(st, &breeds), classifier::GENERALIZATION, Value::Ref(is_a)).unwrap();
        let inherited = archforge_uml::nary::ends(st, obj(st, &owns))[1];
        let held = [value(st, &Given::Instance(obj(st, &rex)))];
        slot_of(st, obj(st, &link), inherited, &held);
    });
    assert_eq!(f.found(), NOTHING);
    f.as_a_file(|st| {
        let [inherited, own] = [&owns, &breeds].map(|a| archforge_uml::nary::ends(st, obj(st, a))[1]);
        st.push(own, archforge_uml::property::REDEFINED_PROPERTY, Value::Ref(inherited)).unwrap();
    });
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].starts_with("object.slot.feature: ") && f.found()[0].ends_with(" | Model::Shop::owns::pet"), "{:#?}", f.found());
}

/// A link that a file gives two associations counts for each: don and rex have one pet link of `owns`
/// that is the second of `breeds` too, whose end takes one.
#[test]
fn a_link_of_two_associations_counts_for_both() {
    let mut f = shop();
    let (owns, breeds) = (f.owns("owns", ("*", true), ("*", true)), f.owns("breeds", ("*", true), ("0..1", true)));
    let (don, rex, max) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]), f.object("max", &[&f.dog.clone()]));
    let both = f.link(&owns, &[&don, &rex]);
    f.link(&breeds, &[&don, &max]);
    f.as_a_file(|st| {
        st.push(obj(st, &both), instance_specification::CLASSIFIER, Value::Ref(obj(st, &breeds))).unwrap();
        for (end, o) in archforge_uml::nary::ends(st, obj(st, &breeds)).into_iter().zip([&don, &rex]) {
            let held = value(st, &Given::Instance(obj(st, o)));
            slot_of(st, obj(st, &both), end, &[held]);
        }
    });
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].starts_with("link.end.upper: Model::Shop::don | Model::Shop::breeds::pet | "), "{:#?}", f.found());
}

/// An instance that an association and a class classify, as a file may give it, is asked of the class's
/// attributes what an object is, and of the association's ends what a link is.
#[test]
fn an_attribute_of_a_link_that_is_an_object_too_is_checked_as_an_objects() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("*", true));
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    let link = f.link(&owns, &[&don, &rex]);
    let (person, tags, age) = (f.person.clone(), f.tags.clone(), f.age.clone());
    f.as_a_file(|st| {
        st.push(obj(st, &link), instance_specification::CLASSIFIER, Value::Ref(obj(st, &person))).unwrap();
        let held = ["a", "b"].map(|t| value(st, &Given::String(t.into())));
        slot_of(st, obj(st, &link), obj(st, &tags), &held);
        let seven = value(st, &Given::Integer(7));
        slot_of(st, obj(st, &link), obj(st, &age), &[seven]);
    });
    assert_eq!(f.found(), NOTHING);
    f.change(&tags, json!({ "multiplicity": "0..1" }));
    f.change(&age, json!({ "type": "Boolean" }));
    let rules: Vec<String> = f.found().iter().map(|line| line.split(':').next().unwrap().to_owned()).collect();
    assert_eq!(rules, ["object.slot.upper", "object.slot.type"], "{:#?}", f.found());
}

/// A link object, an association class's instance (UML 2.5.1 §11.5.3.2), is a link and an object at
/// once (AR-946): its links count against the bounds of the ends, an object at an end is asked the end's
/// type as a link's is, and its attributes are asked what an object's are, narrowed or retyped below its
/// values.
#[test]
fn a_link_object_is_checked_as_a_link_and_as_an_object() {
    let mut f = shop();
    let (person, dog) = (f.person.clone(), f.dog.clone());
    let walks = run(&mut f.s, "uml.association-class.add", json!({ "from": person, "to": dog, "name": "walks" }));
    for (end, role, multiplicity) in [(0, "walker", "0..1"), (1, "pet", "*")] {
        run(&mut f.s, "uml.association.set-end", json!({ "association": walks, "end": end, "role": role, "multiplicity": multiplicity }));
    }
    let hours = f.attribute(&walks, "hours", "Integer", "*");
    let [don, jim] = ["don", "jim"].map(|name| f.object(name, &[&person]));
    let rex = f.object("rex", &[&dog]);
    let first = f.link(&walks, &[&don, &rex]);
    f.set(&first, "hours", json!(["2", "3"]));
    assert_eq!(f.found(), NOTHING);
    f.link(&walks, &[&jim, &rex]);
    let [by_don, by_jim] = ["don", "jim"].map(|walker| format!("Model::Shop::{walker} —walker/pet— rex"));
    let walkers = format!("link.end.upper: Model::Shop::rex | Model::Shop::walks::walker | {by_don} | {by_jim}");
    assert_eq!(f.found(), std::slice::from_ref(&walkers), "a dog has one walker at most");
    f.change(&hours, json!({ "type": "Boolean", "multiplicity": "0..1" }));
    let hours_of = |rule: &str, value: &str| format!("{rule}: {by_don} | {by_don}::hours | Model::Shop::walks::hours{value}");
    let [two, three] = ["2", "3"].map(|v| hours_of("object.slot.type", &format!(" | {by_don}::hours::{v}")));
    let attributes = [hours_of("object.slot.upper", ""), two, three];
    assert_eq!(f.found(), [&attributes[..], std::slice::from_ref(&walkers)].concat());
    f.as_a_file(|st| {
        let (rex, dog, person) = (obj(st, &rex), obj(st, &dog), obj(st, &person));
        st.remove_value(rex, instance_specification::CLASSIFIER, &Value::Ref(dog)).unwrap();
        st.push(rex, instance_specification::CLASSIFIER, Value::Ref(person)).unwrap();
    });
    let pet = |link: &str| format!("link.end.type: {link} | {link}::pet | Model::Shop::walks::pet | {link}::pet::rex | Model::Shop::rex");
    assert_eq!(f.found(), [&[pet(&by_don)], &attributes[..], &[pet(&by_jim), walkers]].concat(), "rex at pet is asked as a link's end");
}

/// A number stays right under every type that has it, however it was typed: an Integer's and an
/// UnlimitedNatural's after the attribute is made a Real, a whole Real's after it is made an Integer or an
/// UnlimitedNatural. One with a fraction is no Integer.
#[test]
fn a_number_stays_right_under_every_type_that_has_it() {
    let mut f = shop();
    let person = f.person.clone();
    let size = f.attribute(&person, "size", "UnlimitedNatural", "1");
    let don = f.object("don", &[&person]);
    f.set(&don, "age", json!(["42"]));
    f.set(&don, "size", json!(["7"]));
    for ty in ["Real", "UnlimitedNatural", "Integer"] {
        f.change(&f.age.clone(), json!({ "type": ty }));
        f.change(&size, json!({ "type": ty }));
        assert_eq!(f.found(), NOTHING, "42 and 7 as {ty}");
    }
    f.change(&f.age.clone(), json!({ "type": "Real" }));
    f.set(&don, "age", json!(["4"]));
    for ty in ["Integer", "UnlimitedNatural"] {
        f.change(&f.age.clone(), json!({ "type": ty }));
        assert_eq!(f.found(), NOTHING, "the Real 4 as {ty}");
    }
    f.change(&f.age.clone(), json!({ "type": "Real" }));
    f.set(&don, "age", json!(["4.5"]));
    f.change(&f.age.clone(), json!({ "type": "Integer" }));
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].ends_with("::4.5"), "{:#?}", f.found());
}

/// A qualified end's bound across counts the links of one qualifier value, which no link holds, so with
/// a String it is never passed, but for a bound of 0, which any link passes; the other end's bound
/// still counts.
#[test]
fn the_end_across_from_a_qualified_one_is_passed_by_a_bound_of_0_alone() {
    let mut f = shop();
    let owns = f.owns("owns", ("1", true), ("1", true));
    run(&mut f.s, "uml.qualifier.add", json!({ "association": owns, "end": 0, "name": "tag", "type": "String" }));
    let (don, jim) = (f.object("don", &[&f.person.clone()]), f.object("jim", &[&f.person.clone()]));
    let (rex, max) = (f.object("rex", &[&f.dog.clone()]), f.object("max", &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    f.link(&owns, &[&don, &max]);
    assert_eq!(f.found(), NOTHING, "two dogs of don under one tag or two: no link says");
    f.link(&owns, &[&jim, &rex]);
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].starts_with("link.end.upper: Model::Shop::rex | Model::Shop::owns::owner | "), "{:#?}", f.found());
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 0, "multiplicity": "*" }));
    assert_eq!(f.found(), NOTHING);
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 1, "multiplicity": "0..0" }));
    let found = f.found();
    assert_eq!(found.len(), 2, "don and jim have a dog under some tag: {found:#?}");
    assert!(found.iter().all(|line| line.contains(" | Model::Shop::owns::pet | ")), "{found:#?}");
}

/// A qualifier of a Boolean or of an enumeration has so many values, so more dogs than the bound allows
/// under all of them together pass it under one: three where each of two values takes one. A qualifier
/// that need not have a value has one case more, one that may have two has their sets too, or their
/// lists where it is ordered, repeats among them where it is not unique, and one without an upper bound
/// has no end unless it is unique, as it then holds each value once at most.
#[test]
fn more_links_than_every_qualifier_value_together_allows_are_a_violation() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("1", true));
    let tag = run(&mut f.s, "uml.qualifier.add", json!({ "association": owns, "end": 0, "name": "tag", "type": "Boolean" }));
    let size = run(&mut f.s, "uml.enumeration.add", json!({ "package": f.shop, "name": "Size" }));
    let don = f.object("don", &[&f.person.clone()]);
    let dog = |f: &mut Shop, name: &str| {
        let o = f.object(name, &[&f.dog.clone()]);
        f.link(&owns, &[&don, &o]);
    };
    dog(&mut f, "rex");
    dog(&mut f, "max");
    assert_eq!(f.found(), NOTHING, "one under true, one under false");
    dog(&mut f, "bo");
    let crowded = |f: &Shop| f.found().iter().filter(|line| line.starts_with("link.end.upper: Model::Shop::don | Model::Shop::owns::pet | ")).count();
    assert_eq!((crowded(&f), f.found().len()), (1, 1), "{:#?}", f.found());
    let set = |f: &mut Shop, to: Json| {
        let mut p = json!({ "qualifier": tag });
        p.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
        run(&mut f.s, "uml.qualifier.set", p);
    };
    set(&mut f, json!({ "multiplicity": "0..1" }));
    assert_eq!(f.found(), NOTHING, "one under none too");
    set(&mut f, json!({ "multiplicity": "*" }));
    dog(&mut f, "ace");
    assert_eq!(f.found(), NOTHING);
    set(&mut f, json!({ "multiplicity": "0..1" }));
    assert_eq!(crowded(&f), 1);
    set(&mut f, json!({ "multiplicity": "1", "type": size }));
    assert_eq!(f.found(), NOTHING, "Size has no literals yet");
    for name in ["Small", "Medium", "Large"] {
        run(&mut f.s, "uml.literal.add", json!({ "enumeration": size, "name": name }));
        assert_eq!(crowded(&f), 1, "{name}");
    }
    run(&mut f.s, "uml.literal.add", json!({ "enumeration": size, "name": "Giant" }));
    assert_eq!(f.found(), NOTHING);
    set(&mut f, json!({ "multiplicity": "1..2", "type": "Boolean" }));
    assert_eq!(crowded(&f), 1, "{{true}}, {{false}} and {{true, false}} hold three of the four");
    let flag = |f: &mut Shop, prop, on: bool| {
        let tag = tag.clone();
        f.as_a_file(move |st| st.set(obj(st, &tag), prop, Value::Bool(on)).unwrap());
    };
    flag(&mut f, multiplicity_element::IS_ORDERED, true);
    assert_eq!(f.found(), NOTHING, "two lists of one value, two of two");
    dog(&mut f, "kim");
    assert_eq!(crowded(&f), 1);
    flag(&mut f, multiplicity_element::IS_UNIQUE, false);
    dog(&mut f, "lou");
    assert_eq!(f.found(), NOTHING, "two lists of one value, four of two");
    dog(&mut f, "moe");
    assert_eq!(crowded(&f), 1);
    flag(&mut f, multiplicity_element::IS_ORDERED, false);
    assert_eq!(crowded(&f), 1, "two bags of one value, three of two");
    flag(&mut f, multiplicity_element::IS_UNIQUE, true);
    set(&mut f, json!({ "multiplicity": "*", "type": size }));
    assert_eq!(f.found(), NOTHING, "the 16 sets of four sizes hold seven dogs");
    set(&mut f, json!({ "type": "Boolean" }));
    assert_eq!(crowded(&f), 1, "the four sets of two values do not");
}

/// A null beside the object at a link's end is a second value, so the end has no object of its own
/// (`link.end.shape`) and the link is not counted.
#[test]
fn a_null_beside_the_object_at_a_links_end_is_its_shape() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("1", true));
    let don = f.object("don", &[&f.person.clone()]);
    let [rex, max] = ["rex", "max"].map(|name| f.object(name, &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    let second = f.link(&owns, &[&don, &max]);
    f.as_a_file(|st| {
        let at_pet = objects::slots(st, obj(st, &second))[1];
        let null = value(st, &Given::Null);
        st.push(at_pet, slot::VALUE, Value::Ref(null)).unwrap();
    });
    assert_eq!(f.found(), ["link.end.shape: Model::Shop::don —owner/pet— ? | Model::Shop::owns::pet"]);
}

/// A qualifier that takes no value is filled in one way whatever its type, so the bound across counts
/// every link, a String's too.
#[test]
fn a_qualifier_of_no_value_leaves_one_group() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("1", true));
    let p = json!({ "association": owns, "end": 0, "name": "tag", "type": "String", "multiplicity": "0..0" });
    run(&mut f.s, "uml.qualifier.add", p);
    let don = f.object("don", &[&f.person.clone()]);
    for name in ["rex", "max"] {
        let o = f.object(name, &[&f.dog.clone()]);
        f.link(&owns, &[&don, &o]);
    }
    assert_eq!(f.found().len(), 1, "{:#?}", f.found());
    assert!(f.found()[0].starts_with("link.end.upper: Model::Shop::don | Model::Shop::owns::pet | "), "{:#?}", f.found());
}

/// A link whose slot for an end names several objects, as a file may have it, joins none that can be
/// told, so its end's shape is the finding (`link.end.shape`) and it is not counted, whichever comes
/// first.
#[test]
fn a_link_naming_two_objects_at_one_end_is_not_counted() {
    for rex_first in [true, false] {
        let mut f = shop();
        let owns = f.owns("owns", ("*", false), ("1", true));
        let don = f.object("don", &[&f.person.clone()]);
        let [rex, max] = ["rex", "max"].map(|name| f.object(name, &[&f.dog.clone()]));
        f.link(&owns, &[&don, &rex]);
        let (first, then) = if rex_first { (&rex, &max) } else { (&max, &rex) };
        let both = f.link(&owns, &[&don, first]);
        f.as_a_file(|st| {
            let at_pet = objects::slots(st, obj(st, &both))[1];
            let also = value(st, &Given::Instance(obj(st, then)));
            st.push(at_pet, slot::VALUE, Value::Ref(also)).unwrap();
        });
        assert_eq!(f.found(), ["link.end.shape: Model::Shop::don —owner/pet— ? | Model::Shop::owns::pet"], "rex first: {rex_first}");
    }
}

/// Where one end is unique and the other is not, several links may join the same two objects (UML 2.5.1
/// §11.5.3.1), so they count once at the unique end and each at the other.
#[test]
fn links_repeated_over_an_end_that_is_not_unique_count_once_at_the_unique_one() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", false), ("1", true));
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    f.link(&owns, &[&don, &rex]);
    assert_eq!(f.found(), NOTHING, "don has one dog, twice");
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 1, "unique": false }));
    assert_eq!(f.found().len(), 1, "no end is unique, so each link counts: {:#?}", f.found());
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 1, "unique": true }));
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 0, "multiplicity": "1" }));
    assert_eq!(f.found().len(), 1, "rex has two owners' links: {:#?}", f.found());
    let max = f.object("max", &[&f.dog.clone()]);
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 0, "multiplicity": "*" }));
    f.link(&owns, &[&don, &max]);
    assert_eq!(f.found().len(), 1, "don has two dogs: {:#?}", f.found());
}

/// Two links between the same two objects are one object at a unique end (UML 2.5.1 §11.5.3.1), though the
/// other end is unique too, so a bound of one takes them; where the end is not unique they are two.
#[test]
fn the_same_objects_linked_twice_are_one_at_a_unique_end() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("0..1", true));
    let (don, rex) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    f.link(&owns, &[&don, &rex]);
    assert_eq!(f.found(), NOTHING);
    run(&mut f.s, "uml.association.set-end", json!({ "association": owns, "end": 1, "unique": false }));
    let link = "Model::Shop::don —owner/pet— rex";
    assert_eq!(f.found(), [format!("link.end.upper: Model::Shop::don | Model::Shop::owns::pet | {link} | {link}")]);
}

/// A link a file leaves without an object at an end is counted at neither end, and an upper bound no
/// literal gives is passed by nothing.
#[test]
fn a_link_without_an_object_and_a_bound_no_literal_gives_are_left_out() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("1", true));
    let (don, rex, max) = (f.object("don", &[&f.person.clone()]), f.object("rex", &[&f.dog.clone()]), f.object("max", &[&f.dog.clone()]));
    f.link(&owns, &[&don, &rex]);
    let second = f.link(&owns, &[&don, &max]);
    f.set(&don, "tags", json!(["a", "b"]));
    assert_eq!(f.found().len(), 1, "two dogs past one");
    let tags = f.tags.clone();
    f.as_a_file(|st| {
        let at_max = objects::slots(st, obj(st, &second))[1];
        archforge_core::destroy_with_links(st, at_max).unwrap();
        let upper = st.create(OPAQUE_EXPRESSION).unwrap();
        st.push(upper, opaque_expression::BODY, Value::str("MAX_TAGS")).unwrap();
        st.set(obj(st, &tags), multiplicity_element::UPPER_VALUE, Value::Ref(upper)).unwrap();
    });
    assert_eq!(f.found(), NOTHING);
}

// The source.

/// Undoing the edit that made a value wrong drops its finding, and redoing it brings it back.
#[test]
fn undoing_a_retype_drops_the_finding() {
    let mut f = shop();
    let don = f.object("don", &[&f.person.clone()]);
    f.set(&don, "age", json!(["42"]));
    f.change(&f.age.clone(), json!({ "type": "String" }));
    let found = |f: &Shop| shared(f.s.doc(), f.s.token()).iter().filter(|x| RULES.contains(&x.rule)).count();
    assert_eq!(found(&f), 1);
    f.s.undo().unwrap();
    assert_eq!(found(&f), 0);
    f.s.redo().unwrap();
    assert_eq!(found(&f), 1);
}

/// A model with something wrong in each rule, for what reads the findings: a package Shop and, inside
/// it, Yard. Each rule is broken once, and one value is unresolved.
fn all_wrong() -> (Shop, String) {
    let mut f = shop();
    let person = f.person.clone();
    let money = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Money" }));
    f.attribute(&person, "salary", &money, "1");
    let owns = f.owns("owns", ("*", true), ("1", true));
    let don = f.object("don", &[&person]);
    f.change(&f.tags.clone(), json!({ "unique": false }));
    f.set(&don, "tags", json!(["a", "a"]));
    f.set(&don, "salary", json!(["10 EUR"]));
    let yard = run(&mut f.s, "uml.package.add", json!({ "name": "Yard", "parent": f.shop }));
    let in_yard = |f: &mut Shop, name: &str, c: &str| run(&mut f.s, "uml.object.add", json!({ "package": yard, "name": name, "classifiers": [c] }));
    let (dog, jim) = (f.dog.clone(), in_yard(&mut f, "jim", &person));
    let (rex, max) = (in_yard(&mut f, "rex", &dog), in_yard(&mut f, "max", &dog));
    f.set(&jim, "age", json!(["42"]));
    let drawn = f.link(&owns, &[&jim, &rex]);
    f.link(&owns, &[&jim, &max]);
    let two_pets = f.link(&owns, &[&don, &rex]);
    // The line of jim's link to rex, which the file moves onto max's card.
    let d = run(&mut f.s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": yard, "name": "Yard" }));
    let place = |f: &mut Shop, o: &str, x: u32| run(&mut f.s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
    let (at_jim, at_rex, at_max) = (place(&mut f, &jim, 0), place(&mut f, &rex, 400), place(&mut f, &max, 800));
    let line = run(&mut f.s, "diagram.connect", json!({ "diagram": d, "element": drawn, "source": at_jim, "target": at_rex }));
    f.change(&f.tags.clone(), json!({ "unique": true }));
    f.change(&f.age.clone(), json!({ "type": "String" }));
    let (age, tags) = (f.age.clone(), f.tags.clone());
    f.as_a_file(|st| {
        st.set(obj(st, &line), archforge_diagram::edge::TARGET, Value::Ref(obj(st, &at_max))).unwrap();
        let (at_pet, also) = (objects::slots(st, obj(st, &two_pets))[1], value(st, &Given::Instance(obj(st, &max))));
        st.push(at_pet, slot::VALUE, Value::Ref(also)).unwrap();
        let held = [value(st, &Given::String("old".into())), value(st, &Given::String("older".into()))];
        slot_of(st, obj(st, &don), obj(st, &age), &held);
        let held = [value(st, &Given::String("b".into()))];
        slot_of(st, obj(st, &don), obj(st, &tags), &held);
        let held = [value(st, &Given::String("c".into()))];
        slot_of(st, obj(st, &rex), obj(st, &tags), &held);
        let text = value(st, &Given::String("a dog".into()));
        st.set(obj(st, &rex), instance_specification::SPECIFICATION, Value::Ref(text)).unwrap();
        let max = obj(st, &max);
        st.remove_value(max, instance_specification::CLASSIFIER, &Value::Ref(obj(st, &dog))).unwrap();
        st.push(max, instance_specification::CLASSIFIER, Value::Ref(obj(st, &person))).unwrap();
    });
    (f, yard)
}

/// A project saved and opened again has the same findings, in the same order.
#[test]
fn a_reopened_project_has_the_same_findings() {
    let (f, _) = all_wrong();
    let before = f.found();
    for rule in RULES {
        assert!(before.iter().any(|line| line.starts_with(&format!("{rule}: "))), "{rule} is broken: {before:#?}");
    }
    let again = session_over(reopened(&f.s, 1 << 60));
    let subjects = |s: &S| collect(s.doc(), &s.token().into(), CONTRIBUTORS).iter().map(|f| (f.rule, f.subjects.clone())).collect::<Vec<_>>();
    assert_eq!(subjects(&again), subjects(&f.s));
    assert_eq!(said(again.doc(), &again), before);
}

// `uml.object.findings`.

/// The answer of `uml.object.findings` for `p`, which changes nothing.
fn listed(s: &mut S, p: Json) -> Json {
    let (before, undo) = (s.doc().changes(), s.undo_label().map(str::to_string));
    let out = s.execute("uml.object.findings", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    assert_eq!((s.doc().changes(), s.undo_label().map(str::to_string)), (before, undo), "{p}: it only reads");
    out
}

fn refused(s: &mut S, p: Json) -> CommandError {
    match s.execute("uml.object.findings", &p) {
        Err(EngineError::Failed { error, .. }) => error,
        other => panic!("{p}: not a refusal: {:?}", other.map(|o| o.value)),
    }
}

/// The command lists what the one source holds of the objects' rules, and nothing of another's, in its
/// order: the whole model's, or those whose object sits in a package or one inside it.
#[test]
fn the_command_lists_the_sources_findings_of_the_model_or_a_package() {
    let (mut f, yard) = all_wrong();
    let package = yard.clone();
    f.as_a_file(|st| {
        let itself = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
        st.set(itself, archforge_uml::package_import::IMPORTED_PACKAGE, Value::Ref(obj(st, &package))).unwrap();
        st.push(obj(st, &package), archforge_uml::namespace::PACKAGE_IMPORT, Value::Ref(itself)).unwrap();
    });
    let source = shared(f.s.doc(), f.s.token());
    assert!(source.iter().any(|x| x.rule == "ns.import.self"), "a finding of another's rule in Yard");
    let whole = listed(&mut f.s, json!({}));
    let mine: Vec<Json> = source
        .iter()
        .filter(|x| RULES.contains(&x.rule))
        .map(|x| {
            let mut x = x.json();
            x.as_object_mut().unwrap().remove("inspected");
            x
        })
        .collect();
    assert_eq!(whole["findings"], Json::Array(mine.clone()));
    let meta = |page: &Json| (page["total"].clone(), page["offset"].clone(), page["page_size"].clone(), page.get("next_cursor").is_some());
    assert_eq!(meta(&whole), (json!(mine.len()), json!(0), json!(100), false));
    let shop = f.shop.clone();
    assert_eq!(listed(&mut f.s, json!({ "package": shop }))["findings"], whole["findings"], "Yard is inside Shop");
    let in_yard: Vec<Json> = mine.iter().filter(|x| x["paths"][0].as_str().unwrap().starts_with("Model::Shop::Yard::")).cloned().collect();
    assert!(!in_yard.is_empty() && in_yard.len() < mine.len());
    assert_eq!(listed(&mut f.s, json!({ "package": yard }))["findings"], Json::Array(in_yard));
    let empty = run(&mut f.s, "uml.package.add", json!({ "name": "Empty" }));
    assert_eq!(listed(&mut f.s, json!({ "package": empty }))["total"], 0);
}

/// Page after page, each continued by the cursor of the one before, the findings are the whole list;
/// a cursor is refused with another package, once the model changed, and when it is none.
#[test]
fn findings_are_paged_and_a_cursor_expires_with_the_model() {
    let (mut f, yard) = all_wrong();
    let whole = listed(&mut f.s, json!({}))["findings"].as_array().unwrap().clone();
    let (mut paged, mut cursor) = (Vec::new(), Json::Null);
    loop {
        let page = listed(&mut f.s, json!({ "page_size": 3, "cursor": cursor }));
        assert_eq!((&page["total"], &page["offset"]), (&json!(whole.len()), &json!(paged.len())));
        paged.extend(page["findings"].as_array().unwrap().iter().cloned());
        match page.get("next_cursor") {
            Some(next) => cursor = next.clone(),
            None => break,
        }
    }
    assert_eq!(paged, whole);
    // A change tried and taken back, or refused as it is tried, is none: the list goes on. No later state
    // is taken for the one tried.
    let odd = run(&mut f.s, "uml.class.add", json!({ "package": yard, "name": "Odd" }));
    let cursor = listed(&mut f.s, json!({ "page_size": 1 }))["next_cursor"].clone();
    let tried = f.s.trial("element.remove", &json!({ "ids": [odd] }), |st, _| st.changes()).unwrap();
    assert!(f.s.trial("element.remove", &json!({ "ids": ["nothing"] }), |_, _| ()).is_err());
    assert_eq!(listed(&mut f.s, json!({ "page_size": 1, "cursor": cursor }))["offset"], 1);
    f.s.execute("element.remove", &json!({ "ids": [odd] })).unwrap();
    assert_ne!(f.s.doc().changes(), tried);
    f.s.undo().unwrap();
    let cursor = listed(&mut f.s, json!({ "page_size": 1 }))["next_cursor"].clone();
    let other = refused(&mut f.s, json!({ "package": yard, "cursor": cursor }));
    assert_eq!((other.key.as_deref(), other.reason), (Some("cursor"), None), "{}", other.message);
    let none = refused(&mut f.s, json!({ "cursor": "nonsense" }));
    assert_eq!((none.key.as_deref(), none.reason), (Some("cursor"), None), "{}", none.message);
    f.object("new", &[]);
    let expired = refused(&mut f.s, json!({ "cursor": cursor }));
    assert_eq!((expired.key.as_deref(), expired.reason), (Some("cursor"), Some(Reason::ExpiredResult)), "{}", expired.message);
    let person = f.person.clone();
    assert_eq!(refused(&mut f.s, json!({ "package": person })).key.as_deref(), Some("package"));
}

// A measurement.

/// What checking the objects and links adds to the findings' source, which collects once for each
/// revision of the model: at most one frame, 16 ms, over 500 objects of 4 slots each and 1,000 links.
/// The findings are collected with and without the objects' rules by turns, and the three things
/// planted wrong, two ages of which one is text and a fifth dog, are found each time, so the work is
/// done.
#[test]
#[ignore = "a measurement, in release"]
fn checking_500_objects_and_1000_links_adds_at_most_a_frame() {
    let mut f = shop();
    let owns = f.owns("owns", ("*", true), ("0..4", true));
    let (person, dog) = (f.person.clone(), f.dog.clone());
    let objects: Vec<String> = (0..500).map(|i| f.object(&format!("o{i}"), &[if i % 2 == 0 { &person } else { &dog }])).collect();
    let of_dog = [("name", "String"), ("age", "Integer"), ("tags", "String"), ("size", "Real")].map(|(n, ty)| f.attribute(&dog, n, ty, "*"));
    for (i, o) in objects.iter().enumerate() {
        if i % 2 == 0 {
            let friend = &objects[(i + 2) % 500];
            let of_person = [(f.name.clone(), json!([format!("n{i}")])), (f.age.clone(), json!(["42"])), (f.tags.clone(), json!(["a", "b", "c"]))];
            of_person.into_iter().chain([(f.friend.clone(), json!([friend]))]).for_each(|(feature, values)| f.set(o, &feature, values));
        } else {
            let values = [json!([format!("n{i}")]), json!(["4"]), json!(["a", "b", "c"]), json!(["4.5"])];
            of_dog.iter().zip(values).for_each(|(feature, values)| f.set(o, feature, values));
        }
    }
    for i in 0..1000 {
        // Each of the 250 people has four dogs, as many as a pet's end takes.
        f.link(&owns, &[&objects[(i % 250) * 2], &objects[((i % 250 + i / 250) % 250) * 2 + 1]]);
    }
    f.link(&owns, &[&objects[0], &objects[11]]);
    let age = f.age.clone();
    f.as_a_file(|st| {
        let slot = objects::slots(st, obj(st, &objects[0]))
            .into_iter()
            .find(|s| st.get(*s, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(obj(st, &age)));
        let wrong = value(st, &Given::String("old".into()));
        st.push(slot.unwrap(), slot::VALUE, Value::Ref(wrong)).unwrap();
    });
    let (st, at) = (f.s.doc(), f.s.token().into());
    let without = &CONTRIBUTORS[..CONTRIBUTORS.len() - 1];
    let ms = |contributors: &[archforge_uml::findings::Contributor], expected: usize| {
        let start = std::time::Instant::now();
        let found = collect(st, &at, contributors);
        let took = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(found.iter().filter(|f| RULES.contains(&f.rule)).count(), expected, "{found:#?}");
        took
    };
    let (mut bare, mut whole) = (Vec::new(), Vec::new());
    for _ in 0..11 {
        bare.push(ms(without, 0));
        whole.push(ms(CONTRIBUTORS, 3));
    }
    let said = |name: &str, runs: &mut Vec<f64>| {
        runs.sort_by(f64::total_cmp);
        let median = runs[runs.len() / 2];
        println!("{name}: median {median:.2} ms, range {:.2} to {:.2} ms over {} runs", runs[0], runs[runs.len() - 1], runs.len());
        median
    };
    let added = said("with the objects' rules", &mut whole) - said("without", &mut bare);
    println!("the objects' rules add {added:.2} ms over {} elements", st.alive().count());
    assert!(added <= 16.0, "{added:.2} ms");
}
