//! ER's and UML's own models in a project's Dolt database, saved, closed and opened again: the
//! fingerprint of their tables, a project of ER alone taking UML, and each notation's own elements
//! (nested classifiers, profiles, stereotype applications, names shared across kinds, schemas and
//! domain checks named alike, templates and their bindings, default diagrams, use case diagrams, a
//! package move) come back as made. The project store's own behaviour is tested on the fake notation in
//! archforge-project's tests; these check what only the real notations hold, so they live in the
//! app, the one crate that holds both (ADR 0005). Needs dolt 2.6 or later, as the project tests do.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use archforge_dolt::{Dolt, Home, ServerOptions};
use archforge_mof::rows;
use archforge_mof::{Store, Uuid, Value};
use archforge_notations::Session;
use archforge_project::{EARLIER_MODELS, ModelSchema, Project, SafeBranch, timestamp};
use mysql::prelude::Queryable;
use serde_json::{Value as Json, json};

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
        let dolt = Dolt::find(&home).unwrap_or_else(|e| panic!("these tests need dolt 2.6 or later on the PATH or in ARCHFORGE_DOLT: {e}"));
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
        let _ = Command::new("/usr/bin/pkill").args(["-KILL", "-f"]).arg(&self.run_root.0).stderr(Stdio::null()).status();
    }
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
    ModelSchema::new(&universe, tables, junctions).unwrap()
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

/// The fingerprint of the app's model tables, ER's and UML's with the core's and the diagrams',
/// is the one this build saves under, and no earlier one.
#[test]
fn a_change_of_the_model_tables_keeps_the_fingerprint_it_had() {
    // When the tables change, this fingerprint goes to EARLIER_MODELS and this line takes the new
    // one: projects of this build must stay upgradable by the next.
    assert_eq!(schema().fingerprint(), CURRENT, "the model's tables changed: add {CURRENT} to EARLIER_MODELS, then update CURRENT");
    assert!(!EARLIER_MODELS.contains(&CURRENT));
}

const CURRENT: &str = "3afa5109a47ff478";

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
    let mut s = archforge_notations::NOTATIONS.new_project_session("Scale", ids(0)).unwrap();
    let world = run(&mut s, "uml.package.add", json!({ "name": "World" }));
    let names = ["Customer", "Order", "Product", "Invoice", "Address"];
    let classes: Vec<String> = names.iter().map(|n| run(&mut s, "uml.class.add", json!({ "package": world, "name": n }))).collect();
    // Binary associations between neighbouring classes, every end `*`.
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
    for k in 0..OBJECTS {
        let c = k % names.len();
        let name = format!("{}{k}", names[c].to_lowercase());
        by_class[c].push(run(&mut s, "uml.object.add", json!({ "package": world, "name": name, "classifiers": [classes[c]] })));
    }
    for k in 0..LINKS {
        let (a, from, to) = &associations[k % associations.len()];
        let (fs, ts, n) = (&by_class[*from], &by_class[*to], k / associations.len());
        let (x, y) = (&fs[n % fs.len()], &ts[(n / fs.len() + n) % ts.len()]);
        run(&mut s, "uml.link.add", json!({ "association": a, "ends": [x, y] }));
    }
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
    project.set_current_branch(SafeBranch::typed(branch).unwrap());
    project.write_model(schema, &rows_of(s.doc(), schema)).unwrap();
    assert!(project.commit(branch).unwrap());
    project.set_current_branch(SafeBranch::default());
}

