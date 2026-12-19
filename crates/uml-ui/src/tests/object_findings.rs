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

/// A link's end that names other than one object, p00's son beside a null, and a line of a link that
/// ends at the card of another object than its end names, don's line to jim drawn to rex, as a file or
/// a merge leaves them, are marked on the link (AR-946).
#[test]
fn a_links_end_without_one_object_and_its_line_elsewhere_are_marked_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Family" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let [don, jim, rex] = ["don", "jim", "rex"].map(|o| {
        let p = json!({ "diagram": d, "element": made[o].to_string(), "x": 0, "y": 0 });
        id(run(&mut tc, "diagram.place", p).unwrap())
    });
    let p = json!({ "diagram": d, "element": made["don-jim"].to_string(), "source": don, "target": jim });
    let line = Uuid::parse(&id(run(&mut tc, "diagram.connect", p).unwrap())).unwrap();
    filed(&mut tc, 0xb1, |st| {
        let to_rex = st.by_uuid(Uuid::parse(&rex).unwrap()).unwrap();
        st.set(st.by_uuid(line).unwrap(), archforge_diagram::edge::TARGET, Value::Ref(to_rex)).unwrap();
        let son = archforge_uml::objects::slots(st, st.by_uuid(made["p00-p01"]).unwrap())[1];
        let null = make(st, &Given::Null, None).unwrap();
        st.push(son, archforge_uml::slot::VALUE, Value::Ref(null)).unwrap();
    });
    let son = "Commerce platform › Snapshots › parenthood › son";
    let (crowd, snapshots) = ("Commerce platform › Crowd", "Commerce platform › Snapshots");
    let (on_p00, _) = said(&tc, made["p00-p01"]);
    assert_eq!(
        on_p00,
        [
            [format!("{crowd} › p00 —father/son— ? does not name exactly one object at {son}")],
            [format!("{crowd} › p00 —father/son— ? nennt am Ende {son} nicht genau ein Objekt")],
        ]
    );
    let (on_don_jim, marked) = said(&tc, made["don-jim"]);
    assert_eq!(
        on_don_jim,
        [
            [format!("A line of {snapshots} › don —father/son— jim ends at {snapshots} › rex, though its end {son} names {snapshots} › jim")],
            [format!(
                "Eine Linie von {snapshots} › don —father/son— jim endet bei {snapshots} › rex, obwohl sein Ende {son} {snapshots} › jim nennt"
            )],
        ]
    );
    assert_eq!(marked, 3, "the two links, and don for his two sons");
}

/// A link's line at an object's card where its end is not given yet, don's line to jim after a file
/// took the son's slot away, is marked on the link as ending at jim though that end names no object
/// (AR-946).
#[test]
fn a_links_line_at_an_end_not_given_yet_is_marked_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Family" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let [don, jim] = ["don", "jim"].map(|o| {
        let p = json!({ "diagram": d, "element": made[o].to_string(), "x": 0, "y": 0 });
        id(run(&mut tc, "diagram.place", p).unwrap())
    });
    let p = json!({ "diagram": d, "element": made["don-jim"].to_string(), "source": don, "target": jim });
    run(&mut tc, "diagram.connect", p).unwrap();
    filed(&mut tc, 0xb2, |st| {
        let son = archforge_uml::objects::slots(st, st.by_uuid(made["don-jim"]).unwrap())[1];
        st.destroy(son).unwrap();
    });
    let (son, snapshots) = ("Commerce platform › Snapshots › parenthood › son", "Commerce platform › Snapshots");
    let (on_don_jim, _) = said(&tc, made["don-jim"]);
    assert_eq!(
        on_don_jim,
        [
            [format!("A line of {snapshots} › don —father/son— ? ends at {snapshots} › jim, though its end {son} names no object")],
            [format!("Eine Linie von {snapshots} › don —father/son— ? endet bei {snapshots} › jim, obwohl sein Ende {son} kein Objekt nennt")],
        ]
    );
}

