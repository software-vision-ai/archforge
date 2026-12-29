//! ER's and UML's own models in a project's Dolt database, saved, closed and opened again: the
//! fingerprint of their tables, a project of ER alone taking UML, and each notation's own elements
//! (nested classifiers, profiles, stereotype applications, names shared across kinds, schemas,
//! domain checks, parameters and handed-up classes named alike, note links, templates and their
//! bindings, default diagrams, use case diagrams, a package move) come back as made. The project
//! store's own behaviour is tested on the fake notation in
//! archforge-project's tests; these check what only the real notations hold, so they live in the
//! app, the one crate that holds both (ADR 0005). Needs dolt 2.9 or later, as the project tests do.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use archforge_dolt::{Dolt, Home, ServerOptions};
use archforge_mof::rows;
use archforge_mof::schema::Table;
use archforge_mof::{DataKind, Store, TypeRef, Uuid, Value};
use archforge_notations::Session;
use archforge_project::{EARLIER_MODELS, ModelSchema, Project, SafeBranch, timestamp};
use mysql::prelude::Queryable;
use serde_json::{Value as Json, json};

#[path = "saved_model/beside.rs"]
mod beside;
#[path = "saved_model/contexts.rs"]
mod contexts;
#[path = "saved_model/crossed.rs"]
mod crossed;
#[path = "saved_model/judging.rs"]
mod judging;
#[path = "saved_model/merging.rs"]
mod merging;
#[path = "saved_model/outside.rs"]
mod outside;
#[path = "saved_model/random.rs"]
mod random;
#[path = "saved_model/way_back.rs"]
mod way_back;

/// A folder of its own in the temporary directory, removed when dropped, so on every path. It is
/// made with `create_dir`, which fails for a name already there: no two runs ever share one.
struct Folder(PathBuf);

impl Folder {
    /// Makes a folder whose name starts with `prefix`, under the first number still free.
    fn new(prefix: &str) -> Folder {
        for n in 0..100_000 {
            let path = std::env::temp_dir().join(format!("{prefix}-{n}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Folder(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("{} cannot be made: {e}", path.display()),
            }
        }
        panic!("no free folder name starts with {prefix}");
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;

    /// The folder's path.
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    /// Removes the folder and what it holds.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Env {
    base: Folder,
    run_root: Folder,
    dolt: Dolt,
}

impl Env {
    /// Folders of its own for the test called `name`, and the dolt the tests run against.
    fn new(name: &str) -> Env {
        let base = Folder::new(&format!("af-pm-{name}"));
        let run_root = Folder::new(&format!("afm-{name}"));
        let home = Home::prepare(&base.join("home")).unwrap();
        let dolt = Dolt::find(&home).unwrap_or_else(|e| panic!("these tests need dolt 2.9 or later on the PATH or in ARCHFORGE_DOLT: {e}"));
        Env { base, run_root, dolt }
    }

    /// Server options that keep everything in this test's folders.
    fn opts(&self) -> ServerOptions {
        ServerOptions {
            run_root: Some(self.run_root.0.clone()),
            ready_budget: Duration::from_secs(20),
            ..ServerOptions::new(self.base.join("records"))
        }
    }
}

impl Drop for Env {
    /// Stops what still runs from the run root; the folders go once the fields are dropped.
    fn drop(&mut self) {
        // With the slash, so that the first of ten folders does not stand for the tenth as well.
        let _ = Command::new("/usr/bin/pkill").args(["-KILL", "-f"]).arg(self.run_root.0.join("")).stderr(Stdio::null()).status();
    }
}

/// The number a random test is given in the environment, as its first seed or its rounds.
fn given(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

/// Ids in creation order after `start`, each a version 7 id of one fixed time.
fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// The model tables of the app's notations, ER's and UML's with the core's and the diagrams'.
fn schema() -> ModelSchema {
    let universe = archforge_notations::NOTATIONS.store(ids(0)).unwrap().universe().clone();
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    ModelSchema::new(&universe, tables, junctions, &archforge_notations::NOTATIONS.claims(), &archforge_notations::NOTATIONS.list_rules()).unwrap()
}

/// Runs the command `cmd` with `p` on `s`, failing the test on a refusal, and gives the id it
/// answers, empty when it answers none.
fn run(s: &mut Session, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value.get("id").and_then(Json::as_str).unwrap_or_default().to_string()
}

/// The ER test model: a schema of two tables, a relationship with its foreign key, an enum, a
/// diagram of the schema showing the first table, and a skill on the schema.
fn model() -> Session {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", ids(0)).unwrap();
    let shop = run(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let customer = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "Kunde · 顧客" }));
    run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "id", "type": "BIGINT", "primary_key": true }));
    let order = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "Order" }));
    run(
        &mut s,
        "er.relationship.add",
        json!({ "from": customer, "to": order, "from_end": "exactly-one", "to_end": "zero-or-more", "create_foreign_key": true }),
    );
    run(&mut s, "er.enum.add", json!({ "schema": shop, "name": "state", "literals": ["open", "paid"] }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Shop" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": customer, "x": 10.5, "y": 20, "width": 240, "height": 120 }));
    run(
        &mut s,
        "skill.add",
        json!({ "subject": shop, "name": "Naming", "applies_to": "table", "triggers": ["naming", "export"], "body": "Singular." }),
    );
    s
}

/// The rows `st` writes to the tables of `schema`.
fn rows_of(st: &Store, schema: &ModelSchema) -> rows::Rows {
    rows::snapshot(st, schema.tables(), &schema.junctions()).unwrap()
}

/// Goes to `branch` to write over what it holds now, whatever that is.
fn goes_to(project: &Project, branch: SafeBranch) {
    project.set_current_branch(branch);
    project.go_by_what_is_there().unwrap();
}

/// A connection to the project's working set.
fn working(project: &Project) -> mysql::Conn {
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    c
}

/// The hash of the project's last commit.
fn head_of(project: &Project) -> String {
    working(project).query_first("SELECT HASHOF('HEAD')").unwrap().unwrap()
}

/// What reading a version must leave alone: the working set's hash, the head, how many commits
/// and how many branches there are.
fn untouched(project: &Project) -> (String, String, i64, i64) {
    let mut c = working(project);
    let unsaved: String = c.query_first("SELECT DOLT_HASHOF_DB('WORKING')").unwrap().unwrap();
    let commits: i64 = c.query_first("SELECT COUNT(*) FROM dolt_log").unwrap().unwrap();
    let branches: i64 = c.query_first("SELECT COUNT(*) FROM dolt_branches").unwrap().unwrap();
    (unsaved, head_of(project), commits, branches)
}

