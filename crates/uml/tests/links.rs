//! Links through the engine (AR-964): a link of a binary or an n-ary association joins one object
//! at each end, an object at its own end's type or a classifier specializing it, one object at
//! several ends a link to itself; it is moved onto another object, listed, and removed with its
//! slots, and an object removed takes the links at it along, each one undo step. A link is no
//! object: it is never listed, counted or named as one. What does not fit is refused with its reason
//! typed, changing nothing, and an association or an end a link has stays while it does. No object
//! ever holds a slot for an association's end, and a qualified end's link holds no qualifier value.
//! A diagram draws a link by its association's line, or its diamond and legs, with its ends' names
//! and its own underlined where one end alone is adorned (AR-965).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::figure::{Card, EndMark, Line, Tone};
use archforge_diagram::{Notation, ProjectView};
use archforge_engine::{CommandError, EndMisfit, EngineError, Instance, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::{
    ALONE, INSTANCE_SPECIFICATION, INSTANCE_VALUE, SLOT, STRUCTURE_DIAGRAM, UmlNotation, instance_specification, instance_value, links, nary,
    objects, property, registry, slot, typed_element,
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

/// A session over a store with the project's Model, named Family.
fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Family")).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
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

/// The element with the id `id`.
fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The id of `o`.
fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

/// How many live elements of `class` the model holds.
fn count(st: &Store, class: archforge_mof::ClassId) -> usize {
    st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count()
}

/// The ends of the link `link`, each as its end's id and its object's name.
fn ends_of(st: &Store, link: &str) -> Vec<(String, String)> {
    links::link_ends(st, obj(st, link)).into_iter().map(|(e, o)| (id_of(st, e), o.map(|o| objects::header(st, o)).unwrap_or_default())).collect()
}

/// The links `uml.link.list` gives for `p`.
fn listed(s: &mut S, p: Json) -> Vec<Json> {
    s.execute("uml.link.list", &p).unwrap().value["links"].as_array().unwrap().clone()
}

/// A family in the package Family: the classes Person, Employee specializing it, and Dog; the
/// association parenthood from Person (role father) to Person (role son); the 3-ary association
/// walk among Person, Person and Dog; the association class Ownership from Person to Dog; the
/// association registry from Person to Dog, its Person end qualified by tag : String; and the
/// objects don : Person, jim : Employee, rex : Dog and loose, classified by nothing, with Home, a
/// second package, holding sue : Person.
struct Family {
    family: String,
    home: String,
    person: String,
    parenthood: String,
    father: String,
    son: String,
    walk: String,
    ownership: String,
    registry: String,
    don: String,
    jim: String,
    rex: String,
    loose: String,
    sue: String,
}

fn family(s: &mut S) -> Family {
    let family = run(s, "uml.package.add", json!({ "name": "Family" }));
    let home = run(s, "uml.package.add", json!({ "name": "Home" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": family, "name": name }));
    let (person, employee, dog) = (class(s, "Person"), class(s, "Employee"), class(s, "Dog"));
    run(s, "uml.generalization.add", json!({ "specific": employee, "general": person }));
    let parenthood = run(s, "uml.association.add", json!({ "from": person, "to": person, "name": "parenthood" }));
    run(s, "uml.association.set-end", json!({ "association": parenthood, "end": 0, "role": "father" }));
    run(s, "uml.association.set-end", json!({ "association": parenthood, "end": 1, "role": "son" }));
    let walk = run(s, "uml.association.add-nary", json!({ "classes": [person, person, dog], "name": "walk" }));
    let ownership = run(s, "uml.association-class.add", json!({ "from": person, "to": dog, "name": "Ownership" }));
    let registry = run(s, "uml.association.add", json!({ "from": person, "to": dog, "name": "registry" }));
    run(s, "uml.qualifier.add", json!({ "association": registry, "end": 0, "name": "tag", "type": "String" }));
    let object = |s: &mut S, package: &str, name: &str, classifiers: &[&str]| {
        run(s, "uml.object.add", json!({ "package": package, "name": name, "classifiers": classifiers }))
    };
    let don = object(s, &family, "don", &[&person]);
    let jim = object(s, &family, "jim", &[&employee]);
    let rex = object(s, &family, "rex", &[&dog]);
    let loose = object(s, &family, "loose", &[]);
    let sue = object(s, &home, "sue", &[&person]);
    let st = s.doc();
    let ends = nary::ends(st, obj(st, &parenthood));
    let (father, son) = (id_of(st, ends[0]), id_of(st, ends[1]));
    Family { family, home, person, parenthood, father, son, walk, ownership, registry, don, jim, rex, loose, sue }
}

/// A link of parenthood joins don and jim, as one undo step, in don's package: an anonymous
/// InstanceSpecification the association classifies, holding a slot for each end, in the ends'
/// order, each naming its object by one InstanceValue typed by the end's type. jim, an Employee,
/// sits at an end that takes a Person. The link is no object.
#[test]
fn a_link_joins_two_objects_along_a_binary_association_as_one_undo_step() {
    let mut s = session();
    let f = family(&mut s);
    let link = one_step(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let st = s.doc();
    let l = obj(st, &link);
    assert_eq!(ends_of(st, &link), [(f.father.clone(), "don : Person".to_string()), (f.son.clone(), "jim : Employee".to_string())]);
    assert_eq!(st.container(l).unwrap().map(|(p, _)| id_of(st, p)), Some(f.family.clone()), "don's package holds it");
    assert_eq!(objects::header(st, l), ": parenthood", "anonymous, classified by its association");
    assert!(links::is_link(st, l) && !objects::is_object(st, l), "a link is no object");
    let slots = objects::slots(st, l);
    assert_eq!(slots.len(), 2, "a slot for each end");
    for (s, end) in slots.iter().zip([&f.father, &f.son]) {
        assert_eq!(st.get(*s, slot::DEFINING_FEATURE).unwrap().as_ref().map(|e| id_of(st, e)).as_deref(), Some(end.as_str()));
        let values = st.list(*s, slot::VALUE).unwrap();
        assert_eq!(values.len(), 1, "one value names the object");
        let v = values[0].as_ref().unwrap();
        assert_eq!(st.class_of(v).ok(), Some(INSTANCE_VALUE));
        assert_eq!(st.get(v, typed_element::TYPE).unwrap().as_ref().map(|t| id_of(st, t)).as_deref(), Some(f.person.as_str()));
    }
    let objects_listed = s.execute("uml.object.list", &json!({ "package": f.family })).unwrap().value["objects"].as_array().unwrap().len();
    assert_eq!(objects_listed, 4, "don, jim, rex and loose; never the link");
}

/// `uml.link.list` gives each link's id, its association and its ends in the association's order,
/// each end and its object as `{id, name}` with the id of the slot that holds it: a package's links
/// in its order, every package's, or the links at one object.
#[test]
fn uml_link_list_gives_each_link_with_its_association_and_ends() {
    let mut s = session();
    let f = family(&mut s);
    let first = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let second = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.sue, f.don] }));
    let named = |id: &str, name: &str| json!({ "id": id, "name": name });
    let parenthood = named(&f.parenthood, "parenthood");
    let slots = |s: &S, link: &str| objects::slots(s.doc(), obj(s.doc(), link)).into_iter().map(|o| id_of(s.doc(), o)).collect::<Vec<_>>();
    let (first_slots, second_slots) = (slots(&s, &first), slots(&s, &second));
    let expected_first = json!({
        "id": first,
        "association": parenthood,
        "ends": [
            { "end": named(&f.father, "father"), "object": named(&f.don, "don"), "slot": first_slots[0] },
            { "end": named(&f.son, "son"), "object": named(&f.jim, "jim"), "slot": first_slots[1] },
        ],
    });
    let expected_second = json!({
        "id": second,
        "association": parenthood,
        "ends": [
            { "end": named(&f.father, "father"), "object": named(&f.sue, "sue"), "slot": second_slots[0] },
            { "end": named(&f.son, "son"), "object": named(&f.don, "don"), "slot": second_slots[1] },
        ],
    });
    assert_eq!(listed(&mut s, json!({ "package": f.family })), std::slice::from_ref(&expected_first));
    assert_eq!(listed(&mut s, json!({ "package": f.home })), std::slice::from_ref(&expected_second), "sue's package holds the second");
    assert_eq!(listed(&mut s, json!({})), [expected_first.clone(), expected_second.clone()], "by package in Models' order");
    assert_eq!(listed(&mut s, json!({ "object": f.don })), [expected_first.clone(), expected_second]);
    assert_eq!(listed(&mut s, json!({ "object": f.jim })), [expected_first]);
    assert!(listed(&mut s, json!({ "object": f.rex })).is_empty());
    assert!(listed(&mut s, json!({ "package": f.family, "object": f.sue })).is_empty(), "each filter narrows");
}

/// A link of a 3-ary association has an object at each of its three ends, given as `{end, object}`
/// items in any order, each end by its place or its id, and keeps them in the ends' order; a link
/// from an object to itself has it at two ends.
#[test]
fn a_link_of_an_nary_association_and_a_link_to_itself() {
    let mut s = session();
    let f = family(&mut s);
    let st = s.doc();
    let walk_ends: Vec<String> = nary::ends(st, obj(st, &f.walk)).into_iter().map(|e| id_of(st, e)).collect();
    let items = json!([
        { "end": 2, "object": f.rex },
        { "end": { "id": walk_ends[0], "name": "person" }, "object": { "id": f.don, "name": "don" } },
        { "end": walk_ends[1], "object": f.jim },
    ]);
    let walk = one_step(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": items }));
    let st = s.doc();
    let objects_at: Vec<String> = ends_of(st, &walk).into_iter().map(|(_, o)| o).collect();
    assert_eq!(objects_at, ["don : Person", "jim : Employee", "rex : Dog"]);
    let itself = one_step(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.don] }));
    let st = s.doc();
    assert_eq!(ends_of(st, &itself), [(f.father.clone(), "don : Person".to_string()), (f.son.clone(), "don : Person".to_string())]);
    assert_eq!(links::links_of(st, obj(st, &f.don)).len(), 2, "the walk and the link to itself, each once");
}

