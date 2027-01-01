use archforge_uml::{self as u, INCLUDE, use_case};

use super::*;

fn library(schema: &ModelSchema) -> (Session, Named) {
    let (mut s, mut made) = crate::use_cases::full(schema);
    for (owner, name) in [("Services", "Reserve a book"), ("Services", "Find a copy"), ("App", "Scan the shelf")] {
        made.insert(name, run(&mut s, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
    }
    for (name, including, included) in [("reserving", "Reserve a book", "Check the card"), ("finding", "Find a copy", "Scan the shelf")] {
        made.insert(name, run(&mut s, "uml.include.add", json!({ "including": made[including], "included": made[included] })));
    }
    (s, made)
}

#[test]
fn what_two_branches_change_of_includes_is_all_there_or_refused() {
    let all = library(&schema());
    let e = Do(&all.1);
    let include = |including: &str, included: &str| vec![("uml.include.add", json!({ "including": e.id(including), "included": e.id(included) }))];
    let to = |line: &str, end: &str, onto: &str| {
        vec![("uml.relationship.reconnect", json!({ "relationship": e.id(line), "end": end, "class": e.id(onto) }))]
    };
    let gone = |name: &str| vec![("element.remove", json!({ "ids": [e.id(name)] }))];
    let owned = |goal: &str, owner: &str| vec![("uml.use-case.move", json!({ "use_case": e.id(goal), "owner": e.id(owner) }))];
    let renamed = vec![("uml.use-case.rename", json!({ "use_case": e.id("Find a copy"), "name": "Look for a copy" }))];
    let described = vec![("element.describe", json!({ "element": e.id("reserving"), "text": "Before anything else." }))];
    let includes = |n: usize| Want::Count(vec![(INCLUDE, n)]);
    let clash = || Want::Refused("uml_include");
    let pairs: Vec<Pair> = vec![
        ("each half of a circle", vec![], [include("Reserve a book", "Find a copy"), include("Find a copy", "Reserve a book")], includes(6)),
        ("one pair included twice", vec![], [include("Reserve a book", "Find a copy"), include("Reserve a book", "Find a copy")], includes(6)),
        ("included / the included one deleted", vec![], [include("Reserve a book", "Renew a loan"), gone("Renew a loan")], clash()),
        ("included / the including one deleted", vec![], [include("Scan the book", "Find a copy"), gone("Scan the book")], clash()),
        ("included / the included one moved", vec![], [include("Reserve a book", "Find a copy"), owned("Find a copy", "Kiosk")], includes(5)),
        ("included / the included one renamed", vec![], [include("Reserve a book", "Find a copy"), renamed], includes(5)),
        (
            "two moved to two use cases",
            vec![],
            [to("reserving", "source", "Scan the book"), to("finding", "source", "Renew a loan")],
            Want::Clean(vec![], vec![]),
        ),
        (
            "two moved to one use case",
            vec![],
            [to("reserving", "source", "Scan the book"), to("finding", "source", "Scan the book")],
            Want::Refused("model_order"),
        ),
        ("a target moved to two", vec![], [to("reserving", "target", "Find a copy"), to("reserving", "target", "Scan the book")], clash()),
        ("a source moved to two", vec![], [to("reserving", "source", "Find a copy"), to("reserving", "source", "Scan the book")], clash()),
        ("one end moved / the other", vec![], [to("reserving", "source", "Find a copy"), to("reserving", "target", "Scan the book")], includes(4)),
        ("moved / deleted", vec![], [to("reserving", "source", "Scan the book"), gone("reserving")], clash()),
        ("moved / described", vec![], [to("reserving", "source", "Scan the book"), described], includes(4)),
    ];
    hold("merge-includes", &all, &pairs);
}

#[test]
fn includes_their_descriptions_and_a_circle_that_a_file_holds_are_saved_and_opened_again() {
    let env = Env::new("includes");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (mut s, made) = library(&schema);
    s.execute("element.describe", &json!({ "element": made["reserving"], "text": "Before anything else." })).unwrap();
    let listed = |s: &mut Session| {
        ["Reserve a book", "Check the card", "Scan the shelf"]
            .map(|of| s.execute("uml.relationship.list", &json!({ "class": made[of] })).unwrap().value)
    };
    let before = listed(&mut s);
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Includes").expect("it opens");
    assert_eq!(listed(&mut back), before);
    for (end, onto) in [("source", "Scan the book"), ("target", "Scan the shelf")] {
        run(&mut back, "uml.relationship.reconnect", json!({ "relationship": made["reserving"], "end": end, "class": made[onto] }));
    }
    let moved = listed(&mut back);
    let mut again = save_and_reopen(&env, &schema, &path, back.doc(), "Moved").expect("it opens moved");
    assert_eq!(listed(&mut again), moved);

    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &rows_of(again.doc(), &schema), schema.tables(), &schema.junctions()).unwrap();
    let [shelf, find] = ["Scan the shelf", "Find a copy"].map(|name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
    let back_to = st.create(INCLUDE).unwrap();
    st.set(back_to, u::include::ADDITION, Value::Ref(find)).unwrap();
    st.push(shelf, use_case::INCLUDE, Value::Ref(back_to)).unwrap();
    let mut circle = save_and_reopen(&env, &schema, &path, &st, "A circle").expect("it opens with a circle");
    let held = listed(&mut circle);
    run(&mut circle, "uml.include.add", json!({ "including": made["Reserve a book"], "included": made["Find a copy"] }));
    let refused = circle.execute("uml.include.add", &json!({ "including": made["Find a copy"], "included": made["Reserve a book"] })).unwrap_err();
    assert!(refused.to_string().contains("Reserve a book already includes Find a copy"), "{refused}");
    run(&mut circle, "element.remove", json!({ "ids": [made["finding"]] }));
    let mut repaired = save_and_reopen(&env, &schema, &path, circle.doc(), "Repaired").expect("it opens repaired");
    assert_ne!(listed(&mut repaired)[2], held[2]);
    assert_eq!(repaired.doc().alive().filter(|o| repaired.doc().class_of(*o) == Ok(INCLUDE)).count(), 5);
}