/// What a refused merge must leave alone on `branch`: every table as it is worked on and as it is
/// staged, those that hold the model together among them, the head and its history, and no merge, no
/// conflict and no broken reference left behind.
fn state_of(project: &Project, branch: &str) -> Vec<String> {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{branch}`")).unwrap();
    let one = "SELECT CONCAT_WS(' ', DOLT_HASHOF_DB('WORKING'), DOLT_HASHOF_DB('STAGED'), HASHOF('HEAD'), \
         (SELECT COUNT(*) FROM dolt_log), (SELECT is_merging FROM dolt_merge_status), \
         (SELECT COUNT(*) FROM dolt_conflicts), (SELECT COUNT(*) FROM dolt_constraint_violations))";
    let mut state: Vec<String> = c.query(one).unwrap();
    state.extend(c.query::<String, _>("SELECT CONCAT_WS(' ', table_name, staged, status) FROM dolt_status").unwrap());
    state
}

/// The fingerprint of the app's model tables, ER's and UML's with the core's and the diagrams',
/// is the one this build saves under, and no earlier one.
#[test]
fn a_change_of_the_model_tables_keeps_the_fingerprint_it_had() {
    // When the tables change, this fingerprint goes to EARLIER_MODELS and this line takes the new
    // one: projects of this build must stay upgradable by the next.
    assert_eq!(schema().fingerprint(), CURRENT, "the model's tables changed: add {CURRENT} to EARLIER_MODELS, then update CURRENT");
    assert!(!EARLIER_MODELS.contains(&CURRENT));
    // The tables of the last Archforge whose projects held no table of the elements, and of the one
    // whose elements did not say their places there: none of those is brought up to date.
    for refused in ["3afa5109a47ff478", "d2f460821439eac9"] {
        assert!(!EARLIER_MODELS.contains(&refused));
    }
}

const CURRENT: &str = "ec10a90c07449e4e";

/// The fingerprint of the tables of the Archforge that held ER alone (before UML joined).
const ER_ALONE: &str = "8c7ee9a29f10f219";

/// A project saved by the Archforge of ER alone opens in this one, brought up to date with its ER
/// model as it was; a UML package and class with a trace link to an ER table, saved beside it,
/// come back side by side.
#[test]
fn er_and_uml_live_in_one_project_and_a_project_of_er_alone_takes_uml() {
    assert!(EARLIER_MODELS.contains(&ER_ALONE));
    let env = Env::new("notations");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Shop", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    // As the Archforge of ER alone left it: an ER model, and that Archforge's fingerprint.
    let s = model();
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    project.commit("Saved").unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'", (ER_ALONE,)).unwrap();
    c.query_drop("DROP TABLE model_tables").unwrap();
    let path = project.path().to_path_buf();
    drop(c);
    project.close().unwrap();
    // Opened by this Archforge: brought up to date, and its ER model reads back as it was.
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &project.read_model(&schema).unwrap(), schema.tables(), &schema.junctions()).unwrap();
    assert_eq!(rows_of(&st, &schema), rows_of(s.doc(), &schema));
    // A UML package with a class beside the ER schema, in a folder of the same Model, with a
    // trace link from the class to an ER table.
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let table = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::ENTITY)).unwrap();
    let folder = st.create(archforge_core::FOLDER).unwrap();
    archforge_core::FolderObj::set_name(&mut st, folder, Some("Domain")).unwrap();
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(folder)).unwrap();
    let pkg = st.create(archforge_uml::PACKAGE).unwrap();
    archforge_uml::PackageObj::set_name(&mut st, pkg, Some("sales")).unwrap();
    archforge_core::FolderObj::push_member(&mut st, folder, Value::Ref(pkg)).unwrap();
    let class = st.create(archforge_uml::CLASS).unwrap();
    archforge_uml::ClassObj::set_name(&mut st, class, Some("Customer")).unwrap();
    st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
    archforge_core::link(&mut st, model, archforge_core::LinkKind::Realization, table, class, None).unwrap();
    assert!(st.validate_all().is_empty(), "{:?}", st.validate_all());
    let both = rows_of(&st, &schema);
    project.write_model(&schema, &both).unwrap();
    project.commit("UML joins").unwrap();
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    let read = project.read_model(&schema).unwrap();
    assert_eq!(read, both, "ER and UML come back side by side");
    let session = archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 41)).unwrap();
    assert!(session.doc().alive().any(|o| session.doc().class_of(o).ok() == Some(archforge_uml::CLASS)));
    project.close().unwrap();
}

/// Classifiers nested in a class (AR-132), and one moved from a package into it, are saved in the
/// project's existing tables and come back nested, in their order, with the type they give, after
/// the project is closed and opened again: no table or column is added for them.
#[test]
fn nested_classifiers_are_saved_and_opened_again_nested() {
    let env = Env::new("nested");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Shop", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let priority = run(&mut s, "uml.nested.add", json!({ "owner": order, "kind": "enumeration", "name": "Priority" }));
    run(&mut s, "uml.literal.add", json!({ "enumeration": priority, "name": "Express" }));
    let line = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Line" }));
    run(&mut s, "uml.classifier.set-owner", json!({ "classifier": line, "owner": order }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "priority", "type": priority }));
    let written = rows_of(s.doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    project.commit("Nested").unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let again = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    again.prepare_model(&schema).unwrap();
    let read = again.read_model(&schema).unwrap();
    assert_eq!(read, written, "the rows come back as written");
    let session = archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 41)).unwrap();
    let st = session.doc();
    let o = st.by_uuid(Uuid::parse(&order).unwrap()).unwrap();
    let names: Vec<String> = archforge_uml::nesting::nested(st, o).into_iter().map(|c| archforge_core::name_of(st, c)).collect();
    assert_eq!(names, ["Priority", "Line"], "nested in Order, in their order");
    let p = st.by_uuid(Uuid::parse(&priority).unwrap()).unwrap();
    assert_eq!(archforge_uml::nesting::qualified_name(st, p), "Order::Priority");
    again.close().unwrap();
}

/// AR-134: profiles, their stereotypes with extensions and properties, a profile applied to a
/// package and the hidden UML library of metaclasses are saved, closed and opened again, the
/// project's tables unchanged and its check on open passing; the reopened model holds them as made.
#[test]
fn profiles_and_the_uml_library_are_saved_and_the_project_opens_again() {
    let env = Env::new("profiles");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Profiles", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Persistence" }));
    let persistence = run(&mut s, "uml.profile.add", json!({ "name": "Persistence", "package": sales }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class", "Association"] }));
    run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Id", "extends": ["Property"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": sales, "profile": persistence }));
    run(&mut s, "uml.profile.diagram", json!({ "profile": persistence }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Profiles").expect("a project with profiles opens");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
    let st = back.doc();
    let p = st.by_uuid(Uuid::parse(&persistence).unwrap()).unwrap();
    let e = st.by_uuid(Uuid::parse(&entity).unwrap()).unwrap();
    assert_eq!(archforge_uml::profiles::extended(st, e), ["Class", "Association"]);
    assert_eq!(archforge_uml::profiles::applying(st, p).len(), 1);
    assert!(archforge_uml::profiles::library(st).is_some(), "the library comes back");
}

/// AR-135: stereotype applications with their values set and left to their defaults, and a class
/// diagram showing the values, are saved, closed and opened again through a real dolt, the
/// project's tables unchanged and its check on open passing; the reopened model holds them as made.
#[test]
fn stereotype_applications_and_their_values_are_saved_and_opened_again() {
    let env = Env::new("applications");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Applications", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let id = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer" }));
    let fetch = run(&mut s, "uml.enumeration.add", json!({ "package": sales, "name": "Fetch" }));
    run(&mut s, "uml.literal.add", json!({ "enumeration": fetch, "name": "lazy" }));
    let persistence = run(&mut s, "uml.profile.add", json!({ "name": "Persistence", "package": sales }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "cached", "type": "Boolean", "default": "false" }));
    run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "fetch", "type": fetch }));
    run(&mut s, "uml.attribute.add", json!({ "class": entity, "name": "tags", "type": "String", "multiplicity": "*" }));
    let key = run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Id", "extends": ["Property"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": sales, "profile": persistence }));
    run(&mut s, "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));
    run(&mut s, "uml.stereotype.apply", json!({ "element": id, "stereotype": key }));
    for (property, values) in [("table", json!(["orders"])), ("fetch", json!(["lazy"])), ("tags", json!(["a", "b"]))] {
        run(&mut s, "uml.stereotype.set-value", json!({ "element": order, "stereotype": entity, "property": property, "values": values }));
    }
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "name": "Sales", "element": sales }));
    run(&mut s, "uml.stereotype.show-values", json!({ "diagram": d, "show": true }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Applications").expect("a project with stereotype applications opens");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
    let st = back.doc();
    let o = st.by_uuid(Uuid::parse(&order).unwrap()).unwrap();
    let e = st.by_uuid(Uuid::parse(&entity).unwrap()).unwrap();
    let i = archforge_uml::applications::application(st, o, e).expect("Order is still an «Entity»");
    let shown: Vec<Option<String>> =
        archforge_uml::profiles::properties(st, e).into_iter().map(|p| archforge_uml::applications::shown(st, i, p)).collect();
    assert_eq!(shown, [Some("\"orders\"".into()), None, Some("lazy".into()), Some("\"a\", \"b\"".into())], "set values back, the default unset");
    assert_eq!(archforge_uml::applications::keywords(st, st.by_uuid(Uuid::parse(&id).unwrap()).unwrap()).as_deref(), Some("«Id»"));
    assert!(archforge_uml::applications::values_shown(st, st.by_uuid(Uuid::parse(&d).unwrap()).unwrap()), "the diagram's choice comes back");
}

/// AR-962: objects made by the object commands, named, anonymous, classified by one classifier, by
/// two and by none, one moved and one reclassified, are saved, closed and opened again through a
/// real dolt with no table changed, the project's check on open passing; each comes back with its
/// package, name and classifiers in order, and an object sharing a class's name still opens.
#[test]
fn objects_are_saved_and_opened_again_with_their_names_and_classifiers() {
    let env = Env::new("objects");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Objects", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let archive = run(&mut s, "uml.package.add", json!({ "name": "Archive" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    let named = run(&mut s, "uml.interface.add", json!({ "package": family, "name": "Named" }));
    let don = run(&mut s, "uml.object.add", json!({ "package": family, "name": "don", "classifiers": [person] }));
    let both = run(&mut s, "uml.object.add", json!({ "package": family, "name": "Person", "classifiers": [named, person] }));
    let anonymous = run(&mut s, "uml.object.add", json!({ "package": family, "classifiers": [person] }));
    let bare = run(&mut s, "uml.object.add", json!({ "package": family }));
    run(&mut s, "uml.object.move", json!({ "object": bare, "package": archive }));
    run(&mut s, "uml.object.set", json!({ "object": anonymous, "classifiers": [named] }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Objects").expect("a project with objects opens");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
    let st = back.doc();
    let at = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let read = |pkg: &str| -> Vec<(String, String, Vec<String>)> {
        archforge_uml::objects::objects(st, at(pkg))
            .into_iter()
            .map(|o| {
                let name = |o| st.get(o, archforge_uml::named_element::NAME).unwrap().as_str().unwrap_or_default().to_string();
                (st.uuid(o).unwrap().to_string(), name(o), archforge_uml::objects::classifiers_of(st, o).into_iter().map(name).collect())
            })
            .collect()
    };
    let objects = |list: &[(&str, &str, &[&str])]| -> Vec<(String, String, Vec<String>)> {
        list.iter().map(|(id, n, cs)| (id.to_string(), n.to_string(), cs.iter().map(|c| c.to_string()).collect())).collect()
    };
    assert_eq!(
        read(&family),
        objects(&[(&don, "don", &["Person"]), (&both, "Person", &["Named", "Person"]), (&anonymous, "", &["Named"])]),
        "Family's objects back, in order, with their classifiers"
    );
    assert_eq!(read(&archive), objects(&[(&bare, "", &[])]), "the moved object back in Archive, unclassified");
}

/// AR-1071: actors, one renamed and one sharing a class's name, are saved and opened again through a real
/// dolt with no table changed; each comes back in its package, in order, with its id and its name, and an
/// agent then reads, renames and removes the same ones.
#[test]
fn actors_are_saved_and_opened_again_with_their_ids_and_names() {
    let env = Env::new("actors");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Actors", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let library = run(&mut s, "uml.package.add", json!({ "name": "Library" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": library }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": library, "name": "Guest" }));
    run(&mut s, "uml.class.add", json!({ "package": library, "name": "Member" }));
    let courier = run(&mut s, "uml.actor.add", json!({ "package": library, "name": "Courier" }));
    let clerk = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    run(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "Member" }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Actors").expect("a project with actors opens");
    let listed = |s: &mut Session| -> Vec<(String, String, String)> {
        let answer = s.execute("uml.actor.list", &json!({})).unwrap().value;
        let word = |a: &Json, key: &str| a[key].as_str().unwrap().to_string();
        answer["actors"].as_array().unwrap().iter().map(|a| (word(a, "id"), word(a, "name"), word(a, "package"))).collect()
    };
    let actor = |id: &str, name: &str, package: &str| (id.to_string(), name.to_string(), package.to_string());
    assert_eq!(listed(&mut back), [actor(&member, "Member", &library), actor(&courier, "Courier", &library), actor(&clerk, "Member", &desk)]);
    run(&mut back, "uml.actor.rename", json!({ "actor": clerk, "name": "Clerk" }));
    run(&mut back, "element.remove", json!({ "ids": [courier] }));
    assert_eq!(listed(&mut back), [actor(&member, "Member", &library), actor(&clerk, "Clerk", &desk)]);
}

/// AR-1072: an actor renamed, described in several lines and moved to another package is all of that when
/// the project is saved and opened again through a real dolt, with no table changed; so it is once an agent has
/// moved it on, and once its description is taken away, each saved and opened again.
#[test]
fn an_actor_moved_and_described_is_there_when_the_project_is_opened_again() {
    let env = Env::new("actor-moves");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Moves", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let library = run(&mut s, "uml.package.add", json!({ "name": "Library" }));
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk", "parent": library }));
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": library, "name": "Guest" }));
    let lines = "Borrows books.\n\nPays \u{201c}fines\u{201d} \u{2013} f\u{fc}r \u{4f1a}\u{5458}.";
    let read = |s: &mut Session| -> [String; 4] {
        let answer = s.execute("uml.actor.list", &json!({})).unwrap().value;
        let [one] = &answer["actors"].as_array().unwrap()[..] else { panic!("one actor: {answer}") };
        ["id", "name", "description", "package"].map(|key| one[key].as_str().unwrap().to_string())
    };
    run(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "Member" }));
    s.execute("element.describe", &json!({ "element": member, "text": lines })).unwrap();
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": desk }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Moved").expect("a project with an actor moved opens");
    assert_eq!(read(&mut back), [&member, "Member", lines, &desk]);
    run(&mut back, "uml.actor.move", json!({ "actor": member, "package": shop }));
    let mut back = save_and_reopen(&env, &schema, &path, back.doc(), "Moved on").expect("it opens moved on");
    assert_eq!(read(&mut back), [&member, "Member", lines, &shop]);
    back.execute("element.describe", &json!({ "element": member, "text": "" })).unwrap();
    let mut back = save_and_reopen(&env, &schema, &path, back.doc(), "Not described").expect("it opens with no description");
    assert_eq!(read(&mut back), [&member, "Member", "", &shop]);
}

/// AR-1073: the figures of an actor on two use case diagrams, one moved, resized and coloured and linked to a
/// note, are saved and opened again through a real dolt with no table changed: each on its diagram, of the one
/// actor, with its place, size and colours, and the note linked to it still.
#[test]
fn an_actors_figures_are_saved_and_opened_again_where_they_stand() {
    let env = Env::new("actor-figures");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Figures", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let library = run(&mut s, "uml.package.add", json!({ "name": "Library" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": library, "name": "Member" }));
    let made = ["Lending", "Returns"].map(|name| {
        let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": library, "name": name }));
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": member, "x": 40, "y": 60 }));
        (d, node)
    });
    let [(lending, node), (returns, _)] = &made;
    let note = run(&mut s, "diagram.note", json!({ "diagram": lending, "text": "Ask", "x": 400, "y": 60 }));
    run(&mut s, "diagram.link-note", json!({ "diagram": lending, "note": note, "target": node }));
    run(&mut s, "diagram.move", json!({ "nodes": [node], "dx": 25, "dy": -10 }));
    run(&mut s, "diagram.resize", json!({ "node": node, "width": 260, "height": 201 }));
    run(&mut s, "diagram.style", json!({ "ids": [node], "stroke": "#AA0000", "fill": "#FFEEDD", "text": "#0000AA", "line": 4 }));
    let read = |s: &mut Session| [lending, returns].map(|d| s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value);
    let before = read(&mut s);
    let figure = &before[0]["nodes"][0];
    assert_eq!((&figure["x"], &figure["width"], &figure["element"]), (&json!(65.0), &json!(260.0), &json!(member)), "{figure}");
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Figures").expect("a project with figures opens");
    assert_eq!(read(&mut back), before);
    let actors = back.execute("uml.actor.list", &json!({})).unwrap().value;
    assert_eq!(actors["actors"].as_array().unwrap().len(), 1, "one actor");
}

/// AR-964: links made by the link commands, of a binary association, of a 3-ary one and from an
/// object to itself, one reconnected, are saved, closed and opened again through a real dolt with
/// no table changed; each comes back in its package, in order, with its association and the object
/// at each end in the ends' order, and none comes back as an object.
#[test]
fn links_are_saved_and_opened_again_with_their_ends() {
    let env = Env::new("links");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Links", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    let dog = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Dog" }));
    let parenthood = run(&mut s, "uml.association.add", json!({ "from": person, "to": person, "name": "parenthood" }));
    run(&mut s, "uml.association.set-end", json!({ "association": parenthood, "end": 0, "role": "father" }));
    run(&mut s, "uml.association.set-end", json!({ "association": parenthood, "end": 1, "role": "son" }));
    let walk = run(&mut s, "uml.association.add-nary", json!({ "classes": [person, person, dog], "name": "walk" }));
    let object = |s: &mut Session, name: &str, of: &str| run(s, "uml.object.add", json!({ "package": family, "name": name, "classifiers": [of] }));
    let (don, jim, sue, rex) =
        (object(&mut s, "don", &person), object(&mut s, "jim", &person), object(&mut s, "sue", &person), object(&mut s, "rex", &dog));
    let fathers = run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": [don, jim] }));
    run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": [sue, sue] }));
    run(&mut s, "uml.link.add", json!({ "association": walk, "ends": [don, sue, rex] }));
    run(&mut s, "uml.link.reconnect", json!({ "link": fathers, "end": 0, "object": sue }));
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let listed = |s: &mut Session| s.execute("uml.link.list", &json!({})).unwrap().value;
    let made = listed(&mut s);
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Links").expect("a project with links opens");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
    let mut back = back;
    assert_eq!(listed(&mut back), made, "every link back, in order, with its association and ends");
    let ends: Vec<Vec<&str>> = made["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["ends"].as_array().unwrap().iter().map(|e| e["object"]["name"].as_str().unwrap()).collect())
        .collect();
    assert_eq!(ends, [vec!["sue", "jim"], vec!["sue", "sue"], vec!["don", "sue", "rex"]]);
    let st = back.doc();
    let at = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let names: Vec<String> = archforge_uml::objects::objects(st, at(&family))
        .into_iter()
        .map(|o| st.get(o, archforge_uml::named_element::NAME).unwrap().as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(names, ["don", "jim", "sue", "rex"], "the links come back as no objects");
    assert_eq!(archforge_uml::links::links(st, at(&family)).len(), 3);
}

/// AR-965: the links drawn on a diagram come back from a real dolt as they were drawn, the bends of
/// their lines, an end's moved name, and a 3-ary one's diamond and legs with them.
#[test]
fn a_diagrams_links_are_saved_and_opened_again_with_their_routes_and_moved_names() {
    let env = Env::new("drawn-links");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Drawn links", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    let parenthood = run(&mut s, "uml.association.add", json!({ "from": person, "to": person }));
    run(&mut s, "uml.association.set-end", json!({ "association": parenthood, "end": 1, "role": "son" }));
    let walk = run(&mut s, "uml.association.add-nary", json!({ "classes": [person, person, person], "name": "walk" }));
    let d = run(
        &mut s,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": family, "name": "Family tree" }),
    );
    let (objects, cards): (Vec<String>, Vec<String>) = [("don", 0), ("jim", 400), ("sue", 800)]
        .map(|(name, x)| {
            let o = run(&mut s, "uml.object.add", json!({ "package": family, "name": name, "classifiers": [person] }));
            let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
            (o, card)
        })
        .into_iter()
        .unzip();
    let link = run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": objects[..2] }));
    let line = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": link, "source": cards[0], "target": cards[1] }));
    run(&mut s, "diagram.route", json!({ "edge": line, "points": [{ "x": 200, "y": 160 }, { "x": 300, "y": 160 }] }));
    run(&mut s, "diagram.label", json!({ "edge": line, "kind": "to_end", "at": "target", "dx": -60, "dy": 24 }));
    let walked = s.execute("uml.link.add", &json!({ "association": walk, "ends": objects })).unwrap().value;
    let diamond = run(&mut s, "diagram.place", json!({ "diagram": d, "element": walked["id"], "x": 420, "y": 300 }));
    for (slot, card) in walked["slots"].as_array().unwrap().iter().zip(&cards) {
        run(&mut s, "diagram.connect", json!({ "diagram": d, "element": slot, "source": diamond, "target": card }));
    }
    let drawn = |s: &Session| {
        let st = s.doc();
        let shown = archforge_diagram::Grid::build(st, st.by_uuid(Uuid::parse(&d).unwrap()).unwrap());
        let lines: Vec<(Uuid, Vec<(f64, f64)>)> = shown.lines().map(|(e, points)| (st.uuid(e).unwrap(), points.to_vec())).collect();
        let labels: Vec<[Value; 2]> = st
            .alive()
            .filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::LABEL))
            .map(|l| [archforge_diagram::label::DX, archforge_diagram::label::DY].map(|p| st.get(l, p).unwrap()))
            .collect();
        (shown.len(), lines, labels)
    };
    let before = drawn(&s);
    assert_eq!(
        (before.0, before.2.clone()),
        ((4, 4), vec![[Value::Real(-60.0), Value::Real(24.0)]]),
        "three cards and a diamond, a line and three legs, the moved name"
    );
    assert!(before.1.iter().any(|(_, points)| points.contains(&(200.0, 160.0))), "the line bends where it was put: {:?}", before.1);
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Drawn links").expect("a project with links drawn opens");
    assert_eq!(drawn(&back), before);
}

/// AR-938: between two versions saved through a real dolt, a link reconnected is one difference and a
/// link added another, each named by its objects and ends.
#[test]
fn a_comparison_of_two_saved_versions_lists_each_link_once() {
    use archforge_notations::differences::{ChangeKind, classified};
    let env = Env::new("link-versions");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Links", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Links", ids(0)).unwrap();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    let parenthood = run(&mut s, "uml.association.add", json!({ "from": person, "to": person, "name": "parenthood" }));
    let [don, jim, sue] =
        ["don", "jim", "sue"].map(|name| run(&mut s, "uml.object.add", json!({ "package": family, "name": name, "classifiers": [person] })));
    let fathers = run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": [don, jim] }));
    let save = |s: &Session, message: &str| {
        project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
        assert!(project.commit(message).unwrap());
        head_of(&project)
    };
    let version = save(&s, "One link");
    run(&mut s, "uml.link.reconnect", json!({ "link": fathers, "end": 0, "object": sue }));
    let added = run(&mut s, "uml.link.add", json!({ "association": parenthood, "ends": [don, sue] }));
    save(&s, "Two links");
    let (then, now) = (project.read_model_at(&schema, &version).unwrap(), project.read_model(&schema).unwrap());
    let found = classified(&archforge_notations::NOTATIONS, &then, &now, |_| {}).unwrap();
    let listed: Vec<_> = found.iter().map(|d| (d.id.to_string(), d.kind, d.name.as_deref())).collect();
    assert_eq!(listed, [(fathers, ChangeKind::Changed, Some("sue —parenthood— jim")), (added, ChangeKind::Added, Some("don —parenthood— sue"))]);
    project.close().unwrap();
}

/// A model of `objects` objects of five classes and `links` links between them, every association's ends
/// `*`; and the objects' ids.
fn linked(objects: usize, links: usize) -> (Session, Vec<String>) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Scale", ids(0)).unwrap();
    let world = run(&mut s, "uml.package.add", json!({ "name": "World" }));
    let names = ["Customer", "Order", "Product", "Invoice", "Address"];
    let classes: Vec<String> = names.iter().map(|n| run(&mut s, "uml.class.add", json!({ "package": world, "name": n }))).collect();
    // Binary associations between neighbouring classes.
    let associations: Vec<(String, usize, usize)> = (0..names.len())
        .map(|i| {
            let (from, to) = (i, (i + 1) % names.len());
            let a = run(&mut s, "uml.association.add", json!({ "from": classes[from], "to": classes[to], "name": format!("r{i}") }));
            for end in [0, 1] {
                run(&mut s, "uml.association.set-end", json!({ "association": a, "end": end, "multiplicity": "*" }));
            }
            (a, from, to)
        })
        .collect();
    let mut by_class: Vec<Vec<String>> = vec![Vec::new(); names.len()];
    let mut all = Vec::new();
    for k in 0..objects {
        let c = k % names.len();
        let name = format!("{}{k}", names[c].to_lowercase());
        let object = run(&mut s, "uml.object.add", json!({ "package": world, "name": name, "classifiers": [classes[c]] }));
        by_class[c].push(object.clone());
        all.push(object);
    }
    for k in 0..links {
        let (a, from, to) = &associations[k % associations.len()];
        let (fs, ts, n) = (&by_class[*from], &by_class[*to], k / associations.len());
        let (x, y) = (&fs[n % fs.len()], &ts[(n / fs.len() + n) % ts.len()]);
        run(&mut s, "uml.link.add", json!({ "association": a, "ends": [x, y] }));
    }
    (s, all)
}

/// AR-964, a probe: 500 objects and 1,000 links between them, made by the link commands, saved,
/// written and committed through a real dolt in at most half a second. Run it in release:
/// `cargo test --release -p archforge --test saved_model -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, in release"]
fn saving_500_objects_and_1000_links_takes_at_most_half_a_second() {
    const OBJECTS: usize = 500;
    const LINKS: usize = 1000;
    let env = Env::new("link-scale");
    let schema = schema();
    let (s, _) = linked(OBJECTS, LINKS);
    let rows = rows_of(s.doc(), &schema);
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Scale", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let started = std::time::Instant::now();
    project.write_model(&schema, &rows).unwrap();
    assert!(project.commit("Scale").unwrap());
    let saved = started.elapsed();
    project.close().unwrap();
    let count = rows.len();
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("LINK SCALE ({build}): {OBJECTS} objects and {LINKS} links, {count} rows, written and committed in {saved:?}");
    assert!(saved <= std::time::Duration::from_millis(500), "saving took {saved:?}, over half a second");
}

/// AR-1064, a probe: a project of 5,000 objects and 10,000 links opens with 1,500 versions behind it in at
/// most 1.5 times what it takes with one. Opening is what the app does for the rows on the screen: the
/// project prepared, its history judged and the model read. What was judged good is remembered, as it is
/// from a project's second opening on. The two projects are opened in turn, 15 times each, so that a slow
/// minute of the machine meets both. Run it in release:
/// `cargo test --release -p archforge --test saved_model -- --ignored --nocapture opening_with_1500`.
#[test]
#[ignore = "a measurement, in release"]
fn opening_with_1500_versions_takes_no_longer_than_with_one() {
    const VERSIONS: usize = 1500;
    let env = Env::new("many-versions");
    let schema = schema();
    let (s, objects) = linked(5000, 10_000);
    let rows = rows_of(s.doc(), &schema);
    let project = |name: &str, versions: usize| {
        let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), name, "test", &timestamp(1_761_670_800)).unwrap();
        project.prepare_model(&schema).unwrap();
        project.write_model(&schema, &rows).unwrap();
        assert!(project.commit("Scale").unwrap());
        for n in 1..versions {
            let id = objects[n % objects.len()].replace('-', "");
            let rename = format!("UPDATE uml_instance_specification SET name = 'Named {n}' WHERE id = UNHEX('{id}')");
            project.run_on_branch("main", &rename).unwrap();
            project.run_on_branch("main", "CALL DOLT_COMMIT('-a', '-m', 'A version', '--author', 'Me <me@example.invalid>')").unwrap();
        }
        project
    };
    let projects = [project("One", 1), project("Many", VERSIONS)];
    let mut times = [Vec::new(), Vec::new()];
    // The first opening of each judges its whole history, and is not timed.
    for turn in 0..=15 {
        for (project, times) in projects.iter().zip(&mut times) {
            let started = std::time::Instant::now();
            let read = project.open_model(&schema).unwrap().rows;
            let took = started.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(read.len(), rows.len());
            if turn > 0 {
                times.push(took);
            }
        }
    }
    let looked = projects[1].check_history(&SafeBranch::default(), &schema).unwrap();
    assert_eq!(looked.versions, 0, "what was judged is remembered");
    let commits: i64 = working(&projects[1]).query_first("SELECT COUNT(*) FROM dolt_log").unwrap().unwrap();
    assert!(commits as usize >= VERSIONS, "{commits} versions");
    for project in projects {
        project.close().unwrap();
    }
    let [one, many] = times.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    });
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("OPENING ({build}), 5,000 objects and 10,000 links, medians of 15: {one:.1} ms with one version, {many:.1} ms with {VERSIONS}");
    assert!(many <= one * 1.5, "with {VERSIONS} versions opening takes {many:.1} ms, over 1.5 times the {one:.1} ms with one");
}

