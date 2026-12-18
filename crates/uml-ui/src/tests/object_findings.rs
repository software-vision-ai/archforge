//! What a snapshot has provably wrong against its class model, as the window says it (AR-939): on the
//! object or the link, in plain words, and nothing where the model cannot tell.

use archforge_mof::{Uuid, Value};
use archforge_shell_api::testing::TestContext;
use archforge_uml::findings::{FindingStatus, shared};
use archforge_uml::instance_specification;
use archforge_uml::object_findings::{SLOT_TYPE, SLOT_UPPER};
use archforge_uml::values::{Value as Given, make};
use serde_json::{Value as Json, json};

use super::slots::{filed, slot, zoo};
use super::{links_model, run, set_language, uml_problems};

/// What the window says of the element `id`, in English and in German, and the number of elements it
/// says something of.
fn said(tc: &TestContext, id: Uuid) -> ([Vec<String>; 2], usize) {
    let element = tc.session.as_ref().unwrap().doc().by_uuid(id).unwrap();
    let said = ["en", "de"].map(|language| {
        set_language(language);
        uml_problems(tc).remove(&element).unwrap_or_default()
    });
    set_language("en");
    (said, uml_problems(tc).len())
}

/// Every rule of an object's slots, after edits to its class and, for two slots of one attribute and
/// one no classifier has, a file: each on the object, and nothing else is marked.
#[test]
fn an_object_whose_slots_no_longer_fit_is_marked_with_what_is_wrong() {
    let (mut tc, made) = zoo();
    let attribute = |tc: &mut TestContext, name: &str, to: Json| {
        let mut p = json!({ "attribute": made[name].to_string() });
        p.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
        run(tc, "uml.attribute.set", p).unwrap();
    };
    attribute(&mut tc, "tags", json!({ "unique": false }));
    for (feature, values) in [("age", json!(["3"])), ("tags", json!(["a", "b", "a"])), ("status", json!(["Active"]))] {
        let p = json!({ "object": made["rex"].to_string(), "feature": made[feature].to_string(), "values": values });
        run(&mut tc, "uml.slot.set", p).unwrap();
    }
    attribute(&mut tc, "age", json!({ "type": "Boolean" }));
    attribute(&mut tc, "tags", json!({ "unique": true, "multiplicity": "0..2" }));
    attribute(&mut tc, "status", json!({ "type": made["Old"].to_string() }));
    filed(&mut tc, 0xb0, |st| {
        let [rex, name] = ["rex", "name"].map(|key| st.by_uuid(made[key]).unwrap());
        for _ in 0..2 {
            let given = make(st, &Given::String("Rex".into()), None).unwrap();
            slot(st, rex, name, given);
        }
    });
    let (on_rex, marked) = said(&tc, made["rex"]);
    let zoo = "Commerce platform › Zoo";
    let en = [
        format!("{zoo} › rex has more than one slot for {zoo} › Dog › name"),
        format!("{zoo} › rex has a slot for {zoo} › Old › chip, which no classifier gives it"),
        format!("{zoo} › rex sets {zoo} › Dog › age to 3, which is no Boolean"),
        format!("{zoo} › rex sets more values of {zoo} › Dog › tags than its multiplicity 0..2 allows"),
        format!("{zoo} › rex sets {zoo} › Dog › tags to \"a\" more than once, though its values are unique"),
        format!("{zoo} › rex sets {zoo} › Dog › status to {zoo} › Status › Active, which is no {zoo} › Old"),
    ];
    let de = [
        format!("{zoo} › rex hat mehr als einen Slot für {zoo} › Dog › name"),
        format!("{zoo} › rex hat einen Slot für {zoo} › Old › chip, aber kein Klassifikator gibt dem Objekt dieses Merkmal"),
        format!("{zoo} › rex setzt {zoo} › Dog › age auf 3, aber das ist kein Wert vom Typ Boolean"),
        format!("{zoo} › rex setzt mehr Werte für {zoo} › Dog › tags, als die Multiplizität 0..2 erlaubt"),
        format!("{zoo} › rex setzt {zoo} › Dog › tags mehr als einmal auf \"a\", obwohl die Werte eindeutig sind"),
        format!("{zoo} › rex setzt {zoo} › Dog › status auf {zoo} › Status › Active, aber das ist kein Wert vom Typ {zoo} › Old"),
    ];
    assert_eq!(on_rex, [en.to_vec(), de.to_vec()]);
    assert_eq!(marked, 1, "nothing on the class, its attributes or tess");
}