/// An object at an end is an instance of the end's type, or of a classifier specializing it: a
/// Dog, an object classified by nothing, a class and a link are refused at a Person end, each typed.
#[test]
fn what_does_not_fit_an_end_is_refused_typed() {
    let mut s = session();
    let f = family(&mut s);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.rex] }));
    assert_eq!(refused.key.as_deref(), Some("ends"));
    let misfit = |object: &str| Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: "son".into(), ty: "Person".into() }));
    assert_eq!(refused.reason, Some(misfit("rex")), "{}", refused.message);
    assert!(refused.message.contains("rex is no instance of Person"), "{}", refused.message);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.loose] }));
    assert_eq!(refused.reason, Some(misfit("loose")));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.person, f.don] }));
    assert_eq!(refused.reason, Some(Reason::NotAnObject { name: "Person".into(), kind: "class" }));
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [link, f.jim] }));
    assert!(matches!(refused.reason, Some(Reason::NotAnObject { kind: "link", .. })), "{:?}", refused.reason);
    let refused = refusal(&mut s, "uml.object.rename", json!({ "object": link, "name": "bond" }));
    assert!(matches!(refused.reason, Some(Reason::NotAnObject { kind: "link", .. })), "an object command takes no link: {:?}", refused.reason);
}

/// An object a link has at an end keeps fitting it: reclassified so it is no instance of the end's
/// type, nor of one specializing it, it is refused, typed as the misfit, and keeps its classifiers;
/// reclassified as another that still fits, as jim from Employee to Person, it changes.
#[test]
fn reclassifying_an_object_a_link_has_keeps_it_fitting_its_end() {
    let mut s = session();
    let f = family(&mut s);
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let dog = run(&mut s, "uml.class.add", json!({ "package": f.family, "name": "Hound" }));
    for to in [json!([]), json!([dog])] {
        let refused = refusal(&mut s, "uml.object.set", json!({ "object": f.don, "classifiers": to }));
        assert_eq!(refused.key.as_deref(), Some("classifiers"), "{to}");
        let misfit = Reason::EndMisfit(Box::new(EndMisfit { object: "don".into(), end: "father".into(), ty: "Person".into() }));
        assert_eq!(refused.reason, Some(misfit), "{to}: {}", refused.message);
        let st = s.doc();
        assert_eq!(objects::header(st, obj(st, &f.don)), "don : Person", "{to}: unchanged");
    }
    run(&mut s, "uml.object.set", json!({ "object": f.jim, "classifiers": [f.person] }));
    let st = s.doc();
    assert_eq!(objects::header(st, obj(st, &f.jim)), "jim : Person", "a Person still fits the son end");
}