/// AR-956: class, package and object diagrams are saved through a real dolt with no table or column
/// added, the model's fingerprint and every diagram's kind as they were, their types in core tags;
/// closed and opened again, each reports the type it had.
#[test]
fn diagram_types_are_saved_in_core_tags_and_opened_again() {
    let env = Env::new("diagram-types");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Types", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    for (name, ty) in [("Shop classes", None), ("Shop packages", Some(archforge_uml::PACKAGE_DIAGRAM_TYPE)), ("Shop objects", Some("object"))] {
        let mut p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": name });
        if let Some(ty) = ty {
            p["type"] = json!(ty);
        }
        run(&mut s, "diagram.add", p);
    }
    let heads = |s: &mut Session| {
        let list = s.execute("diagram.list", &json!({})).unwrap().value;
        let mut heads: Vec<(String, String, String)> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|d| (d["name"].as_str().unwrap().into(), d["kind"].as_str().unwrap().into(), d["type"].as_str().unwrap().into()))
            .collect();
        heads.sort();
        heads
    };
    let made = heads(&mut s);
    let structure = archforge_uml::STRUCTURE_DIAGRAM.to_string();
    let expected = [("Shop classes", "class"), ("Shop objects", "object"), ("Shop packages", "package")]
        .map(|(name, ty)| (name.to_string(), structure.clone(), ty.to_string()));
    assert_eq!(made, expected);
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Types").expect("a project with typed diagrams opens");
    assert_eq!(heads(&mut back), made, "each diagram's kind and type come back");
}

/// Makes the branch `branch` from main's head, opens `base` there with ids from `from`, as another
/// person's Archforge would, makes the change `edit` and saves it on that branch. The project is
/// left on main.
fn edit_on_branch(project: &Project, schema: &ModelSchema, branch: &str, base: &rows::Rows, from: u64, edit: impl FnOnce(&mut Session)) {
    working(project).query_drop(format!("CALL DOLT_BRANCH('{branch}')")).unwrap();
    let mut s = archforge_notations::NOTATIONS.session_from_rows(base, ids(from)).unwrap();
    edit(&mut s);
    goes_to(project, SafeBranch::typed(branch).unwrap());
    project.write_model(schema, &rows_of(s.doc(), schema)).unwrap();
    assert!(project.commit(branch).unwrap());
    project.set_current_branch(SafeBranch::default());
}

/// Merges `branch` into main as Dolt merges, row by row; Dolt's refusal when rows conflict.
fn merge(project: &Project, branch: &str) -> Result<(), String> {
    project.run_on_branch("main", &format!("CALL DOLT_MERGE('--author', 'Test <test@example.invalid>', '-m', 'Merge {branch}', '{branch}')"))
}

/// Merges `branch` into main, which refuses it and is left as it was, its tables as Dolt has them and
/// the model as it reads back: Dolt's words.
fn refused(project: &Project, schema: &ModelSchema, branch: &str) -> String {
    let as_it_is = || (state_of(project, "main"), project.read_model(schema).unwrap());
    let before = as_it_is();
    let Err(refused) = merge(project, branch) else { panic!("{branch} merged") };
    assert!(as_it_is() == before, "the refused merge of {branch} changed something");
    refused
}

/// The type tags of `st`, each by its name with the names of the diagrams it lists, sorted.
fn type_tags(st: &Store) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = st
        .alive()
        .filter(|t| archforge_diagram::types::tag_key(st, *t).is_some())
        .map(|t| {
            let listed = st.list(t, archforge_core::tag::ELEMENT).unwrap();
            let mut names: Vec<String> = listed.iter().filter_map(Value::as_ref).map(|d| archforge_core::name_of(st, d)).collect();
            names.sort();
            (archforge_core::name_of(st, t), names)
        })
        .collect();
    out.sort();
    out
}

/// AR-991: two branches each add a use case diagram to the same package, one with a note, and a
/// third adds a class to it. Every two of them merge in both directions with one result: what both
/// added is there, the diagrams in one order, each with its kind, name, package and note. The
/// project opens without a finding, since a use case diagram is no package's default and writes no
/// record of one; two first structure diagrams would leave one (`merging.rs`).
#[test]
fn use_case_diagrams_two_branches_add_merge_cleanly() {
    let env = Env::new("use-cases-merged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Use cases", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    let draw = |s: &mut Session, name: &str| run(s, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": shop, "name": name }));
    edit_on_branch(&project, &schema, "buying", &base, 1 << 40, |s| {
        let d = draw(s, "buying");
        run(s, "diagram.note", json!({ "diagram": d, "text": "Ask sales first", "x": 40, "y": 60 }));
    });
    edit_on_branch(&project, &schema, "selling", &base, 1 << 41, |s| {
        draw(s, "selling");
    });
    edit_on_branch(&project, &schema, "order", &base, 1 << 42, |s| {
        run(s, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    });
    // Each diagram of the merged model, in the order of the Model's members: its name, its kind, the
    // name of what it is of and how many shapes it holds.
    let drawn = |opened: &Session| -> Vec<(String, String, String, usize)> {
        let st = opened.doc();
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let members = st.list(model, archforge_core::model::MEMBER).unwrap();
        let text = |d, p| st.get(d, p).unwrap().as_str().unwrap().to_string();
        members
            .iter()
            .filter_map(Value::as_ref)
            .filter(|m| st.class_of(*m).ok() == Some(archforge_diagram::DIAGRAM))
            .map(|d| {
                let of = st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
                let shapes = st.list(d, archforge_diagram::diagram::NODE).unwrap().len();
                (text(d, archforge_diagram::diagram::NAME), text(d, archforge_diagram::diagram::KIND), archforge_core::name_of(st, of), shapes)
            })
            .collect()
    };
    let classes = |opened: &Session| {
        let st = opened.doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS)).map(|c| archforge_core::name_of(st, c)).collect::<Vec<_>>()
    };
    let made = |name: &str, shapes| (name.to_string(), archforge_uml::USE_CASE_DIAGRAM.to_string(), "Shop".to_string(), shapes);
    let (buying, selling) = (made("buying", 1), made("selling", 0));
    for (one, other, diagrams, class) in [
        ("buying", "selling", vec![buying.clone(), selling.clone()], &[][..]),
        ("buying", "order", vec![buying], &["Order"]),
        ("order", "selling", vec![selling], &["Order"]),
    ] {
        let opened = merged_alike(&project, &schema, one, other);
        assert_eq!(drawn(&opened), diagrams, "{one} and {other}");
        assert_eq!(classes(&opened), class, "{one} and {other}");
        assert_eq!(archforge_diagram::defaults::bindings(opened.doc()), [], "{one} and {other}: no default was written");
    }
    project.close().unwrap();
}

/// AR-991: a use case diagram with a note is saved through a real dolt with no table or column
/// added, and opened again under its id, with its kind, its name, its package and its note.
#[test]
fn a_use_case_diagram_is_saved_and_opened_again() {
    let env = Env::new("use-case-diagram");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Use cases", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": shop, "name": "Buying" }));
    run(&mut s, "diagram.note", json!({ "diagram": d, "text": "Ask sales first", "x": 40, "y": 60 }));
    let read = |s: &mut Session| s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
    let made = read(&mut s);
    assert_eq!((made["kind"].as_str(), made["nodes"].as_array().map(Vec::len)), (Some(archforge_uml::USE_CASE_DIAGRAM), Some(1)), "{made}");
    assert_eq!(schema.fingerprint(), CURRENT, "no table changed");
    let mut back = save_and_reopen(&env, &schema, &path, s.doc(), "Use cases").expect("a project with a use case diagram opens");
    assert_eq!(read(&mut back), made);
}

/// AR-956: two branches retype one object diagram, to class on one and to package on the other,
/// each in a tag the other leaves alone. A diagram's one type is claimed, so Dolt refuses the second
/// merge and changes nothing: neither change is lost unseen. Rows that hold both types all the same
/// open: the diagram is listed under both type tags and reported; it reads as the first of its
/// kind's types listed, class, until its type is set again.
#[test]
fn two_retypes_of_one_diagram_merged_are_reported_and_never_one_kept_unseen() {
    let env = Env::new("retypes-merged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Retypes", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let mut typed = |name: &str, ty: &str| {
        run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": name, "type": ty }))
    };
    // Each type has its tag in the base, so each branch lists the diagram in a tag the other leaves
    // alone and no list conflicts.
    let orders = typed("Orders", "object");
    typed("Stock", "object");
    let layers = typed("Layers", "package");
    typed("Classes", "class");
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    for (branch, ty, from) in [("to-class", "class", 1 << 40), ("to-package", "package", 1 << 41)] {
        edit_on_branch(&project, &schema, branch, &base, from, |s| {
            run(s, "diagram.set-type", json!({ "diagram": orders, "type": ty }));
        });
    }
    merge(&project, "to-class").unwrap();
    project.prepare_model(&schema).unwrap();
    let mut merged = project.read_model(&schema).unwrap();
    assert_eq!(stops(&project, "main", "to-package"), (BTreeSet::from(["model_claim".to_string()]), BTreeSet::new()));
    refused(&project, &schema, "to-package");
    // The rows such a merge gave before: the diagram in the package tag's list too.
    let listed = schema.junctions().iter().position(|j| j.name == "core_tag_element").unwrap();
    let entry = |id: &str| rows::Cell::Id(Uuid::parse(id).unwrap());
    let package = merged.junctions[listed].iter().find(|(_, _, d)| *d == entry(&layers)).unwrap().0;
    merged.junctions[listed].push((package, 1, entry(&orders)));
    project.write_model(&schema, &merged).unwrap();
    let merged = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&merged, ids(1 << 42), |_| {}).expect("the merged project opens");
    let st = opened.session.doc();
    let tag = |key: &str| format!("{}{key}", archforge_diagram::types::TAG_PREFIX);
    let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(
        type_tags(st),
        [(tag("class"), names(&["Classes", "Orders"])), (tag("object"), names(&["Stock"])), (tag("package"), names(&["Layers", "Orders"]))],
        "both retypes are kept"
    );
    let d = st.by_uuid(Uuid::parse(&orders).unwrap()).unwrap();
    let reported: Vec<_> = opened.problems.iter().map(|p| (p.owner, p.code, p.message.clone())).collect();
    assert_eq!(reported, [(Some(d), "diagram_type_conflict", "the diagram has more than one type: class, package".to_string())]);
    let read = |s: &mut Session| s.execute("diagram.get", &json!({ "diagram": orders })).unwrap().value["type"].clone();
    assert_eq!(read(&mut opened.session), json!("class"), "the first of the kind's types listed");
    run(&mut opened.session, "diagram.set-type", json!({ "diagram": orders, "type": "package" }));
    assert_eq!(archforge_notations::NOTATIONS.open_problems(opened.session.doc()), [], "setting the type mends it");
    assert_eq!(read(&mut opened.session), json!("package"));
}

/// AR-956: a type tag's id is fixed by its type, so the tag two branches each make first is one
/// row. Both branches giving the untyped Orders the object type merge without a conflict into one
/// object tag listing it, and the project opens; with an id of its own on each branch, the Model's
/// two tags clashed. A third branch making the same tag for another diagram adds to the tag's list,
/// and both diagrams are in it. A fourth giving Orders another type is refused and changes nothing,
/// so neither type is lost unseen.
#[test]
fn the_type_tag_two_branches_make_first_is_one_tag_once_merged() {
    let env = Env::new("tags-merged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Tags", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let mut untyped = |name: &str| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": name }));
    let (orders, stock) = (untyped("Orders"), untyped("Stock"));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    let branches = [("orders-a", &orders, "object"), ("orders-b", &orders, "object"), ("stock", &stock, "object"), ("orders-c", &orders, "package")];
    for ((branch, diagram, ty), n) in branches.into_iter().zip(40..) {
        edit_on_branch(&project, &schema, branch, &base, 1 << n, |s| {
            run(s, "diagram.set-type", json!({ "diagram": diagram, "type": ty }));
        });
    }
    merge(&project, "orders-a").unwrap();
    merge(&project, "orders-b").expect("the same tag made on two branches merges without a conflict");
    merge(&project, "stock").expect("two diagrams added to one tag merge");
    let another_type = refused(&project, &schema, "orders-c");
    assert!(another_type.contains("conflict"), "{another_type}");
    let merged = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&merged, ids(1 << 43), |_| {}).expect("the merged project opens");
    let object = format!("{}object", archforge_diagram::types::TAG_PREFIX);
    assert_eq!(type_tags(opened.session.doc()), [(object, ["Orders", "Stock"].map(String::from).to_vec())], "one object tag");
    assert_eq!(opened.problems, []);
    for diagram in [&orders, &stock] {
        let read = opened.session.execute("diagram.get", &json!({ "diagram": diagram })).unwrap().value["type"].clone();
        assert_eq!(read, json!("object"));
    }
}

