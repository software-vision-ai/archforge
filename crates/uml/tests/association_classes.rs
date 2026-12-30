#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::{ALONE, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn store(start: u64) -> Store {
    let mut n: u64 = start;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

fn snapshot(s: &S) -> String {
    format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap())
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn round_trip(s: &mut S, cmd: &str, p: Json) -> String {
    let before = snapshot(s);
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    let after = snapshot(s);
    s.undo().unwrap();
    assert_eq!(snapshot(s), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(snapshot(s), after, "redo of {cmd}");
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn refused(s: &mut S, cmd: &str, p: Json, words: &[&str]) {
    let before = snapshot(s);
    let e = s.execute(cmd, &p).expect_err(&format!("{cmd} {p} is refused")).to_string();
    for w in words {
        assert!(e.contains(w), "{cmd} {p}: {e} lacks {w:?}");
    }
    assert_eq!(snapshot(s), before, "{cmd} {p} changed nothing");
}

fn obj(s: &S, id: &str) -> Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn gone(s: &S, id: &str) -> bool {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).is_none_or(|o| !s.doc().is_alive(o))
}

fn shop(s: &mut S) -> (String, String, Vec<String>, Vec<String>) {
    let pkg = run(s, "uml.package.add", json!({ "name": "Shop" }));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Shop" }));
    let mut ids = Vec::new();
    let mut nodes = Vec::new();
    for (i, name) in ["Customer", "Product", "Store"].into_iter().enumerate() {
        let c = run(s, "uml.class.add", json!({ "package": pkg, "name": name }));
        nodes.push(run(s, "diagram.place", json!({ "diagram": d, "element": c, "x": 400 * i, "y": 300 })));
        ids.push(c);
    }
    for (cmd, name) in
        [("uml.interface.add", "Rated"), ("uml.enumeration.add", "Stars"), ("uml.data-type.add", "Money"), ("uml.primitive-type.add", "Sku")]
    {
        ids.push(run(s, cmd, json!({ "package": pkg, "name": name })));
    }
    (pkg, d, ids, nodes)
}

fn ends(s: &mut S, ac: &str) -> Vec<Json> {
    s.execute("uml.class.get", &json!({ "class": ac })).unwrap().value["ends"].as_array().unwrap().clone()
}

#[test]
fn an_association_class_is_one_element_made_in_one_step_owning_two_plain_ends() {
    use archforge_diagram::figure::EndMark as M;
    let mut s = session();
    let (pkg, d, c, _) = shop(&mut s);
    let before = s.doc().alive().count();
    let ac = round_trip(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    let st = s.doc();
    let a = obj(&s, &ac);
    assert_eq!(st.class_of(a).unwrap(), archforge_uml::ASSOCIATION_CLASS);
    assert_eq!(st.alive().count(), before + 3);
    assert_eq!(archforge_uml::commands::package_of(st, a), Some(obj(&s, &pkg)));
    assert_eq!(archforge_uml::figures::ends(st, a), Some((obj(&s, &c[0]), obj(&s, &c[1]))));
    for end in archforge_uml::figures::member_ends(st, a).unwrap() {
        assert_eq!(st.container(end).unwrap(), Some((a, archforge_uml::association::OWNED_END)), "the association class owns its end");
        assert!(!archforge_uml::figures::navigable(st, a, end), "navigable to neither class");
    }
    let line = archforge_uml::figures::line(st, a).unwrap();
    assert_eq!([line.ends[0].mark, line.ends[1].mark], [M::None, M::None]);
    assert!(line.ends.iter().all(|e| e.text.is_none() && e.role.is_none()), "no roles, no multiplicities");
    let card = archforge_uml::figures::card(st, a, obj(&s, &d)).unwrap();
    assert_eq!((&*card.title.text(), card.compartments.len()), ("Review", 2));
    assert!(matches!(card.eyebrow, archforge_diagram::figure::Text::Said("Association class", _)));
    for class in &c[..2] {
        assert!(archforge_uml::members::attributes(s.doc(), obj(&s, class)).is_empty());
        let listed = s.execute("uml.relationship.list", &json!({ "class": class })).unwrap().value["relationships"].clone();
        assert_eq!(listed[0]["kind"], "association_class");
        assert_eq!(listed[0]["id"], ac.as_str());
    }
    let read = s.execute("uml.class.get", &json!({ "class": ac })).unwrap().value;
    assert_eq!(read["kind"], "association_class");
    assert_eq!(read["ends"].as_array().map(Vec::len), Some(2));
    run(&mut s, "uml.association-class.add", json!({ "from": c[1], "to": c[2] }));
}

#[test]
fn only_classes_are_at_its_ends_and_a_refusal_names_the_id_and_the_accepted_kinds() {
    let mut s = session();
    let (_, _, c, _) = shop(&mut s);
    for (other, what) in [(&c[3], "an interface"), (&c[4], "an enumeration"), (&c[5], "a data type"), (&c[6], "a primitive type")] {
        for (from, to, key) in [(&c[0], other, "to"), (other, &c[0], "from")] {
            refused(
                &mut s,
                "uml.association-class.add",
                json!({ "from": from, "to": to }),
                &[key, other.as_str(), what, "an association class joins only classes (a class or an association class)"],
            );
        }
    }
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    run(&mut s, "uml.association-class.add", json!({ "from": ac, "to": c[2], "name": "Moderation" }));
}

#[test]
fn its_name_is_kept_apart_from_its_package_s_classifiers_and_it_renames_and_moves() {
    let mut s = session();
    let (pkg, _, c, _) = shop(&mut s);
    refused(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "product" }), &["name", "a class named Product"]);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    refused(&mut s, "uml.class.add", json!({ "package": pkg, "name": "REVIEW" }), &["an association class named Review"]);
    refused(&mut s, "uml.interface.rename", json!({ "interface": c[3], "name": "review" }), &["an association class named Review"]);
    refused(&mut s, "uml.association-class.rename", json!({ "association_class": ac, "name": "Store" }), &["a class named Store"]);
    round_trip(&mut s, "uml.association-class.rename", json!({ "association_class": ac, "name": "Rating" }));
    assert_eq!(archforge_core::name_of(s.doc(), obj(&s, &ac)), "Rating");
    round_trip(&mut s, "uml.association-class.rename", json!({ "association_class": ac, "name": "" }));
    run(&mut s, "uml.association-class.rename", json!({ "association_class": ac, "name": "Rating" }));
    let other = run(&mut s, "uml.package.add", json!({ "name": "Reviews" }));
    round_trip(&mut s, "uml.association-class.move", json!({ "association_class": ac, "package": other }));
    assert_eq!(archforge_uml::commands::package_of(s.doc(), obj(&s, &ac)), Some(obj(&s, &other)));
    assert_eq!(archforge_uml::figures::ends(s.doc(), obj(&s, &ac)), Some((obj(&s, &c[0]), obj(&s, &c[1]))));
}