/// An end typed by an interface takes the objects of a class realizing it, as an interface has no
/// direct instances: ace, a Retriever realizing Runner, and bo, a Hound specializing Retriever, at an
/// end typed by Walker, which Runner specializes. It takes no object of a class that realizes
/// nothing, and ace reclassified so is refused while the link has it there.
#[test]
fn an_end_typed_by_an_interface_takes_an_object_of_a_class_realizing_it() {
    let mut s = session();
    let f = family(&mut s);
    let [walker, runner] = ["Walker", "Runner"].map(|n| run(&mut s, "uml.interface.add", json!({ "package": f.family, "name": n })));
    run(&mut s, "uml.generalization.add", json!({ "specific": runner, "general": walker }));
    let [retriever, hound] = ["Retriever", "Hound"].map(|n| run(&mut s, "uml.class.add", json!({ "package": f.family, "name": n })));
    run(&mut s, "uml.generalization.add", json!({ "specific": hound, "general": retriever }));
    run(&mut s, "uml.realization.add", json!({ "class": retriever, "interface": runner }));
    let led = run(&mut s, "uml.association.add", json!({ "from": f.person, "to": walker, "name": "led" }));
    run(&mut s, "uml.association.set-end", json!({ "association": led, "end": 1, "role": "walker" }));
    let object = |s: &mut S, name: &str, c: &str| run(s, "uml.object.add", json!({ "package": f.family, "name": name, "classifiers": [c] }));
    let (ace, bo) = (object(&mut s, "ace", &retriever), object(&mut s, "bo", &hound));
    for o in [&ace, &bo] {
        one_step(&mut s, "uml.link.add", json!({ "association": led, "ends": [f.don, o] }));
    }
    let misfit = |object: &str| Some(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: "walker".into(), ty: "Walker".into() })));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": led, "ends": [f.don, f.jim] }));
    assert_eq!(refused.reason, misfit("jim"), "{}", refused.message);
    let refused = refusal(&mut s, "uml.object.set", json!({ "object": ace, "classifiers": [f.person] }));
    assert_eq!(refused.reason, misfit("ace"), "{}", refused.message);
    one_step(&mut s, "uml.object.set", json!({ "object": ace, "classifiers": [hound] }));
}

/// A link has one object at each end: fewer or more are refused, typed with how many the
/// association takes; so is an end given twice, one at no place, and an item with another key.
#[test]
fn another_number_of_objects_than_ends_is_refused_typed() {
    let mut s = session();
    let f = family(&mut s);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don] }));
    assert_eq!(refused.reason, Some(Reason::EndCount { association: "parenthood".into(), ends: 2, given: 1 }));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim, f.don] }));
    assert_eq!(refused.reason, Some(Reason::EndCount { association: "parenthood".into(), ends: 2, given: 3 }));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim] }));
    assert_eq!(refused.reason, Some(Reason::EndCount { association: "walk".into(), ends: 3, given: 2 }));
    let twice = json!([{ "end": 0, "object": f.don }, { "end": 0, "object": f.jim }]);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": twice }));
    assert_eq!(refused.reason, Some(Reason::NamedTwice { kind: "end", name: "father".into() }));
    let nowhere = json!([{ "end": 0, "object": f.don }, { "end": 5, "object": f.jim }]);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": nowhere }));
    assert_eq!(refused.reason, Some(Reason::NoPlace { kind: "end", at: 5, last: 1 }));
    let extra = json!([{ "end": 0, "object": f.don, "tag": "x" }, { "end": 1, "object": f.jim }]);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": extra }));
    assert!(matches!(refused.reason, Some(Reason::UnknownKey { .. })), "{:?}", refused.reason);
}

/// What a link is of is an association: a class is refused as none, and an association class as
/// a link object, which is not made yet.
#[test]
fn what_is_no_association_is_refused_typed() {
    let mut s = session();
    let f = family(&mut s);
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.person, "ends": [f.don, f.jim] }));
    assert_eq!(refused.key.as_deref(), Some("association"));
    assert_eq!(refused.reason, Some(Reason::NotA { kind: "association", name: "Person".into() }));
    let refused = refusal(&mut s, "uml.link.add", json!({ "association": f.ownership, "ends": [f.don, f.rex] }));
    assert_eq!(refused.reason, Some(Reason::LinkObject { name: "Ownership".into() }));
}

/// A link along a qualified end holds no qualifier value: a slot for each end and nothing else,
/// and a call that gives qualifier values is refused as an unknown parameter, changing nothing (D6).
#[test]
fn a_qualified_end_links_with_no_qualifier_value() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.registry, "ends": [f.don, f.rex] }));
    let st = s.doc();
    let l = obj(st, &link);
    let features: Vec<Obj> = objects::slots(st, l).into_iter().filter_map(|s| st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref()).collect();
    assert_eq!(features, nary::ends(st, obj(st, &f.registry)), "a slot for each end, none for the qualifier");
    let before = picture(s.doc());
    let given = json!({ "association": f.registry, "ends": [f.don, f.rex], "qualifiers": { "tag": "A1" } });
    let refused = s.execute("uml.link.add", &given);
    assert!(matches!(&refused, Err(EngineError::UnknownKey { key, .. }) if key == "qualifiers"), "{refused:?}");
    assert_eq!(picture(s.doc()), before, "nothing changed");
}

/// An end of a link moves onto another object as one undo step, its slot naming the new one alone;
/// onto the object there already it changes nothing; an object that does not fit, a place past the
/// last end and what is no link are refused, typed.
#[test]
fn reconnect_moves_an_end_onto_another_object_as_one_undo_step() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    one_step(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 1, "object": f.sue }));
    let st = s.doc();
    assert_eq!(ends_of(st, &link), [(f.father.clone(), "don : Person".to_string()), (f.son.clone(), "sue : Person".to_string())]);
    assert_eq!(count(st, INSTANCE_VALUE), 2, "the value naming jim went");
    assert!(links::links_of(st, obj(st, &f.jim)).is_empty());
    let before = picture(s.doc());
    run(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 0, "object": f.don }));
    assert_eq!(picture(s.doc()), before, "onto the object there already, nothing changes");
    let refused = refusal(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 0, "object": f.rex }));
    assert_eq!(refused.key.as_deref(), Some("object"));
    assert!(matches!(refused.reason, Some(Reason::EndMisfit(_))), "{:?}", refused.reason);
    let refused = refusal(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 2, "object": f.don }));
    assert_eq!(refused.reason, Some(Reason::NoPlace { kind: "end", at: 2, last: 1 }));
    let refused = refusal(&mut s, "uml.link.reconnect", json!({ "link": f.don, "end": 0, "object": f.don }));
    assert_eq!(refused.reason, Some(Reason::NotA { kind: "link", name: "don".into() }));
}