/// AR-952: two branches give one object's attribute different values, and Dolt merges them row by
/// row. A slot and its value are edited in place, so two values written over one, and null set over a
/// value the other branch changes, stop on a conflict, as do two slots each branch makes for an
/// attribute that had none. A refused merge changes nothing, so no branch's value is lost unseen.
#[test]
fn two_branches_values_of_one_attribute_never_merge_unseen() {
    let env = Env::new("slots-merged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Slots", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    for name in ["age", "height"] {
        run(&mut s, "uml.attribute.add", json!({ "class": person, "name": name, "type": "Integer" }));
    }
    let don = run(&mut s, "uml.object.add", json!({ "package": family, "name": "don", "classifiers": [person] }));
    run(&mut s, "uml.slot.set", json!({ "object": don, "feature": "age", "values": ["30"] }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    let edits = [
        ("age-31", "age", json!(["31"])),
        ("age-32", "age", json!(["32"])),
        ("age-null", "age", json!([null])),
        ("height-180", "height", json!(["180"])),
        ("height-190", "height", json!(["190"])),
    ];
    for ((branch, feature, values), n) in edits.into_iter().zip(40..) {
        edit_on_branch(&project, &schema, branch, &base, 1 << n, |s| {
            run(s, "uml.slot.set", json!({ "object": don, "feature": feature, "values": values }));
        });
    }
    for (first, others) in [("age-31", &["age-32", "age-null"][..]), ("height-180", &["height-190"][..])] {
        merge(&project, first).unwrap();
        for branch in others {
            let two_values = refused(&project, &schema, branch);
            assert!(two_values.contains("conflict"), "{branch}: {two_values}");
        }
    }
    let merged = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 50)).expect("the merged project opens");
    let features = opened.execute("uml.slot.list", &json!({ "object": don })).unwrap().value["features"].clone();
    let values: Vec<Json> = features.as_array().unwrap().iter().map(|f| f["values"].clone()).collect();
    assert_eq!(values, [json!(["31"]), json!(["180"])]);
}

/// AR-953: a diagram's choice to show a value's type is one tag under an id of its own, so it comes
/// back as a project is saved and opened again, and two branches that each make it merge into one
/// tag. A branch that makes the tag of another value merges too, and both types show. One that cleared
/// a value whose type main shows stops on the tag's entry: the value it names would be gone.
#[test]
fn the_types_a_diagram_shows_are_saved_and_merge_to_one_tag() {
    let env = Env::new("slot-types");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Types", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    for name in ["age", "height"] {
        run(&mut s, "uml.attribute.add", json!({ "class": person, "name": name, "type": "Integer" }));
    }
    let don = run(&mut s, "uml.object.add", json!({ "package": family, "name": "don", "classifiers": [person] }));
    for (name, value) in [("age", "42"), ("height", "180")] {
        run(&mut s, "uml.slot.set", json!({ "object": don, "feature": name, "values": [value] }));
    }
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    let show = |s: &mut Session, feature: &str| {
        run(s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": feature, "show": true }));
    };
    let tag = |st: &Store| st.alive().filter(|t| archforge_uml::slot_types::is_tag(st, *t)).count();
    let rows = |s: &mut Session| s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"][0]["rows"].clone();
    let typed = json!(["age : Integer = 42", "height = 180"]);
    for (branch, from) in [("age-a", 1 << 40), ("age-b", 1 << 41)] {
        edit_on_branch(&project, &schema, branch, &base, from, |s| show(s, "age"));
    }
    edit_on_branch(&project, &schema, "height", &base, 1 << 42, |s| show(s, "height"));
    edit_on_branch(&project, &schema, "cleared", &base, 1 << 43, |s| {
        run(s, "uml.slot.clear", json!({ "object": don, "feature": "age" }));
    });
    merge(&project, "age-a").unwrap();
    merge(&project, "age-b").expect("the same tag made on two branches merges without a conflict");
    let one = project.read_model(&schema).unwrap();
    merge(&project, "height").expect("two tags added to the Model's list merge");
    let both = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&one, ids(1 << 44)).expect("the merged project opens");
    assert_eq!((tag(opened.doc()), rows(&mut opened)), (1, typed));
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&both, ids(1 << 45)).expect("the merged project opens");
    let shown = json!(["age : Integer = 42", "height : Integer = 180"]);
    assert_eq!((tag(opened.doc()), rows(&mut opened)), (2, shown.clone()));
    run(&mut opened, "uml.package.add", json!({ "name": "More" }));
    let mut back = save_and_reopen(&env, &schema, &path, opened.doc(), "Both").expect("a project that shows types opens");
    assert_eq!((tag(back.doc()), rows(&mut back)), (2, shown));
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    assert_eq!(stops(&project, "main", "cleared"), (BTreeSet::new(), BTreeSet::from(["core_tag_element".to_string()])));
    refused(&project, &schema, "cleared");
    project.close().unwrap();
}

/// AR-953: two branches that each hide the type of another value merge, and both stay hidden. In
/// one list, hiding the first moved the second into its place, and the merge brought it back.
#[test]
fn types_hidden_on_two_branches_stay_hidden_once_merged() {
    let env = Env::new("slot-types-hidden");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Types", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    let don = run(&mut s, "uml.object.add", json!({ "package": family, "name": "don", "classifiers": [person] }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    let show = |s: &mut Session, feature: &str, on: bool| {
        run(s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": feature, "show": on }));
    };
    for name in ["age", "height", "salary"] {
        run(&mut s, "uml.attribute.add", json!({ "class": person, "name": name, "type": "Integer" }));
        run(&mut s, "uml.slot.set", json!({ "object": don, "feature": name, "values": ["1"] }));
        show(&mut s, name, true);
    }
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    for (feature, from) in [("age", 1 << 40), ("height", 1 << 41)] {
        edit_on_branch(&project, &schema, feature, &base, from, |s| show(s, feature, false));
    }
    for feature in ["age", "height"] {
        merge(&project, feature).unwrap();
    }
    let merged = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 44)).expect("the merged project opens");
    let rows = opened.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"][0]["rows"].clone();
    assert_eq!(rows, json!(["age = 1", "height = 1", "salary : Integer = 1"]));
}

/// A type tag lists several diagrams, and Dolt merges the list row by row. Where one branch takes the
/// first off it and the other adds one, and where both add the same one beside, the merge itself gives
/// the right entries: opening mends nothing, so the project opens with nothing unsaved and each
/// diagram's type as chosen.
#[test]
fn a_type_tag_two_branches_changed_needs_no_mending_as_the_project_opens() {
    let env = Env::new("type-tag-mended");
    let schema = schema();
    for (at, also) in [("one taken off", false), ("one both added", true)] {
        let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), at, "test", &timestamp(1_761_670_800)).unwrap();
        let path = project.path().to_path_buf();
        project.prepare_model(&schema).unwrap();
        let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
        let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
        let [first, _, _, _, last] =
            [("First", "object"), ("Second", "object"), ("Layers", "package"), ("Classes", "class"), ("Last", "class")].map(|(name, ty)| {
                run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": name, "type": ty }))
            });
        let base = rows_of(s.doc(), &schema);
        project.write_model(&schema, &base).unwrap();
        assert!(project.commit("Base").unwrap());
        let retype = |s: &mut Session, d: &str, ty: &str| {
            run(s, "diagram.set-type", json!({ "diagram": d, "type": ty }));
        };
        edit_on_branch(&project, &schema, "one", &base, 1 << 40, |s| {
            retype(s, &first, "package");
            if also {
                retype(s, &last, "object");
            }
        });
        edit_on_branch(&project, &schema, "other", &base, 1 << 41, |s| retype(s, &last, "object"));
        merge(&project, "one").unwrap();
        merge(&project, "other").unwrap();
        project.prepare_model(&schema).unwrap();
        let merged = project.read_model(&schema).unwrap();
        let opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 44)).unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(rows_of(opened.doc(), &schema), merged, "{at}: nothing to mend");
        project.write_model(&schema, &rows_of(opened.doc(), &schema)).unwrap();
        assert!(!project.has_unsaved().unwrap(), "{at}: nothing unsaved");
        project.close().unwrap();
        let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
        project.prepare_model(&schema).unwrap();
        let back = archforge_notations::NOTATIONS.session_from_rows(&project.read_model(&schema).unwrap(), ids(1 << 45)).unwrap();
        project.close().unwrap();
        for s in [&opened, &back] {
            let tag =
                |key: &str, names: &[&str]| (format!("{}{key}", archforge_diagram::types::TAG_PREFIX), names.iter().map(|n| n.to_string()).collect());
            assert_eq!(
                type_tags(s.doc()),
                [tag("class", &["Classes"]), tag("object", &["Last", "Second"]), tag("package", &["First", "Layers"])],
                "{at}"
            );
        }
    }
}

/// A list without order holds its entries as they were added, and the project has them by their ids. So a
/// tag whose entries were added in another order than their ids reads back as it was written, and nothing
/// is unsaved once it is saved, opened again and written as it was opened.
#[test]
fn entries_added_in_another_order_than_their_ids_leave_nothing_unsaved() {
    let env = Env::new("set-order");
    let schema = schema();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let [first, second, third] = ["First", "Second", "Third"]
        .map(|name| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": name, "type": "object" })));
    for d in [&third, &first, &second] {
        run(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "package" }));
    }
    let st = s.doc();
    let tag = st.alive().find(|t| archforge_diagram::types::tag_key(st, *t).as_deref() == Some("package")).unwrap();
    let listed: Vec<_> =
        st.list(tag, archforge_core::tag::ELEMENT).unwrap().iter().map(|d| archforge_core::name_of(st, d.as_ref().unwrap())).collect();
    assert!(listed == ["Third", "First", "Second"] && first < second && second < third, "{listed:?}");
    let written = rows_of(st, &schema);
    let project = project_of(&env, &schema, "Shop", &written);
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    let read = project.read_model(&schema).unwrap();
    assert!(merging::sorted(&read) == merging::sorted(&written));
    let opened = archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 40)).unwrap();
    for rows in [&rows_of(opened.doc(), &schema), &written] {
        project.write_model(&schema, rows).unwrap();
        assert!(!project.has_unsaved().unwrap());
    }
    project.close().unwrap();
}

/// Saved, closed and opened again through the project, the rows come back and a session is made
/// of them, or the reason it is not.
fn save_and_reopen(env: &Env, schema: &ModelSchema, path: &std::path::Path, st: &Store, message: &str) -> Result<Session, String> {
    let project = Project::open(&env.dolt, &env.opts(), path).unwrap();
    project.prepare_model(schema).unwrap();
    let written = rows_of(st, schema);
    project.write_model(schema, &written).unwrap();
    assert!(project.commit(message).unwrap());
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), path).unwrap();
    project.prepare_model(schema).unwrap();
    let read = project.read_model(schema).unwrap();
    project.close().unwrap();
    assert_eq!(read, written, "{message}: the rows come back as written");
    archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 44)).map_err(String::from)
}

/// AR-208: a project whose names differ only in case across kinds (an attribute and an operation,
/// a package and a class in one package) saved, but its check as it opened refused it, so it never
/// opened again. As UML has it, elements of different kinds share names: such a project opens, one
/// that opened before still does, and so does one saved in that state before the fix; two
/// elements of one kind named alike still never open.
#[test]
fn names_shared_across_kinds_are_saved_and_the_project_opens_again() {
    let env = Env::new("names");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Names", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    // A project that opened before opens still.
    let mut s = model();
    save_and_reopen(&env, &schema, &path, s.doc(), "As before").expect("a project that opened before opens");
    // Made by the commands, as the bug was found.
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total" }));
    run(&mut s, "uml.operation.add", json!({ "class": order, "name": "Total" }));
    let line = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Line" }));
    run(&mut s, "uml.attribute.add", json!({ "class": line, "name": "total" }));
    run(&mut s, "uml.operation.add", json!({ "class": line, "name": "total" }));
    run(&mut s, "uml.package.add", json!({ "parent": sales, "name": "Billing" }));
    run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Billing" }));
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Names shared across kinds").expect("names of different kinds open");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
    // Saved before the fix, written straight into the store as no command would now: a data
    // type's attribute and operation named alike, and a package beside a classifier of its name.
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 42)).unwrap();
    rows::restore(&mut st, &rows_of(s.doc(), &schema), schema.tables(), &schema.junctions()).unwrap();
    let sales = st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap();
    let named = |st: &mut Store, owner, prop, class, name: &str| {
        let o = st.create(class).unwrap();
        st.set(o, archforge_uml::named_element::NAME, Value::str(name)).unwrap();
        st.push(owner, prop, Value::Ref(o)).unwrap();
        o
    };
    let money = named(&mut st, sales, archforge_uml::package::PACKAGED_ELEMENT, archforge_uml::DATA_TYPE, "Money");
    named(&mut st, money, archforge_uml::data_type::OWNED_ATTRIBUTE, archforge_uml::PROPERTY, "amount");
    named(&mut st, money, archforge_uml::data_type::OWNED_OPERATION, archforge_uml::OPERATION, "AMOUNT");
    named(&mut st, sales, archforge_uml::package::PACKAGED_ELEMENT, archforge_uml::PACKAGE, "money");
    save_and_reopen(&env, &schema, &path, &st, "Saved in the old state").expect("a project saved before the fix opens");
    // Two classifiers of one name never open.
    named(&mut st, sales, archforge_uml::package::PACKAGED_ELEMENT, archforge_uml::ENUMERATION, "ORDER");
    let e = save_and_reopen(&env, &schema, &path, &st, "Two of one kind").err().expect("two classifiers of one name are refused");
    assert!(e.contains("DuplicateName"), "{e}");
}

/// AR-209: two ER schemas whose names differed only in case were added, or renamed into, and the
/// project saved, but its check as it opened refused it, so it never opened again. SQL names a
/// schema once in a database: the commands refuse the second, whatever the case, and a project of
/// distinct names, with a table and a column named like their schema, opens again.
#[test]
fn schemas_named_alike_are_refused_and_distinct_ones_are_saved_and_open_again() {
    let env = Env::new("schemas");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Schemas", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    // As the bug was found: a second schema named like the first ("shop"), added or renamed into.
    let mut s = model();
    let added = s.execute("er.schema.add", &json!({ "name": "Shop" })).map(|_| ());
    save_and_reopen(&env, &schema, &path, s.doc(), "A second shop").expect("the project opens again after er.schema.add");
    let e = added.expect_err("a second schema named shop is refused");
    assert!(e.to_string().contains("there is a schema named shop already"), "{e}");
    let billing = run(&mut s, "er.schema.add", json!({ "name": "billing" }));
    let renamed = s.execute("er.schema.rename", &json!({ "schema": billing, "name": "SHOP" })).map(|_| ());
    save_and_reopen(&env, &schema, &path, s.doc(), "Renamed onto shop").expect("the project opens again after er.schema.rename");
    let e = renamed.expect_err("a schema renamed onto shop is refused");
    assert!(e.to_string().contains("there is a schema named shop already"), "{e}");
    // Distinct names, a schema's own name in another case, and a table and a column named like
    // their schema save and open again.
    run(&mut s, "er.schema.rename", json!({ "schema": billing, "name": "Billing" }));
    let table = run(&mut s, "er.entity.add", json!({ "schema": billing, "name": "billing" }));
    run(&mut s, "er.attribute.add", json!({ "entity": table, "name": "Billing", "type": "TEXT" }));
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Distinct schemas").expect("distinct schemas open");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema));
}

/// A saved project a command is tried on that would make a second of what may exist once (AR-1000).
struct Once<'a> {
    env: &'a Env,
    schema: &'a ModelSchema,
    path: PathBuf,
}