#[test]
fn its_ends_take_the_association_commands_and_its_members_the_class_commands() {
    let mut s = session();
    let (_, _, c, _) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    round_trip(
        &mut s,
        "uml.association.set-end",
        json!({ "association": ac, "end": 0, "role": "reviewer", "multiplicity": "*", "navigable": false }),
    );
    round_trip(
        &mut s,
        "uml.association.set-end",
        json!({ "association": ac, "end": 1, "role": "item", "multiplicity": "1", "aggregation": "shared" }),
    );
    let e = ends(&mut s, &ac);
    assert_eq!((e[0]["role"].as_str(), e[0]["multiplicity"].as_str(), e[0]["navigable"].as_bool()), (Some("reviewer"), Some("*"), Some(false)));
    assert_eq!((e[1]["role"].as_str(), e[1]["aggregation"].as_str()), (Some("item"), Some("shared")));
    refused(&mut s, "uml.association.set-end", json!({ "association": ac, "end": 0, "navigable": true }), &["navigable"]);
    let stars = round_trip(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "stars", "type": "Integer" }));
    let text = round_trip(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "text", "type": "String" }));
    let publish = round_trip(&mut s, "uml.operation.add", json!({ "class": ac, "name": "publish" }));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": stars, "name": "rating", "type": "Integer", "multiplicity": "0..1" }));
    round_trip(&mut s, "uml.attribute.move", json!({ "attribute": text, "at": 0 }));
    let read = s.execute("uml.class.get", &json!({ "class": ac })).unwrap().value;
    let names: Vec<&str> = read["attributes"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
    assert_eq!(names, ["text", "rating"], "its attributes, never its ends");
    assert_eq!(read["operations"][0]["id"], publish.as_str());
    refused(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "Text" }), &["the association class has an attribute named text already"]);
    let card = archforge_uml::figures::card(s.doc(), obj(&s, &ac), obj(&s, &ac)).unwrap();
    assert_eq!(card.compartments.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1]);
    let end = e[0]["id"].as_str().unwrap().to_string();
    refused(&mut s, "element.remove", json!({ "ids": [end] }), &["ids"]);
}