/// An object removed takes the links at it along, with their slots and values, one at it twice
/// once, and leaves the objects at their other ends; undone, all comes back as it was. A link
/// removed goes with its slots and values alone.
#[test]
fn removing_an_object_removes_its_links_and_undo_restores_them() {
    let mut s = session();
    let f = family(&mut s);
    let st = s.doc();
    let (instances, slots, values) = (count(st, INSTANCE_SPECIFICATION), count(st, SLOT), count(st, INSTANCE_VALUE));
    let kept = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.sue, f.jim] }));
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.don] }));
    run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.jim, f.don, f.rex] }));
    let with_links = picture(s.doc());
    one_step(&mut s, "element.remove", json!({ "ids": [f.don] }));
    let st = s.doc();
    assert_eq!(links::all_links(st), [obj(st, &kept)], "only the link without don stays");
    assert_eq!(count(st, INSTANCE_SPECIFICATION), instances - 1 + 1, "don went, the link without him stayed");
    assert_eq!((count(st, SLOT), count(st, INSTANCE_VALUE)), (slots + 2, values + 2), "the slots and values of the links at don went");
    assert!(objects::is_object(st, obj(st, &f.jim)), "jim stays");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), with_links, "undone, don and his links come back");
    one_step(&mut s, "element.remove", json!({ "ids": [kept] }));
    let st = s.doc();
    assert_eq!(links::all_links(st).len(), 3);
    assert!(links::links_of(st, obj(st, &f.sue)).is_empty(), "sue stays, with no link");
}

/// An association a link stays classified by stays, refused naming the links by their text, typed,
/// and so does an n-ary association's end a link has an object at (AR-940); an end's bounds change
/// whatever its links hold; with its links removed, the association goes.
#[test]
fn an_association_a_link_has_stays_until_its_links_go() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let refused = refusal(&mut s, "element.remove", json!({ "ids": [f.parenthood] }));
    let named = Box::new(["don —father/son— jim".into()]);
    let classified = Reason::ObjectsClassified { name: "parenthood".into(), objects: named, count: 1, kind: Instance::Link };
    assert_eq!(refused.reason, Some(classified), "{}", refused.message);
    assert_eq!(refused.message, "parenthood classifies the link don —father/son— jim; remove it first");
    // An end's bounds count the links at an object, never a link's values: they change freely.
    run(&mut s, "uml.association.set-end", json!({ "association": f.parenthood, "end": 1, "multiplicity": "2..*" }));
    run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    let refused = refusal(&mut s, "uml.association.remove-end", json!({ "association": f.walk, "end": 2, "binary": true }));
    let set = Reason::ObjectsSet { name: "dog".into(), objects: Box::new(["walk(don, jim, rex)".into()]), count: 1, kind: Instance::Link };
    assert_eq!(refused.reason, Some(set), "{}", refused.message);
    run(&mut s, "element.remove", json!({ "ids": [link] }));
    run(&mut s, "element.remove", json!({ "ids": [f.parenthood] }));
    assert!(s.doc().by_uuid(Uuid::parse(&f.parenthood).unwrap()).is_none_or(|a| !s.doc().is_alive(a)), "parenthood went");
}

/// An end with links under it is moved onto no other class, refused naming the links by their
/// text, typed, under `class`: parenthood's son with `uml.relationship.reconnect` and walk's dog end
/// with `uml.association.reconnect-end`; two links that read alike are counted. Moved onto the class
/// it has, nothing is refused (AR-940).
#[test]
fn moving_an_end_with_links_under_it_is_refused_naming_the_links() {
    let mut s = session();
    let f = family(&mut s);
    let cat = run(&mut s, "uml.class.add", json!({ "package": f.family, "name": "Cat" }));
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    let cases = [
        ("uml.relationship.reconnect", json!({ "relationship": f.parenthood, "end": "target", "class": cat }), "son", "don —father/son— jim"),
        ("uml.association.reconnect-end", json!({ "association": f.walk, "end": 2, "class": cat }), "dog", "walk(don, jim, rex)"),
    ];
    for (cmd, p, end, link) in cases {
        let refused = refusal(&mut s, cmd, p);
        assert_eq!(refused.message, format!("{end} is set on the link {link}; remove it first"), "{cmd}");
        let set = Reason::ObjectsSet { name: end.into(), objects: Box::new([link.into()]), count: 1, kind: Instance::Link };
        assert_eq!((refused.reason, refused.key.as_deref()), (Some(set), Some("class")), "{cmd}");
    }
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let refused = refusal(&mut s, "uml.relationship.reconnect", json!({ "relationship": f.parenthood, "end": "target", "class": cat }));
    assert_eq!(refused.message, "son is set on 2 links; remove them first");
    assert_eq!(refused.reason, Some(Reason::ObjectsSet { name: "son".into(), objects: Box::new([]), count: 2, kind: Instance::Link }));
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": f.parenthood, "end": "target", "class": f.person }));
}

/// No object ever holds a slot for an association's end: after links of a binary, an n-ary and a
/// qualified association, a link to itself and a reconnection, every slot of an end is a link's and
/// no object holds one.
#[test]
fn no_object_ever_holds_a_slot_for_an_association_end() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.sue, f.sue] }));
    run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.sue, f.rex] }));
    run(&mut s, "uml.link.add", json!({ "association": f.registry, "ends": [f.jim, f.rex] }));
    run(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 0, "object": f.sue }));
    let st = s.doc();
    let end_slots: Vec<Obj> = st
        .alive()
        .filter(|s| st.class_of(*s).ok() == Some(SLOT))
        .filter(|s| {
            st.get(*s, slot::DEFINING_FEATURE).unwrap().as_ref().is_some_and(|e| st.get(e, property::ASSOCIATION).unwrap().as_ref().is_some())
        })
        .collect();
    assert_eq!(end_slots.len(), 2 + 2 + 3 + 2, "a slot for each end of each link");
    for s in end_slots {
        let (holder, prop) = st.container(s).unwrap().unwrap();
        assert!(links::is_link(st, holder) && prop == instance_specification::SLOT, "a link holds every end's slot");
    }
    for o in [&f.don, &f.jim, &f.rex, &f.sue, &f.loose] {
        assert!(objects::slots(st, obj(st, o)).is_empty(), "{o} holds no slot");
    }
    let named: usize = st
        .alive()
        .filter(|v| st.class_of(*v).ok() == Some(INSTANCE_VALUE))
        .filter(|v| st.get(*v, instance_value::INSTANCE).unwrap().as_ref().is_some())
        .count();
    assert_eq!(named, 9, "each end's slot names its object by one value");
}