impl<'a> Once<'a> {
    /// A saved project of its own, named `name`.
    fn new(env: &'a Env, schema: &'a ModelSchema, name: &str) -> Once<'a> {
        let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), name, "test", &timestamp(1_761_670_800)).unwrap();
        let path = project.path().to_path_buf();
        project.close().unwrap();
        Once { env, schema, path }
    }

    /// Runs `cmd` with `p` on `s`, saves whatever it left and opens it again, then holds it to the
    /// refusal. `s` has a change to save before it.
    fn refused(&self, s: &mut Session, cmd: &str, p: Json, words: &str) {
        let done = s.execute(cmd, &p).map(|_| ());
        save_and_reopen(self.env, self.schema, &self.path, s.doc(), cmd).unwrap_or_else(|e| panic!("the project does not open after {cmd} {p}: {e}"));
        let Err(e) = done else { panic!("{cmd} {p} is refused") };
        assert!(e.to_string().contains(words), "{cmd} {p}: {e}");
    }
}

/// A UML project with the package Sales and the class Order in it: the session and both ids.
fn sales() -> (Session, String, String) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    (s, sales, order)
}

/// AR-1000: an operation given the parameters É and é was made and saved, but its project was
/// refused as it opened, which ignores the case of every letter and not only of A to Z.
#[test]
fn parameters_named_alike_in_any_letter_are_refused_and_the_project_opens_again() {
    let (env, schema) = (Env::new("parameters"), schema());
    let once = Once::new(&env, &schema, "Parameters");
    let (mut s, _, order) = sales();
    let twice = json!([{ "name": "É" }, { "name": "é" }]);
    once.refused(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "parameters": twice }), "two parameters are named é");
    let pay = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "parameters": [{ "name": "É" }, { "name": "e" }] }));
    once.refused(&mut s, "uml.operation.set", json!({ "operation": pay, "name": "pay", "parameters": twice }), "two parameters are named é");
}

/// AR-1000: the first use of a built-in type made the package Types beside a profile named types,
/// which is a package too, and the project was refused as it opened. Once the profile is renamed
/// the type is made.
#[test]
fn a_built_in_type_is_refused_beside_a_profile_named_types_and_the_project_opens_again() {
    let (env, schema) = (Env::new("types-profile"), schema());
    let once = Once::new(&env, &schema, "Types");
    let (mut s, _, order) = sales();
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "types" }));
    let typed = json!({ "class": order, "name": "total", "type": "Integer" });
    once.refused(&mut s, "uml.attribute.add", typed.clone(), "the root package holds a profile named types");
    let pay = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay" }));
    let returns = json!({ "operation": pay, "name": "pay", "returns": "Integer" });
    once.refused(&mut s, "uml.operation.set", returns, "the root package holds a profile named types");
    run(&mut s, "uml.profile.rename", json!({ "profile": profile, "name": "Audit" }));
    run(&mut s, "uml.attribute.add", typed);
    save_and_reopen(&env, &schema, &once.path, s.doc(), "Typed").expect("the project opens with the type made");
}

/// AR-1000: `diagram.connect` with no element joined a note a second time to what it is linked to,
/// from either end, which a diagram holds once and `diagram.link-note` refuses.
#[test]
fn a_note_connected_twice_to_one_element_is_refused_and_saved_linked_once() {
    let (env, schema) = (Env::new("note-links"), schema());
    let once = Once::new(&env, &schema, "Notes");
    let (mut s, sales, order) = sales();
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": order, "x": 0, "y": 0 }));
    let note = run(&mut s, "diagram.note", json!({ "diagram": d, "text": "paid first", "x": 300, "y": 0 }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "source": node, "target": note }));
    once.refused(&mut s, "diagram.connect", json!({ "diagram": d, "source": note, "target": node }), "the note is linked to it already");
    run(&mut s, "uml.class.rename", json!({ "class": order, "name": "Purchase" }));
    once.refused(&mut s, "diagram.connect", json!({ "diagram": d, "source": node, "target": note }), "the note is linked to it already");
    let back = save_after(&once, &mut s, &order);
    let links = back.doc().alive().filter(|o| back.doc().class_of(*o).ok() == Some(archforge_diagram::EDGE)).count();
    assert_eq!(links, 1, "the note is linked once");
}

/// `s` saved after one more change, a rename of the class `class`, and opened again.
fn save_after(once: &Once<'_>, s: &mut Session, class: &str) -> Session {
    run(s, "uml.class.rename", json!({ "class": class, "name": "Last" }));
    save_and_reopen(once.env, once.schema, &once.path, s.doc(), "Last").unwrap()
}

/// AR-1000: packages removed together handed up to one package what each held, two classes named
/// alike among it, as each was held only against what the package above it had; the project was
/// refused as it opened. So it was of packages beside each other and of one inside the other.
#[test]
fn packages_removed_together_never_hand_up_two_of_one_name() {
    let (env, schema) = (Env::new("handed-up"), schema());
    let once = Once::new(&env, &schema, "Handed");
    let (mut s, sales, _) = sales();
    let billing = run(&mut s, "uml.package.add", json!({ "parent": sales, "name": "Billing" }));
    let audit = run(&mut s, "uml.package.add", json!({ "parent": sales, "name": "Audit" }));
    run(&mut s, "uml.class.add", json!({ "package": billing, "name": "Étage" }));
    let other = run(&mut s, "uml.class.add", json!({ "package": audit, "name": "étage" }));
    once.refused(
        &mut s,
        "element.remove",
        json!({ "ids": [billing, audit] }),
        "Sales would take a class named Étage and a class named étage at once",
    );
    run(&mut s, "uml.package.move", json!({ "package": audit, "to": billing }));
    once.refused(
        &mut s,
        "element.remove",
        json!({ "ids": [billing, audit] }),
        "Sales would take a class named Étage and a class named étage at once",
    );
    // What an inner package holds is held against the package it ends up in, not the one that goes.
    run(&mut s, "uml.class.rename", json!({ "class": other, "name": "ORDER" }));
    once.refused(&mut s, "element.remove", json!({ "ids": [audit, billing] }), "Sales has a class named Order already");
    // Named apart, both go and what they held is in Sales.
    run(&mut s, "uml.class.rename", json!({ "class": other, "name": "Report" }));
    run(&mut s, "element.remove", json!({ "ids": [audit, billing] }));
    let back = save_and_reopen(&env, &schema, &once.path, s.doc(), "Removed").expect("the project opens without them");
    let home = back.doc().by_uuid(Uuid::parse(&sales).unwrap()).unwrap();
    assert_eq!(archforge_uml::commands::classes(back.doc(), home).len(), 3, "Order, Étage and Report");
}

/// AR-1001: a model may nest 256 levels deep. Each command that adds an element deeper, or moves one
/// whose contents would lie deeper, was let through, and the project was refused as it opened.
#[test]
fn a_model_nested_too_deep_is_refused_and_the_project_opens_again() {
    let (env, schema) = (Env::new("nested"), schema());
    let once = Once::new(&env, &schema, "Nested");
    let mut s = archforge_notations::NOTATIONS.new_project_session("Nested", ids(0)).unwrap();
    let chain = |s: &mut Session, name: &str, levels: usize| -> Vec<String> {
        let mut made: Vec<String> = Vec::new();
        for n in 1..=levels {
            let parent = made.last().map(String::as_str).unwrap_or_default();
            made.push(run(s, "uml.package.add", json!({ "parent": parent, "name": format!("{name}{n}") })));
        }
        made
    };
    // The project's root and the model in it are above the first.
    let deep = chain(&mut s, "P", 255);
    let (last, above) = (&deep[254], &deep[253]);
    let words = "an element would lie more than 256 levels deep, and the project would not open again";
    // Nothing goes into the deepest package, whatever it is, on its own or in one batch.
    once.refused(&mut s, "uml.package.add", json!({ "parent": last, "name": "Deeper" }), words);
    run(&mut s, "uml.package.rename", json!({ "package": last, "name": "Last" }));
    once.refused(&mut s, "uml.class.add", json!({ "package": last, "name": "Deeper" }), words);
    run(&mut s, "uml.package.rename", json!({ "package": last, "name": "Deepest" }));
    let batch = s.batch("Add two", |b| {
        b.execute("uml.package.add", &json!({ "name": "Beside" }))?;
        b.execute("uml.package.add", &json!({ "parent": last, "name": "Deeper" })).map(|_| ())
    });
    assert!(batch.is_err_and(|e| e.to_string().contains(words)), "a batch is held to the same");
    // A class goes in where there is a level left, and takes nothing itself.
    let order = run(&mut s, "uml.class.add", json!({ "package": above, "name": "Order" }));
    once.refused(&mut s, "uml.nested.add", json!({ "owner": order, "kind": "class", "name": "Line" }), words);
    run(&mut s, "uml.class.rename", json!({ "class": order, "name": "Invoice" }));
    once.refused(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total" }), words);
    // An attribute on the last level takes no multiplicity, which would lie in it.
    let invoice = run(&mut s, "uml.class.add", json!({ "package": deep[252], "name": "Order" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": invoice, "name": "total" }));
    once.refused(&mut s, "uml.attribute.set", json!({ "attribute": total, "multiplicity": "0..5" }), words);
    // What is moved is held to the limit with all it holds: a package of three levels, and a class
    // with a member.
    let moved = chain(&mut s, "M", 3);
    once.refused(&mut s, "uml.package.move", json!({ "package": moved[0], "to": deep[252] }), words);
    let line = run(&mut s, "uml.class.add", json!({ "package": moved[0], "name": "Line" }));
    run(&mut s, "uml.attribute.add", json!({ "class": line, "name": "count" }));
    once.refused(&mut s, "uml.classifier.set-owner", json!({ "classifier": line, "owner": order }), words);
    // One level up there is room for all three.
    run(&mut s, "uml.package.move", json!({ "package": moved[0], "to": deep[251] }));
    save_and_reopen(&env, &schema, &once.path, s.doc(), "Moved").expect("a model of 256 levels opens");
}

/// AR-209, found beside it: a domain given two checks whose names differed only in case saved, but
/// the check as it opened refused it. As SQL names a domain's constraints once, the commands refuse
/// them, and a domain whose checks are named apart opens again.
#[test]
fn a_domain_with_two_checks_named_alike_is_refused_and_one_named_apart_opens_again() {
    let env = Env::new("domain-checks");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Checks", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let mut s = model();
    let shop = s.doc().alive().find(|o| s.doc().class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap();
    let shop = s.doc().uuid(shop).unwrap().to_string();
    let twice = json!([{ "expression": "VALUE > 0", "name": "positive" }, { "expression": "VALUE < 100", "name": "Positive" }]);
    let added = s.execute("er.domain.add", &json!({ "schema": shop, "name": "amount", "base_type": "INTEGER", "checks": twice })).map(|_| ());
    save_and_reopen(&env, &schema, &path, s.doc(), "Checks named alike").expect("the project opens again after er.domain.add");
    let e = added.expect_err("two checks named alike are refused");
    assert!(e.to_string().contains("two checks are named Positive"), "{e}");
    let apart = json!([{ "expression": "VALUE > 0", "name": "positive" }, { "expression": "VALUE < 100", "name": "small" }]);
    let amount = run(&mut s, "er.domain.add", json!({ "schema": shop, "name": "amount", "base_type": "INTEGER", "checks": apart }));
    let set = s.execute("er.domain.set", &json!({ "domain": amount, "name": "amount", "base_type": "INTEGER", "checks": twice })).map(|_| ());
    let back = save_and_reopen(&env, &schema, &path, s.doc(), "Checks named apart").expect("the project opens again after er.domain.set");
    let e = set.expect_err("checks set alike are refused");
    assert!(e.to_string().contains("two checks are named Positive"), "{e}");
    assert_eq!(rows_of(back.doc(), &schema), rows_of(s.doc(), &schema), "the checks named apart come back");
}

/// A template's parameters (AR-130), with their kinds, constraint, default and order, and a member
/// typed by one, are saved in the project's existing tables and come back as written after the
/// project is closed and opened again: no table or column is added for them, and the signature's
/// parameter list is read back once, not twice.
#[test]
fn template_parameters_are_saved_and_opened_again() {
    let env = Env::new("templates");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Shop", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let entity = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Entity" }));
    let repo = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Repository" }));
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": repo, "name": "T", "constraint": entity, "default": entity }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": repo, "name": "Key", "kind": "data-type", "default": "Integer", "at": 0 }));
    let element = s.execute("uml.template-parameter.list", &json!({ "classifier": repo })).unwrap().value["parameters"][1]["element"]
        .as_str()
        .unwrap()
        .to_string();
    run(&mut s, "uml.attribute.add", json!({ "class": repo, "name": "items", "type": element, "multiplicity": "*" }));
    let written = rows_of(s.doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    project.commit("Templates").unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let again = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    again.prepare_model(&schema).unwrap();
    let read = again.read_model(&schema).unwrap();
    assert_eq!(read, written, "the rows come back as written");
    let mut session = archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 41)).unwrap();
    assert_eq!(rows_of(session.doc(), &schema), written, "read into a model, the same rows again");
    let st = session.doc();
    let r = st.by_uuid(Uuid::parse(&repo).unwrap()).unwrap();
    assert_eq!(archforge_uml::templates::signature_rows(st, r), ["Key : DataType = Integer", "T : Class > Entity = Entity"]);
    let listed = session.execute("uml.template-parameter.list", &json!({ "classifier": repo })).unwrap().value;
    assert_eq!(listed["parameters"][1]["id"], json!(t), "the parameter keeps its id");
    let card = session.execute("uml.class.get", &json!({ "class": repo })).unwrap().value;
    assert_eq!(card["attributes"][0]["type"]["id"], json!(element), "the member keeps its type");
    again.close().unwrap();
}

/// A template binding (AR-131), its substitutions and its line with its label, are saved in the
/// project's existing tables and come back as written after the project is closed and opened
/// again: no table or column is added for them, and the binding reads the same.
#[test]
fn template_bindings_are_saved_and_opened_again() {
    let env = Env::new("bindings");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Shop", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let repo = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Repository" }));
    let bound = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "OrderRepository" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": repo, "name": "T" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": repo, "name": "Key", "kind": "data-type", "default": "Integer" }));
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": bound, "template": repo, "arguments": { "T": order, "Key": "String" } }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let from = run(&mut s, "diagram.place", json!({ "diagram": d, "element": bound, "x": 0, "y": 300 }));
    let to = run(&mut s, "diagram.place", json!({ "diagram": d, "element": repo, "x": 400, "y": 0 }));
    let e = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": b, "source": from, "target": to }));
    run(&mut s, "diagram.label", json!({ "edge": e, "kind": "name", "at": "middle" }));
    let before = s.execute("uml.template-binding.list", &json!({ "classifier": bound })).unwrap().value;
    let written = rows_of(s.doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    project.commit("Bindings").unwrap();
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let again = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    again.prepare_model(&schema).unwrap();
    let read = again.read_model(&schema).unwrap();
    assert_eq!(read, written, "the rows come back as written");
    let mut session = archforge_notations::NOTATIONS.session_from_rows(&read, ids(1 << 41)).unwrap();
    assert_eq!(rows_of(session.doc(), &schema), written, "read into a model, the same rows again");
    assert_eq!(session.execute("uml.template-binding.list", &json!({ "classifier": bound })).unwrap().value, before);
    let st = session.doc();
    let binding = st.by_uuid(Uuid::parse(&b).unwrap()).unwrap();
    assert_eq!(archforge_uml::bindings::label(st, binding), "«bind» <T -> Order, Key -> String>");
    assert_eq!(archforge_diagram::views_of(st, binding).1.len(), 1, "its line");
    again.close().unwrap();
}

/// AR-586: a version opened to be looked at reports the default-diagram problems stored in that
/// revision, not those of the work, and opens as it was saved; reading it changes nothing.
#[test]
fn a_version_reports_the_binding_problems_it_was_saved_with() {
    let env = Env::new("defaults");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Defaults", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Defaults", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let sound = rows_of(s.doc(), &schema);
    // A second binding of Sales, as no command makes one: two defaults.
    let mut st = archforge_notations::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &sound, schema.tables(), &schema.junctions()).unwrap();
    let [binding] = archforge_diagram::defaults::bindings(&st)[..] else { panic!("Sales's diagram is bound") };
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let twin = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    for prop in [OWNER_ELEMENT, DEFAULT_DIAGRAM] {
        let end = st.get(binding, prop).unwrap();
        st.set(twin, prop, end).unwrap();
    }
    st.push(model, archforge_core::model::MEMBER, Value::Ref(twin)).unwrap();
    let duplicated = rows_of(&st, &schema);
    project.write_model(&schema, &duplicated).unwrap();
    assert!(project.commit("Two defaults").unwrap());
    let version = head_of(&project);
    project.write_model(&schema, &sound).unwrap();
    assert!(project.commit("One default").unwrap());

    let before = untouched(&project);
    let problems = |read: &rows::Rows, rows: &rows::Rows| {
        let mut opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(read, ids(1 << 41), |_| {}).unwrap();
        opened.session.set_read_only(true).unwrap();
        let st = opened.session.doc();
        assert_eq!(&rows_of(st, &schema), rows, "opened as it was saved");
        opened.problems.iter().map(|p| (p.owner.map(|o| archforge_core::name_of(st, o)), p.message.clone())).collect::<Vec<_>>()
    };
    let duplicate = archforge_uml::defaults::BindingProblem::Duplicate(Vec::new()).to_string();
    assert_eq!(problems(&project.read_model_at(&schema, &version).unwrap(), &duplicated), [(Some("Sales".to_string()), duplicate)]);
    assert_eq!(problems(&project.read_model(&schema).unwrap(), &sound), [], "the work's own bindings are sound");
    assert_eq!(untouched(&project), before, "reading and opening a version change nothing");
    project.close().unwrap();
}

