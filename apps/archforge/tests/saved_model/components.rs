use archforge_uml as u;

use super::*;

const LINES: &str = "Stands at the door.\n\nf\u{fc}r \u{4f1a}\u{5458}.";

fn library(schema: &ModelSchema) -> (Session, Named) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Library", ids(0)).unwrap();
    let mut made = Named::new();
    for name in ["Services", "Shop"] {
        made.insert(name, run(&mut s, "uml.package.add", json!({ "name": name })));
    }
    for (name, command, package) in [
        ("Desk", "uml.class.add", "Services"),
        ("Kiosk", "uml.component.add", "Services"),
        ("Scanner", "uml.component.add", "Services"),
        ("Till", "uml.class.add", "Shop"),
        ("Member", "uml.actor.add", "Shop"),
    ] {
        made.insert(name, run(&mut s, command, json!({ "package": made[package], "name": name })));
    }
    for (name, owner) in [("Pay", "Kiosk"), ("Lend", "Services")] {
        made.insert(name, run(&mut s, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
        run(&mut s, "uml.use-case.subject.add", json!({ "use_case": made[name], "subject": made["Kiosk"] }));
    }
    run(&mut s, "element.describe", json!({ "element": made["Kiosk"], "text": LINES }));
    made.insert("Goals", run(&mut s, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Kiosk"], "name": "Goals" })));
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 30)).unwrap();
    rows::restore(&mut st, &rows_of(s.doc(), schema), schema.tables(), &schema.junctions()).unwrap();
    let kiosk = st.by_uuid(Uuid::parse(&made["Kiosk"]).unwrap()).unwrap();
    for name in ["Print", "Scan"] {
        let goal = st.create(u::USE_CASE).unwrap();
        st.set(goal, u::named_element::NAME, Value::str(name)).unwrap();
        st.push(kiosk, u::component::PACKAGED_ELEMENT, Value::Ref(goal)).unwrap();
        made.insert(name, st.uuid(goal).unwrap().to_string());
    }
    let [shop, member] = ["Shop", "Member"].map(|name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
    let line = st.create(u::ASSOCIATION).unwrap();
    st.set(line, u::named_element::NAME, Value::str("stands at")).unwrap();
    st.push(shop, u::package::PACKAGED_ELEMENT, Value::Ref(line)).unwrap();
    for ty in [member, kiosk] {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(ty)).unwrap();
        st.push(line, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(line, u::association::OWNED_END, Value::Ref(end)).unwrap();
    }
    made.insert("stands at", st.uuid(line).unwrap().to_string());
    (archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(1 << 31)).unwrap(), made)
}

fn listed(s: &mut Session) -> Json {
    s.execute("uml.component.list", &json!({})).unwrap().value["components"].clone()
}

fn goals(s: &mut Session, owner: &str) -> Vec<String> {
    let all = s.execute("uml.use-case.list", &json!({ "owner": owner })).unwrap().value;
    all["use_cases"].as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect()
}

fn joined(s: &mut Session, component: &str) -> Json {
    s.execute("uml.relationship.list", &json!({ "class": component })).unwrap().value["relationships"].clone()
}

#[test]
fn a_component_with_all_it_holds_is_saved_moved_and_opened_again() {
    let env = Env::new("components");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (mut s, made) = library(&schema);
    let kiosk = &made["Kiosk"];
    let before = listed(&mut s);
    let named = |goals: &Json| goals.as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((before[0]["description"].as_str(), before.as_array().unwrap().len()), (Some(LINES), 2));
    assert_eq!([&before[0]["owned_use_cases"], &before[0]["offered_use_cases"]].map(named), [vec!["Pay", "Print", "Scan"], vec!["Lend", "Pay"]]);
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Components").expect("it opens");
    assert_eq!(listed(&mut back), before);
    let line = joined(&mut back, kiosk);
    let ends = [&line[0]["id"], &line[0]["from"], &line[0]["to"]];
    assert_eq!(ends, [&made["stands at"], &made["Member"], kiosk].map(|id| json!(id)).each_ref(), "the association that a file has with it");
    run(&mut back, "uml.component.rename", json!({ "component": kiosk, "name": "Terminal" }));
    run(&mut back, "uml.component.move", json!({ "component": kiosk, "package": made["Shop"] }));
    run(&mut back, "uml.use-case.move", json!({ "use_case": made["Scan"], "owner": made["Scanner"] }));
    let moved = listed(&mut back);
    let terminal = moved.as_array().unwrap().iter().find(|c| c["id"] == json!(kiosk)).unwrap();
    assert_eq!((&terminal["name"], &terminal["path"], &terminal["description"]), (&json!("Terminal"), &json!(["Library", "Shop"]), &json!(LINES)));
    let mut back = save_and_reopen(&env, &schema, &path, back.doc(), "Moved").expect("it opens moved");
    assert_eq!((listed(&mut back), goals(&mut back, kiosk)), (moved, vec!["Pay".to_string(), "Print".to_string()]));
    assert_eq!(joined(&mut back, kiosk), line);
    let of = back.execute("diagram.list", &json!({ "element": kiosk })).unwrap().value;
    assert_eq!(of.as_array().unwrap().iter().map(|d| d["id"].clone()).collect::<Vec<_>>(), [json!(made["Goals"])], "{of}");
    back.execute("element.remove", &json!({ "ids": [kiosk] })).unwrap();
    let left = (listed(&mut back), back.execute("uml.use-case.list", &json!({})).unwrap().value);
    let mut back = save_and_reopen(&env, &schema, &path, back.doc(), "Without it").expect("it opens without it");
    assert_eq!((listed(&mut back), back.execute("uml.use-case.list", &json!({})).unwrap().value), left);
    assert_eq!(joined(&mut back, &made["Member"]), json!([]), "it went with the component");
    assert_eq!((goals(&mut back, &made["Services"]), goals(&mut back, &made["Scanner"])), (vec!["Lend".to_string()], vec!["Scan".to_string()]));
}

#[test]
fn what_two_branches_change_of_components_is_all_there_or_refused() {
    let all = library(&schema());
    let e = Do(&all.1);
    let add = |command: &'static str, package: &str, name: &str| vec![(command, json!({ "package": e.id(package), "name": name }))];
    let (component, interface, actor) = ("uml.component.add", "uml.interface.add", "uml.actor.add");
    let renamed = |name: &str, to: &str| vec![("uml.component.rename", json!({ "component": e.id(name), "name": to }))];
    let moved = |name: &str, to: &str| vec![("uml.component.move", json!({ "component": e.id(name), "package": e.id(to) }))];
    let goal = |name: &str| vec![("uml.use-case.add", json!({ "owner": e.id("Kiosk"), "name": name }))];
    let out = |name: &str| vec![("uml.use-case.move", json!({ "use_case": e.id(name), "owner": e.id("Services") }))];
    let offer = |name: &str, system: &str| vec![("uml.use-case.subject.add", json!({ "use_case": e.id(name), "subject": e.id(system) }))];
    let described = vec![("element.describe", json!({ "element": e.id("Kiosk"), "text": "Lends at night." }))];
    let gone = vec![("element.remove", json!({ "ids": [e.id("Kiosk")] }))];
    let takes_part = || vec![("uml.association.add", json!({ "from": e.id("Member"), "to": e.id("Pay") }))];
    let line_named = vec![("uml.relationship.rename", json!({ "relationship": e.id("stands at"), "name": "uses" }))];
    let in_services = |names| reads(e.id("Services"), u::package::PACKAGED_ELEMENT, names);
    let owned = reads(e.id("Kiosk"), u::classifier::OWNED_USE_CASE, "Pay Renew Reserve");
    let kept = reads(e.id("Kiosk"), u::component::PACKAGED_ELEMENT, "Print");
    let pairs: Vec<Pair> = vec![
        (
            "a component more in one package",
            vec![],
            [add(component, "Services", "App"), add(component, "Services", "Gate")],
            in_services("Desk Kiosk Scanner Lend App Gate"),
        ),
        ("one name in one package", vec![], [add(component, "Services", "App"), add(component, "Services", "app")], Want::Refused("model_claim")),
        ("a component / an interface", vec![], [add(component, "Shop", "App"), add(interface, "Shop", "APP")], Want::Refused("model_claim")),
        (
            "a component / an actor",
            vec![],
            [add(component, "Services", "App"), add(actor, "Services", "App")],
            in_services("Desk Kiosk Scanner Lend App App"),
        ),
        ("renamed / one of that name", vec![], [renamed("Kiosk", "App"), add(component, "Services", "App")], Want::Refused("model_claim")),
        ("two of one name", vec![], [renamed("Kiosk", "App"), renamed("Scanner", "APP")], Want::Refused("model_claim")),
        ("renamed two ways", vec![], [renamed("Kiosk", "App"), renamed("Kiosk", "Gate")], Want::Refused("uml_component")),
        ("moved / renamed", vec![], [moved("Kiosk", "Shop"), renamed("Kiosk", "App")], Want::Refused("model_part")),
        ("moved / a class of its name there", vec![], [moved("Kiosk", "Shop"), add(interface, "Shop", "KIOSK")], Want::Refused("model_claim")),
        ("moved / described", vec![], [moved("Kiosk", "Shop"), described.clone()], in_services("Desk Scanner Lend")),
        (
            "moved / a use case more",
            vec![],
            [moved("Kiosk", "Shop"), goal("Renew")],
            reads(e.id("Kiosk"), u::classifier::OWNED_USE_CASE, "Pay Renew"),
        ),
        ("moved / offers one more", vec![], [moved("Scanner", "Shop"), offer("Lend", "Scanner")], in_services("Desk Kiosk Lend")),
        ("a use case more in each", vec![], [goal("Renew"), goal("Reserve")], owned),
        ("one use case twice", vec![], [goal("Renew"), goal("RENEW")], Want::Refused("model_claim")),
        ("one of its own contents out / described", vec![], [out("Scan"), described], kept),
        ("one of its own contents out / another out", vec![], [out("Scan"), out("Print")], Want::Refused("model_order")),
        ("moved / an actor takes part in its use case", vec![], [moved("Kiosk", "Shop"), takes_part()], Want::Count(vec![(u::ASSOCIATION, 2)])),
        ("deleted / an actor takes part in its use case", vec![], [gone.clone(), takes_part()], Want::Refused("uml_property")),
        ("deleted / its association renamed", vec![], [gone.clone(), line_named], Want::Refused("uml_association")),
        ("deleted / a use case more", vec![], [gone, goal("Renew")], Want::Refused("model_part")),
    ];
    hold("merge-components", &all, &pairs);
}