/// A link is no object: no instance its association lists, no object of its package, and the
/// type of the element it is in a refusal is a link (AR-969, AR-970).
#[test]
fn a_link_is_neither_an_object_nor_an_instance_of_its_association() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let st = s.doc();
    let (l, family) = (obj(st, &link), obj(st, &f.family));
    assert!(objects::instances_of(st, obj(st, &f.parenthood)).is_empty(), "an association lists no instance");
    assert!(!objects::objects(st, family).contains(&l));
    assert_eq!(links::links(st, family), [l]);
    let out = s.execute("uml.object.instances", &json!({ "classifier": f.person })).unwrap().value;
    let names: Vec<&str> = out["objects"].as_array().unwrap().iter().filter_map(|o| o["name"].as_str()).collect();
    assert_eq!(names, ["don", "sue"], "a Person's own instances are objects, never the link");
}

/// A link reads by its ends (AR-968): a binary one its objects with their ends' roles between
/// them, in the association's order, `don —father/son— jim`, the slash kept where one end has no
/// role and the association's name where neither has, a dash alone with no name either; a link to
/// itself names its object twice; an anonymous object reads by its header; a 3-ary one is its
/// association's name with its objects in parentheses; and an end a file left without an object
/// reads `?`.
#[test]
fn a_link_reads_by_its_ends_and_their_roles() {
    let mut s = session();
    let f = family(&mut s);
    let association = |s: &mut S, name: &str, roles: [&str; 2]| {
        let a = run(s, "uml.association.add", json!({ "from": f.person, "to": f.person, "name": name }));
        for (end, role) in roles.into_iter().enumerate().filter(|(_, r)| !r.is_empty()) {
            run(s, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }));
        }
        a
    };
    let mentoring = association(&mut s, "mentoring", ["", "mentee"]);
    let friendship = association(&mut s, "friendship", ["", ""]);
    let nameless = association(&mut s, "", ["", ""]);
    let someone = run(&mut s, "uml.object.add", json!({ "package": f.family, "name": "", "classifiers": [f.person] }));
    let link = |s: &mut S, a: &str, ends: Json| run(s, "uml.link.add", json!({ "association": a, "ends": ends }));
    let made = [
        (link(&mut s, &f.parenthood, json!([f.don, f.jim])), "don —father/son— jim"),
        (link(&mut s, &mentoring, json!([f.don, f.jim])), "don —/mentee— jim"),
        (link(&mut s, &friendship, json!([f.don, f.jim])), "don —friendship— jim"),
        (link(&mut s, &nameless, json!([f.don, f.jim])), "don — jim"),
        (link(&mut s, &f.parenthood, json!([f.don, f.don])), "don —father/son— don"),
        (link(&mut s, &f.parenthood, json!([someone, f.jim])), ": Person —father/son— jim"),
        (link(&mut s, &f.walk, json!([f.don, f.jim, f.rex])), "walk(don, jim, rex)"),
    ];
    let st = s.doc();
    for (id, text) in &made {
        assert_eq!(links::row_text(st, obj(st, id)), *text);
    }
    // jim's end left without an object, as a file may leave it.
    let (first, _) = &made[0];
    let tables = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect::<Vec<_>>();
    let junctions = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect::<Vec<_>>();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1 << 40);
    archforge_mof::rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    let son_slot = objects::slots(&st, obj(&st, first))[1];
    let value = st.list(son_slot, slot::VALUE).unwrap()[0].as_ref().unwrap();
    st.destroy(value).unwrap();
    assert_eq!(links::row_text(&st, obj(&st, first)), "don —father/son— ?");
}

/// A class diagram of Family's package showing `shown`, side by side, each with its node.
fn diagram(s: &mut S, f: &Family, shown: &[&str]) -> (String, Vec<String>) {
    let d = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": f.family, "name": "Objects" }));
    let nodes = shown.iter().enumerate().map(|(i, o)| place(s, &d, o, i)).collect();
    (d, nodes)
}

fn place(s: &mut S, d: &str, element: &str, i: usize) -> String {
    run(s, "diagram.place", json!({ "diagram": d, "element": element, "x": 400 * i, "y": 0 }))
}

fn slots_of(s: &S, link: &str) -> Vec<String> {
    objects::slots(s.doc(), obj(s.doc(), link)).into_iter().map(|o| id_of(s.doc(), o)).collect()
}

fn connect(s: &mut S, d: &str, element: &str, source: &str, target: &str) -> String {
    run(s, "diagram.connect", json!({ "diagram": d, "element": element, "source": source, "target": target }))
}

fn line(s: &S, element: &str) -> Line {
    UmlNotation.line(s.doc(), obj(s.doc(), element)).unwrap()
}

/// What a line writes: the text beside each end, and its title, underlined.
fn words(line: &Line) -> ([Option<&str>; 2], Option<String>) {
    let [from, to] = &line.ends;
    ([from.text.as_deref(), to.text.as_deref()], line.title.as_ref().map(|t| t.text().into_owned()))
}

fn role(s: &mut S, association: &str, end: usize, role: &str) {
    run(s, "uml.association.set-end", json!({ "association": association, "end": end, "role": role }));
}

/// UML's Figure 9.30: a link whose two ends have names shows both, and no name of its own.
#[test]
fn a_link_with_both_ends_named_shows_the_two_names_alone() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let drawn = line(&s, &link);
    assert_eq!(words(&drawn), ([Some("father"), Some("son")], None));
    assert_eq!(drawn.ends.each_ref().map(|e| e.mark), [EndMark::None; 2], "neither end is navigable");
    assert!(!drawn.dashed && drawn.keyword.is_none(), "a plain solid line");
    let st = s.doc();
    assert_eq!(UmlNotation.slot_text(st, obj(st, &link), "to_end"), "son", "what a moved end's label says");
    assert_eq!(UmlNotation.text_slots(INSTANCE_SPECIFICATION), ["from_end", "to_end"]);
    assert_eq!(UmlNotation.text_slots(SLOT), ["to_end"]);
}

/// A link shows its association's name, as an instance's, while exactly one end is adorned, with no
/// step of its own: the name is worked out of what is drawn.
#[test]
fn a_links_name_comes_and_goes_with_the_names_of_its_ends() {
    let mut s = session();
    let f = family(&mut s);
    let frames = run(&mut s, "uml.association.add", json!({ "from": f.person, "to": f.person, "name": "frames" }));
    let link = run(&mut s, "uml.link.add", json!({ "association": frames, "ends": [f.don, f.jim] }));
    assert_eq!(words(&line(&s, &link)), ([None, None], None), "told by the objects it joins");
    role(&mut s, &frames, 1, "frame");
    assert_eq!(words(&line(&s, &link)), ([None, Some("frame")], Some(": frames".into())));
    role(&mut s, &frames, 0, "holder");
    assert_eq!(words(&line(&s, &link)), ([Some("holder"), Some("frame")], None));
    role(&mut s, &frames, 1, "");
    assert_eq!(words(&line(&s, &link)), ([Some("holder"), None], Some(": frames".into())));
    run(&mut s, "uml.relationship.rename", json!({ "relationship": frames, "name": "" }));
    assert_eq!(words(&line(&s, &link)).1.as_deref(), Some(":"), "an association with no name");
}