/// A link to an object that is none of its end's type is marked on the link, so on its line; more
/// links at an object than the end across allows, don's two where he has one son, on the object.
#[test]
fn a_link_is_marked_for_its_objects_type_and_an_object_for_its_links() {
    let (mut tc, made) = links_model();
    filed(&mut tc, 0xb0, |st| {
        let [p01, person, dog] = ["p01", "Person", "rex"].map(|key| st.by_uuid(made[key]).unwrap());
        let dog = st.list(dog, instance_specification::CLASSIFIER).unwrap()[0].as_ref().unwrap();
        st.remove_value(p01, instance_specification::CLASSIFIER, &Value::Ref(person)).unwrap();
        st.push(p01, instance_specification::CLASSIFIER, Value::Ref(dog)).unwrap();
    });
    let son = "Commerce platform › Snapshots › parenthood › son";
    let (crowd, snapshots) = ("Commerce platform › Crowd", "Commerce platform › Snapshots");
    let (on_link, _) = said(&tc, made["p00-p01"]);
    assert_eq!(
        on_link,
        [
            [format!("{crowd} › p01 is no instance of {snapshots} › Person: {crowd} › p00 —father/son— p01 has it at {son}")],
            [format!("{crowd} › p01 ist keine Instanz von {snapshots} › Person: {crowd} › p00 —father/son— p01 hat es am Ende {son}")],
        ]
    );
    let (on_don, marked) = said(&tc, made["don"]);
    assert_eq!(
        on_don,
        [
            [format!("More links join {snapshots} › don to {son} than its multiplicity 1 allows")],
            [format!("Mehr Links verbinden {snapshots} › don mit {son}, als die Multiplizität 1 erlaubt")],
        ]
    );
    assert_eq!(marked, 2, "don and the link");
}

/// rex's two expressions, whose types and number of values nothing tells, are unresolved findings agents
/// read, and the window says nothing of them.
#[test]
fn a_value_the_model_cannot_check_is_not_marked() {
    let (mut tc, made) = zoo();
    run(&mut tc, "uml.slot.clear", json!({ "object": made["rex"].to_string(), "feature": made["chip"].to_string() })).unwrap();
    let s = tc.session.as_ref().unwrap();
    let found = shared(s.doc(), s.token());
    assert!(found.iter().all(|f| f.status == FindingStatus::Unresolved));
    assert_eq!([SLOT_TYPE, SLOT_UPPER].map(|rule| found.iter().filter(|f| f.rule == rule).count()), [2, 2]);
    assert_eq!(found.len(), 4);
    assert_eq!(said(&tc, made["rex"]), (Default::default(), 0));
}

/// An object's own value of none of its classifiers, which a file may hold, is marked on the object with
/// its value and its classifiers (AR-926): tess's 7, which is no Dog, and nemo's, which is none of Dog
/// and Old.
#[test]
fn an_objects_value_of_none_of_its_classifiers_is_marked_on_it() {
    let (mut tc, made) = zoo();
    let classifiers = [made["Dog"].to_string(), made["Old"].to_string()];
    let nemo = run(&mut tc, "uml.object.add", json!({ "package": made["Zoo"].to_string(), "name": "nemo", "classifiers": classifiers })).unwrap();
    let nemo = Uuid::parse(nemo["id"].as_str().unwrap()).unwrap();
    filed(&mut tc, 0xb0, |st| {
        for o in [made["tess"], nemo] {
            let seven = make(st, &Given::Integer(7), None).unwrap();
            st.set(st.by_uuid(o).unwrap(), instance_specification::SPECIFICATION, Value::Ref(seven)).unwrap();
        }
    });
    let zoo = "Commerce platform › Zoo";
    let (on_tess, marked) = said(&tc, made["tess"]);
    assert_eq!(
        on_tess,
        [
            [format!("{zoo} › tess has the value 7, which is no {zoo} › Dog")],
            [format!("{zoo} › tess hat den Wert 7, aber das ist kein Wert vom Typ {zoo} › Dog")],
        ]
    );
    let (on_nemo, _) = said(&tc, nemo);
    assert_eq!(on_nemo[0], [format!("{zoo} › nemo has the value 7, which is none of {zoo} › Dog, {zoo} › Old")]);
    assert_eq!(marked, 3, "tess, nemo and rex, whose chip no classifier gives");
}