/// A version saved before Orders moved, read through Dolt, keeps Orders in Sales with its one
/// appearance, while the work has moved it into Billing and placed it on Billing's diagram;
/// compared, the two show the move in the model and the placement in the diagrams. Reading
/// changes nothing (Decision 26, AR-573).
#[test]
fn a_version_from_before_a_package_move_keeps_its_owner_and_appearances() {
    let env = Env::new("moved");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Moved", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Moved", ids(0)).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let mut diagram =
        |of: &str, name: &str| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name }));
    let (sales_d, billing_d) = (diagram(&sales, "Sales"), diagram(&billing, "Billing"));
    let shown = run(&mut s, "diagram.place", json!({ "diagram": sales_d, "element": orders, "x": 40, "y": 60 }));
    let saved = rows_of(s.doc(), &schema);
    project.write_model(&schema, &saved).unwrap();
    assert!(project.commit("Before the move").unwrap());
    let version = head_of(&project);
    run(&mut s, "uml.package.move", json!({ "package": orders, "to": billing }));
    let placed = run(&mut s, "diagram.place", json!({ "diagram": billing_d, "element": orders, "x": 300, "y": 40 }));
    let work = rows_of(s.doc(), &schema);
    project.write_model(&schema, &work).unwrap();

    let before = untouched(&project);
    let (then, now) = (project.read_model_at(&schema, &version).unwrap(), project.read_model(&schema).unwrap());
    // Its owner, and each appearance as its node and the diagram holding it, in id order.
    let read = |rows: &rows::Rows| {
        let mut st = archforge_notations::NOTATIONS.store(ids(1 << 40)).unwrap();
        rows::restore(&mut st, rows, schema.tables(), &schema.junctions()).unwrap();
        let package = st.by_uuid(Uuid::parse(&orders).unwrap()).unwrap();
        let owner = archforge_uml::commands::package_of(&st, package).map(|p| archforge_core::name_of(&st, p));
        let at = |n| [n, archforge_diagram::diagram_of(&st, n).unwrap()].map(|o| st.uuid(o).unwrap().to_string());
        let mut nodes: Vec<_> = archforge_diagram::views_of(&st, package).2.into_iter().map(at).collect();
        nodes.sort();
        (rows_of(&st, &schema), owner, nodes)
    };
    assert_eq!(read(&then), (saved, Some("Sales".into()), vec![[shown.clone(), sales_d.clone()]]), "the version as it was saved");
    assert_eq!(read(&now), (work, Some("Billing".into()), vec![[shown, sales_d], [placed.clone(), billing_d]]), "the work moved and placed");
    let found = archforge_notations::differences::classified(&archforge_notations::NOTATIONS, &then, &now, |_| {}).unwrap();
    let areas: Vec<_> = found.iter().map(|d| (d.id.to_string(), d.area, d.kind)).collect();
    use archforge_notations::differences::{Area, ChangeKind};
    assert_eq!(
        areas,
        [(sales, Area::Model, ChangeKind::Changed), (billing, Area::Model, ChangeKind::Changed), (placed, Area::Diagram, ChangeKind::Added)]
    );
    assert_eq!(untouched(&project), before, "reading a version and the work changes nothing");
    project.close().unwrap();
}

/// Every column that holds an element's id, a list's owner and entries among them, refers to the
/// table of the elements, in every table of the app's notations: told by the tables' own
/// description of what they store, with no exception. That each of these is a foreign key in the
/// database is the project store's own (archforge-project's tests).
#[test]
fn every_reference_to_an_element_is_held() {
    let schema = schema();
    let mut expected = BTreeSet::new();
    for t in schema.tables() {
        expected.extend(t.columns.iter().filter(|c| c.prop.is_some() && c.sql.starts_with("BINARY(16)")).map(|c| (t.name, c.name)));
    }
    let single = expected.len();
    // A list of parts has no table: each part's own row says where it is, and names its owner.
    let universe = archforge_notations::NOTATIONS.universe().unwrap();
    for j in schema.junctions().iter().filter(|j| !universe.prop(j.prop).unwrap().is_composite) {
        expected.insert((j.name, "owner"));
        if j.reference {
            expected.insert((j.name, "value"));
        }
    }
    assert!(single > 0 && expected.contains(&("core_tag_element", "value")), "the entries of a tag among them");
    expected.extend([("model_part", "owner"), ("model_order", "owner"), ("model_anchor", "id"), ("model_rest", "part")]);
    assert_eq!(schema.references().collect::<BTreeSet<_>>(), expected);
}

/// The values of `kind` a project keeps, the hard ones first.
fn values_of(kind: &DataKind) -> Vec<Value> {
    let text = |t: &str| Value::Str(t.into());
    match kind {
        DataKind::Boolean => vec![Value::Bool(true), Value::Bool(false)],
        DataKind::Integer => vec![Value::Int(i64::MIN), Value::Int(i64::MAX), Value::Int(-1), Value::Int(7)],
        DataKind::Real => [0.1 + 0.2, f64::MAX, 5e-324, -0.0, 1e23, -123_456_789.123_456_78].map(Value::Real).into(),
        DataKind::String => {
            let long = "顧".repeat(20_000);
            [" Ünï 'q' \"d\" `b` \\ \\n %_ ", "", "a\r\n\tb\u{1}\u{7f}", "e\u{301} é 👩‍💻 \u{feff}", "NULL", "0x41", &long].map(text).into()
        }
        DataKind::UnlimitedNatural => vec![Value::Unlimited(None), Value::Unlimited(Some(0)), Value::Unlimited(Some(i64::MAX as u64))],
        DataKind::Enumeration(all) => (0..all.len() as u32).rev().map(Value::Enum).collect(),
    }
}

/// An object of every class, and in it a value of every single property and two in every list, each another
/// object where it is one. Whether it means anything together is not asked: this is what a project can keep. It
/// keeps an element in one list of parts, so what would stand in a second one is left out. A list that no command
/// writes has no rule, which a test must not write; here it is given the one it has all the same. The ids count
/// down, so that no list has its entries in the order of their ids, in which one without an order is read back.
fn full() -> Store {
    let mut left = 1 << 40;
    let down = move || {
        left -= 1;
        ids(left)()
    };
    let st = archforge_notations::NOTATIONS.store(Box::new(down)).unwrap();
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let universe = st.universe().clone();
    let given = st.rules().clone();
    let bare = junctions.iter().map(|j| j.prop).filter(|list| !given.given(*list)).map(|list| (list, list));
    let mut st = st.with_rules(std::sync::Arc::new((*given).clone().sharing(bare)));
    let all: Vec<_> = tables.iter().map(|t| st.create(t.class).unwrap()).collect();
    let mut turn = 0;
    for (t, &o) in tables.iter().zip(&all) {
        let info = universe.info(t.class).unwrap();
        for &at in &info.stored {
            let prop = universe.prop(at).unwrap();
            let of_parts = |p: archforge_mof::PropId| universe.prop(p).unwrap().is_composite;
            let twice = prop.is_composite && info.subsetted.get(&at).is_some_and(|others| others.iter().any(|p| of_parts(*p)));
            if twice || prop.opposite.is_some_and(of_parts) && st.container(o).unwrap().is_some() {
                continue;
            }
            // One that has a value to begin with gets another.
            let mut given = 0;
            for Table { class, .. } in tables.iter().chain(&tables) {
                let value = match prop.ty {
                    TypeRef::Data(d) => {
                        let values = values_of(&universe.data_type(d).unwrap().kind);
                        turn += 1;
                        values[turn % values.len()].clone()
                    }
                    _ if !universe.conforms(*class, prop.ty) => continue,
                    _ => Value::Ref(st.create(*class).unwrap()),
                };
                // One that does not go there leaves everything as it was.
                given += usize::from(if prop.is_many() { st.push(o, at, value).is_ok() } else { st.set(o, at, value).is_ok() });
                if given == if prop.is_many() { 2 } else { 1 } {
                    break;
                }
            }
            // An extension has its one own end in a column, so none goes to the list of those.
            let none = t.class == archforge_uml::EXTENSION && at == archforge_uml::association::NAVIGABLE_OWNED_END;
            assert!(none || given > 0, "{} {}", t.name, universe.prop_name(at));
        }
    }
    st
}

/// A model is the same once it was written and read back, whatever it holds: values of every kind, and lists in
/// their order. So the comparison that tells whether a branch has the work that waits takes no work for other work.
#[test]
fn a_model_with_every_value_and_list_is_the_same_once_it_is_read_back() {
    let env = Env::new("same");
    let schema = schema();
    let rows = rows_of(&full(), &schema);
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Same", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &rows).unwrap();
    let read = project.read_model(&schema).unwrap();
    let compared = |one, other| archforge_mof::compare::compare(one, other, schema.tables(), &schema.junctions(), usize::MAX).unwrap();
    assert!(archforge::same_model(&rows, &read), "{:?}", compared(&rows, &read));
    project.close().unwrap();
}

/// A project of its own named `name`, `base` saved in it as its first version.
fn project_of(env: &Env, schema: &ModelSchema, name: &str, base: &rows::Rows) -> Project {
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), name, "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(schema).unwrap();
    project.write_model(schema, base).unwrap();
    assert!(project.commit("Base").unwrap());
    project
}

/// The elements the merge tests change, by the names they go by here.
type Named = BTreeMap<&'static str, String>;

/// A change a branch makes: a command and what it takes.
type Edit = (&'static str, Json);

/// The model two branches of the merge tests start from: packages with classes, an object with a
/// value, diagrams with and without a type (every type has a diagram of its own beside), a note, a
/// profile, a template, and a schema of tables.
fn workshop() -> (Session, Named) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Workshop", ids(0)).unwrap();
    let mut o = Named::new();
    let top = run(&mut s, "uml.package.add", json!({ "name": "Top" }));
    for name in ["P", "Q", "R"] {
        o.insert(name, run(&mut s, "uml.package.add", json!({ "parent": top, "name": name })));
    }
    for name in ["A", "B", "C", "D"] {
        o.insert(name, run(&mut s, "uml.class.add", json!({ "package": o["P"], "name": name })));
    }
    o.insert("Moves", run(&mut s, "uml.class.add", json!({ "package": o["R"], "name": "Moves" })));
    o.insert("Face", run(&mut s, "uml.interface.add", json!({ "package": o["R"], "name": "Face" })));
    o.insert("Template", run(&mut s, "uml.class.add", json!({ "package": o["R"], "name": "Template" })));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": o["Template"], "name": "T", "kind": "class" }));
    for name in ["age", "height"] {
        run(&mut s, "uml.attribute.add", json!({ "class": o["A"], "name": name, "type": "Integer" }));
    }
    // A template of two parameters, by the names T and V.
    o.insert("Pair", run(&mut s, "uml.class.add", json!({ "package": o["R"], "name": "Pair" })));
    for name in ["T", "V"] {
        o.insert(name, run(&mut s, "uml.template-parameter.add", json!({ "classifier": o["Pair"], "name": name, "kind": "class" })));
    }
    o.insert("don", run(&mut s, "uml.object.add", json!({ "package": o["R"], "name": "don", "classifiers": [o["A"]] })));
    run(&mut s, "uml.slot.set", json!({ "object": o["don"], "feature": "age", "values": ["42"] }));
    let structure = archforge_uml::STRUCTURE_DIAGRAM;
    for (name, ty) in [("Classes", "class"), ("Typed", "class"), ("Packages", "package"), ("Objects", "object")] {
        o.insert(name, run(&mut s, "diagram.add", json!({ "kind": structure, "element": top, "name": name, "type": ty })));
    }
    o.insert("Untyped", run(&mut s, "diagram.add", json!({ "kind": structure, "element": top, "name": "Untyped" })));
    for (name, element, x) in [("seen don", "don", 0), ("seen A", "A", 400), ("seen B", "B", 800)] {
        o.insert(name, run(&mut s, "diagram.place", json!({ "diagram": o["Objects"], "element": o[element], "x": x })));
    }
    o.insert("knows", run(&mut s, "uml.association.add", json!({ "from": o["A"], "to": o["B"], "name": "knows" })));
    o.insert("note", run(&mut s, "diagram.note", json!({ "diagram": o["Objects"], "text": "Look" })));
    for name in ["Applied", "Other"] {
        o.insert(name, run(&mut s, "uml.profile.add", json!({ "name": name })));
    }
    o.insert("Entity", run(&mut s, "uml.stereotype.add", json!({ "profile": o["Applied"], "name": "Entity", "extends": ["Class"] })));
    run(&mut s, "uml.profile.apply", json!({ "package": top, "profile": o["Applied"] }));
    let schema = run(&mut s, "er.schema.add", json!({ "name": "shop" }));
    o.insert("shop", schema.clone());
    for (table, key, column) in [("t1", "t1 key", "t1 more"), ("t2", "t2 key", "t2 more"), ("t3", "t3 key", "t3 more")] {
        o.insert(table, run(&mut s, "er.entity.add", json!({ "schema": schema, "name": table })));
        o.insert(key, run(&mut s, "er.attribute.add", json!({ "entity": o[table], "name": "id", "type": "BIGINT", "primary_key": true })));
        o.insert(column, run(&mut s, "er.attribute.add", json!({ "entity": o[table], "name": "more", "type": "TEXT" })));
    }
    (s, o)
}

/// Makes `edits` on `s`.
fn make(s: &mut Session, edits: &[Edit]) {
    edits.iter().for_each(|edit| _ = made(s, edit));
}

/// Makes the edit, a package command and a reconnect with the revision it is made at: the id it
/// answers, empty when it answers none.
fn made(s: &mut Session, (command, p): &Edit) -> String {
    let mut p = p.clone();
    if command.starts_with("uml.package-") || *command == "uml.relationship.reconnect" {
        p["expected_revision"] = json!({ "history": s.history(), "revision": s.revision() });
    }
    run(s, command, p)
}

/// The tables that stop a merge of `from` into `into`: those whose rows conflict, and those the
/// merge would leave with a reference to no element. None when it goes through. The branches stay as
/// they are.
fn stops(project: &Project, into: &str, from: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{into}`")).unwrap();
    c.query_drop("SET autocommit = 0").unwrap();
    c.query_drop(format!("CALL DOLT_MERGE('--no-commit', '{from}')")).unwrap();
    let conflicts = c.query("SELECT `table` FROM dolt_conflicts").unwrap().into_iter().collect();
    let missing = c.query("SELECT `table` FROM dolt_constraint_violations").unwrap().into_iter().collect();
    c.query_drop("ROLLBACK").unwrap();
    (conflicts, missing)
}

/// What is claimed on `branch`, each claim with the element that has it.
fn claims_on(project: &Project, branch: &str) -> BTreeMap<Vec<u8>, Uuid> {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{branch}`")).unwrap();
    let rows: Vec<(Vec<u8>, Vec<u8>)> = c.query("SELECT claim, part FROM model_claim").unwrap();
    rows.into_iter().map(|(claim, part)| (claim, Uuid(part.try_into().unwrap()))).collect()
}

/// The model's rows on `branch`.
fn rows_on(project: &Project, schema: &ModelSchema, branch: &str) -> rows::Rows {
    project.set_current_branch(SafeBranch::found(branch).unwrap());
    let rows = project.read_model(schema).unwrap();
    project.set_current_branch(SafeBranch::default());
    rows
}

