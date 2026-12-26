//! What a use case diagram may be of (AR-992), in a project's Dolt database: a diagram of each kind of
//! element saved and opened again. Archforge cannot create a component, a use case, an activity, an
//! interaction or a state machine yet, so the project that holds them is prepared here, as another tool
//! may make it. The live check opens the same project ([`writes_the_prepared_project`]).

use archforge_uml as u;

use super::*;

/// A project with an element of every kind a use case diagram may be of, and their ids by name. The
/// package Services holds the class Desk, with the class Drawer nested in it, an interaction and a state
/// machine of its own, the class Loan, the association class Booking between the two, the interface
/// Catalogue, an activity, the UML model Branches, and the component Kiosk, with a use case in it whose
/// subject it is. A second Desk is in the package Shop.
fn every_kind(schema: &ModelSchema) -> (Session, BTreeMap<&'static str, String>) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Library", ids(0)).unwrap();
    let mut made = BTreeMap::new();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Desk" }));
    let desk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Desk" }));
    let loan = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Loan" }));
    made.insert("Drawer", run(&mut s, "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Drawer" })));
    made.insert("Catalogue", run(&mut s, "uml.interface.add", json!({ "package": services, "name": "Catalogue" })));
    made.insert("Booking", run(&mut s, "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan })));
    // Another tool's work: no command of Archforge writes a component's list, so its lists have no rule.
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 32)).unwrap().with_rules(Default::default());
    rows::restore(&mut st, &rows_of(s.doc(), schema), schema.tables(), &schema.junctions()).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let mut put = |owner: &str, prop, class, name: &'static str| {
        let o = st.create(class).unwrap();
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
        st.push(at(&st, owner), prop, Value::Ref(o)).unwrap();
        let id = st.uuid(o).unwrap().to_string();
        made.insert(name, id.clone());
        id
    };
    let kiosk = put(&services, u::package::PACKAGED_ELEMENT, u::COMPONENT, "Kiosk");
    let lend = put(&kiosk, u::component::PACKAGED_ELEMENT, u::USE_CASE, "Lend a book");
    put(&services, u::package::PACKAGED_ELEMENT, u::ACTIVITY, "Sort returns");
    put(&services, u::package::PACKAGED_ELEMENT, u::MODEL, "Branches");
    put(&desk, u::behaviored_classifier::OWNED_BEHAVIOR, u::INTERACTION, "Greeting");
    let shift = put(&desk, u::behaviored_classifier::OWNED_BEHAVIOR, u::STATE_MACHINE, "Shift");
    // UML asks a state machine for a region.
    let region = st.create(u::REGION).unwrap();
    st.push(at(&st, &shift), u::state_machine::REGION, Value::Ref(region)).unwrap();
    let subject = Value::Ref(at(&st, &kiosk));
    st.push(at(&st, &lend), u::use_case::SUBJECT, subject).unwrap();
    made.extend([("Services", services), ("Desk", desk)]);
    (archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(1 << 33)).unwrap(), made)
}

/// Every element but what draws diagrams, with its owner and, for a use case, its subjects.
fn held(s: &Session) -> BTreeSet<(Uuid, Option<Uuid>, Vec<Uuid>)> {
    let st = s.doc();
    let id = |o| st.uuid(o).unwrap();
    let subjects = |o| if st.class_of(o) == Ok(u::USE_CASE) { st.list(o, u::use_case::SUBJECT).unwrap().to_vec() } else { Vec::new() };
    st.alive()
        .filter(|o| ![archforge_diagram::DIAGRAM, archforge_diagram::STYLE].contains(&st.class_of(*o).unwrap()))
        .map(|o| (id(o), st.container(o).unwrap().map(|(c, _)| id(c)), subjects(o).iter().filter_map(Value::as_ref).map(id).collect()))
        .collect()
}

/// A use case diagram of each kind of element that can have one, wherever the model holds it, saved
/// through a real dolt and opened again, is of the same element. No element's owner and no use case's
/// subject changes by it.
#[test]
fn a_use_case_diagram_of_each_kind_of_element_is_saved_and_opened_again() {
    let env = Env::new("use-case-contexts");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (mut s, made) = every_kind(&schema);
    let kinds: BTreeSet<_> = made.values().map(|id| s.doc().class_of(s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()).unwrap()).collect();
    assert_eq!(kinds, u::contexts::KINDS.iter().map(|(kind, _)| *kind).collect(), "one of each kind");
    let before = held(&s);
    assert_eq!(before.iter().filter(|(.., subjects)| *subjects == [Uuid::parse(&made["Kiosk"]).unwrap()]).count(), 1);
    let mut drawn = Vec::new();
    for of in made.values() {
        drawn.push((run(&mut s, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": of, "name": "Goals" })), of));
    }
    assert_eq!(held(&s), before, "no owner and no subject changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Contexts").expect("it opens");
    for (d, of) in drawn {
        let read = back.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
        assert_eq!((read["kind"].as_str(), read["element"].as_str()), (Some(u::USE_CASE_DIAGRAM), Some(of.as_str())), "{read}");
    }
    assert_eq!(held(&back), before, "nor by saving");
}

/// Writes the project with an element of every kind into the folder `ARCHFORGE_PREPARED` names, for the
/// live check, which cannot create all of them in the app; without that folder there is nothing to write.
#[test]
#[ignore = "writes a project to the folder ARCHFORGE_PREPARED names"]
fn writes_the_prepared_project() {
    let Some(folder) = std::env::var_os("ARCHFORGE_PREPARED").map(PathBuf::from) else {
        println!("ARCHFORGE_PREPARED names no folder, so no project is written");
        return;
    };
    let env = Env::new("prepared");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &folder, "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (s, _) = every_kind(&schema);
    save_and_reopen(&env, &schema, &path, s.doc(), "A project with every kind of element").expect("it opens");
    println!("{}", path.display());
}
