use archforge_uml as u;

use super::*;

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
    let region = st.create(u::REGION).unwrap();
    st.push(at(&st, &shift), u::state_machine::REGION, Value::Ref(region)).unwrap();
    let subject = Value::Ref(at(&st, &kiosk));
    st.push(at(&st, &lend), u::use_case::SUBJECT, subject).unwrap();
    made.extend([("Services", services), ("Desk", desk)]);
    (archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(1 << 33)).unwrap(), made)
}

fn held(s: &Session) -> BTreeSet<(Uuid, Option<Uuid>, Vec<Uuid>)> {
    let st = s.doc();
    let id = |o| st.uuid(o).unwrap();
    let subjects = |o| if st.class_of(o) == Ok(u::USE_CASE) { st.list(o, u::use_case::SUBJECT).unwrap().to_vec() } else { Vec::new() };
    st.alive()
        .filter(|o| ![archforge_diagram::DIAGRAM, archforge_diagram::STYLE].contains(&st.class_of(*o).unwrap()))
        .map(|o| (id(o), st.container(o).unwrap().map(|(c, _)| id(c)), subjects(o).iter().filter_map(Value::as_ref).map(id).collect()))
        .collect()
}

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