/// A link keeps its association's arrows and diamonds, each adorning its end as a name does, and
/// none of its multiplicities, modifiers or qualifiers.
#[test]
fn a_link_keeps_its_associations_marks_and_none_of_its_other_words() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.registry, "ends": [f.don, f.rex] }));
    let set = |s: &mut S, end: usize, p: Json| {
        let mut call = json!({ "association": f.registry, "end": end });
        call.as_object_mut().unwrap().extend(p.as_object().unwrap().clone());
        run(s, "uml.association.set-end", call);
    };
    set(&mut s, 1, json!({ "multiplicity": "1..*", "ordered": true, "read_only": true }));
    let association = line(&s, &f.registry);
    assert!(association.ends[1].text.as_deref().is_some_and(|t| t.contains("1..*") && t.contains("ordered")), "{association:?}");
    assert_eq!(association.ends[0].qualifiers.len(), 1, "the association's own end is qualified");
    let drawn = line(&s, &link);
    assert_eq!(words(&drawn), ([None, None], None));
    assert!(drawn.ends.iter().all(|e| e.qualifiers.is_empty() && e.role.is_none()), "{drawn:?}");
    set(&mut s, 1, json!({ "navigable": true }));
    let drawn = line(&s, &link);
    assert_eq!(drawn.ends.each_ref().map(|e| e.mark), [EndMark::None, EndMark::OpenArrow]);
    assert_eq!(words(&drawn), ([None, None], Some(": registry".into())), "the arrow adorns its end");
    set(&mut s, 1, json!({ "aggregation": "composite" }));
    let drawn = line(&s, &link);
    assert_eq!(drawn.ends.each_ref().map(|e| e.mark), [EndMark::FilledDiamond, EndMark::OpenArrow], "the diamond at the whole");
    assert_eq!(words(&drawn).1, None, "both ends adorned");
}

fn diamond(s: &S, link: &str, d: &str) -> Card {
    UmlNotation.card(s.doc(), obj(s.doc(), link), obj(s.doc(), d)).unwrap()
}

/// A link of a 3-ary association is a diamond with a leg to each object, its name shown on a
/// diagram that draws exactly one adorned leg, so two diagrams of one link may differ.
#[test]
fn an_nary_links_name_follows_the_legs_each_diagram_shows() {
    let mut s = session();
    let f = family(&mut s);
    let out = s.execute("uml.link.add", &json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] })).unwrap().value;
    let walk = out["id"].as_str().unwrap().to_string();
    let slots = slots_of(&s, &walk);
    assert_eq!(out["slots"], json!(slots), "answered in the ends' order, to draw the legs with");
    let (all, cards) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex]);
    let node = place(&mut s, &all, &walk, 3);
    let st = s.doc();
    let size = [archforge_diagram::node::WIDTH, archforge_diagram::node::HEIGHT].map(|side| st.get(obj(st, &node), side).unwrap());
    assert_eq!(size, [Value::Real(nary::DIAMOND_SIZE.0), Value::Real(nary::DIAMOND_SIZE.1)]);
    let card = diamond(&s, &walk, &all);
    assert_eq!((card.tone, card.title.text().as_ref()), (Tone::Diamond, ""), "no leg yet");
    for (i, slot) in slots.iter().enumerate() {
        connect(&mut s, &all, slot, &node, &cards[i]);
        let title = diamond(&s, &walk, &all).title.text().into_owned();
        assert_eq!(title, if i == 0 { ": walk" } else { "" }, "with {} of the legs", i + 1);
    }
    let legs: Vec<Line> = slots.iter().map(|o| line(&s, o)).collect();
    let said: Vec<_> = legs.iter().map(words).collect();
    assert_eq!(said, [([None, Some("person")], None), ([None, Some("person2")], None), ([None, Some("dog")], None)]);
    run(&mut s, "uml.association.set-end", json!({ "association": f.walk, "end": 2, "navigable": true, "multiplicity": "1" }));
    assert_eq!(line(&s, &slots[2]).ends[1].mark, EndMark::OpenArrow);
    assert_eq!(words(&line(&s, &slots[2])).0, [None, Some("dog")], "no multiplicity");
    let (some, cards) = diagram(&mut s, &f, &[&f.don]);
    let node = place(&mut s, &some, &walk, 1);
    connect(&mut s, &some, &slots[0], &node, &cards[0]);
    assert_eq!(diamond(&s, &walk, &some).title.text(), ": walk");
    assert_eq!(diamond(&s, &walk, &all).title.text(), "", "the other diagram is as it was");
    role(&mut s, &f.walk, 0, "");
    assert_eq!(diamond(&s, &walk, &some).title.text(), "");
    let st = s.doc();
    assert_eq!(UmlNotation.selects_as(st, obj(st, &slots[0])), obj(st, &walk), "a click on a leg selects the link");
    assert!(UmlNotation.drawn_as_card(st, obj(st, &walk)) && !UmlNotation.line_handles(st, obj(st, &slots[0])));
}

/// The associations that could join `objects`, each with the objects' names in its ends' order.
fn offered(s: &S, objects: &[&str]) -> Vec<(String, Vec<String>)> {
    let st = s.doc();
    let objects: Vec<Obj> = objects.iter().map(|o| obj(st, o)).collect();
    let named = |o: &Obj| archforge_core::name_of(st, *o);
    links::offers(st, &objects).iter().map(|o| (named(&o.association), o.ends.iter().map(named).collect())).collect()
}

