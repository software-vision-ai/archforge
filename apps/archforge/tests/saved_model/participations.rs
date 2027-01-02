use archforge_uml::{self as u, use_case};

use super::*;

const REFERRED_TO: &str = "uml_property";
const ENDS: &str = "model_order";

fn library(schema: &ModelSchema) -> (Session, Named) {
    let (mut s, mut made) = crate::use_cases::full(schema);
    for name in ["Member", "Librarian"] {
        made.insert(name, run(&mut s, "uml.actor.add", json!({ "package": made["Services"], "name": name })));
    }
    let takes_part = json!({ "from": made["Member"], "to": made["Lend a book"], "name": "borrows" });
    made.insert("borrows", run(&mut s, "uml.association.add", takes_part));
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &rows_of(s.doc(), schema), schema.tables(), &schema.junctions()).unwrap();
    let of = |name: &str| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap();
    let (services, ends) = (of("Services"), [of("Check the card"), of("Renew a loan")]);
    let line = st.create(u::ASSOCIATION).unwrap();
    st.set(line, u::named_element::NAME, Value::str("comes before")).unwrap();
    st.push(services, u::package::PACKAGED_ELEMENT, Value::Ref(line)).unwrap();
    for goal in ends {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(goal)).unwrap();
        st.push(line, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(line, u::association::OWNED_END, Value::Ref(end)).unwrap();
    }
    made.insert("comes before", st.uuid(line).unwrap().to_string());
    (archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(1 << 41)).unwrap(), made)
}

#[test]
fn what_two_branches_change_of_participations_is_all_there_or_refused() {
    let all = library(&schema());
    let e = Do(&all.1);
    let join = |actor: &str, goal: &str| vec![("uml.association.add", json!({ "from": e.id(actor), "to": e.id(goal) }))];
    let to = |line: &str, end: &str, onto: &str| {
        vec![("uml.relationship.reconnect", json!({ "relationship": e.id(line), "end": end, "class": e.id(onto) }))]
    };
    let gone = |name: &str| vec![("element.remove", json!({ "ids": [e.id(name)] }))];
    let named = |command: &'static str, key: &str, name: &str, now: &str| vec![(command, json!({ key: e.id(name), "name": now }))];
    let offer = |goal: &str| vec![("uml.use-case.subject.add", json!({ "use_case": e.id(goal), "subject": e.id("Kiosk") }))];
    let inside = vec![("uml.use-case.move", json!({ "use_case": e.id("Renew a loan"), "owner": e.id("Member") }))];
    let renamed = reads(e.id("Services"), u::package::PACKAGED_ELEMENT, "Kiosk App Lend a book Check the card Member Librarian lends comes before");
    let shared = [("Check the card", "Kiosk"), ("Lend a book", "Kiosk App")].map(|(goal, all)| (e.id(goal), use_case::SUBJECT, all));
    let associations = |n: usize| Want::Count(vec![(u::ASSOCIATION, n)]);
    let pairs: Vec<Pair> = vec![
        ("one pair associated twice", vec![], [join("Librarian", "Renew a loan"), join("Librarian", "Renew a loan")], associations(4)),
        ("associated / the use case deleted", vec![], [join("Librarian", "Renew a loan"), gone("Renew a loan")], Want::Refused(REFERRED_TO)),
        ("associated / the actor deleted", vec![], [join("Librarian", "Renew a loan"), gone("Librarian")], Want::Refused(REFERRED_TO)),
        ("associated / the use case moved", vec![], [join("Librarian", "Renew a loan"), inside], associations(3)),
        (
            "associated / the actor renamed",
            vec![],
            [join("Librarian", "Renew a loan"), named("uml.actor.rename", "actor", "Librarian", "Clerk")],
            associations(3),
        ),
        (
            "one end moved / the other end moved",
            vec![],
            [to("borrows", "source", "Librarian"), to("borrows", "target", "Renew a loan")],
            Want::Refused(ENDS),
        ),
        (
            "one end moved to two places",
            vec![],
            [to("borrows", "target", "Check the card"), to("borrows", "target", "Renew a loan")],
            Want::Refused(REFERRED_TO),
        ),
        ("an end moved / deleted", vec![], [to("borrows", "source", "Librarian"), gone("borrows")], Want::Refused(REFERRED_TO)),
        ("an end moved / its actor deleted", vec![], [to("borrows", "source", "Librarian"), gone("Member")], Want::Refused(REFERRED_TO)),
        (
            "an end moved / renamed",
            vec![],
            [to("borrows", "source", "Librarian"), named("uml.relationship.rename", "relationship", "borrows", "lends")],
            renamed,
        ),
        (
            "two use cases associated / one more subject",
            vec![],
            [to("comes before", "target", "Lend a book"), offer("Check the card")],
            Want::Clean(shared.to_vec(), vec![]),
        ),
        ("one more subject each", vec![], [offer("Check the card"), offer("Renew a loan")], associations(2)),
    ];
    hold("merge-participations", &all, &pairs);
}

#[test]
fn participations_and_the_associations_that_a_file_has_beyond_them_are_saved_and_opened_again() {
    let env = Env::new("participations");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (mut s, made) = library(&schema);
    let end = json!({ "association": made["borrows"], "end": 1, "role": "loan", "multiplicity": "0..3" });
    s.execute("uml.association.set-end", &end).unwrap();
    s.execute("element.describe", &json!({ "element": made["borrows"], "text": "Once a day at most." })).unwrap();
    let listed = |s: &mut Session| {
        ["Member", "Lend a book", "Renew a loan"].map(|of| s.execute("uml.relationship.list", &json!({ "class": made[of] })).unwrap().value)
    };
    let before = listed(&mut s);
    let kinds = |found: &Json| {
        let all: BTreeSet<_> = found["relationships"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap().to_string()).collect();
        all.into_iter().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(
        before.each_ref().map(kinds),
        ["association", "association extend generalization include", "association extend generalization include"]
    );
    let joins = |kind: &str, ends: [&str; 2]| {
        let all = before[1]["relationships"].as_array().unwrap();
        all.iter().filter(|r| r["kind"] == json!(kind)).map(|r| ends.map(|end| r[end].to_string())).collect::<BTreeSet<_>>()
    };
    let between = |one: &str, other: &str| [one, other].map(|name| json!(made[name]).to_string());
    let includes = [between("Lend a book", "Check the card"), between("Renew a loan", "Lend a book")];
    assert_eq!(joins("include", ["including", "included"]), includes.into());
    assert_eq!(joins("extend", ["from", "to"]), [between("Lend a book", "Renew a loan"), between("Renew a loan", "Lend a book")].into());
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Participations").expect("it opens");
    assert_eq!(listed(&mut back), before);
    for (line, end, onto) in [("borrows", "source", "Librarian"), ("comes before", "target", "Lend a book")] {
        _ = crate::made(&mut back, &("uml.relationship.reconnect", json!({ "relationship": made[line], "end": end, "class": made[onto] })));
    }
    let moved = listed(&mut back);
    let mut again = save_and_reopen(&env, &schema, &path, back.doc(), "Moved").expect("it opens moved");
    assert_eq!(listed(&mut again), moved);
    let refused = again.execute("uml.use-case.subject.add", &json!({ "use_case": made["Check the card"], "subject": made["App"] })).unwrap_err();
    assert!(refused.to_string().contains("Lend a book"), "{refused}");
}