/// A leg of the 3-ary link walk that a file left starting at another walk's diamond, though it ends at
/// don's card, is marked on walk as starting there, not at its own diamond (AR-946).
#[test]
fn a_leg_off_its_own_diamond_is_marked_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let walk = {
        let st = tc.session.as_ref().unwrap().doc();
        let a = archforge_uml::links::association_of(st, st.by_uuid(made["walk"]).unwrap()).unwrap();
        st.uuid(a).unwrap().to_string()
    };
    let ends = ["jim", "don", "rex"].map(|o| made[o].to_string());
    let other = id(run(&mut tc, "uml.link.add", json!({ "association": walk, "ends": ends })).unwrap());
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Walks" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let place = |tc: &mut TestContext, element: String, x: i32| {
        id(run(tc, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 0 })).unwrap())
    };
    let cards = ["don", "jim", "rex"].map(|o| place(&mut tc, made[o].to_string(), 0));
    let [own, theirs] = [made["walk"].to_string(), other].map(|l| place(&mut tc, l, 400));
    let slots: Vec<String> = {
        let st = tc.session.as_ref().unwrap().doc();
        archforge_uml::objects::slots(st, st.by_uuid(made["walk"]).unwrap()).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect()
    };
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| id(run(&mut tc, "diagram.connect", json!({ "diagram": d, "element": slot, "source": own, "target": card })).unwrap()))
        .collect();
    filed(&mut tc, 0xb3, |st| {
        let (leg, theirs) = [&legs[0], &theirs].map(|u| st.by_uuid(Uuid::parse(u).unwrap()).unwrap()).into();
        st.set(leg, archforge_diagram::edge::SOURCE, Value::Ref(theirs)).unwrap();
    });
    let (snapshots, end) = ("Commerce platform › Snapshots", "Commerce platform › Snapshots › walk › person");
    let (on_walk, _) = said(&tc, made["walk"]);
    assert_eq!(
        on_walk,
        [
            [format!(
                "A leg of {snapshots} › walk(don, jim, rex) at its end {end} starts at {snapshots} › walk(jim, don, rex), not at its own diamond"
            )],
            [format!(
                "Ein Schenkel von {snapshots} › walk(don, jim, rex) an seinem Ende {end} beginnt bei {snapshots} › walk(jim, don, rex), nicht an seiner eigenen Raute"
            )],
        ]
    );
}

/// The 3-ary link walk's legs at a note, which shows nothing, are each marked on walk by the side they
/// are at: the one a file left starting at the note, though it ends at don's card, as off its own
/// diamond, and the one a file left ending at the note, though it starts at walk's diamond, as ending
/// there; the note is said by its text (AR-946).
#[test]
fn a_legs_side_at_a_note_is_told_apart_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Walks" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let place = |tc: &mut TestContext, element: String, x: i32| {
        id(run(tc, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 0 })).unwrap())
    };
    let cards = ["don", "jim", "rex"].map(|o| place(&mut tc, made[o].to_string(), 0));
    let own = place(&mut tc, made["walk"].to_string(), 400);
    let note = id(run(&mut tc, "diagram.note", json!({ "diagram": d, "text": "Ask about walks", "x": 800, "y": 0 })).unwrap());
    let slots: Vec<String> = {
        let st = tc.session.as_ref().unwrap().doc();
        archforge_uml::objects::slots(st, st.by_uuid(made["walk"]).unwrap()).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect()
    };
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| id(run(&mut tc, "diagram.connect", json!({ "diagram": d, "element": slot, "source": own, "target": card })).unwrap()))
        .collect();
    filed(&mut tc, 0xb4, |st| {
        let [first, second, note] = [&legs[0], &legs[1], &note].map(|u| st.by_uuid(Uuid::parse(u).unwrap()).unwrap());
        st.set(first, archforge_diagram::edge::SOURCE, Value::Ref(note)).unwrap();
        st.set(second, archforge_diagram::edge::TARGET, Value::Ref(note)).unwrap();
    });
    let (snapshots, note) = ("Commerce platform › Snapshots", "Walks › Ask about walks");
    let (link, [first, second]) = (format!("{snapshots} › walk(don, jim, rex)"), ["person", "person2"].map(|e| format!("{snapshots} › walk › {e}")));
    let (on_walk, _) = said(&tc, made["walk"]);
    assert_eq!(
        on_walk,
        [
            [
                format!("A leg of {link} at its end {first} starts at {note}, not at its own diamond"),
                format!("A line of {link} ends at {note}, though its end {second} names {snapshots} › jim"),
            ],
            [
                format!("Ein Schenkel von {link} an seinem Ende {first} beginnt bei {note}, nicht an seiner eigenen Raute"),
                format!("Eine Linie von {link} endet bei {note}, obwohl sein Ende {second} {snapshots} › jim nennt"),
            ],
        ]
    );
}