/// Two objects are offered every association whose ends take them, in Models' order, swapped only
/// when nothing else fits; an association class is told apart, with the reason it is refused.
#[test]
fn offers_are_the_associations_whose_ends_take_the_objects() {
    let mut s = session();
    let f = family(&mut s);
    let offer = |name: &str, ends: &[&str]| (name.to_string(), ends.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    assert_eq!(offered(&s, &[&f.don, &f.jim]), [offer("parenthood", &["don", "jim"])], "jim, an Employee, is a Person");
    assert_eq!(offered(&s, &[&f.jim, &f.don]), [offer("parenthood", &["jim", "don"])]);
    assert_eq!(offered(&s, &[&f.don, &f.don]), [offer("parenthood", &["don", "don"])], "a link to itself");
    assert_eq!(offered(&s, &[&f.don, &f.rex]), [offer("registry", &["don", "rex"])], "the association class Ownership is left out");
    assert_eq!(offered(&s, &[&f.rex, &f.don]), [offer("registry", &["don", "rex"])], "only the other way round fits");
    let mentoring = run(&mut s, "uml.association.add", json!({ "from": f.person, "to": f.person, "name": "mentoring" }));
    assert_eq!(offered(&s, &[&f.don, &f.jim]), [offer("parenthood", &["don", "jim"]), offer("mentoring", &["don", "jim"])]);
    assert!(offered(&s, &[&f.rex, &f.rex]).is_empty(), "nothing joins two dogs");
    assert!(offered(&s, &[&f.don, &f.loose]).is_empty(), "an object of no class fits no typed end");
    assert!(offered(&s, &[&f.don, &f.person]).is_empty(), "a class is no object");
    assert!(offered(&s, &[&f.don]).is_empty() && offered(&s, &[]).is_empty());
    run(&mut s, "element.remove", json!({ "ids": [mentoring, f.registry] }));
    let st = s.doc();
    let pair = [obj(st, &f.rex), obj(st, &f.don)];
    assert!(links::offers(st, &pair).is_empty());
    let ownership = links::link_object(st, &pair).unwrap();
    assert_eq!((ownership.association, &ownership.ends[..]), (obj(st, &f.ownership), &[obj(st, &f.don), obj(st, &f.rex)][..]));
    assert_eq!(ownership.refusal(st).unwrap().reason, Some(Reason::LinkObject { name: "Ownership".into() }));
    assert_eq!(links::link_object(st, &[obj(st, &f.rex), obj(st, &f.rex)]), None);
}

/// Each of three objects sits at the first end that leaves the others a place; an end typed by an
/// interface takes an object of a class realizing it.
#[test]
fn offers_seat_three_objects_at_the_ends_that_take_them() {
    let mut s = session();
    let f = family(&mut s);
    let offer = |ends: [&str; 3]| [("walk".to_string(), ends.map(str::to_string).to_vec())];
    assert_eq!(offered(&s, &[&f.don, &f.jim, &f.rex]), offer(["don", "jim", "rex"]));
    assert_eq!(offered(&s, &[&f.rex, &f.don, &f.jim]), offer(["don", "jim", "rex"]));
    assert_eq!(offered(&s, &[&f.rex, &f.jim, &f.don]), offer(["jim", "don", "rex"]));
    assert_eq!(offered(&s, &[&f.don, &f.rex, &f.don]), offer(["don", "don", "rex"]), "don at two ends");
    assert!(offered(&s, &[&f.don, &f.jim, &f.sue]).is_empty(), "no dog to walk");
    assert!(offered(&s, &[&f.rex, &f.rex, &f.don]).is_empty(), "two dogs and one end for them");
    let employee = objects::classifiers_of(s.doc(), obj(s.doc(), &f.jim))[0];
    let employee = id_of(s.doc(), employee);
    run(&mut s, "uml.association.add-nary", json!({ "classes": [f.person, f.person, employee], "name": "shift" }));
    assert_eq!(offered(&s, &[&f.jim, &f.don, &f.sue]), [("shift".to_string(), ["don", "sue", "jim"].map(str::to_string).to_vec())]);
    let pet = run(&mut s, "uml.interface.add", json!({ "package": f.family, "name": "Pet" }));
    let dog = id_of(s.doc(), objects::classifiers_of(s.doc(), obj(s.doc(), &f.rex))[0]);
    run(&mut s, "uml.association.add", json!({ "from": f.person, "to": pet, "name": "keeps" }));
    assert_eq!(offered(&s, &[&f.don, &f.rex]).len(), 1, "a Dog is no Pet yet");
    run(&mut s, "uml.realization.add", json!({ "class": dog, "interface": pet }));
    assert_eq!(offered(&s, &[&f.don, &f.rex])[1], ("keeps".to_string(), vec!["don".to_string(), "rex".to_string()]));
}

/// An end's candidates are exactly the objects `uml.link.reconnect` puts there, in Models' order: an
/// instance of the end's type or of a class specializing it, from any package, and never a link.
#[test]
fn an_ends_candidates_are_the_objects_reconnect_takes() {
    let mut s = session();
    let f = family(&mut s);
    let walk = run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    for (end, wanted) in [(0, vec![&f.don, &f.jim, &f.sue]), (2, vec![&f.rex])] {
        let st = s.doc();
        let given = links::candidates(st, nary::ends(st, obj(st, &f.walk))[end]);
        assert_eq!(given, wanted.iter().map(|o| obj(st, o)).collect::<Vec<_>>());
        for o in [&f.don, &f.jim, &f.sue, &f.rex, &f.loose, &walk] {
            let taken = s.execute("uml.link.reconnect", &json!({ "link": walk, "end": end, "object": o })).is_ok();
            assert_eq!(taken, wanted.contains(&o), "end {end}, {o}");
        }
    }
}

/// An association is named, or else said by its ends, each by its role, or its type when it has none.
#[test]
fn an_association_without_a_name_is_said_by_its_ends() {
    let mut s = session();
    let f = family(&mut s);
    let said = |s: &S, a: &str| links::association_text(s.doc(), obj(s.doc(), a));
    assert_eq!(said(&s, &f.parenthood), "parenthood");
    run(&mut s, "uml.relationship.rename", json!({ "relationship": f.parenthood, "name": "" }));
    assert_eq!(said(&s, &f.parenthood), "father/son");
    role(&mut s, &f.parenthood, 1, "");
    assert_eq!(said(&s, &f.parenthood), "father/Person");
}

/// The edges of `element`, each as its diagram and the elements its two nodes show.
fn edges(s: &S, element: &str) -> Vec<(String, [String; 2])> {
    use archforge_diagram::{edge, node};
    let st = s.doc();
    let shown = |e: Obj, prop| id_of(st, st.get(st.get(e, prop).unwrap().as_ref().unwrap(), node::ELEMENT).unwrap().as_ref().unwrap());
    let (_, edges, _) = archforge_diagram::views_of(st, obj(st, element));
    edges.into_iter().map(|e| (id_of(st, archforge_diagram::diagram_of(st, e).unwrap()), [shown(e, edge::SOURCE), shown(e, edge::TARGET)])).collect()
}

fn views(st: &Store) -> [usize; 3] {
    [archforge_diagram::NODE, archforge_diagram::EDGE, archforge_diagram::LABEL].map(|class| count(st, class))
}

/// A link's end moved onto another object takes its line or leg along on every diagram, its bends
/// dropped, and off a diagram that does not show that object, as one undo step.
#[test]
fn a_reconnected_links_line_and_leg_follow_on_every_diagram() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let walk = run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    let slots = slots_of(&s, &walk);
    let (with, cards) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex, &f.sue]);
    let (without, others) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex]);
    for (d, cards) in [(&with, &cards), (&without, &others)] {
        let e = connect(&mut s, d, &link, &cards[0], &cards[1]);
        run(&mut s, "diagram.route", json!({ "edge": e, "points": [{ "x": 300, "y": 200 }] }));
        let node = place(&mut s, d, &walk, 5);
        slots.iter().zip(cards).for_each(|(slot, card)| drop(connect(&mut s, d, slot, &node, card)));
    }
    one_step(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 1, "object": f.sue }));
    assert_eq!(edges(&s, &link), [(with.clone(), [f.don.clone(), f.sue.clone()])], "gone where sue is not shown");
    assert_eq!(count(s.doc(), archforge_diagram::POINT), 0, "its bends were for jim");
    one_step(&mut s, "uml.link.reconnect", json!({ "link": walk, "end": 1, "object": f.sue }));
    assert_eq!(edges(&s, &slots[1]), [(with.clone(), [walk.clone(), f.sue.clone()])]);
    assert_eq!(edges(&s, &slots[0]).len(), 2, "don's legs stay");
    let st = s.doc();
    assert_eq!(nary::diamonds(st, obj(st, &walk)).len(), 2, "and both diamonds");
}