/// What Archforge says of the merges `branch` comes from, before it reads it.
fn judged(project: &Project, schema: &ModelSchema, branch: &str) -> Result<archforge_project::Looked, archforge_project::Error> {
    project.check_history(&SafeBranch::found(branch).unwrap(), schema)
}

/// Whether what Dolt said of a merge, `why`, is that the two do not go together. Any other error says
/// nothing of them.
fn refuses(why: &str) -> bool {
    why.contains("conflict") || why.contains("constraint violation")
}

/// Merges `from` into a copy of `into`, so both branches stay as they are: the merged rows, or
/// Dolt's refusal, which changed nothing, or Archforge's, which changes nothing either.
fn merged(project: &Project, schema: &ModelSchema, into: &str, from: &str) -> Result<rows::Rows, String> {
    let copy = format!("{into}-takes-{from}");
    project.run_on_branch(into, &format!("CALL DOLT_BRANCH('{copy}', '{into}')")).unwrap();
    let as_it_is = || (state_of(project, &copy), rows_on(project, schema, &copy));
    let before = as_it_is();
    let merged = project.run_on_branch(&copy, &format!("CALL DOLT_MERGE('--author', 'Test <test@example.invalid>', '-m', 'Merged', '{from}')"));
    if let Err(why) = &merged {
        assert!(refuses(why), "the merge of {from} into {into} failed: {why}");
        assert!(as_it_is() == before, "the refused merge of {from} into {into} changed something");
    }
    merged?;
    let (made, sides) = (state_of(project, &copy), [into, from].map(|side| state_of(project, side)));
    match judged(project, schema, &copy) {
        Ok(_) => Ok(rows_on(project, schema, &copy)),
        Err(refused @ archforge_project::Error::BadMerge { .. }) => {
            assert!(state_of(project, &copy) == made, "the judging of {from} into {into} changed something");
            assert!([into, from].map(|side| state_of(project, side)) == sides, "{into} or {from} changed");
            Err(refused.to_string())
        }
        Err(e) => panic!("the merge of {from} into {into} was not judged: {e}"),
    }
}

/// Pairs of branches that Dolt merged into a project Archforge did not open, or with something
/// missing: one takes away what the other refers to. Each is refused in both directions because a
/// reference would name no element, and no list both branches wrote to stops it: without the
/// references it would go through. (A diagram's other type is its claim's to refuse as well.)
#[test]
fn a_merge_that_would_leave_a_reference_to_no_element_is_refused() {
    let env = Env::new("merge-missing");
    let schema = schema();
    let (s, o) = workshop();
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Missing", &base);
    let remove = |what: &str| ("element.remove", json!({ "ids": [o[what]] }));
    let drop_diagram = |what: &str| ("diagram.remove", json!({ "diagram": o[what] }));
    let retype = |diagram: &str, ty: &str| ("diagram.set-type", json!({ "diagram": o[diagram], "type": ty }));
    let show_values = |diagram: &str| ("uml.stereotype.show-values", json!({ "diagram": o[diagram], "show": true }));
    let show_type = ("uml.slot.show-type", json!({ "diagram": o["Objects"], "object": o["don"], "feature": "age", "show": true }));
    let pairs: Vec<(&str, Edit, Vec<Edit>)> = vec![
        ("a class / placed on a diagram", remove("D"), vec![("diagram.place", json!({ "diagram": o["Classes"], "element": o["D"] }))]),
        ("a class / the type of an attribute", remove("D"), vec![("uml.attribute.add", json!({ "class": o["B"], "name": "d", "type": o["D"] }))]),
        ("a class / a generalization to it", remove("D"), vec![("uml.generalization.add", json!({ "specific": o["B"], "general": o["D"] }))]),
        (
            "a column / an index on it",
            ("er.attribute.remove", json!({ "attribute": o["t1 more"] })),
            vec![("er.index.add", json!({ "entity": o["t1"], "columns": [{ "attribute": o["t1 more"] }], "name": "ix" }))],
        ),
        ("a package / a class added into it", remove("Q"), vec![("uml.class.add", json!({ "package": o["Q"], "name": "New" }))]),
        ("a package / a class moved into it", remove("Q"), vec![("uml.class.move", json!({ "class": o["Moves"], "package": o["Q"] }))]),
        (
            "a package / a diagram of it",
            remove("Q"),
            vec![("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": o["Q"], "name": "Of Q" }))],
        ),
        ("a diagram / its first type", drop_diagram("Untyped"), vec![retype("Untyped", "package")]),
        ("a diagram / another type", drop_diagram("Typed"), vec![retype("Typed", "package")]),
        ("a diagram without a type / its stereotype values", drop_diagram("Untyped"), vec![show_values("Untyped")]),
        ("a diagram with a type / its stereotype values", drop_diagram("Typed"), vec![show_values("Typed")]),
        ("a value emptied / its type shown", ("uml.slot.clear", json!({ "object": o["don"], "feature": "age" })), vec![show_type.clone()]),
        ("an object / the type of its value shown", remove("don"), vec![show_type]),
    ];
    for ((n, (what, gone, refers)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let (one, other) = (format!("gone-{n}"), format!("refers-{n}"));
        edit_on_branch(&project, &schema, &one, &base, from, |s| make(s, std::slice::from_ref(gone)));
        edit_on_branch(&project, &schema, &other, &base, from + (1 << 10), |s| make(s, refers));
        for (into, from) in [(&one, &other), (&other, &one)] {
            let (conflicts, missing) = stops(&project, into, from);
            assert!(!missing.is_empty(), "{what}: {from} into {into}");
            assert!(conflicts.iter().all(|table| table == "model_claim"), "{what}: {from} into {into}: {conflicts:?} stop it too");
            merged(&project, &schema, into, from).expect_err(what);
        }
    }
    project.close().unwrap();
}

/// Pairs of branches that each make one of what may exist once. The claim stops the merge in both
/// directions: the two rows of one claim conflict, and no list both branches wrote to does, so
/// without the claim they would merge. A template's parameters and the columns of a key, which a
/// table takes over with its supertype, are decided as a whole, so two changes of them conflict there
/// as well.
#[test]
fn a_merge_that_would_leave_two_of_what_may_exist_once_is_refused() {
    let env = Env::new("merge-twice");
    let schema = schema();
    let (s, o) = workshop();
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Twice", &base);
    let rename = |class: &str, name: &str| ("uml.class.rename", json!({ "class": o[class], "name": name }));
    let class = |name: &str| ("uml.class.add", json!({ "package": o["P"], "name": name }));
    let parameter = |of: &str, name: &str| ("uml.template-parameter.set", json!({ "parameter": o[of], "name": name }));
    let add_parameter = |of: &str, name: &str, kind: &str| ("uml.template-parameter.add", json!({ "classifier": o[of], "name": name, "kind": kind }));
    let skill = |subject: Option<&str>, name: &str| {
        let mut p = json!({ "name": name, "description": "How", "body": "So." });
        if let Some(subject) = subject {
            p["subject"] = json!(o[subject]);
        }
        ("skill.add", p)
    };
    let check = |table: &str, name: &str| ("er.check.add", json!({ "entity": o[table], "expression": "more <> ''", "name": name }));
    let key =
        |command: &'static str, table: &str, column: &str, name: &str| (command, json!({ "entity": o[table], "columns": [o[column]], "name": name }));
    let index = ("er.index.add", json!({ "entity": o["t2"], "columns": [{ "attribute": o["t2 more"] }], "name": "RULE" }));
    let foreign = ("er.foreign-key.add", json!({ "entity": o["t2"], "references": o["t3"], "columns": [o["t2 key"]], "name": "Rule" }));
    let place = |element: &str, x: f64| ("diagram.place", json!({ "diagram": o["Classes"], "element": o[element], "x": x }));
    let retype = |diagram: &str, ty: &str| ("diagram.set-type", json!({ "diagram": o[diagram], "type": ty }));
    let supertype = |table: &str| ("er.generalization.add", json!({ "supertype": o[table], "subtype": o["t3"] }));
    let slot = ("uml.slot.set", json!({ "object": o["don"], "feature": "height", "values": ["180"] }));
    let link = ("diagram.link-note", json!({ "diagram": o["Objects"], "note": o["note"], "target": o["seen A"] }));
    let import = ("uml.package-import.add", json!({ "importing_package": o["P"], "imported_package": o["Q"], "visibility": "public" }));
    let bind = ("uml.template-binding.add", json!({ "bound": o["A"], "template": o["Template"], "arguments": { "T": o["B"] } }));
    let line = ("diagram.connect", json!({ "diagram": o["Objects"], "source": o["seen A"], "target": o["seen B"], "element": o["knows"] }));
    let twice = |edit: Edit| [edit.clone(), edit];
    // What there would be two of, the table of the first branch's, and what each branch does.
    let pairs: Vec<(&str, &str, [Edit; 2])> = vec![
        ("a name renamed to and added", "uml_class", [rename("A", "New"), class("New")]),
        ("a name renamed to and added in another case", "uml_class", [rename("A", "New"), class("NEW")]),
        ("a name two are renamed to", "uml_class", [rename("A", "New"), rename("B", "New")]),
        ("a name added", "uml_class", [class("New"), class("New")]),
        ("a template parameter's name renamed to and added", "uml_class", [parameter("T", "New"), add_parameter("Pair", "new", "interface")]),
        ("a template parameter's name two are renamed to", "uml_class", [parameter("T", "New"), parameter("V", "NEW")]),
        ("a template parameter's name added", "uml_class", [add_parameter("Pair", "New", "class"), add_parameter("Pair", "New", "data-type")]),
        ("a skill's name for one subject", "core_skill", [skill(Some("P"), "Naming"), skill(Some("P"), "naming")]),
        ("a skill's name for the model", "core_skill", [skill(None, "Naming"), skill(None, "naming")]),
        ("a check's name in two tables", "er_check_constraint", [check("t1", "rule"), check("t2", "Rule")]),
        ("a check's name an index has", "er_check_constraint", [check("t1", "rule"), index]),
        ("a unique constraint's name a foreign key has", "er_unique_constraint", [key("er.unique.add", "t1", "t1 more", "rule"), foreign]),
        ("a primary key's name a check has", "er_primary_key", [key("er.primary-key.set", "t1", "t1 key", "rule"), check("t2", "rule")]),
        ("an object's slot for a feature", "uml_slot", twice(slot)),
        ("an element shown on a diagram", "diagram_node", [place("C", 0.0), place("C", 300.0)]),
        ("a relationship's line on a diagram", "diagram_edge", twice(line)),
        ("a diagram's type, its first", "core_tag", [retype("Untyped", "class"), retype("Untyped", "package")]),
        ("a diagram's type, another", "core_tag", [retype("Typed", "object"), retype("Typed", "package")]),
        ("a table's supertype", "er_generalization", [supertype("t1"), supertype("t2")]),
        ("a generalization", "uml_generalization", twice(("uml.generalization.add", json!({ "specific": o["A"], "general": o["B"] })))),
        ("an interface realization", "uml_interface_realization", twice(("uml.realization.add", json!({ "class": o["A"], "interface": o["Face"] })))),
        ("a dependency", "uml_dependency", twice(("uml.dependency.add", json!({ "client": o["A"], "supplier": o["B"] })))),
        ("a package import", "uml_package_import", twice(import)),
        ("a package merge", "uml_package_merge", twice(("uml.package-merge.add", json!({ "receiving_package": o["P"], "merged_package": o["Q"] })))),
        ("a profile application", "uml_profile_application", twice(("uml.profile.apply", json!({ "package": o["P"], "profile": o["Other"] })))),
        ("a template binding", "uml_template_binding", twice(bind)),
        ("a stereotype on an element", "core_link", twice(("uml.stereotype.apply", json!({ "element": o["A"], "stereotype": o["Entity"] })))),
        ("a note's link to its target", "diagram_edge", twice(link)),
    ];
    for ((n, (what, table, edits)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let branches = [format!("one-{n}"), format!("other-{n}")];
        for ((branch, edit), from) in branches.iter().zip(edits).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        // The claim itself, as each branch stored it: one row, another element in it.
        let [ours, theirs] = [&branches[0], &branches[1]].map(|branch| claims_on(&project, branch));
        let mut rivals = ours.iter().filter(|(claim, part)| theirs.get(*claim).is_some_and(|other| other != *part));
        let first = rows_on(&project, &schema, &branches[0]);
        let at = schema.tables().iter().position(|t| t.name == *table).unwrap();
        let of_the_table = |part: &Uuid| first.tables[at].iter().any(|row| row[0] == rows::Cell::Id(*part));
        assert!(rivals.any(|(_, part)| of_the_table(part)), "{what}: no claim of a {table} is on both branches");
        for (into, from) in [(&branches[0], &branches[1]), (&branches[1], &branches[0])] {
            let (conflicts, _) = stops(&project, into, from);
            assert!(conflicts.contains("model_claim"), "{what}: {from} into {into}: {conflicts:?}");
            // A template's parameters and a primary key's columns are decided as a whole: the mark of the
            // list conflicts beside the claim, and what the two have at one position of it.
            let beside: &[&str] = match *what {
                "a template parameter's name added" => &["model_order", "uml_redefinable_template_signature_parameter"],
                "a table's supertype" => &["er_primary_key_column", "model_order"],
                _ if what.starts_with("a template parameter") => &["model_order"],
                _ => &[],
            };
            let expected: BTreeSet<String> = beside.iter().chain(&["model_claim"]).map(|table| table.to_string()).collect();
            assert_eq!(conflicts, expected, "{what}: {from} into {into}");
            merged(&project, &schema, into, from).expect_err(what);
        }
    }
    project.close().unwrap();
}

/// What may exist twice is not claimed: two diagrams of one name, elements of different kinds of
/// one name, one name in two packages or two templates' parameters, a parameter and a class of one
/// name, an element on two diagrams, and one element's relationships to two others.
#[test]
fn what_two_branches_may_both_make_is_claimed_by_neither() {
    let env = Env::new("merge-both");
    let schema = schema();
    let (s, o) = workshop();
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Both", &base);
    let diagram = ("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": o["P"], "name": "Again" }));
    let place = |on: &str| ("diagram.place", json!({ "diagram": o[on], "element": o["C"] }));
    let general = |to: &str| ("uml.generalization.add", json!({ "specific": o["A"], "general": o[to] }));
    let named = |command: &'static str, owner: &str, of: &str| (command, json!({ owner: o[of], "name": "More" }));
    let parameter = |of: &str| ("uml.template-parameter.add", json!({ "classifier": o[of], "name": "More", "kind": "class" }));
    let pairs: [(&str, [Edit; 2]); 7] = [
        ("one parameter name in two templates", [parameter("Pair"), parameter("Template")]),
        ("a parameter and a class beside its template of one name", [parameter("Pair"), named("uml.class.add", "package", "R")]),
        ("two diagrams of one name", [diagram.clone(), diagram]),
        ("an attribute and an operation of one name", [named("uml.attribute.add", "class", "B"), named("uml.operation.add", "class", "B")]),
        ("one name in two packages", [named("uml.class.add", "package", "P"), named("uml.class.add", "package", "Q")]),
        ("an element on two diagrams", [place("Classes"), place("Typed")]),
        ("two generalizations of one class", [general("B"), general("C")]),
    ];
    for ((n, (what, edits)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let branches = [format!("one-{n}"), format!("other-{n}")];
        for ((branch, edit), from) in branches.iter().zip(edits).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        let (conflicts, _) = stops(&project, &branches[0], &branches[1]);
        assert!(!conflicts.contains("model_claim"), "{what}: {conflicts:?}");
    }
    project.close().unwrap();
}

/// Merges `one` and `other` in both directions, each clean with one result, which opens.
fn merged_alike(project: &Project, schema: &ModelSchema, one: &str, other: &str) -> Session {
    let [rows, mirrored] = [(one, other), (other, one)].map(|(into, from)| merged(project, schema, into, from).unwrap());
    assert!(rows == mirrored, "both directions give the same rows");
    let opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&rows, ids(1 << 50), |_| {}).unwrap();
    assert_eq!(opened.problems, []);
    opened.session
}