/// A leg of the 3-ary link walk that a file left with both of its sides on jim's card, which is neither
/// walk's diamond nor don's card, the object its end names, is marked on walk twice, once for each
/// side, each in its own words: off its own diamond at its start, and ending at jim's card though its
/// end names don (AR-946).
#[test]
fn a_legs_two_sides_on_one_wrong_card_are_each_marked_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Walks" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let place = |tc: &mut TestContext, element: String, x: i32| {
        id(run(tc, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 0 })).unwrap())
    };
    let cards = ["don", "jim", "rex"].map(|o| place(&mut tc, made[o].to_string(), 0));
    let own = place(&mut tc, made["walk"].to_string(), 400);
    let slots: Vec<String> = {
        let st = tc.session.as_ref().unwrap().doc();
        archforge_uml::objects::slots(st, st.by_uuid(made["walk"]).unwrap()).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect()
    };
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| id(run(&mut tc, "diagram.connect", json!({ "diagram": d, "element": slot, "source": own, "target": card })).unwrap()))
        .collect();
    filed(&mut tc, 0xb5, |st| {
        let [leg, jim] = [&legs[0], &cards[1]].map(|u| st.by_uuid(Uuid::parse(u).unwrap()).unwrap());
        st.set(leg, archforge_diagram::edge::SOURCE, Value::Ref(jim)).unwrap();
        st.set(leg, archforge_diagram::edge::TARGET, Value::Ref(jim)).unwrap();
    });
    let snapshots = "Commerce platform › Snapshots";
    let (link, end) = (format!("{snapshots} › walk(don, jim, rex)"), format!("{snapshots} › walk › person"));
    let (jim, don) = (format!("{snapshots} › jim"), format!("{snapshots} › don"));
    let (on_walk, _) = said(&tc, made["walk"]);
    assert_eq!(
        on_walk,
        [
            [
                format!("A line of {link} ends at {jim}, though its end {end} names {don}"),
                format!("A leg of {link} at its end {end} starts at {jim}, not at its own diamond"),
            ],
            [
                format!("Eine Linie von {link} endet bei {jim}, obwohl sein Ende {end} {don} nennt"),
                format!("Ein Schenkel von {link} an seinem Ende {end} beginnt bei {jim}, nicht an seiner eigenen Raute"),
            ],
        ]
    );
}

/// A leg of the 3-ary link walk that a file left starting at a card of another diagram, and the line
/// of the link don-jim left ending at that leg, a line, so that neither can be drawn, are each marked
/// on their link as having no card at that end, a leg's start as not at its own diamond (AR-946).
#[test]
fn a_line_without_a_card_at_an_end_is_marked_on_the_link() {
    let (mut tc, made) = links_model();
    let id = |v: Json| v["id"].as_str().unwrap().to_string();
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Walks" });
    let d = id(run(&mut tc, "diagram.add", p).unwrap());
    let place = |tc: &mut TestContext, element: String, x: i32| {
        id(run(tc, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 0 })).unwrap())
    };
    let cards = ["don", "jim", "rex"].map(|o| place(&mut tc, made[o].to_string(), 0));
    let own = place(&mut tc, made["walk"].to_string(), 400);
    let slots: Vec<String> = {
        let st = tc.session.as_ref().unwrap().doc();
        archforge_uml::objects::slots(st, st.by_uuid(made["walk"]).unwrap()).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect()
    };
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| id(run(&mut tc, "diagram.connect", json!({ "diagram": d, "element": slot, "source": own, "target": card })).unwrap()))
        .collect();
    let p = json!({ "diagram": d, "element": made["don-jim"].to_string(), "source": cards[0], "target": cards[1] });
    let line = id(run(&mut tc, "diagram.connect", p).unwrap());
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Snapshots"].to_string(), "name": "Elsewhere" });
    let other = id(run(&mut tc, "diagram.add", p).unwrap());
    let away = id(run(&mut tc, "diagram.place", json!({ "diagram": other, "element": made["walk"].to_string(), "x": 0, "y": 0 })).unwrap());
    filed(&mut tc, 0xb6, |st| {
        let [leg, line, away] = [&legs[0], &line, &away].map(|u| st.by_uuid(Uuid::parse(u).unwrap()).unwrap());
        st.set(leg, archforge_diagram::edge::SOURCE, Value::Ref(away)).unwrap();
        st.set(line, archforge_diagram::edge::TARGET, Value::Ref(leg)).unwrap();
    });
    let snapshots = "Commerce platform › Snapshots";
    let (walk, person) = (format!("{snapshots} › walk(don, jim, rex)"), format!("{snapshots} › walk › person"));
    let (don_jim, son) = (format!("{snapshots} › don —father/son— jim"), format!("{snapshots} › parenthood › son"));
    let (on_walk, _) = said(&tc, made["walk"]);
    assert_eq!(
        on_walk,
        [
            [format!("A leg of {walk} at its end {person} starts at no card, not at its own diamond")],
            [format!("Ein Schenkel von {walk} an seinem Ende {person} beginnt an keiner Karte, nicht an seiner eigenen Raute")],
        ]
    );
    let (on_don_jim, _) = said(&tc, made["don-jim"]);
    assert_eq!(
        on_don_jim,
        [
            [format!("A line of {don_jim} ends at no card for its end {son}")],
            [format!("Eine Linie von {don_jim} endet für ihr Ende {son} an keiner Karte")],
        ]
    );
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