#[test]
fn it_reconnects_onto_classes_only_and_keeps_the_generalization_and_realization_rules() {
    let mut s = session();
    let (_, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": ac, "end": "target", "class": c[2] }));
    assert_eq!(archforge_uml::figures::ends(s.doc(), obj(&s, &ac)), Some((obj(&s, &c[0]), obj(&s, &c[2]))));
    assert_eq!(s.doc().get(obj(&s, &edge), archforge_diagram::edge::TARGET).unwrap(), Value::Ref(obj(&s, &nodes[2])));
    for (other, what) in [(&c[3], "an interface"), (&c[4], "an enumeration"), (&c[5], "a data type"), (&c[6], "a primitive type")] {
        refused(
            &mut s,
            "uml.relationship.reconnect",
            json!({ "relationship": ac, "end": "source", "class": other }),
            &["class", other.as_str(), what],
        );
    }
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": ac, "end": "source", "class": ac }), &["the association class itself"]);
    refused(&mut s, "uml.generalization.add", json!({ "specific": c[0], "general": ac }), &["general", "nothing specializes"]);
    let other = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Rating" }));
    refused(&mut s, "uml.generalization.add", json!({ "specific": other, "general": ac }), &["general", "nothing specializes"]);
    round_trip(&mut s, "uml.generalization.add", json!({ "specific": ac, "general": c[2] }));
    round_trip(&mut s, "uml.realization.add", json!({ "class": ac, "interface": c[3] }));
}

#[test]
fn removal_takes_its_ends_members_and_views_and_a_class_it_joins_takes_it_along() {
    let mut s = session();
    let (_, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    let stars = run(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "stars" }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": ac, "x": 200, "y": 0 }));
    let depends = run(&mut s, "uml.dependency.add", json!({ "client": c[2], "supplier": ac }));
    let counts = |s: &S| {
        let d = obj(s, &d);
        (s.doc().list(d, archforge_diagram::diagram::NODE).unwrap().len(), s.doc().list(d, archforge_diagram::diagram::EDGE).unwrap().len())
    };
    assert_eq!(counts(&s), (4, 1));
    let end = ends(&mut s, &ac)[0]["id"].as_str().unwrap().to_string();
    round_trip(&mut s, "element.remove", json!({ "ids": [ac] }));
    assert!(gone(&s, &ac) && gone(&s, &stars) && gone(&s, &end) && gone(&s, &depends));
    assert_eq!(counts(&s), (3, 0), "its card and its line went");
    s.undo().unwrap();
    round_trip(&mut s, "element.remove", json!({ "ids": [c[1]] }));
    assert!(gone(&s, &ac) && gone(&s, &stars) && gone(&s, &depends) && !gone(&s, &c[0]));
    assert_eq!(counts(&s), (2, 0));
}

#[test]
fn unplacing_its_card_takes_its_line_from_the_diagram_too() {
    let mut s = session();
    let (_, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": ac, "x": 200, "y": 0 }));
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap().len();
    round_trip(&mut s, "diagram.unplace", json!({ "nodes": [card] }));
    assert_eq!(edges(&s), 0, "its line went with its card");
    assert!(!gone(&s, &ac), "the model keeps it");
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    assert_eq!(edges(&s), 1);
}

#[test]
fn unplacing_a_card_takes_the_line_of_an_association_class_card_nested_in_it() {
    let mut s = session();
    let (pkg, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": pkg }));
    let holder = run(&mut s, "diagram.place", json!({ "diagram": d, "element": inner, "x": 200, "y": -400, "width": 600, "height": 400 }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": ac, "x": 240, "y": -340, "parent": holder }));
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap().len();
    assert_eq!(edges(&s), 1);
    round_trip(&mut s, "diagram.unplace", json!({ "nodes": [holder] }));
    assert_eq!(edges(&s), 0, "the nested card's line went with it");
    assert!(!gone(&s, &ac), "the model keeps it");
}

#[test]
fn association_classes_come_back_from_their_rows_identical() {
    let mut s = session();
    let (_, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    run(&mut s, "uml.association.set-end", json!({ "association": ac, "end": 1, "role": "item", "multiplicity": "1..*" }));
    run(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "stars", "type": "Integer" }));
    run(&mut s, "uml.operation.add", json!({ "class": ac, "name": "publish" }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": ac, "x": 200, "y": 0 }));
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    let at = |id: &str| back.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let a = at(&ac);
    assert_eq!(back.class_of(a).unwrap(), archforge_uml::ASSOCIATION_CLASS);
    assert_eq!(archforge_uml::figures::ends(&back, a), Some((at(&c[0]), at(&c[1]))));
    assert_eq!(archforge_uml::members::attributes(&back, a).len(), 1);
    assert_eq!(archforge_uml::members::operations(&back, a).len(), 1);
    let end = archforge_uml::figures::member_ends(&back, a).unwrap()[1];
    assert_eq!((archforge_core::name_of(&back, end), archforge_uml::figures::multiplicity(&back, end)), ("item".to_string(), "1..*".to_string()));
    let (_, edges, nodes) = archforge_diagram::views_of(&back, a);
    assert_eq!((edges.len(), nodes.len()), (1, 1), "its line and its card");
}

#[test]
fn the_sweep_over_association_classes_breaks_nothing() {
    let mut s = session();
    let (pkg, d, c, nodes) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    let stars = run(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "stars" }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": ac, "source": nodes[0], "target": nodes[1] }));
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": ac, "x": 200, "y": 0 }));
    let names: Vec<String> = s.registry().infos(&s.facts()).into_iter().map(|i| i.id.to_string()).collect();
    for cmd in ["uml.association-class.add", "uml.association-class.rename", "uml.association-class.move"] {
        assert!(names.iter().any(|n| n == cmd), "{cmd}");
    }
    let ids = [
        pkg.as_str(),
        d.as_str(),
        c[0].as_str(),
        c[1].as_str(),
        c[3].as_str(),
        c[4].as_str(),
        ac.as_str(),
        stars.as_str(),
        card.as_str(),
        "not-an-id",
    ];
    let calls = sweep_with(&mut s, &ids, |st| format!("{:?}", archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap())).unwrap();
    assert!(calls > 100, "{calls}");
}

#[test]
fn its_attributes_and_its_ends_roles_share_its_names() {
    let mut s = session();
    let (_, _, c, _) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    run(&mut s, "uml.association.set-end", json!({ "association": ac, "end": 0, "role": "reviewer" }));
    let end = ends(&mut s, &ac)[0]["id"].as_str().unwrap().to_string();
    refused(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "Reviewer" }), &["name", ac.as_str(), end.as_str(), "the role reviewer"]);
    let stars = run(&mut s, "uml.attribute.add", json!({ "class": ac, "name": "stars" }));
    refused(&mut s, "uml.attribute.set", json!({ "attribute": stars, "name": "reviewer" }), &["name", end.as_str()]);
    refused(
        &mut s,
        "uml.association.set-end",
        json!({ "association": ac, "end": 1, "role": "STARS" }),
        &["role", ac.as_str(), stars.as_str(), "named stars", "the role STARS takes another"],
    );
    run(&mut s, "uml.attribute.add", json!({ "class": c[0], "name": "reviewer" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "reviewer" }));
}

#[test]
fn renaming_it_as_a_relationship_points_to_its_own_command() {
    let mut s = session();
    let (_, _, c, _) = shop(&mut s);
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Review" }));
    refused(
        &mut s,
        "uml.relationship.rename",
        json!({ "relationship": ac, "name": "Rating" }),
        &["relationship", ac.as_str(), "uml.association-class.rename"],
    );
}