/// A diagram removed, saved, brought back by undo and saved again is the same diagram: another
/// branch that gave it its first type, or another one, merges with it, and it keeps the type.
#[test]
fn a_diagram_whose_removal_was_undone_merges_with_the_type_another_branch_gave_it() {
    let env = Env::new("undone-removal");
    let schema = schema();
    let (s, o) = workshop();
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Undone", &base);
    for (diagram, from) in [("Untyped", 1 << 40), ("Typed", 1 << 41)] {
        let [undone, typed] = ["undone", "typed"].map(|branch| format!("{branch}-{}", diagram.to_lowercase()));
        edit_on_branch(&project, &schema, &undone, &base, from, |s| {
            make(s, &[("diagram.remove", json!({ "diagram": o[diagram] }))]);
            goes_to(&project, SafeBranch::typed(&undone).unwrap());
            project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
            assert!(project.commit("Removed").unwrap());
            s.undo().unwrap();
        });
        edit_on_branch(&project, &schema, &typed, &base, from + (1 << 20), |s| {
            make(s, &[("diagram.set-type", json!({ "diagram": o[diagram], "type": "package" }))]);
        });
        let mut opened = merged_alike(&project, &schema, &undone, &typed);
        let read = opened.execute("diagram.get", &json!({ "diagram": o[diagram] })).unwrap().value;
        assert_eq!((&read["name"], &read["type"]), (&json!(diagram), &json!("package")));
    }
    project.close().unwrap();
}

/// One branch swaps the names of two classes, the other gives a third class of the package another
/// name: nothing is claimed twice, whichever way they merge.
#[test]
fn swapped_names_merge_with_a_third_ones_new_name() {
    let env = Env::new("swapped");
    let schema = schema();
    let (s, o) = workshop();
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Swapped", &base);
    let rename = |class: &str, name: &str| ("uml.class.rename", json!({ "class": o[class], "name": name }));
    edit_on_branch(&project, &schema, "swap", &base, 1 << 40, |s| make(s, &[rename("A", "Free"), rename("B", "A"), rename("A", "B")]));
    edit_on_branch(&project, &schema, "third", &base, 1 << 41, |s| make(s, &[rename("C", "Third")]));
    let opened = merged_alike(&project, &schema, "swap", "third");
    let st = opened.doc();
    let named = ["A", "B", "C", "D"].map(|class| archforge_core::name_of(st, st.by_uuid(Uuid::parse(&o[class]).unwrap()).unwrap()));
    assert_eq!(named, ["B", "A", "Third", "D"]);
    project.close().unwrap();
}

/// Of two branches, one gives an element another owner and the other a name, another owner of its
/// own or, where its owner follows what it joins, something else to join. Neither meets the other in
/// a list or in what is claimed, so the element's own row, which both changed, refuses it. An element
/// without a name is no exception, though it claims none until the other branch names it, and
/// neither is a name that is free in the new owner: a named class moved and renamed is refused alike.
#[test]
fn an_element_two_branches_gave_an_owner_and_a_name_or_another_owner_is_refused() {
    let env = Env::new("owner-apart");
    let schema = schema();
    let (mut s, mut o) = workshop();
    // A package in Q whose elements go up to Q with it, a package of a class and its dependency, and
    // in Q an object and a class named X. What is moved is the last of its package, so that no other
    // element takes the place it leaves.
    o.insert("Sub", run(&mut s, "uml.package.add", json!({ "parent": o["Q"], "name": "Sub" })));
    o.insert("inner class", run(&mut s, "uml.class.add", json!({ "package": o["Sub"], "name": "Inner" })));
    let clients = run(&mut s, "uml.package.add", json!({ "name": "Clients" }));
    o.insert("Client", run(&mut s, "uml.class.add", json!({ "package": clients, "name": "Client" })));
    o.insert("needs", run(&mut s, "uml.dependency.add", json!({ "client": o["Client"], "supplier": o["D"] })));
    for (object, association, package) in [("object", "joined", "P"), ("inner object", "inner joined", "Sub")] {
        o.insert(association, run(&mut s, "uml.association-class.add", json!({ "name": "", "from": o["A"], "to": o["B"] })));
        run(&mut s, "uml.association-class.move", json!({ "association_class": o[association], "package": o[package] }));
        o.insert(object, run(&mut s, "uml.object.add", json!({ "package": o[package], "name": "", "classifiers": [o["A"]] })));
    }
    for (command, p) in [("uml.object.add", json!({ "classifiers": [o["A"]] })), ("uml.class.add", json!({}))] {
        let mut p = p;
        (p["package"], p["name"]) = (json!(o["Q"]), json!("X"));
        run(&mut s, command, p);
    }
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Apart", &base);
    let object = |of: &str, to: &str| ("uml.object.move", json!({ "object": o[of], "package": o[to] }));
    let named = |of: &str, name: &str| ("uml.object.rename", json!({ "object": o[of], "name": name }));
    let joined = |of: &str, to: &str| ("uml.association-class.move", json!({ "association_class": o[of], "package": o[to] }));
    let joined_named = |of: &str, name: &str| ("uml.association-class.rename", json!({ "association_class": o[of], "name": name }));
    let class = |of: &str, to: &str| ("uml.class.move", json!({ "class": o[of], "package": o[to] }));
    let class_named = |of: &str, name: &str| ("uml.class.rename", json!({ "class": o[of], "name": name }));
    let owner = |of: &str, to: &str| ("uml.classifier.set-owner", json!({ "classifier": o[of], "owner": o[to] }));
    let reconnect = |end: &str, to: &str| ("uml.relationship.reconnect", json!({ "relationship": o["needs"], "end": end, "class": o[to] }));
    let ungroup = ("element.remove", json!({ "ids": [o["Sub"]] }));
    let pairs: Vec<(&str, Edit, Edit)> = vec![
        ("an object without a name / a name taken there", object("object", "Q"), named("object", "x")),
        ("an object without a name / a name free there", object("object", "Q"), named("object", "Free")),
        ("its package removed / a name taken above", ungroup.clone(), named("inner object", "X")),
        ("its package removed / a name free above", ungroup.clone(), named("inner object", "Free")),
        ("an association class without a name / a name taken there", joined("joined", "Q"), joined_named("joined", "X")),
        ("an association class without a name / a name free there", joined("joined", "Q"), joined_named("joined", "Free")),
        ("the same with the Owner selector's command", owner("joined", "Q"), joined_named("joined", "X")),
        ("an association class's package removed / a name taken above", ungroup.clone(), joined_named("inner joined", "X")),
        ("an association class's package removed / a name free above", ungroup.clone(), joined_named("inner joined", "Free")),
        ("a named class / another name", class("D", "Q"), class_named("D", "New")),
        ("a named class nested / another name", owner("D", "Moves"), class_named("D", "New")),
        ("a class's package removed / another name", ungroup.clone(), class_named("inner class", "New")),
        ("an object without a name / the same to another package", object("object", "Q"), object("object", "R")),
        ("its package removed / it to another package", ungroup.clone(), object("inner object", "R")),
        ("an association class without a name / the same to another package", joined("joined", "Q"), joined("joined", "R")),
        ("a dependency's class / the dependency to a class elsewhere", class("Client", "Q"), reconnect("source", "Moves")),
        ("a dependency's class / the dependency to another supplier", class("Client", "Q"), reconnect("target", "B")),
        ("a dependency to another client / to another supplier", reconnect("source", "Moves"), reconnect("target", "B")),
    ];
    for ((n, (what, one, other)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let branches = [format!("one-{n}"), format!("other-{n}")];
        for ((branch, edit), from) in branches.iter().zip([one, other]).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        for (into, from) in [(&branches[0], &branches[1]), (&branches[1], &branches[0])] {
            // Where the owner is gone, the row that still names it says so as well.
            // Two moves of what may hold others change who owns whom as well.
            let (part, (mut conflicts, missing)) = (BTreeSet::from(["model_part".to_string()]), stops(&project, into, from));
            if what.starts_with("an association class") && what.ends_with("the same to another package") {
                assert!(conflicts.remove("model_order"), "{what}: {from} into {into}");
            }
            assert_eq!(conflicts, part, "{what}: {from} into {into}");
            assert!(missing.is_empty() || what.contains("package removed") && missing == part, "{what}: {from} into {into}: {missing:?}");
            merged(&project, &schema, into, from).expect_err(what);
        }
    }
    // Anything else the other branch changes of the element merges, and so does the same move.
    let label = ("uml.relationship.rename", json!({ "relationship": o["needs"], "name": "uses" }));
    let classified = ("uml.object.set", json!({ "object": o["object"], "classifiers": [o["B"]] }));
    let valued = ("uml.slot.set", json!({ "object": o["object"], "feature": "age", "values": ["43"] }));
    let pairs: Vec<(&str, Edit, Edit)> = vec![
        ("an object without a name / its classifier", object("object", "Q"), classified),
        ("an object without a name / a value of it", object("object", "Q"), valued),
        ("an object without a name / the same move", object("object", "Q"), object("object", "Q")),
        ("a dependency's class / the dependency's label", class("Client", "Q"), label),
        ("a package removed / another object's name", ungroup, named("object", "Free")),
    ];
    for ((n, (_, one, other)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 41 | n << 20)) {
        let branches = [format!("moves-{n}"), format!("edits-{n}")];
        for ((branch, edit), from) in branches.iter().zip([one, other]).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        merged_alike(&project, &schema, &branches[0], &branches[1]);
    }
    project.close().unwrap();
}

/// An actor moved on one branch meets the other branch as a class does (AR-1072): named, moved elsewhere or its
/// name taken there by an actor, the merge is refused whichever way it goes; described, moved alike or beside a
/// class of its name, it is one actor in its new package.
#[test]
fn an_actor_one_branch_moved_merges_or_is_refused_as_a_class_is() {
    let env = Env::new("actor-merges");
    let schema = schema();
    let mut s = model();
    let [p, q, r] = ["P", "Q", "R"].map(|name| run(&mut s, "uml.package.add", json!({ "name": name })));
    let member = run(&mut s, "uml.actor.add", json!({ "package": p, "name": "Member" }));
    let theirs = run(&mut s, "uml.actor.add", json!({ "package": q, "name": "Clerk" }));
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Actors", &base);
    let moved = |to: &str| ("uml.actor.move", json!({ "actor": member, "package": to }));
    let named = |actor: &str, name: &str| ("uml.actor.rename", json!({ "actor": actor, "name": name }));
    let described = || ("element.describe", json!({ "element": member, "text": "Borrows books." }));
    let class = || ("uml.class.add", json!({ "package": q, "name": "Member" }));
    let pairs: Vec<(&str, Edit, bool)> = vec![
        ("a name free there", named(&member, "Free"), false),
        ("a name taken there", named(&member, "Clerk"), false),
        ("another package", moved(&r), false),
        ("an actor of its name made there", ("uml.actor.add", json!({ "package": q, "name": "member" })), false),
        ("an actor there given its name", named(&theirs, "MEMBER"), false),
        ("a description", described(), true),
        ("the same move", moved(&q), true),
        ("a class of its name there", class(), true),
    ];
    for ((n, (what, other, merges)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let branches = [format!("moved-{n}"), format!("other-{n}")];
        for ((branch, edit), from) in branches.iter().zip([&moved(&q), other]).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        if *merges {
            let mut opened = merged_alike(&project, &schema, &branches[0], &branches[1]);
            let all = opened.execute("uml.actor.list", &json!({})).unwrap().value;
            let of: Vec<&Json> = all["actors"].as_array().unwrap().iter().filter(|a| a["id"] == json!(member)).collect();
            let words = if *what == "a description" { "Borrows books." } else { "" };
            assert_eq!(of.len(), 1, "{what}: {all}");
            assert_eq!((&of[0]["package"], &of[0]["description"]), (&json!(q), &json!(words)), "{what}");
        } else {
            for (into, from) in [(&branches[0], &branches[1]), (&branches[1], &branches[0])] {
                merged(&project, &schema, into, from).expect_err(what);
            }
        }
    }
    project.close().unwrap();
}

/// A rename that changes only the case of a name meets a move as any rename does: an element's own
/// row holds its name as spelled, while what it claims ignores case. So a package types holding a
/// primitive type of the model's own named Integer, taken to the top level on one branch and named
/// Types on the other, never merges into a package Types whose Integer would be taken for the
/// built-in one; nor does a class or a primitive type moved and renamed in case. A change of case
/// beside another change of the element merges, and so does one of a name nothing claims, a
/// dependency's, beside a move.
#[test]
fn a_rename_that_changes_only_the_case_meets_a_move() {
    let env = Env::new("case");
    let schema = schema();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Kinds", ids(0)).unwrap();
    let mut o = Named::new();
    for name in ["Q", "R"] {
        o.insert(name, run(&mut s, "uml.package.add", json!({ "name": name })));
    }
    o.insert("types", run(&mut s, "uml.package.add", json!({ "parent": o["Q"], "name": "types" })));
    o.insert("Integer", run(&mut s, "uml.primitive-type.add", json!({ "package": o["types"], "name": "Integer" })));
    o.insert("Order", run(&mut s, "uml.class.add", json!({ "package": o["Q"], "name": "Order" })));
    o.insert("Line", run(&mut s, "uml.class.add", json!({ "package": o["R"], "name": "Line" })));
    o.insert("needs", run(&mut s, "uml.dependency.add", json!({ "client": o["Order"], "supplier": o["Line"] })));
    run(&mut s, "uml.relationship.rename", json!({ "relationship": o["needs"], "name": "uses" }));
    assert_eq!(archforge_uml::members::types_package(s.doc()), None, "no package Types yet");
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Case", &base);
    let package = |to: &str| ("uml.package.move", json!({ "package": o["types"], "to": to }));
    let package_named = |name: &str| ("uml.package.rename", json!({ "package": o["types"], "name": name }));
    let primitive = |to: &str| ("uml.primitive-type.move", json!({ "primitive_type": o["Integer"], "package": o[to] }));
    let primitive_named = |name: &str| ("uml.primitive-type.rename", json!({ "primitive_type": o["Integer"], "name": name }));
    let class = |to: &str| ("uml.class.move", json!({ "class": o["Order"], "package": o[to] }));
    let class_named = |name: &str| ("uml.class.rename", json!({ "class": o["Order"], "name": name }));
    // What rests on the package, and the row it rests by, meet as well.
    let pairs: Vec<(&str, Edit, Edit, &[&str])> = vec![
        (
            "a package types holding Integer: to the top level / named Types",
            package(""),
            package_named("Types"),
            &["model_anchor", "model_part", "model_rest"],
        ),
        ("a class: to another package / its name in another case", class("R"), class_named("ORDER"), &["model_part"]),
        (
            "a primitive type Integer: to another package / its name in another case",
            primitive("R"),
            primitive_named("integer"),
            &["model_part", "model_rest"],
        ),
    ];
    for ((n, (what, one, other, by)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 40 | n << 20)) {
        let branches = [format!("one-{n}"), format!("other-{n}")];
        for ((branch, edit), from) in branches.iter().zip([one, other]).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        for (into, from) in [(&branches[0], &branches[1]), (&branches[1], &branches[0])] {
            let by = by.iter().map(|table| table.to_string()).collect();
            assert_eq!(stops(&project, into, from), (by, BTreeSet::new()), "{what}: {from} into {into}");
            merged(&project, &schema, into, from).expect_err(what);
        }
    }
    let attribute = ("uml.attribute.add", json!({ "class": o["Order"], "name": "count" }));
    let label = ("uml.relationship.rename", json!({ "relationship": o["needs"], "name": "Uses" }));
    let pairs: Vec<(&str, Edit, Edit)> = vec![
        ("a class: its name in another case / an attribute of it", class_named("ORDER"), attribute),
        ("a dependency's class to another package / the dependency's name in another case", class("R"), label),
    ];
    for ((n, (what, one, other)), from) in pairs.iter().enumerate().zip((40..).map(|n| 1u64 << 41 | n << 20)) {
        let branches = [format!("case-{n}"), format!("beside-{n}")];
        for ((branch, edit), from) in branches.iter().zip([one, other]).zip([from, from + (1 << 10)]) {
            edit_on_branch(&project, &schema, branch, &base, from, |s| make(s, std::slice::from_ref(edit)));
        }
        let opened = merged_alike(&project, &schema, &branches[0], &branches[1]);
        let st = opened.doc();
        let element = |name: &str| st.by_uuid(Uuid::parse(&o[name]).unwrap()).unwrap();
        let both = (archforge_core::name_of(st, element("Order")), archforge_core::name_of(st, element("needs")));
        assert!(matches!((n, both.0.as_str(), both.1.as_str()), (0, "ORDER", "uses") | (1, "Order", "Uses")), "{what}: {both:?}");
    }
    project.close().unwrap();
}