/// Merges `branch` into main as Dolt merges, row by row; Dolt's refusal when rows conflict.
fn merge(project: &Project, branch: &str) -> Result<(), String> {
    project.run_on_branch("main", &format!("CALL DOLT_MERGE('--author', 'Test <test@example.invalid>', '-m', 'Merge {branch}', '{branch}')"))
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

/// AR-991: a use case diagram added on one branch merges with a class added to its package on
/// another, and both are there. Two branches that each add a use case diagram stop on a conflict,
/// as two structure diagrams do: every new diagram takes the next place in the Model's list of
/// members, and both take the same one. The refused merge changes nothing and the branch keeps its
/// diagram, so neither is lost unseen.
#[test]
fn use_case_diagrams_two_branches_add_never_merge_unseen() {
    let env = Env::new("use-cases-merged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Use cases", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Base").unwrap());
    for (branch, from) in [("buying", 1 << 40), ("selling", 1 << 41)] {
        edit_on_branch(&project, &schema, branch, &base, from, |s| {
            run(s, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": shop, "name": branch }));
        });
    }
    edit_on_branch(&project, &schema, "order", &base, 1 << 42, |s| {
        run(s, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    });
    merge(&project, "buying").unwrap();
    merge(&project, "order").expect("a diagram of a package and a class added to it merge without a conflict");
    let merged = project.read_model(&schema).unwrap();
    let refused = merge(&project, "selling").expect_err("two diagrams added at one place of the Model's list conflict");
    assert!(refused.contains("conflict"), "{refused}");
    assert_eq!(project.read_model(&schema).unwrap(), merged, "the refused merge changed nothing");
    project.set_current_branch(SafeBranch::typed("selling").unwrap());
    let theirs = project.read_model(&schema).unwrap();
    project.close().unwrap();
    for (rows, name, classes) in [(&merged, "buying", &["Order"][..]), (&theirs, "selling", &[])] {
        let opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(rows, ids(1 << 43), |_| {}).expect("the project opens");
        let st = opened.session.doc();
        let of_class = |class| st.alive().filter(move |o| st.class_of(*o).ok() == Some(class)).collect::<Vec<_>>();
        let diagrams = of_class(archforge_diagram::DIAGRAM);
        assert_eq!(diagrams.len(), 1, "{name}");
        let read = |p| st.get(diagrams[0], p).unwrap();
        assert_eq!(
            (read(archforge_diagram::diagram::NAME).as_str(), read(archforge_diagram::diagram::KIND).as_str()),
            (Some(name), Some(archforge_uml::USE_CASE_DIAGRAM))
        );
        assert_eq!(read(archforge_diagram::diagram::ELEMENT).as_ref().map(|p| archforge_core::name_of(st, p)), Some("Shop".to_string()), "{name}");
        let found: Vec<String> = of_class(archforge_uml::CLASS).into_iter().map(|c| archforge_core::name_of(st, c)).collect();
        assert_eq!(found, classes, "{name}");
        assert_eq!(opened.problems, [], "{name}");
        assert_eq!(archforge_diagram::defaults::bindings(st), [], "{name}: no default was written");
    }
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
/// and Dolt merges them row by row without a conflict. The merged project opens, lists the
/// diagram under both type tags and reports it; the diagram reads as the first of its kind's types
/// listed, class, until its type is set again. Before, the class change only took the diagram off
/// its object tag, so the merge kept the package change and lost the class change unseen.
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
    // alone and the rows do not conflict.
    let orders = typed("Orders", "object");
    typed("Stock", "object");
    typed("Layers", "package");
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
    merge(&project, "to-package").expect("the two retypes merge without a conflict");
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
/// two tags clashed. A third branch making the same tag for another diagram adds to the tag's list
/// where the others did: Dolt reports the conflict, so neither diagram's type is lost unseen.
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
    for (branch, diagram, from) in [("orders-a", &orders, 1 << 40), ("orders-b", &orders, 1 << 41), ("stock", &stock, 1 << 42)] {
        edit_on_branch(&project, &schema, branch, &base, from, |s| {
            run(s, "diagram.set-type", json!({ "diagram": diagram, "type": "object" }));
        });
    }
    merge(&project, "orders-a").unwrap();
    merge(&project, "orders-b").expect("the same tag made on two branches merges without a conflict");
    let merged = project.read_model(&schema).unwrap();
    let refused = merge(&project, "stock").expect_err("two diagrams added at one place of the tag's list conflict");
    assert!(refused.contains("conflict"), "{refused}");
    assert_eq!(project.read_model(&schema).unwrap(), merged, "the refused merge changed nothing");
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&merged, ids(1 << 43), |_| {}).expect("the merged project opens");
    let object = format!("{}object", archforge_diagram::types::TAG_PREFIX);
    assert_eq!(type_tags(opened.session.doc()), [(object, vec!["Orders".to_string()])], "one object tag");
    assert_eq!(opened.problems, []);
    let read = opened.session.execute("diagram.get", &json!({ "diagram": orders })).unwrap().value["type"].clone();
    assert_eq!(read, json!("object"));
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
        let merged = project.read_model(&schema).unwrap();
        for branch in others {
            let refused = merge(&project, branch).expect_err("two values of one attribute conflict");
            assert!(refused.contains("conflict"), "{branch}: {refused}");
            assert_eq!(project.read_model(&schema).unwrap(), merged, "{branch}: the refused merge changed nothing");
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
/// tag. A branch that makes the tag of another value stops on a conflict in the Model's list of tags,
/// so no choice is lost unseen. One that cleared a value whose type main shows merges, and the project
/// opens with the other types still shown (the value and its type are gone).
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
    let merged = project.read_model(&schema).unwrap();
    let refused = merge(&project, "height").expect_err("two tags added at one place of the Model's list conflict");
    assert!(refused.contains("conflict"), "{refused}");
    assert_eq!(project.read_model(&schema).unwrap(), merged, "the refused merge changed nothing");
    project.close().unwrap();
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 44)).expect("the merged project opens");
    assert_eq!((tag(opened.doc()), rows(&mut opened)), (1, typed));
    show(&mut opened, "height");
    let mut back = save_and_reopen(&env, &schema, &path, opened.doc(), "Both").expect("a project that shows types opens");
    assert_eq!((tag(back.doc()), rows(&mut back)), (2, json!(["age : Integer = 42", "height : Integer = 180"])));
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    merge(&project, "cleared").expect("a value cleared on one branch and its type shown on main merge");
    let merged = project.read_model(&schema).unwrap();
    project.close().unwrap();
    let cleared = json!(["height : Integer = 180"]);
    let mut opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 45)).expect("the merged project opens");
    assert_eq!((tag(opened.doc()), rows(&mut opened)), (2, cleared.clone()));
    let mut back = save_and_reopen(&env, &schema, &path, opened.doc(), "Cleared").expect("saved, it opens again");
    assert_eq!((tag(back.doc()), rows(&mut back)), (2, cleared));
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
/// first off it and the other adds one, the merge leaves a place out; where the first branch adds that
/// one too, it is listed twice. Either way the project opens, with each diagram's type as chosen.
#[test]
fn a_type_tag_two_branches_changed_is_mended_as_the_project_opens() {
    let env = Env::new("type-tag-mended");
    let schema = schema();
    for (at, also) in [("a place left out", false), ("a diagram twice", true)] {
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
        let merged = project.read_model(&schema).unwrap();
        project.close().unwrap();
        let opened = archforge_notations::NOTATIONS.session_from_rows(&merged, ids(1 << 44)).unwrap_or_else(|e| panic!("{at}: {e}"));
        let back = save_and_reopen(&env, &schema, &path, opened.doc(), at).expect("saved, it opens again");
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
