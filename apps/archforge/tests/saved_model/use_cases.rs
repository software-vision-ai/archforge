use archforge_mof::{ClassId, Obj, PropId};
use archforge_uml as u;

use super::*;

const BEFORE_USE_CASES: &str = "ec10a90c07449e4e";

pub(super) fn full(schema: &ModelSchema) -> (Session, Named) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Library", ids(0)).unwrap();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let mut made = BTreeMap::from([("Services", services.clone())]);
    for name in ["Kiosk", "App"] {
        made.insert(name, run(&mut s, "uml.class.add", json!({ "package": services, "name": name })));
    }
    for (owner, name) in [("Services", "Lend a book"), ("Lend a book", "Scan the book"), ("Services", "Check the card"), ("Kiosk", "Renew a loan")] {
        made.insert(name, run(&mut s, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
    }
    for subject in ["Kiosk", "App"] {
        run(&mut s, "uml.use-case.subject.add", json!({ "use_case": made["Lend a book"], "subject": made[subject] }));
    }
    s.execute("element.describe", &json!({ "element": made["Lend a book"], "text": "A member takes a book home." })).unwrap();
    let lending = run(&mut s, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Lend a book"], "name": "Lending" }));
    made.insert("Lending", lending);
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 30)).unwrap();
    rows::restore(&mut st, &rows_of(s.doc(), schema), schema.tables(), &schema.junctions()).unwrap();
    let [lend, check, renew] = ["Lend a book", "Check the card", "Renew a loan"].map(|name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
    let mut put = |owner: Obj, list: PropId, class: ClassId, name: &str, to: Option<(PropId, Obj)>| {
        let o = st.create(class).unwrap();
        if !name.is_empty() {
            st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
        }
        if let Some((end, to)) = to {
            st.set(o, end, Value::Ref(to)).unwrap();
        }
        st.push(owner, list, Value::Ref(o)).unwrap();
        o
    };
    let points = [(lend, "Card expired"), (lend, "Too many books"), (renew, "Too late")]
        .map(|(goal, name)| put(goal, u::use_case::EXTENSION_POINT, u::EXTENSION_POINT, name, None));
    put(lend, u::use_case::INCLUDE, u::INCLUDE, "", Some((u::include::ADDITION, check)));
    put(renew, u::use_case::INCLUDE, u::INCLUDE, "", Some((u::include::ADDITION, lend)));
    let extends = [(lend, renew, points[2]), (renew, lend, points[1])]
        .map(|(from, to, at)| (put(from, u::use_case::EXTEND, u::EXTEND, "", Some((u::extend::EXTENDED_CASE, to))), at));
    put(renew, u::classifier::GENERALIZATION, u::GENERALIZATION, "", Some((u::generalization::GENERAL, lend)));
    for (extend, at) in extends {
        st.push(extend, u::extend::EXTENSION_LOCATION, Value::Ref(at)).unwrap();
    }
    for (name, o) in [("expired", points[0]), ("too many", points[1]), ("extend", extends[1].0)] {
        made.insert(name, st.uuid(o).unwrap().to_string());
    }
    (archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(1 << 31)).unwrap(), made)
}

fn listed(s: &mut Session) -> Json {
    s.execute("uml.use-case.list", &json!({})).unwrap().value
}

#[test]
fn a_use_case_with_all_it_holds_is_saved_moved_and_opened_again() {
    let env = Env::new("use-cases");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let (mut s, made) = full(&schema);
    let lend = &made["Lend a book"];
    let before = listed(&mut s);
    let held = |g: &Json| ["subjects", "extension_points", "includes", "extends"].map(|key| g[key].as_array().unwrap().len());
    assert_eq!(before["use_cases"].as_array().unwrap().len(), 4);
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Use cases").expect("it opens");
    assert_eq!(listed(&mut back), before);
    for (owner, named) in [("Kiosk", vec!["Library", "Services", "Kiosk"]), ("Check the card", vec!["Library", "Services", "Check the card"])] {
        run(&mut back, "uml.use-case.move", json!({ "use_case": lend, "owner": made[owner] }));
        let moved = listed(&mut back);
        back = save_and_reopen(&env, &schema, &path, back.doc(), owner).expect("it opens moved");
        assert_eq!(listed(&mut back), moved);
        let goal = moved["use_cases"].as_array().unwrap().iter().find(|g| g["id"] == json!(lend)).unwrap().clone();
        assert_eq!(goal["path"], json!(named));
        assert_eq!(held(&goal), [2, 2, 1, 1]);
    }
    let diagrams = back.execute("diagram.list", &json!({ "element": lend })).unwrap().value;
    assert_eq!(diagrams.as_array().unwrap().len(), 1, "{diagrams}");
    back.execute("element.remove", &json!({ "ids": [lend] })).unwrap();
    let left = listed(&mut back);
    let mut back = save_and_reopen(&env, &schema, &path, back.doc(), "Without the one extended").expect("it opens without it");
    assert_eq!(listed(&mut back), left);
    let goals: Vec<_> = left["use_cases"].as_array().unwrap().iter().map(|g| (g["name"].as_str().unwrap(), held(g))).collect();
    assert_eq!(goals, [("Check the card", [0; 4]), ("Renew a loan", [0, 1, 0, 0])], "what named it went along");
}

#[test]
fn a_project_from_before_use_cases_takes_one() {
    let env = Env::new("before-use-cases");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let library = run(&mut s, "uml.package.add", json!({ "name": "Library" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": library, "name": "Kiosk" }));
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Before").expect("it opens");
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    let mut c = working(&project);
    c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'", (BEFORE_USE_CASES,)).unwrap();
    let tables: Vec<String> = c.query("SHOW TABLES LIKE '%use\\_case%'").unwrap();
    assert!(tables.is_empty(), "no table of use cases is there before the first one: {tables:?}");
    drop(c);
    project.close().unwrap();
    let lend = run(&mut back, "uml.use-case.add", json!({ "owner": kiosk, "name": "Lend a book" }));
    run(&mut back, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": kiosk }));
    let now = listed(&mut back);
    let mut again = save_and_reopen(&env, &schema, &path, back.doc(), "Now").expect("it opens with its first use case");
    assert_eq!(listed(&mut again), now);
}