/// A link removed and an object removed leave no line, no diamond and no leg behind, and an object's
/// card taken off its diagram takes the lines at it alone; each is one undo step.
#[test]
fn removing_and_unplacing_leave_nothing_of_a_link_behind() {
    let mut s = session();
    let f = family(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.sue] }));
    let walk = run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    let (d, cards) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex, &f.sue]);
    let bare = views(s.doc());
    let line = connect(&mut s, &d, &link, &cards[0], &cards[3]);
    run(&mut s, "diagram.label", json!({ "edge": line, "kind": "from_end", "at": "source", "dx": 4, "dy": 9 }));
    let node = place(&mut s, &d, &walk, 5);
    slots_of(&s, &walk).iter().zip(&cards).for_each(|(slot, card)| drop(connect(&mut s, &d, slot, &node, card)));
    let drawn = views(s.doc());
    assert_eq!(drawn, [bare[0] + 1, bare[1] + 4, bare[2] + 1]);
    one_step(&mut s, "element.remove", json!({ "ids": [walk] }));
    assert_eq!(views(s.doc()), [bare[0], bare[1] + 1, bare[2] + 1], "the diamond and its legs went");
    one_step(&mut s, "element.remove", json!({ "ids": [link] }));
    assert_eq!(views(s.doc()), bare, "the line and its label went");
    s.undo().unwrap();
    s.undo().unwrap();
    one_step(&mut s, "element.remove", json!({ "ids": [f.don] }));
    assert_eq!(views(s.doc()), [bare[0] - 1, bare[1], bare[2]], "don's card, and both links wholly");
    s.undo().unwrap();
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [cards[0]] }));
    assert_eq!(views(s.doc()), [drawn[0] - 1, drawn[1] - 2, drawn[2] - 1], "don's card took his link's line and the leg at him");
    assert_eq!(links::all_links(s.doc()).len(), 2, "the model keeps both links");
}

/// `s`'s model as a file may hold it, with `package` beside the root package instead of in it.
fn with_loose_package(s: &S, package: &str) -> S {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let mut st = store(1 << 40);
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let p = obj(&st, package);
    let (root, held) = st.container(p).unwrap().unwrap();
    st.remove_value(root, held, &Value::Ref(p)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Removing a package hands its links up to its parent, so their line, diamond and legs stay on
/// another package's diagram; one with no parent takes its links and all that draws them.
#[test]
fn a_removed_package_takes_the_lines_of_the_links_it_does_not_hand_up() {
    let mut s = session();
    let f = family(&mut s);
    let held = run(&mut s, "uml.package.add", json!({ "name": "Held" }));
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim], "package": held }));
    let walk = run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex], "package": held }));
    let (d, cards) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex]);
    let bare = views(s.doc());
    connect(&mut s, &d, &link, &cards[0], &cards[1]);
    let node = place(&mut s, &d, &walk, 5);
    slots_of(&s, &walk).iter().zip(&cards).for_each(|(slot, card)| drop(connect(&mut s, &d, slot, &node, card)));
    let drawn = views(s.doc());
    assert_eq!(drawn, [bare[0] + 1, bare[1] + 4, bare[2]]);
    let mut loose = with_loose_package(&s, &held);
    one_step(&mut loose, "element.remove", json!({ "ids": [held] }));
    assert_eq!(views(loose.doc()), bare);
    one_step(&mut s, "element.remove", json!({ "ids": [held] }));
    assert_eq!(views(s.doc()), drawn);
}

/// `diagram.connect-all` draws the links between the objects shown and the legs of an n-ary link
/// whose diamond is shown; an object and its slots draw no line.
#[test]
fn connect_all_draws_the_links_between_the_objects_shown() {
    let mut s = session();
    let f = family(&mut s);
    let age = run(&mut s, "uml.attribute.add", json!({ "class": f.person, "name": "age", "type": "Integer" }));
    run(&mut s, "uml.slot.set", json!({ "object": f.don, "feature": age, "values": ["42"] }));
    let link = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.jim] }));
    let hidden = run(&mut s, "uml.link.add", json!({ "association": f.parenthood, "ends": [f.don, f.sue] }));
    let walk = run(&mut s, "uml.link.add", json!({ "association": f.walk, "ends": [f.don, f.jim, f.rex] }));
    let (d, _) = diagram(&mut s, &f, &[&f.don, &f.jim, &f.rex]);
    assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value["added"], json!(1), "the diamond is not shown yet");
    assert_eq!(edges(&s, &link), [(d.clone(), [f.don.clone(), f.jim.clone()])]);
    assert!(edges(&s, &hidden).is_empty());
    place(&mut s, &d, &walk, 4);
    assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value["added"], json!(3));
    let legs: Vec<_> = slots_of(&s, &walk).iter().flat_map(|slot| edges(&s, slot)).collect();
    assert_eq!(legs, [&f.don, &f.jim, &f.rex].map(|o| (d.clone(), [walk.clone(), o.clone()])));
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": d, "element": link, "x": 0, "y": 0 }));
    assert!(matches!(refused.reason, Some(Reason::OutsideDiagram { .. })), "a binary link is no card: {:?}", refused.reason);
}
