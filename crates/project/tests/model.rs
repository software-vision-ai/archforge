//! A project's model in its Dolt database: written, saved, closed and opened
//! again, it comes back identical; the unsaved state follows the writes and the saves; a project
//! made for other tables is refused. Needs dolt 2.9 or later, as the project tests do.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use archforge_dolt::{Dolt, Home, ServerOptions};
use archforge_mof::claims::{Claim, Key};
use archforge_mof::places::{ListRule, ListRules, Mark, Rank};
use archforge_mof::{DataKind, PropId, Store, TypeRef, Uuid};
use archforge_mof::{rows, toy};
use archforge_notations::Session;
use archforge_project::{EARLIER_MODELS, Error, MOST_UNKNOWN_KINDS, ModelSchema, Project, SafeBranch, timestamp};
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
        let _ = Command::new("/usr/bin/pkill").args(["-KILL", "-f"]).arg(&self.run_root.0).stderr(Stdio::null()).status();
    }
}

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// The model tables of the fake notation, with the core's and the diagrams'.
fn schema() -> ModelSchema {
    let universe = archforge_notations::fake::NOTATIONS.store(ids(0)).unwrap().universe().clone();
    let (tables, junctions) = archforge_notations::fake::NOTATIONS.storage();
    ModelSchema::new(&universe, tables, junctions, &archforge_notations::fake::NOTATIONS.claims(), &archforge_notations::fake::NOTATIONS.list_rules())
        .unwrap()
}

fn run(s: &mut Session, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value.get("id").and_then(Json::as_str).unwrap_or_default().to_string()
}

/// The test model, on the fake notation: a package of two classes, one with an attribute, the
/// other with an operation, an association between them, a sketch of the package showing the first,
/// and a skill on the package.
fn model() -> Session {
    let mut s = archforge_notations::fake::NOTATIONS.new_project_session("Commerce platform", ids(0)).unwrap();
    let shop = run(&mut s, "sketch.package.add", json!({ "name": "shop" }));
    let customer = run(&mut s, "sketch.class.add", json!({ "package": shop, "name": "Kunde · 顧客" }));
    run(&mut s, "sketch.attribute.add", json!({ "class": customer, "name": "id" }));
    let order = run(&mut s, "sketch.class.add", json!({ "package": shop, "name": "Order" }));
    run(&mut s, "sketch.operation.add", json!({ "class": order, "name": "pay" }));
    run(&mut s, "sketch.association.add", json!({ "from": customer, "to": order, "from_role": "buyer" }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_notations::fake::KIND, "element": shop, "name": "Shop" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": customer, "x": 10.5, "y": 20, "width": 240, "height": 120 }));
    run(
        &mut s,
        "skill.add",
        json!({ "subject": shop, "name": "Naming", "applies_to": "class", "triggers": ["naming", "export"], "body": "Singular." }),
    );
    s
}

fn rows_of(st: &Store, schema: &ModelSchema) -> rows::Rows {
    rows::snapshot(st, schema.tables(), &schema.junctions()).unwrap()
}

/// Whether the list `name` has a table: one of parts has none, as each part's own row says its place.
fn has_a_table(schema: &ModelSchema, name: &str) -> bool {
    schema.references().any(|(table, column)| (table, column) == (name, "owner"))
}

#[test]
fn a_saved_model_opens_again_identical_and_the_unsaved_state_follows() {
    let env = Env::new("roundtrip");
    let schema = schema();
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let s = model();
    let written = rows_of(s.doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    assert!(project.has_unsaved().unwrap(), "written, not yet saved");
    assert!(project.commit("Saved by the test").unwrap());
    assert!(!project.has_unsaved().unwrap());
    assert!(!project.commit("Nothing to save").unwrap(), "a save with nothing new is a save");
    // Writing twice replaces, never doubles.
    project.write_model(&schema, &written).unwrap();
    assert!(!project.has_unsaved().unwrap(), "the same rows again change nothing");
    let path = project.path().to_path_buf();
    project.close().unwrap();
    let again = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    again.prepare_model(&schema).unwrap();
    let read = again.read_model(&schema).unwrap();
    let mut back = archforge_notations::fake::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut back, &read, schema.tables(), &schema.junctions()).unwrap();
    assert_eq!(rows_of(&back, &schema), written, "the model comes back identical");
    // The last save is in the history with its message.
    let mut c = again.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let newest: String = c.query_first("SELECT message FROM dolt_log ORDER BY date DESC LIMIT 1").unwrap().unwrap();
    assert_eq!(newest, "Saved by the test");
    // The project holds the tables its rows went to, not every table of the model: a table it
    // lacks reads as empty.
    let held: i64 = c.query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'project'").unwrap().unwrap();
    let lists = schema.junctions();
    let used = written.tables.iter().filter(|t| !t.is_empty()).count()
        + lists.iter().zip(&written.junctions).filter(|(j, entries)| has_a_table(&schema, j.name) && !entries.is_empty()).count();
    assert_eq!(
        held as usize,
        used + 8,
        "the tables used, the settings, the list of the tables used, the elements, what may exist once, the marks, what rests on what, and the mark of the work"
    );
    // The packet limit is the one the server is started with.
    let packet: u64 = c.query_first("SELECT @@max_allowed_packet").unwrap().unwrap();
    assert_eq!(packet, archforge_dolt::MAX_PACKET as u64);
    drop(c);
    again.close().unwrap();
}

/// A connection to the project's working set.
fn working(project: &Project) -> mysql::Conn {
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    c
}

/// The foreign key to the elements that each column has, by its table and its name.
fn held_by(c: &mut mysql::Conn) -> BTreeMap<(String, String), String> {
    let rows: Vec<(String, String, String)> = c
        .query(
            "SELECT table_name, column_name, constraint_name FROM information_schema.key_column_usage
             WHERE table_schema = 'project' AND referenced_table_name = 'model_part' AND referenced_column_name = 'id'",
        )
        .unwrap();
    rows.into_iter().map(|(table, column, name)| ((table, column), name)).collect()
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

/// Rows read back, in the order a snapshot gives them, so they compare with rows written.
fn restored(read: &rows::Rows, schema: &ModelSchema) -> rows::Rows {
    let mut back = archforge_notations::fake::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut back, read, schema.tables(), &schema.junctions()).unwrap();
    rows_of(&back, schema)
}

/// Each version reads back as saved, while unsaved work, the head and the history stay as they were.
#[test]
fn a_version_reads_as_it_was_saved_and_reading_it_changes_nothing() {
    let env = Env::new("version");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Versions", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = model();
    let first = rows_of(s.doc(), &schema);
    project.write_model(&schema, &first).unwrap();
    assert!(project.commit("First").unwrap());
    let first_hash = head_of(&project);
    run(&mut s, "sketch.package.add", json!({ "name": "billing" }));
    let second = rows_of(s.doc(), &schema);
    project.write_model(&schema, &second).unwrap();
    assert!(project.commit("Second").unwrap());
    let second_hash = head_of(&project);
    run(&mut s, "sketch.package.add", json!({ "name": "unsaved" }));
    let current = rows_of(s.doc(), &schema);
    project.write_model(&schema, &current).unwrap();
    // Three different states, so only the one asked for can match.
    assert_ne!(first, second);
    assert_ne!(second, current);

    let before = untouched(&project);
    assert_eq!(restored(&project.read_model_at(&schema, &first_hash).unwrap(), &schema), first, "the first version");
    assert_eq!(restored(&project.read_model_at(&schema, &second_hash).unwrap(), &schema), second, "the second version");
    assert_eq!(untouched(&project), before, "reading a version leaves the working set, the head and the history alone");
    assert!(project.has_unsaved().unwrap(), "the unsaved work is still unsaved");
    assert_eq!(restored(&project.read_model(&schema).unwrap(), &schema), current, "and is still what the project holds");

    // The server itself refuses a write over a version.
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{first_hash}`")).unwrap();
    assert!(c.query_drop("DELETE FROM settings").is_err(), "a version takes no writes");
    drop(c);
    assert_eq!(untouched(&project), before);
    project.close().unwrap();
}

/// A version's shapes come from that commit: a working set of another shape does not refuse it.
#[test]
fn a_version_is_checked_against_its_own_table_shapes() {
    let env = Env::new("shapes");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Shapes", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let written = rows_of(model().doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    project.commit("Saved").unwrap();
    let hash = head_of(&project);
    // Only the working set takes another shape: the commit keeps the one it was saved with.
    working(&project).query_drop("ALTER TABLE diagram_style DROP COLUMN `avoid`").unwrap();
    let refused = project.read_model(&schema).err();
    assert!(matches!(&refused, Some(Error::Damaged { why, .. }) if why.contains("diagram_style")), "the working set is checked: {refused:?}");
    assert_eq!(restored(&project.read_model_at(&schema, &hash).unwrap(), &schema), written, "and the version against its own shapes");
    project.close().unwrap();
}

/// Text that is no hash, a hash Dolt does not know and another branch's commit are all refused.
#[test]
fn only_a_commit_on_the_projects_own_line_is_a_version() {
    let env = Env::new("notversion");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Refusals", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &rows_of(model().doc(), &schema)).unwrap();
    project.commit("Saved").unwrap();
    // A real commit, well shaped and known to Dolt, on another line.
    let mut c = working(&project);
    c.query_drop("CALL DOLT_BRANCH('side')").unwrap();
    c.query_drop("USE `project/side`").unwrap();
    c.query_drop("INSERT INTO settings (`key`, `value`) VALUES ('elsewhere', 'x')").unwrap();
    c.query_drop("CALL DOLT_COMMIT('-Am', 'Elsewhere', '--author', 'Test <test@localhost>')").unwrap();
    let side: String = c.query_first("SELECT HASHOF('HEAD')").unwrap().unwrap();
    drop(c);
    let before = untouched(&project);
    let unknown = "0123456789abcdefghijklmnopqrstuv".to_string();
    let injected = "abc`; CALL DOLT_RESET('--hard'); -- ".to_string();
    for wrong in [String::new(), "HEAD".into(), "main".into(), "side".into(), injected, unknown, side, "x".repeat(50)] {
        let Some(Error::NotAVersion { commit }) = project.read_model_at(&schema, &wrong).err() else {
            panic!("{wrong:?} is not a version");
        };
        assert_eq!(commit, wrong.chars().take(40).collect::<String>(), "the refusal names what was asked for, within bounds");
    }
    assert_eq!(untouched(&project), before, "a refusal changes nothing");
    project.close().unwrap();
}

/// Another branch's version reads on that branch's line, as saved there, while the current branch
/// stays where it was; on a line it is not on, it is refused.
#[test]
fn another_branchs_version_reads_on_its_own_line() {
    use archforge_project::SafeBranch;
    let env = Env::new("onbranch");
    let schema = schema();
    let project = with_branches(&env, &schema, &["side", "bare"]);
    let mut s = model();
    run(&mut s, "sketch.package.add", json!({ "name": "billing" }));
    let written = rows_of(s.doc(), &schema);
    let mut side = on_branch(&project, "side");
    project.set_current_branch(SafeBranch::found("side").unwrap());
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &written).unwrap();
    project.set_current_branch(SafeBranch::found("main").unwrap());
    let hash = commit_all(&mut side, "On side");
    let (reader, before) = (project.version_reader(), untouched(&project));
    let read = reader.read_model_on(&schema, &SafeBranch::found("side").unwrap(), &hash).unwrap();
    assert_eq!(restored(&read, &schema), written, "the version as the other branch saved it");
    assert!(matches!(reader.read_model_at(&schema, &hash), Err(Error::NotAVersion { .. })), "not on the current line");
    let refused = reader.read_model_on(&schema, &SafeBranch::found("bare").unwrap(), &hash);
    assert!(matches!(refused, Err(Error::NotAVersion { .. })), "nor on a line it is not on");
    assert_eq!((untouched(&project), project.current_branch()), (before, SafeBranch::found("main").unwrap()), "reading moves nothing");
    on_branch(&project, "main").query_drop("CALL DOLT_BRANCH('-D', 'side')").unwrap();
    let gone = reader.read_model_on(&schema, &SafeBranch::found("side").unwrap(), &hash);
    assert!(matches!(gone, Err(Error::NotAVersion { .. })), "a branch deleted since: {gone:?}");
    project.close().unwrap();
}

/// Commits everything the working set of `c` holds and gives the new commit's hash.
fn commit_all(c: &mut mysql::Conn, message: &str) -> String {
    c.exec_drop("CALL DOLT_COMMIT('-Am', ?, '--author', 'Test <test@localhost>')", (message,)).unwrap();
    c.query_first("SELECT HASHOF('HEAD')").unwrap().unwrap()
}

/// A project with the test model saved in it, its tables prepared.
fn saved_project(env: &Env, schema: &ModelSchema) -> Project {
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "History", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(schema).unwrap();
    project.write_model(schema, &rows_of(model().doc(), schema)).unwrap();
    assert!(project.commit("Saved").unwrap());
    project
}

/// A version saved by an earlier Archforge reads as the real upgrade leaves those rows, column for
/// column, while the commit and the working set stay as they were.
#[test]
fn a_version_from_before_an_upgrade_reads_as_the_upgrade_leaves_it() {
    let env = Env::new("earlier");
    let schema = schema();
    let project = saved_project(&env, &schema);
    // As an earlier Archforge saved it: later columns (one optional, two that a new object fills),
    // a list table and the list of the tables in use all missing, and a row the fills must reach.
    let mut c = working(&project);
    let style = held_by(&mut c).remove(&("diagram_diagram".into(), "style".into())).expect("a diagram's style is held");
    c.query_drop(format!("ALTER TABLE diagram_diagram DROP FOREIGN KEY `{style}`")).unwrap();
    c.query_drop("ALTER TABLE diagram_diagram DROP COLUMN `style`").unwrap();
    c.query_drop("ALTER TABLE diagram_style DROP COLUMN `avoid`").unwrap();
    c.query_drop("ALTER TABLE diagram_style DROP COLUMN `routing`").unwrap();
    c.query_drop("INSERT INTO diagram_style (id, name, fill, stroke, `text`, line) VALUES (UNHEX('00000000000000000000000000000abc'), NULL, '#FFFFFF', NULL, NULL, 2)").unwrap();
    c.query_drop("DROP TABLE core_skill_trigger").unwrap();
    c.query_drop("DROP TABLE model_tables").unwrap();
    c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'", (EARLIER_MODELS[EARLIER_MODELS.len() - 1],)).unwrap();
    let saved = commit_all(&mut c, "Saved by an earlier Archforge");
    drop(c);
    // The real upgrade of those same rows, in the working set, is what the version must read as.
    project.prepare_model(&schema).unwrap();
    let upgraded = project.read_model(&schema).unwrap();
    let before = untouched(&project);
    assert_eq!(project.read_model_at(&schema, &saved).unwrap(), upgraded, "the later columns read as the upgrade fills them");
    assert_eq!(untouched(&project), before, "and reading it upgrades nothing");
    project.close().unwrap();
}

/// A reader reads a version by itself, and once its project has closed it reads nothing.
#[test]
fn a_version_reader_reads_on_its_own_and_fails_once_the_project_has_closed() {
    let env = Env::new("reader");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let hash = head_of(&project);
    let reader = project.version_reader();
    assert_eq!(reader.read_model_at(&schema, &hash).unwrap(), project.read_model_at(&schema, &hash).unwrap());
    project.close().unwrap();
    assert!(matches!(reader.read_model_at(&schema, &hash), Err(Error::Server(_) | Error::Sql { .. })));
}

/// Each commit Archforge cannot read names its own reason, and which commit it was about.
#[test]
fn a_version_of_a_shape_this_archforge_cannot_read_is_refused_with_its_reason() {
    let env = Env::new("foreign");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let mut c = working(&project);
    let created: String = c.query_first("SELECT commit_hash FROM dolt_log WHERE message = 'Create the project'").unwrap().unwrap();
    c.query_drop("UPDATE settings SET `value` = '0123456789abcdef' WHERE `key` = 'model_schema'").unwrap();
    let other_model = commit_all(&mut c, "Another model's tables");
    c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'", (EARLIER_MODELS[0],)).unwrap();
    c.query_drop("CREATE TABLE library_book (id BINARY(16) NOT NULL PRIMARY KEY, title MEDIUMTEXT NULL)").unwrap();
    let unknown_table = commit_all(&mut c, "A table Archforge does not know");
    c.query_drop("DROP TABLE library_book").unwrap();
    c.query_drop("ALTER TABLE diagram_style ADD COLUMN z DOUBLE NULL").unwrap();
    let later_column = commit_all(&mut c, "A column Archforge does not write");
    drop(c);
    for (commit, reason) in
        [(&created, "no fingerprint"), (&other_model, "0123456789abcdef"), (&unknown_table, "library_book"), (&later_column, "diagram_style")]
    {
        let Some(Error::VersionShape { commit: named, why }) = project.read_model_at(&schema, commit).err() else {
            panic!("{reason}: not refused as a shape");
        };
        assert_eq!(&named, commit);
        assert!(why.contains(reason), "{reason}: {why}");
    }
    project.close().unwrap();
}

/// The fingerprint decides, not the columns: under this Archforge's own, an earlier shape is
/// damage, though the same columns under an earlier fingerprint would read.
#[test]
fn a_version_of_this_archforges_fingerprint_must_have_exactly_its_shape() {
    let env = Env::new("exact");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let mut c = working(&project);
    c.query_drop("ALTER TABLE diagram_style DROP COLUMN `avoid`").unwrap();
    let saved = commit_all(&mut c, "Current fingerprint, earlier columns");
    drop(c);
    let refused = project.read_model_at(&schema, &saved).err();
    assert!(matches!(&refused, Some(Error::Damaged { why, .. }) if why.contains("diagram_style")), "{refused:?}");
    project.close().unwrap();
}

#[test]
fn a_project_made_for_other_tables_is_refused() {
    let env = Env::new("other");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Library", "test", &timestamp(1_761_670_800)).unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    c.query_drop("INSERT INTO settings (`key`, `value`) VALUES ('model_schema', '0123456789abcdef')").unwrap();
    // A fingerprint no earlier Archforge made: refused as it is, nothing added. The reason comes
    // before the path, so that Home's card says it first.
    let refused = project.prepare_model(&schema).expect_err("another Archforge's model");
    assert!(matches!(refused, Error::OtherModel { .. }));
    assert!(refused.to_string().starts_with("it was made by another version of Archforge; "), "{refused}");
    let tables: i64 = c.query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'project'").unwrap().unwrap();
    assert_eq!(tables, 1, "only the settings");
    // An earlier Archforge's fingerprint over a project that has every table of its own, each case
    // with one table that is not an earlier shape, which alone refuses it: without that table the
    // project is brought up to date.
    let earlier = "UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'";
    c.query_drop("DELETE FROM settings WHERE `key` = 'model_schema'").unwrap();
    project.prepare_model(&schema).unwrap();
    let wrong = [
        ("a table Archforge does not know", "library_book", "id BINARY(16) NOT NULL PRIMARY KEY, title MEDIUMTEXT NULL"),
        ("columns it does not write", "diagram_point", "id BINARY(16) NOT NULL PRIMARY KEY, x MEDIUMTEXT NULL"),
        ("columns past those it writes", "diagram_point", "id BINARY(16) NOT NULL PRIMARY KEY, x DOUBLE NOT NULL, y DOUBLE NOT NULL, z DOUBLE NULL"),
        ("a column that may be empty where its may not", "diagram_point", "id BINARY(16) NOT NULL PRIMARY KEY, x DOUBLE NULL"),
        (
            "a list table of another shape",
            "core_tag_element",
            "owner BINARY(16) NOT NULL, position INT NOT NULL, value BINARY(16) NOT NULL, PRIMARY KEY (owner, position)",
        ),
    ];
    for (what, table, columns) in wrong {
        c.exec_drop(earlier, (EARLIER_MODELS[0],)).unwrap();
        c.query_drop(format!("CREATE TABLE {table} ({columns})")).unwrap();
        let refused = project.prepare_model(&schema);
        assert!(matches!(&refused, Err(Error::OtherModel { found, .. }) if found == EARLIER_MODELS[0]), "{what}: {refused:?}");
        c.query_drop(format!("DROP TABLE {table}")).unwrap();
        project.prepare_model(&schema).unwrap_or_else(|e| panic!("without {what}: {e}"));
    }
    drop(c);
    project.close().unwrap();
}

#[test]
fn a_project_of_an_earlier_archforge_gets_the_columns_and_tables_added_since() {
    let env = Env::new("upgrade");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Earlier", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let s = model();
    let written = rows_of(s.doc(), &schema);
    project.write_model(&schema, &written).unwrap();
    project.commit("Saved").unwrap();
    // As an earlier Archforge left it: the diagram's style and a style's routing and avoid (the
    // last columns: one optional, two that a new object fills), and a list table, missing.
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let references = held_by(&mut c);
    let style = &references[&("diagram_diagram".to_string(), "style".to_string())];
    c.query_drop(format!("ALTER TABLE diagram_diagram DROP FOREIGN KEY `{style}`")).unwrap();
    c.query_drop("ALTER TABLE diagram_diagram DROP COLUMN `style`").unwrap();
    c.query_drop("ALTER TABLE diagram_style DROP COLUMN `avoid`").unwrap();
    c.query_drop("ALTER TABLE diagram_style DROP COLUMN `routing`").unwrap();
    c.query_drop("INSERT INTO diagram_style (id, name, fill, stroke, `text`, line) VALUES (UNHEX('00000000000000000000000000000abc'), NULL, '#FFFFFF', NULL, NULL, 2)").unwrap();
    c.query_drop("DROP TABLE core_skill_trigger").unwrap();
    c.query_drop("DROP TABLE model_tables").unwrap();
    c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'", (EARLIER_MODELS[EARLIER_MODELS.len() - 1],)).unwrap();
    drop(c);
    project.prepare_model(&schema).unwrap();
    let read = project.read_model(&schema).unwrap();
    let mut back = archforge_notations::fake::NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut back, &read, schema.tables(), &schema.junctions()).unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    // The style an earlier Archforge wrote takes what a new style holds: routing as the diagram, no avoiding.
    let filled: (i64, i64) =
        c.query_first("SELECT routing, avoid FROM diagram_style WHERE id = UNHEX('00000000000000000000000000000abc')").unwrap().unwrap();
    assert_eq!(filled, (0, 0));
    let held: String = c.query_first("SELECT `value` FROM settings WHERE `key` = 'model_schema'").unwrap().unwrap();
    assert_eq!(held, schema.fingerprint(), "the fingerprint is the current one");
    // The column that refers to an element comes with its foreign key, named as a new project's.
    let mut expected = references;
    expected.retain(|(table, _), _| table != "core_skill_trigger");
    assert_eq!(held_by(&mut c), expected);
    c.query_drop("UPDATE diagram_diagram SET style = UNHEX('00000000000000000000000000000def')").expect_err("a style that is no element is refused");
    // The tables it held are the ones in use; the one it lacked is not.
    let in_use: i64 = c.query_first("SELECT COUNT(*) FROM model_tables WHERE name IN ('diagram_style', 'core_skill_trigger')").unwrap().unwrap();
    assert_eq!(in_use, 1);
    // Opened again, nothing more to add.
    project.prepare_model(&schema).unwrap();
    drop(c);
    project.close().unwrap();
}

/// The kinds outside the known ones are read raw, before the project is prepared: none without a
/// diagram table; on a table of an earlier shape whose text compares without case, each kind once
/// and apart from those differing only in case, an empty one as `""`, a long one cut to 256 bytes
/// at a character's end, at most [`MOST_UNKNOWN_KINDS`]; in another character set, known kinds are
/// still known; a kind longer than any text, unless kinds outside the known ones came before it,
/// another kind of table, and a generated `kind` are refused. The reading writes nothing.
#[test]
fn the_diagram_kinds_outside_the_known_ones_are_read_raw_on_every_shape() {
    let env = Env::new("kinds");
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Kinds", "test", &timestamp(1_761_670_800)).unwrap();
    // The kinds the caller knows: the fake notation's and another, `draft`, that sorts before
    // every kind in the rows but the empty one and its own upper case.
    let (main, known) = (SafeBranch::default(), ["draft", archforge_notations::fake::KIND]);
    assert_eq!(project.unknown_diagram_kinds(&main, &known).unwrap(), Vec::<String>::new(), "no diagram table");
    let mut c = working(&project);
    c.query_drop("CREATE TABLE diagram_diagram (id INT NOT NULL PRIMARY KEY, kind MEDIUMTEXT COLLATE utf8mb4_0900_ai_ci NULL, name MEDIUMTEXT NULL)")
        .unwrap();
    c.query_drop("INSERT INTO diagram_diagram (id, kind) VALUES (1, 'draft'), (2, 'legacy.kind'), (3, 'legacy.kind'), (4, 'DRAFT'), (5, NULL), (6, ''), (7, REPEAT('x', 300)), (8, 'test.sketch'), (9, REPEAT('é', 200))").unwrap();
    let before = untouched(&project);
    let (long, wide) = ("x".repeat(256), "é".repeat(128));
    assert_eq!(project.unknown_diagram_kinds(&main, &known).unwrap(), ["", "DRAFT", "legacy.kind", long.as_str(), wide.as_str()]);
    assert_eq!(untouched(&project), before, "nothing written");
    for n in 0..20 {
        c.exec_drop("INSERT INTO diagram_diagram (id, kind) VALUES (?, ?)", (100 + n, format!("k{n:02}"))).unwrap();
    }
    // Known kinds that none of the diagrams has leave every row read to the unknown ones.
    let most = project.unknown_diagram_kinds(&main, &["absent.a", "absent.b"]).unwrap();
    assert_eq!((most.len(), &most[..4]), (MOST_UNKNOWN_KINDS, &["".to_string(), "DRAFT".into(), "draft".into(), "k00".into()][..]));
    // A kind longer than any text a model holds is refused, as the model's reading refuses it, unless
    // kinds outside the known ones are read, before it or after it: those refuse the branch anyway.
    c.query_drop("INSERT INTO diagram_diagram (id, kind) VALUES (200, REPEAT('y', 262141))").unwrap();
    let after = project.unknown_diagram_kinds(&main, &known).unwrap();
    c.query_drop("UPDATE diagram_diagram SET id = 0 WHERE id = 200").unwrap();
    assert_eq!((&after[..3], project.unknown_diagram_kinds(&main, &known).unwrap()), (&["", "DRAFT", "k00"].map(String::from)[..], after.clone()));
    c.query_drop("DELETE FROM diagram_diagram WHERE id NOT IN (0, 1)").unwrap();
    assert!(matches!(project.unknown_diagram_kinds(&main, &known), Err(Error::Damaged { why, .. }) if why.contains("longer than")));
    c.query_drop("DROP TABLE diagram_diagram").unwrap();
    c.query_drop("CREATE TABLE diagram_diagram (id INT NOT NULL PRIMARY KEY, kind VARCHAR(64) CHARACTER SET utf16 NULL)").unwrap();
    c.query_drop("INSERT INTO diagram_diagram (id, kind) VALUES (1, 'draft'), (2, 'legacy.kind')").unwrap();
    assert_eq!(project.unknown_diagram_kinds(&main, &known).unwrap(), ["legacy.kind"], "another character set");
    // Only a kind read whole matches a known one: one longer than what is read is unknown, though
    // the part read is known; and the kinds given are in byte order once cut.
    c.query_drop("DROP TABLE diagram_diagram").unwrap();
    c.query_drop("CREATE TABLE diagram_diagram (id INT NOT NULL PRIMARY KEY, kind MEDIUMTEXT NULL)").unwrap();
    let (a, b, c257) = ("a".repeat(256), "b".repeat(255), "c".repeat(257));
    let stored = [a.clone(), format!("{a}x"), format!("{b}z"), format!("{b}é"), format!("{c257}y")];
    for (id, kind) in stored.iter().enumerate() {
        c.exec_drop("INSERT INTO diagram_diagram (id, kind) VALUES (?, ?)", (id, kind)).unwrap();
    }
    let given = project.unknown_diagram_kinds(&main, &[a.as_str(), c257.as_str()]).unwrap();
    assert_eq!(given, [a.clone(), b.clone(), format!("{b}z"), "c".repeat(256)], "cut kinds unknown, in byte order");
    // A generated `kind` holds no stored kind: damaged, as the model's shape check finds it, not
    // its computed value given as a kind (AR-752).
    for generated in ["VIRTUAL", "STORED"] {
        c.query_drop("DROP TABLE diagram_diagram").unwrap();
        c.query_drop(format!(
            "CREATE TABLE diagram_diagram (id INT NOT NULL PRIMARY KEY, kind VARCHAR(64) GENERATED ALWAYS AS ('legacy.kind') {generated})"
        ))
        .unwrap();
        c.query_drop("INSERT INTO diagram_diagram (id) VALUES (1)").unwrap();
        let read = project.unknown_diagram_kinds(&main, &known);
        assert!(matches!(&read, Err(Error::Damaged { why, .. }) if why.contains("generated")), "{generated}: {read:?}");
    }
    c.query_drop("DROP TABLE diagram_diagram").unwrap();
    c.query_drop("CREATE VIEW diagram_diagram AS SELECT 'legacy.kind' AS kind").unwrap();
    assert!(matches!(project.unknown_diagram_kinds(&main, &known), Err(Error::Damaged { .. })));
    drop(c);
    project.close().unwrap();
}

#[test]
fn a_long_text_in_any_script_is_written_and_read_back_whole() {
    let env = Env::new("long");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Long", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    // The longest text the store takes, in a script of three bytes a character: more than a TEXT
    // column holds. (Commands cap their parameters lower, so the rows carry it directly.)
    let mut written = rows_of(model().doc(), &schema);
    let entities = schema.tables().iter().position(|t| t.name == "sketch_class").unwrap();
    let name = schema.tables()[entities].columns.iter().position(|c| c.name == "name").unwrap();
    written.tables[entities][0][name] = rows::Cell::Text("顧".repeat(archforge_mof::MAX_STRING).into());
    project.write_model(&schema, &written).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), written);
    project.close().unwrap();
}

#[test]
fn a_damaged_database_is_refused_with_a_reason_and_without_reading_it() {
    let env = Env::new("damaged");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Damaged", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &rows_of(model().doc(), &schema)).unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let refused = |c: &mut mysql::Conn, damage: &[&str], undo: &[&str]| {
        for d in damage {
            c.query_drop(*d).unwrap_or_else(|e| panic!("{d}: {e}"));
        }
        let e = project.read_model(&schema).expect_err("a damaged model was read");
        for u in undo {
            c.query_drop(*u).unwrap_or_else(|e| panic!("{u}: {e}"));
        }
        assert!(matches!(e, Error::Damaged { .. }), "{e:?}");
        e.to_string()
    };
    // A column of a type longer than the one written: its cells could be any size.
    let e = refused(&mut c, &["ALTER TABLE sketch_class MODIFY `name` LONGTEXT NULL"], &["ALTER TABLE sketch_class MODIFY `name` MEDIUMTEXT NULL"]);
    assert!(e.contains("shape"), "{e}");
    // A view in place of a table.
    let e = refused(
        &mut c,
        &["RENAME TABLE sketch_class TO sketch_class_kept", "CREATE VIEW sketch_class AS SELECT * FROM sketch_class_kept"],
        &["DROP VIEW sketch_class", "RENAME TABLE sketch_class_kept TO sketch_class"],
    );
    assert!(e.contains("not a table"), "{e}");
    // A column more, or one missing.
    let e = refused(&mut c, &["ALTER TABLE sketch_class ADD COLUMN `extra` INT NULL"], &["ALTER TABLE sketch_class DROP COLUMN `extra`"]);
    assert!(e.contains("shape"), "{e}");
    // A generated column of the right name and type, computed on every read.
    let e = refused(
        &mut c,
        &[
            "ALTER TABLE sketch_association DROP COLUMN `name`",
            "ALTER TABLE sketch_association ADD COLUMN `name` MEDIUMTEXT AS (REPEAT(HEX(`id`), 1000)) VIRTUAL AFTER `id`",
        ],
        &["ALTER TABLE sketch_association DROP COLUMN `name`", "ALTER TABLE sketch_association ADD COLUMN `name` MEDIUMTEXT NULL AFTER `id`"],
    );
    assert!(e.contains("shape"), "{e}");
    // A model table named in another case: the database finds it under either name, so it is
    // neither read as missing nor cleared as the model's.
    let e = refused(
        &mut c,
        &["RENAME TABLE sketch_class TO class_kept", "RENAME TABLE class_kept TO SKETCH_CLASS"],
        &["RENAME TABLE SKETCH_CLASS TO class_kept", "RENAME TABLE class_kept TO sketch_class"],
    );
    assert!(e.contains("another case"), "{e}");
    // A table far wider than any model table, beside the ones read: refused, not read short.
    let wide: Vec<String> = (0..700).map(|i| format!("ADD COLUMN `w{i}` INT NULL")).collect();
    let drop_wide: Vec<String> = (0..700).map(|i| format!("DROP COLUMN `w{i}`")).collect();
    let e = refused(
        &mut c,
        &[&format!("ALTER TABLE sketch_class {}", wide.join(", "))],
        &[&format!("ALTER TABLE sketch_class {}", drop_wide.join(", "))],
    );
    assert!(e.contains("more columns"), "{e}");
    // A table the model uses, gone: refused as lost, not read as never used.
    let e = refused(&mut c, &["RENAME TABLE sketch_property TO property_kept"], &["RENAME TABLE property_kept TO sketch_property"]);
    assert!(e.contains("missing"), "{e}");
    // The list of the tables in use, of another shape: a name written to it could be cut short.
    let e = refused(
        &mut c,
        &["ALTER TABLE model_tables MODIFY `name` VARCHAR(63) NOT NULL"],
        &["ALTER TABLE model_tables MODIFY `name` VARCHAR(64) NOT NULL"],
    );
    assert!(e.contains("shape"), "{e}");
    // The places of the parts and the marks are the only record of a list of parts: one that cannot
    // be is refused, never left out.
    c.query_drop("SET foreign_key_checks = 0").unwrap();
    let part = "(SELECT * FROM (SELECT `id` FROM model_part WHERE `place` IS NOT NULL ORDER BY `id` LIMIT 1) AS one)";
    let kept: Vec<u8> = c.query_first(format!("SELECT `place` FROM model_part WHERE `id` = {part}")).unwrap().unwrap();
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let id: Vec<u8> = c.query_first(format!("SELECT {part}")).unwrap().unwrap();
    let set = |place: &[u8]| format!("UPDATE model_part SET `place` = x'{}' WHERE `id` = x'{}'", hex(place), hex(&id));
    let list = kept[16..].iter().position(|b| *b == 0).unwrap() + 16;
    for (place, why) in [
        (kept[..15].to_vec(), "does not read"),
        (kept[..list].to_vec(), "does not read"),
        (kept[..=list].iter().copied().chain(std::iter::repeat_n(1, archforge_mof::places::MAX_RANK + 1)).collect(), "does not read"),
        ([&kept[..16], b"no_such_list", &kept[list..]].concat(), "is in a list this Archforge does not know"),
    ] {
        let e = refused(&mut c, &[&set(&place)], &[&set(&kept)]);
        assert!(e.contains(why), "{e}");
    }
    let mark = |list: &str, n: u8| format!("INSERT INTO model_order VALUES (x'{}', '{list}', x'{}')", hex(&[n; 16]), hex(&[7; 16]));
    let clear = "DELETE FROM model_order WHERE `mark` = x'07070707070707070707070707070707'";
    let e = refused(&mut c, &[&mark("no_such_list", 1)], &[clear]);
    assert!(e.contains("names a list this Archforge does not know"), "{e}");
    let e = refused(&mut c, &[&mark("", 1), &mark("", 2)], &[clear]);
    assert!(e.contains("marked twice"), "{e}");
    // After every repair the model reads again.
    assert!(project.read_model(&schema).is_ok());
    drop(c);
    project.close().unwrap();
}

/// A failed save says whether a version exists, by the head and by whether the server answered;
/// a retry then finds nothing left and makes no second version.
#[test]
fn a_save_says_whether_it_made_a_version_and_a_retry_makes_no_second_one() {
    use archforge_project::{AfterFailure, Author, Saved};
    let env = Env::new("made");
    let schema = schema();
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &rows_of(model().doc(), &schema)).unwrap();
    let lost = || mysql::Error::IoError(std::io::ErrorKind::TimedOut.into());

    // The server refuses an empty message: it answered, the head did not move, so no version.
    let refused = project.save_version("", &Author::person("")).unwrap_err();
    assert_eq!(refused.version, AfterFailure::NoVersion, "{}", refused.error);
    // A lost reply with a head that did not move: the commit may still be running.
    assert_eq!(project.save_with(|_| Err(lost())).unwrap_err().version, AfterFailure::CannotTell);
    assert!(project.has_unsaved().unwrap(), "the work is still there");

    // The commit went through and only its reply was lost: the moved head proves the version.
    let made = project.save_with(|c| c.query_drop("CALL DOLT_COMMIT('-m', 'Kept', '--author', 'T <t@t>')").and(Err(lost()))).unwrap_err();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let newest: String = c.query_first("SELECT commit_hash FROM dolt_log LIMIT 1").unwrap().unwrap();
    assert_eq!(made.version, AfterFailure::Version(newest));
    assert_eq!(project.save_version("Again", &Author::person("")).unwrap(), Saved::NothingNew, "the retry makes no second version");
    project.close().unwrap();
}

/// The versions of a line: every kind of commit in one history, read a page at a time.
#[test]
fn the_versions_are_saves_only_newest_first_and_a_page_starts_after_a_version() {
    use archforge_project::CHAT_AUTHOR;
    let env = Env::new("versions");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let mut commit = |message: &str, author: &str| -> String {
        c.exec_drop("CALL DOLT_COMMIT('--allow-empty', '-m', ?, '--author', ?)", (message, author)).unwrap();
        c.query_first("SELECT commit_hash FROM dolt_log LIMIT 1").unwrap().unwrap()
    };
    let now = || timestamp(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());

    // The root, the creation and a chat commit: nothing to list yet.
    let chat = commit("Chat 1: turn 1", CHAT_AUTHOR);
    assert_eq!(project.versions(None, 50).unwrap().versions, []);

    let before = now();
    let automatic = commit("Saved 2026-11-08T10:00:00Z", "Archforge <archforge@localhost>");
    let after = now();
    // A person's name decides nothing: this one is named like the chat, the next chat like a person.
    let typed = commit("Saved the day", "Archforge chat <archforge@localhost>");
    commit("Chat 1: turn 2", "Ada <chat@localhost>");
    let agent = commit("Work of the agent", "Chat 3 <agent@localhost>");
    let newest = commit("Renamed Customer", "Ada Lovelace <archforge@localhost>");

    let first = project.versions(None, 2).unwrap();
    let hashes = |page: &archforge_project::Versions| page.versions.iter().map(|v| v.hash.clone()).collect::<Vec<_>>();
    assert_eq!(hashes(&first), [newest.clone(), agent.clone()]);
    assert!(first.more);
    assert_eq!(first.versions[0].previous.as_ref(), Some(&agent));
    assert_eq!(first.versions[1].previous.as_ref(), Some(&typed), "past the chat commit, not the Dolt parent; and off the page");
    assert_eq!(first.versions[0].author.as_deref(), Some("Ada Lovelace"));
    assert_eq!(first.versions[0].description.as_deref(), Some("Renamed Customer"));
    assert!(!first.versions[0].by_agent);
    assert_eq!(first.versions[1].author.as_deref(), Some("Chat 3"));
    assert!(first.versions[1].by_agent);

    // A save made meanwhile shifts nothing: the next page still starts after the same version.
    commit("One more", "Ada <archforge@localhost>");
    let second = project.versions(Some(&agent), 2).unwrap();
    assert_eq!(hashes(&second), [typed.clone(), automatic.clone()]);
    assert!(!second.more, "the root and the creation are left out");
    assert_eq!(second.versions[0].previous.as_ref(), Some(&automatic));
    assert_eq!(second.versions[0].description.as_deref(), Some("Saved the day"));
    assert_eq!(second.versions[0].author.as_deref(), Some("Archforge chat"));
    let oldest = &second.versions[1];
    assert_eq!((oldest.description.as_ref(), oldest.author.as_ref(), oldest.previous.as_ref()), (None, None, None));
    assert!(before <= oldest.date && oldest.date <= after, "in UTC: {before} {} {after}", oldest.date);

    for not_one in [chat.as_str(), "nosuchversion"] {
        assert!(matches!(project.versions(Some(not_one), 2), Err(Error::NotAVersion { commit }) if commit == not_one));
    }
    assert!(matches!(project.versions(None, 201), Err(Error::TooLarge { size: 201, .. })));
    project.close().unwrap();
}

/// On a branch, the versions from where it parts from `main` on are marked shared, whatever page
/// they come on and though `main` has moved since; on `main` none is.
#[test]
fn a_branch_marks_the_versions_it_shares_with_main() {
    use archforge_project::SafeBranch;
    let env = Env::new("shared");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let commit = |c: &mut mysql::Conn, message: &str, author: &str| -> String {
        c.exec_drop("CALL DOLT_COMMIT('--allow-empty', '-m', ?, '--author', ?)", (message, author)).unwrap();
        c.query_first("SELECT commit_hash FROM dolt_log LIMIT 1").unwrap().unwrap()
    };
    let saved = "Ada <archforge@localhost>";
    let mut main = on_branch(&project, "main");
    let first = commit(&mut main, "First", saved);
    let second = commit(&mut main, "Second", saved);
    // The branch parts at a chat commit, which is not a version itself.
    commit(&mut main, "Chat 1: turn 1", archforge_project::CHAT_AUTHOR);
    main.query_drop("CALL DOLT_BRANCH('other')").unwrap();
    main.query_drop("CALL DOLT_BRANCH('same')").unwrap();
    commit(&mut main, "Later on main", saved);
    let mut other = on_branch(&project, "other");
    let own = commit(&mut other, "Own", saved);
    let newest = commit(&mut other, "Newest", saved);

    let marks = |page: archforge_project::Versions| page.versions.into_iter().map(|v| (v.hash, v.shared)).collect::<Vec<_>>();
    let reader = project.version_reader();
    let other_branch = SafeBranch::found("other").unwrap();
    let all = [(newest.clone(), false), (own.clone(), false), (second.clone(), true), (first.clone(), true)];
    assert_eq!(marks(reader.versions_on(&other_branch, None, 50).unwrap()), all);
    assert_eq!(marks(reader.versions_on(&other_branch, Some(&own), 1).unwrap()), [all[2].clone()], "the base went by before the page");
    assert_eq!(marks(reader.versions_on(&other_branch, None, 1).unwrap()), [all[0].clone()], "the base is beyond the page");
    let same = marks(reader.versions_on(&SafeBranch::found("same").unwrap(), None, 50).unwrap());
    assert_eq!(same, [(second.clone(), true), (first.clone(), true)], "nothing of its own yet");
    for on_main in ["main", "MAIN"] {
        let page = reader.versions_on(&SafeBranch::found(on_main).unwrap(), None, 50).unwrap();
        assert_eq!(page.versions.len(), 3);
        assert!(page.versions.iter().all(|v| !v.shared), "{on_main}");
    }
    project.close().unwrap();
}

/// Dolt takes every stored name as a branch, keeps names apart that differ only in case as typed,
/// and a `USE` of each reaches that branch.
#[test]
fn every_typed_name_is_a_branch_dolt_takes_and_a_use_reaches() {
    use archforge_project::SafeBranch;
    let env = Env::new("branches");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE project").unwrap();
    let emoji = "😀".repeat(60);
    let hash = "0123456789abcdefghijklmnopqrstuv";
    for text in [
        "plain-1_x",
        "Foo",
        "foo",
        "FOO",
        "Release 1",
        "李雷 Ü",
        "a'b`c;d/e",
        "a.b",
        "a.lock",
        "..",
        "-D",
        "--amend",
        "head",
        "HEAD",
        hash,
        emoji.as_str(),
    ] {
        let name = SafeBranch::typed(text).unwrap();
        c.exec_drop("CALL DOLT_BRANCH(?)", (name.stored(),)).unwrap_or_else(|e| panic!("{text:?} as {}: {e}", name.stored()));
        c.query_drop(format!("USE `project/{}`", name.stored())).unwrap();
        let active: String = c.query_first("SELECT active_branch()").unwrap().unwrap();
        assert_eq!(active, name.stored(), "{text:?}");
        c.query_drop("USE project").unwrap();
    }
    project.close().unwrap();
}

/// A project with the branches named, each on its own connection for the test to write through.
fn on_branch(project: &Project, branch: &str) -> mysql::Conn {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{branch}`")).unwrap();
    c
}

/// What the list says of each branch, in order.
fn listed(project: &Project, max: usize) -> Vec<(String, Option<bool>, bool)> {
    project.branches(max).unwrap().listed.into_iter().map(|b| (b.name, b.unsaved, b.current)).collect()
}

/// Reads, writes, saves and a reader made before the move all follow the current branch.
#[test]
fn every_connection_follows_the_current_branch() {
    use archforge_project::SafeBranch;
    let env = Env::new("follow");
    let schema = schema();
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let empty = project.read_model(&schema).unwrap();
    project.write_model(&schema, &rows_of(model().doc(), &schema)).unwrap();
    project.commit("On main").unwrap();
    let on_main = project.read_model(&schema).unwrap();
    on_branch(&project, "main").query_drop("CALL DOLT_BRANCH('other')").unwrap();
    let reader = project.version_reader();

    project.set_current_branch(SafeBranch::found("other").unwrap());
    assert!(matches!(project.write_model(&schema, &empty), Err(Error::NotTaken)), "nothing is written over a branch not read");
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &empty).unwrap();
    assert!(project.has_unsaved().unwrap());
    assert!(project.commit("On other").unwrap());
    assert_eq!(project.newest_commit_messages(1).unwrap(), ["On other"]);
    assert_eq!(reader.versions(None, 1).unwrap().versions[0].description.as_deref(), Some("On other"), "a reader made before the move");
    assert_eq!(project.read_model(&schema).unwrap(), empty, "the shape checks see this branch");

    project.set_current_branch(SafeBranch::found("MAIN").unwrap());
    assert_eq!(project.newest_commit_messages(1).unwrap(), ["On main"]);
    assert_eq!(project.read_model(&schema).unwrap(), on_main);
    assert!(!project.has_unsaved().unwrap(), "the other branch's save left main as it was");
    let current: Vec<_> = listed(&project, 10).into_iter().filter(|b| b.2).map(|b| b.0).collect();
    assert_eq!(current, ["main"], "the case it was asked by does not make a second current branch");
    project.close().unwrap();
}

/// Each branch answers for itself, chat changes are not unsaved work, and a bad name is kept.
#[test]
fn the_branch_list_reads_each_branch_and_counts_only_the_model() {
    use archforge_project::{SafeBranch, UnsafeBranch};
    let env = Env::new("branches2");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let mut main = on_branch(&project, "main");
    for branch in ["chatty", "clean", "edited", "a;b"] {
        main.exec_drop("CALL DOLT_BRANCH(?)", (branch,)).unwrap();
    }
    on_branch(&project, "chatty").query_drop("CREATE TABLE chat_turn (id INT PRIMARY KEY)").unwrap();
    on_branch(&project, "edited").query_drop("CREATE TABLE sketch_extra (id INT PRIMARY KEY)").unwrap();
    let row = |name: &str, unsaved, current| (name.to_string(), unsaved, current);
    let expected = |main_unsaved, hostile| {
        vec![
            row("a;b", hostile, false),
            row("chatty", Some(false), false),
            row("clean", Some(false), false),
            row("edited", Some(true), false),
            row("main", main_unsaved, true),
        ]
    };
    assert_eq!(listed(&project, 10), expected(Some(false), Some(false)));

    // The current branch's own status differs from each branch's, so only theirs can decide.
    main.query_drop("CREATE TABLE sketch_on_main (id INT PRIMARY KEY)").unwrap();
    on_branch(&project, "a;b").query_drop("CREATE TABLE sketch_x (id INT PRIMARY KEY)").unwrap();
    assert_eq!(listed(&project, 10), expected(Some(true), None), "chatty stays clean though main is not, and a;b cannot be read");

    project.set_current_branch(SafeBranch::found("chatty").unwrap());
    let from_chatty = listed(&project, 10);
    assert_eq!((from_chatty[3].1, from_chatty[1].2), (Some(true), true), "edited is unsaved seen from a branch that is not");

    let list = project.branches(10).unwrap();
    assert_eq!(list.listed[0].usable, Err(UnsafeBranch::Character(';')));
    assert_eq!((list.listed.len(), list.cut), (5, false));
    let at_limit = project.branches(5).unwrap();
    assert_eq!((at_limit.listed.len(), at_limit.cut), (5, false));
    let over = project.branches(4).unwrap();
    assert_eq!((over.listed.len(), over.cut), (4, true));
    project.close().unwrap();
}

/// A list over the most branches is refused before anything is read: the refusal comes even where
/// a connection could not be opened.
#[test]
fn a_list_of_more_branches_than_the_most_is_refused_before_it_is_read() {
    use archforge_project::{MAX_BRANCHES, SafeBranch};
    let env = Env::new("cap");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    assert_eq!(project.branches(MAX_BRANCHES).unwrap().listed.len(), 1);
    let refused =
        |e: Error| matches!(e, Error::TooLarge { what: "a list", size, max, unit: "branches" } if size == MAX_BRANCHES + 1 && max == MAX_BRANCHES);
    assert!(refused(project.branches(MAX_BRANCHES + 1).unwrap_err()));
    project.set_current_branch(SafeBranch::found("nosuchbranch").unwrap());
    assert!(matches!(project.branches(MAX_BRANCHES), Err(Error::Sql { .. })), "this branch cannot be opened");
    assert!(refused(project.branches(MAX_BRANCHES + 1).unwrap_err()), "the refusal needed no connection");
    project.close().unwrap();
}

/// A commit that went through on one branch is reported with that branch's head, however the
/// current branch moved before the failure was looked at; a branch gone by then cannot be told.
#[test]
fn a_lost_reply_is_read_back_from_the_branch_the_save_started_on() {
    use archforge_project::{AfterFailure, SafeBranch};
    let env = Env::new("landed");
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let mut main = on_branch(&project, "main");
    for branch in ["landed", "gone"] {
        main.exec_drop("CALL DOLT_BRANCH(?)", (branch,)).unwrap();
        on_branch(&project, branch).query_drop("CREATE TABLE sketch_extra (id INT PRIMARY KEY)").unwrap();
    }
    let schema = schema();
    let lost = || mysql::Error::IoError(std::io::ErrorKind::TimedOut.into());
    let found = |name: &str| SafeBranch::found(name).unwrap();
    project.set_current_branch(found("landed"));
    project.prepare_model(&schema).unwrap();
    let landed = project
        .save_with(|c| {
            let done = c.query_drop("CALL DOLT_COMMIT('-m', 'Kept', '--author', 'T <t@t>')");
            project.set_current_branch(found("main"));
            done.and(Err(lost()))
        })
        .unwrap_err();
    let newest: String = on_branch(&project, "landed").query_first("SELECT commit_hash FROM dolt_log LIMIT 1").unwrap().unwrap();
    assert_eq!(landed.version, AfterFailure::Version(newest));

    project.set_current_branch(found("gone"));
    project.prepare_model(&schema).unwrap();
    let unknown = project
        .save_with(|_| {
            project.set_current_branch(found("main"));
            main.query_drop("CALL DOLT_BRANCH('-D', '-f', 'gone')").unwrap();
            Err(lost())
        })
        .unwrap_err();
    assert_eq!(unknown.version, AfterFailure::CannotTell);
    project.close().unwrap();
}

/// A project with its model saved and the branches named made from it.
fn with_branches(env: &Env, schema: &ModelSchema, branches: &[&str]) -> Project {
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(schema).unwrap();
    project.write_model(schema, &rows_of(model().doc(), schema)).unwrap();
    project.commit("Saved").unwrap();
    let mut main = on_branch(&project, "main");
    for branch in branches {
        main.exec_drop("CALL DOLT_BRANCH(?)", (branch,)).unwrap();
    }
    project
}

/// Each hazard refuses the branch that has it, by its own reason and only that branch.
#[test]
fn a_branch_is_checked_for_itself_and_the_current_one_decides_nothing() {
    use archforge_project::{FORMAT, SafeBranch};
    let env = Env::new("checks");
    let schema = schema();
    let names = ["newer", "trigger", "procedure", "event", "other", "clean", "bare"];
    let project = with_branches(&env, &schema, &names);
    let found = |name: &str| SafeBranch::found(name).unwrap();
    let newer = FORMAT + 1;
    let format = format!("UPDATE settings SET `value` = '{newer}' WHERE `key` = 'format'");
    let trigger = "CREATE TRIGGER t BEFORE UPDATE ON settings FOR EACH ROW SET NEW.`value` = NEW.`value`";
    let procedure = "CREATE PROCEDURE p() SELECT 1";
    let event = "CREATE EVENT e ON SCHEDULE EVERY 1 DAY DO SELECT 1";
    let other = "UPDATE settings SET `value` = 'not this model' WHERE `key` = 'model_schema'";
    for (name, statement) in [
        ("newer", format.as_str()),
        ("trigger", trigger),
        ("procedure", procedure),
        ("event", event),
        ("other", other),
        ("bare", "DROP TABLE settings"),
    ] {
        on_branch(&project, name).query_drop(statement).unwrap();
    }
    let on_main = project.read_model(&schema).unwrap();
    let unmoved = |p: &Project| {
        assert_eq!(p.current_branch(), found("main"));
        assert_eq!(p.read_model(&schema).unwrap(), on_main, "the current branch reads as before");
    };

    assert_eq!(project.check_branch(&found("clean"), &schema).unwrap(), on_main);
    unmoved(&project);
    assert!(
        matches!(project.check_branch(&found("newer"), &schema), Err(Error::NewerFormat { found, supported }) if found == newer && supported == FORMAT)
    );
    unmoved(&project);
    for (name, reason) in [("trigger", "triggers"), ("procedure", "stored procedures"), ("event", "events")] {
        assert!(matches!(project.check_branch(&found(name), &schema), Err(Error::Scripted { what, .. }) if what == reason), "{name}");
        unmoved(&project);
    }
    assert!(matches!(project.check_branch(&found("other"), &schema), Err(Error::OtherModel { .. })));
    unmoved(&project);
    assert!(matches!(project.check_branch(&found("bare"), &schema), Err(Error::Damaged { why, .. }) if why == "it has no settings table"));
    unmoved(&project);
    let missing = project.check_branch(&found("nosuchbranch"), &schema).unwrap_err().to_string();
    assert!(missing.contains("its project/nosuchbranch database cannot be used"), "{missing}");
    unmoved(&project);

    // The other way round: from a current branch with each hazard, a clean target passes.
    for name in ["newer", "trigger", "procedure", "event"] {
        project.set_current_branch(found(name));
        assert_eq!(project.check_branch(&found("clean"), &schema).unwrap(), on_main, "seen from {name}");
        assert_eq!(project.current_branch(), found(name));
    }
    project.close().unwrap();
}

/// A branch that has not had its model prepared gets it there and nowhere else, its own rows are
/// what comes back, and conversation tables waiting on it are no part of the check.
#[test]
fn a_branch_is_prepared_and_read_on_its_own() {
    use archforge_project::SafeBranch;
    let env = Env::new("own");
    let schema = schema();
    let project =
        Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Commerce platform", "test", &timestamp(1_761_670_800)).unwrap();
    let found = |name: &str| SafeBranch::found(name).unwrap();
    // Made before the model was: this branch has no fingerprint yet.
    on_branch(&project, "main").query_drop("CALL DOLT_BRANCH('fresh')").unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &rows_of(model().doc(), &schema)).unwrap();
    on_branch(&project, "fresh").query_drop("CREATE TABLE chat_turn (id INT PRIMARY KEY)").unwrap();
    let on_main = project.read_model(&schema).unwrap();
    let fresh = project.check_branch(&found("fresh"), &schema).unwrap();
    assert_ne!(fresh, on_main, "the branch's own rows, not the current branch's");
    assert_eq!((project.current_branch(), project.read_model(&schema).unwrap()), (found("main"), on_main));
    let mut c = on_branch(&project, "fresh");
    let kept: Option<String> = c.query_first("SELECT `value` FROM settings WHERE `key` = 'model_schema'").unwrap();
    assert!(kept.is_some(), "the fingerprint went to the branch checked");
    project.close().unwrap();
}

/// One row for every table and one entry for every list of the model, every reference among them to
/// the first table's row, every part a row more of its own, and a mark for every list and for who owns
/// whom.
fn one_of_each(schema: &ModelSchema) -> rows::Rows {
    use rows::Cell;
    let universe = archforge_notations::fake::NOTATIONS.universe().unwrap();
    let rules = archforge_notations::fake::NOTATIONS.list_rules();
    let mut next = ids(0);
    let id: Vec<Uuid> = schema.tables().iter().map(|_| next()).collect();
    let owns = |p: PropId| universe.prop(p).unwrap().is_composite;
    let value = |p: PropId| match universe.prop(p).unwrap().ty {
        TypeRef::Data(d) => match universe.data_type(d).unwrap().kind {
            DataKind::String => Cell::Text("x".into()),
            DataKind::Boolean => Cell::Bool(true),
            DataKind::Real => Cell::Real(1.0),
            _ => Cell::Int(1),
        },
        _ => Cell::Id(id[0]),
    };
    let row = |t: &archforge_mof::schema::Table, id: Uuid| -> Vec<Cell> {
        t.columns.iter().map(|c| c.prop.map_or(Cell::Id(id), |p| if owns(p) { Cell::Null } else { value(p) })).collect()
    };
    let mut rows = rows::Rows { tables: schema.tables().iter().zip(&id).map(|(t, id)| vec![row(t, *id)]).collect(), ..rows::Rows::default() };
    let mut part = |rows: &mut rows::Rows, p: PropId| {
        // A part of the last table's class where the list takes any element.
        let fits = |t: &archforge_mof::schema::Table| universe.conforms(t.class, universe.prop(p).unwrap().ty);
        let at = schema.tables().iter().position(fits).unwrap_or(schema.tables().len() - 1);
        let id = next();
        rows.tables[at].push(row(&schema.tables()[at], id));
        Cell::Id(id)
    };
    for (at, t) in schema.tables().iter().enumerate() {
        for (column, p) in t.columns.iter().enumerate().filter_map(|(n, c)| Some((n, c.prop.filter(|p| owns(*p))?))) {
            rows.tables[at][0][column] = part(&mut rows, p);
        }
    }
    for (n, j) in (0u8..).zip(schema.junctions()) {
        let entry = if owns(j.prop) { part(&mut rows, j.prop) } else { value(j.prop) };
        rows.junctions.push(vec![(id[0], 0, entry)]);
        let ranks = if !owns(j.prop) { vec![] } else { vec![if rules.of(j.prop) == ListRule::NoOrder { Rank::none() } else { Rank::at(0) }] };
        rows.order.ranks.push(ranks);
        rows.order.marks.push(vec![(id[0], Mark([n; 16]))]);
    }
    rows.order.tree = Some(Mark([0xff; 16]));
    rows
}

/// Every element has one row in one table, and every column that holds an element's id is a foreign
/// key to it, by what the database says of its columns: an element's owner, and a list's owner and its
/// entries too. One that names no element is refused, and so is an element's removal while something
/// names it. What rests on an element refers to it by its anchor, with the digest that has, and to no
/// other.
#[test]
fn every_reference_to_an_element_is_a_foreign_key() {
    let env = Env::new("held");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Held", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let written = one_of_each(&schema);
    project.write_model(&schema, &written).unwrap();
    assert!(project.commit("Saved").unwrap());
    let mut c = working(&project);
    let of_an_element: BTreeSet<(String, String)> = c
        .query(
            "SELECT table_name, column_name FROM information_schema.columns
             WHERE table_schema = 'project' AND column_type = 'binary(16)' AND column_name NOT IN ('owner_and_claim', 'mark')
             AND (column_name <> 'id' OR table_name = 'model_anchor') AND column_name NOT IN ('on_part', 'on_digest')
             AND table_name NOT LIKE 'chat%' AND table_name <> 'model_claim'",
        )
        .unwrap()
        .into_iter()
        .collect();
    let held: BTreeSet<(String, String)> = held_by(&mut c).into_keys().collect();
    assert_eq!(held, of_an_element);
    assert_eq!(held, schema.references().map(|(table, column)| (table.to_string(), column.to_string())).collect(), "every list was made");
    // Nothing of these rests on anything.
    c.query_drop("INSERT INTO model_rest SELECT id, id, owner_and_claim FROM model_anchor LIMIT 1").unwrap();
    for (table, column) in &held {
        let refused = c.query_drop(format!("UPDATE `{table}` SET `{column}` = UNHEX('00000000000000000000000000000abc')"));
        assert!(refused.is_err_and(|e| e.to_string().contains("Foreign key violation")), "{table}.{column}");
    }
    let rests: Vec<(String, String, String, String)> = c
        .query(
            "SELECT table_name, column_name, referenced_table_name, referenced_column_name FROM information_schema.key_column_usage
             WHERE table_schema = 'project' AND constraint_name = 'held_rests' ORDER BY ordinal_position",
        )
        .unwrap();
    let pairs = [("on_part", "id"), ("on_digest", "owner_and_claim")];
    let expected = pairs.map(|(column, of)| ["model_rest", column, "model_anchor", of].map(String::from).into());
    assert_eq!(rests, expected);
    for pair in ["UNHEX('00000000000000000000000000000abc'), owner_and_claim", "id, UNHEX('00000000000000000000000000000abc')"] {
        let refused = c.query_drop(format!("REPLACE INTO model_rest SELECT id, {pair} FROM model_anchor LIMIT 1"));
        assert!(refused.is_err_and(|e| e.to_string().contains("Foreign key violation")), "{pair}");
    }
    c.query_drop("DELETE FROM model_rest").unwrap();
    let parts: BTreeSet<Vec<u8>> = c.query("SELECT id FROM model_part").unwrap().into_iter().collect();
    assert_eq!(parts.len(), written.tables.iter().map(Vec::len).sum::<usize>(), "one row for every element");
    let refused = c.query_drop("DELETE FROM model_part").expect_err("elements that others name");
    assert!(refused.to_string().contains("Foreign key violation"), "{refused}");
    drop(c);
    // Everything goes at once all the same, and comes back.
    let mut none = written.clone();
    none.tables.iter_mut().for_each(Vec::clear);
    none.junctions.iter_mut().for_each(Vec::clear);
    none.order.ranks.iter_mut().for_each(Vec::clear);
    none.order.marks.iter_mut().for_each(Vec::clear);
    none.order.tree = None;
    project.write_model(&schema, &none).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), none);
    project.write_model(&schema, &written).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), written);
    assert!(!project.has_unsaved().unwrap());
    project.close().unwrap();
}

/// A write touches only the rows that differ from those the project holds, in the tables of the
/// lists as in the others, and an edit written and undone leaves nothing unsaved. What an addition
/// writes says nothing of its neighbours nor of the list.
#[test]
fn only_the_rows_that_differ_are_written_and_an_undone_edit_leaves_nothing_unsaved() {
    let env = Env::new("differ");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Differ", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = model();
    let sales = run(&mut s, "sketch.package.add", json!({ "name": "sales" }));
    let order = run(&mut s, "sketch.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "sketch.attribute.add", json!({ "class": order, "name": "id" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    // On a branch of its own, every change of a row of the model leaves a line behind.
    working(&project).query_drop("CALL DOLT_BRANCH('watched')").unwrap();
    project.set_current_branch(SafeBranch::typed("watched").unwrap());
    let mut c = project.server().connect().unwrap();
    c.query_drop("USE `project/watched`").unwrap();
    c.query_drop("CREATE TABLE touched (n INT NOT NULL PRIMARY KEY AUTO_INCREMENT, what VARCHAR(100) NOT NULL)").unwrap();
    let mut tables: Vec<String> = c.query("SELECT name FROM model_tables").unwrap();
    assert!(tables.iter().any(|t| t == "sketch_class_feature"), "{tables:?}");
    tables.extend(["model_part", "model_claim", "model_order", "model_anchor", "model_rest"].map(String::from));
    for table in &tables {
        for (n, change) in ["insert", "update", "delete"].iter().enumerate() {
            c.query_drop(format!(
                "CREATE TRIGGER t{n}_{table} AFTER {change} ON {table} FOR EACH ROW INSERT INTO touched (what) VALUES ('{change} {table}')"
            ))
            .unwrap();
        }
    }
    project.prepare_model(&schema).unwrap();
    let touched = |c: &mut mysql::Conn| {
        let mut what: Vec<String> = c.query("SELECT what FROM touched").unwrap();
        c.query_drop("DELETE FROM touched").unwrap();
        what.sort();
        what
    };
    project.write_model(&schema, &base).unwrap();
    assert_eq!(touched(&mut c), Vec::<String>::new(), "the same rows again");
    let expected = |rows: &[(&str, &str)]| {
        let mut what: Vec<String> = rows.iter().map(|(change, table)| format!("{change} {table}")).collect();
        what.sort();
        what
    };
    run(&mut s, "sketch.attribute.add", json!({ "class": order, "name": "total" }));
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    let of = ["model_part", "model_claim", "sketch_property", "sketch_class_feature"];
    assert_eq!(touched(&mut c), expected(&of.iter().map(|t| ("insert", *t)).collect::<Vec<_>>()), "an attribute more");
    s.undo().unwrap();
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    assert_eq!(touched(&mut c), expected(&of.iter().map(|t| ("delete", *t)).collect::<Vec<_>>()), "and undone");
    let mut renamed = base.clone();
    let class = schema.tables().iter().position(|t| t.name == "sketch_class").unwrap();
    let name = schema.tables()[class].columns.iter().position(|col| col.name == "name").unwrap();
    let row = renamed.tables[class].iter_mut().find(|row| row[0] == rows::Cell::Id(Uuid::parse(&order).unwrap())).unwrap();
    row[name] = rows::Cell::Text("Purchase".into());
    project.write_model(&schema, &renamed).unwrap();
    let of = [("update", "sketch_class"), ("update", "model_part"), ("delete", "model_claim"), ("insert", "model_claim")];
    assert_eq!(touched(&mut c), expected(&of), "another name");
    // A class that rests on its package has a row more, which follows the package's name.
    project.write_model(&schema, &base).unwrap();
    touched(&mut c);
    run(&mut s, "sketch.class.add", json!({ "package": sales, "name": archforge_notations::fake::UNIT }));
    let resting = rows_of(s.doc(), &schema);
    project.write_model(&schema, &resting).unwrap();
    let of = ["model_part", "model_claim", "sketch_class", "model_rest"];
    assert_eq!(touched(&mut c), expected(&of.map(|t| ("insert", t))), "a class that rests on its package");
    let mut renamed = resting.clone();
    let package = schema.tables().iter().position(|t| t.name == "sketch_package").unwrap();
    let name = schema.tables()[package].columns.iter().position(|col| col.name == "name").unwrap();
    let row = renamed.tables[package].iter_mut().find(|row| row[0] == rows::Cell::Id(Uuid::parse(&sales).unwrap())).unwrap();
    row[name] = rows::Cell::Text("Trade".into());
    project.write_model(&schema, &renamed).unwrap();
    let updated = ["sketch_package", "model_part", "model_anchor", "model_rest"].map(|t| ("update", t));
    assert_eq!(touched(&mut c), expected(&[&updated[..], &[("delete", "model_claim"), ("insert", "model_claim")]].concat()), "its package renamed");
    s.undo().unwrap();
    drop(c);
    // The same on main, where nothing watches.
    project.set_current_branch(SafeBranch::default());
    project.prepare_model(&schema).unwrap();
    s.redo().unwrap();
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    assert!(project.has_unsaved().unwrap());
    s.undo().unwrap();
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    assert!(!project.has_unsaved().unwrap());
    project.close().unwrap();
}

/// A project saved before its elements had a table of their own, or before that table said their
/// places, is refused as made for other tables and left as it is: under an earlier Archforge's
/// fingerprint, though its tables could take every column they lack, and without a fingerprint.
#[test]
fn a_project_saved_before_its_elements_were_held_is_refused_and_left_as_it_is() {
    let env = Env::new("before-parts");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let mut c = working(&project);
    for ((table, _), name) in held_by(&mut c) {
        c.query_drop(format!("ALTER TABLE `{table}` DROP FOREIGN KEY `{name}`")).unwrap();
    }
    let earlier = "UPDATE settings SET `value` = ? WHERE `key` = 'model_schema'";
    let made_so = [
        ("no places", "ALTER TABLE model_part DROP COLUMN `owner`, DROP COLUMN `place`", "DROP TABLE model_order"),
        ("no table of its elements", "DROP TABLE model_part", "DROP TABLE model_claim"),
    ];
    for (what, one, other) in made_so {
        c.query_drop(one).unwrap();
        c.query_drop(other).unwrap();
        for fingerprint in EARLIER_MODELS {
            c.exec_drop(earlier, (fingerprint,)).unwrap();
            commit_all(&mut c, "Saved by an earlier Archforge");
            let before = untouched(&project);
            let refused = project.prepare_model(&schema).expect_err(what);
            assert!(matches!(&refused, Error::OtherModel { found, .. } if found == fingerprint), "{what}: {refused:?}");
            assert_eq!(untouched(&project), before, "{what}: {fingerprint}");
        }
    }
    c.query_drop("DELETE FROM settings WHERE `key` = 'model_schema'").unwrap();
    commit_all(&mut c, "Saved without a fingerprint");
    let before = untouched(&project);
    assert!(matches!(project.prepare_model(&schema), Err(Error::OtherModel { .. })));
    assert_eq!(untouched(&project), before, "without a fingerprint");
    drop(c);
    project.close().unwrap();
}

/// A project that lost the table of what may exist once is damaged: it is neither read nor written,
/// so a merge is never left without it.
#[test]
fn a_project_without_what_holds_it_together_is_neither_read_nor_written() {
    let env = Env::new("no-claims");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let written = project.read_model(&schema).unwrap();
    let mut c = working(&project);
    c.query_drop("RENAME TABLE model_claim TO kept").unwrap();
    let refused = project.read_model(&schema).err();
    assert!(matches!(&refused, Some(Error::Damaged { why, .. }) if why.contains("model_claim")), "{refused:?}");
    assert!(matches!(project.write_model(&schema, &written), Err(Error::ChangedOutside)));
    c.query_drop("RENAME TABLE kept TO model_claim").unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), written);
    drop(c);
    project.close().unwrap();
}

/// Don't save takes away the tables made since the last save, whose rows refer to each other's, and
/// the rows go there again.
#[test]
fn tables_first_used_since_a_save_go_with_dont_save() {
    let env = Env::new("dont-save");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Tables", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let base = rows_of(archforge_notations::fake::NOTATIONS.new_project_session("Tables", ids(1 << 30)).unwrap().doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let more = rows_of(model().doc(), &schema);
    for _ in 0..2 {
        project.write_model(&schema, &more).unwrap();
        assert_eq!(project.read_model(&schema).unwrap(), more);
        project.discard("2026-01-01T00:00:00.000Z").unwrap();
        assert_eq!(project.read_model(&schema).unwrap(), base);
        assert!(!project.has_unsaved().unwrap());
    }
    project.close().unwrap();
}

/// A table first used since the last version goes again once nothing is in it, with its name in the
/// list of those in use, so an edit undone leaves nothing unsaved, closed and opened again too. One
/// the last version has stays, though nothing is in it.
#[test]
fn a_table_first_used_since_the_last_version_goes_with_its_last_row() {
    let env = Env::new("first-use");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Tables", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.prepare_model(&schema).unwrap();
    let base = rows_of(archforge_notations::fake::NOTATIONS.new_project_session("Tables", ids(1 << 30)).unwrap().doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let tables = |project: &Project| -> (Vec<String>, Vec<String>) {
        let mut c = working(project);
        (c.query("SHOW TABLES").unwrap(), c.query("SELECT name FROM model_tables ORDER BY name").unwrap())
    };
    let (saved, more) = (tables(&project), rows_of(model().doc(), &schema));
    for _ in 0..2 {
        project.write_model(&schema, &more).unwrap();
        assert_eq!(project.read_model(&schema).unwrap(), more);
        assert!(tables(&project).1.len() > saved.1.len());
        project.write_model(&schema, &base).unwrap();
        assert!(!project.has_unsaved().unwrap());
        assert_eq!(tables(&project), saved);
    }
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    assert!(!project.has_unsaved().unwrap(), "opened again");
    project.write_model(&schema, &more).unwrap();
    assert!(project.commit("More").unwrap());
    let used = tables(&project);
    for _ in 0..2 {
        project.write_model(&schema, &base).unwrap();
        assert_eq!(tables(&project), used, "tables of the last version");
    }
    assert_eq!(project.read_model(&schema).unwrap(), base);
    assert!(project.has_unsaved().unwrap());
    project.close().unwrap();
}

/// A Save that fails leaves the work as it was before, and what it staged counts for nothing: undone
/// then, it leaves nothing unsaved, a table first used for it included, and there is nothing to
/// save. The same when the reply was lost and what was staged stays: the next Save finds nothing new.
#[test]
fn work_undone_after_a_save_that_failed_leaves_nothing_unsaved() {
    let env = Env::new("failed-save");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Failed", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::fake::NOTATIONS.new_project_session("Failed", ids(1 << 30)).unwrap();
    run(&mut s, "sketch.package.add", json!({ "name": "shop" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let before = untouched(&project);
    let edited = rows_of(model().doc(), &schema);
    run(&mut s, "sketch.package.add", json!({ "name": "sales" }));
    let more = rows_of(s.doc(), &schema);
    let refused = |c: &mut mysql::Conn| c.query_drop("SELECT nothing FROM nowhere").map(|()| String::new());
    let lost = |_: &mut mysql::Conn| Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()));
    // Work in tables the last version has, and work that is the first of its kind.
    for work in [&more, &edited] {
        project.write_model(&schema, work).unwrap();
        assert_eq!(project.save_with(refused).unwrap_err().version, archforge_project::AfterFailure::NoVersion);
        assert!(project.has_unsaved().unwrap(), "the work is still there");
        assert_eq!(project.read_model(&schema).unwrap(), *work);
        project.write_model(&schema, &base).unwrap();
        assert!(!project.has_unsaved().unwrap());
        assert_eq!(untouched(&project), before);
    }
    project.write_model(&schema, &more).unwrap();
    assert_eq!(project.save_with(lost).unwrap_err().version, archforge_project::AfterFailure::CannotTell);
    project.write_model(&schema, &base).unwrap();
    assert!(!project.commit("Nothing to save").unwrap());
    assert!(!project.has_unsaved().unwrap());
    assert_eq!(untouched(&project), before);
    project.close().unwrap();
}

/// A Save whose staging fails, refused part of the way or with its reply lost after it staged
/// everything, is as one whose commit fails: the work stays, and undone it leaves nothing unsaved, a
/// table first used for it included, and nothing to save.
#[test]
fn work_undone_after_a_save_whose_staging_failed_leaves_nothing_unsaved() {
    type Staging = fn(&mut mysql::Conn, &[String]) -> Result<(), mysql::Error>;
    let env = Env::new("failed-staging");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Failed", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::fake::NOTATIONS.new_project_session("Failed", ids(1 << 30)).unwrap();
    run(&mut s, "sketch.package.add", json!({ "name": "shop" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let before = untouched(&project);
    let edited = rows_of(model().doc(), &schema);
    run(&mut s, "sketch.package.add", json!({ "name": "sales" }));
    let more = rows_of(s.doc(), &schema);
    let refused: Staging = |c, tables| {
        c.exec_drop("CALL DOLT_ADD(?)", (tables[0].as_str(),))?;
        c.query_drop("SELECT nothing FROM nowhere")
    };
    let lost: Staging = |c, tables| {
        tables.iter().try_for_each(|t| c.exec_drop("CALL DOLT_ADD(?)", (t.as_str(),)))?;
        Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()))
    };
    // Work in tables the last version has, and work that is the first of its kind.
    for (staging, work) in [refused, lost].into_iter().flat_map(|staging| [(staging, &more), (staging, &edited)]) {
        project.write_model(&schema, work).unwrap();
        let failed = project.save_with_steps(staging, |_| panic!("a commit after the staging failed")).unwrap_err();
        assert_eq!(failed.version, archforge_project::AfterFailure::NoVersion);
        assert!(project.has_unsaved().unwrap(), "the work is still there");
        assert_eq!(project.read_model(&schema).unwrap(), *work);
        project.write_model(&schema, &base).unwrap();
        assert!(!project.has_unsaved().unwrap(), "nothing it staged stays");
        assert!(!project.commit("Nothing to save").unwrap());
        assert_eq!(untouched(&project), before);
    }
    project.close().unwrap();
}

/// A write that fails in its transaction takes away the tables it made for its rows, which the
/// database keeps although nothing went there: the model does not record them, and a Save would
/// take them for tables the version needs. So the project is not unsaved for it, a Save right after
/// makes no version, and an edit into such a table and its undo leave nothing unsaved.
#[test]
fn a_write_that_fails_takes_back_the_tables_it_made() {
    let env = Env::new("failed-write");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Left", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let base = rows_of(archforge_notations::fake::NOTATIONS.new_project_session("Left", ids(1 << 30)).unwrap().doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let before = untouched(&project);
    let tables = |project: &Project| -> (Vec<String>, Vec<String>) {
        let mut c = working(project);
        (c.query("SHOW TABLES").unwrap(), c.query("SELECT name FROM model_tables ORDER BY name").unwrap())
    };
    let saved = tables(&project);
    let edited = rows_of(model().doc(), &schema);
    // A row twice in a table the last version lacks: its key refuses it inside the transaction.
    let first = (0..schema.tables().len()).find(|t| base.tables[*t].is_empty() && !edited.tables[*t].is_empty()).unwrap();
    let mut twice = edited.clone();
    let again = twice.tables[first][0].clone();
    twice.tables[first].push(again);
    assert!(matches!(project.write_model(&schema, &twice), Err(Error::Sql { .. })));
    assert_eq!(tables(&project), saved, "no table it made stays");
    assert!(!project.has_unsaved().unwrap());
    assert!(!project.commit("Nothing new").unwrap());
    project.write_model(&schema, &edited).unwrap();
    assert!(project.has_unsaved().unwrap());
    project.write_model(&schema, &base).unwrap();
    assert!(!project.has_unsaved().unwrap(), "the edit into it and its undo");
    assert_eq!(tables(&project), saved);
    assert_eq!(untouched(&project), before);
    project.close().unwrap();
}

/// A Save's staging that lands after the Save gave up is no change of its own: a Save unstages
/// first and commits what the working set changed since the last version. So the work stays
/// unsaved, and undone, a table first used for it included, it leaves nothing unsaved and nothing to
/// save.
#[test]
fn work_staged_after_its_save_gave_up_and_undone_leaves_nothing_unsaved() {
    let env = Env::new("late-staging");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Late", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::fake::NOTATIONS.new_project_session("Late", ids(1 << 30)).unwrap();
    run(&mut s, "sketch.package.add", json!({ "name": "shop" }));
    let base = rows_of(s.doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let before = untouched(&project);
    let tables = |project: &Project| -> Vec<String> { working(project).query("SHOW TABLES").unwrap() };
    let saved = tables(&project);
    let edited = rows_of(model().doc(), &schema);
    run(&mut s, "sketch.package.add", json!({ "name": "sales" }));
    let more = rows_of(s.doc(), &schema);
    // Work in tables the last version has, and work that is the first of its kind.
    for work in [&more, &edited] {
        project.write_model(&schema, work).unwrap();
        let lost = || Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()));
        let failed = project.save_with_steps(|_, _| lost(), |_| panic!("a commit after the staging failed")).unwrap_err();
        assert_eq!(failed.version, archforge_project::AfterFailure::NoVersion);
        let mut c = working(&project);
        let changed: Vec<String> = c.query("SELECT table_name FROM dolt_status").unwrap();
        changed.iter().for_each(|table| c.exec_drop("CALL DOLT_ADD(?)", (table,)).unwrap());
        drop(c);
        assert!(project.has_unsaved().unwrap(), "the work is still unsaved");
        assert_eq!(project.read_model(&schema).unwrap(), *work);
        project.write_model(&schema, &base).unwrap();
        assert!(!project.has_unsaved().unwrap(), "nothing staged counts once the work is undone");
        assert_eq!(tables(&project), saved, "the tables first used for it are gone");
        assert!(!project.commit("Nothing to save").unwrap());
        assert_eq!(untouched(&project), before);
    }
    project.close().unwrap();
}

/// A table of the model that the last version lacks and `model_tables` does not name goes when the
/// project is prepared, as each opening does, staged or not: an empty one that a write that failed
/// left, as when the database stopped while it took its tables away, and one with its rows that
/// `dolt reset --hard` or `dolt stash` left. So the project opens saved, and a Save makes no version.
/// Preparing a project that holds no such table writes nothing; one the last version has and one that
/// is not the model's stay.
#[test]
fn an_opening_takes_away_the_tables_no_version_has_and_nothing_uses() {
    let env = Env::new("left-tables");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Left", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.prepare_model(&schema).unwrap();
    let base = rows_of(archforge_notations::fake::NOTATIONS.new_project_session("Left", ids(1 << 30)).unwrap().doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let edited = rows_of(model().doc(), &schema);
    let first: Vec<&str> =
        (0..schema.tables().len()).filter(|t| base.tables[*t].is_empty() && !edited.tables[*t].is_empty()).map(|t| schema.tables()[t].name).collect();
    assert!(first.len() >= 3, "{first:?}");
    // Each table as a first use makes it.
    project.write_model(&schema, &edited).unwrap();
    let made: Vec<String> = first[..3]
        .iter()
        .map(|table| working(&project).query_first::<(String, String), _>(format!("SHOW CREATE TABLE `{table}`")).unwrap().unwrap().1)
        .collect();
    project.write_model(&schema, &base).unwrap();
    let mut c = working(&project);
    c.query_drop(&made[2]).unwrap();
    c.exec_drop("CALL DOLT_ADD(?)", (first[2],)).unwrap();
    c.query_drop("CALL DOLT_COMMIT('-m', 'An empty table', '--author', 'T <t@t>')").unwrap();
    let staged = |c: &mut mysql::Conn| -> String { c.query_first("SELECT DOLT_HASHOF_DB('STAGED')").unwrap().unwrap() };
    let (before, stage) = (untouched(&project), staged(&mut c));
    let tables = |project: &Project| -> Vec<String> { working(project).query("SHOW TABLES").unwrap() };
    let saved = tables(&project);
    project.prepare_model(&schema).unwrap();
    assert_eq!((untouched(&project), staged(&mut c)), (before.clone(), stage), "nothing left, nothing written");
    // Left as a failed write leaves them, one also staged, as a late staging leaves it.
    c.query_drop(&made[0]).unwrap();
    c.query_drop(&made[1]).unwrap();
    c.exec_drop("CALL DOLT_ADD(?)", (first[1],)).unwrap();
    drop(c);
    assert!(project.has_unsaved().unwrap());
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    assert_eq!(tables(&project), saved, "the empty tables left are gone, the one the last version has stays");
    assert!(!project.has_unsaved().unwrap());
    assert!(!project.commit("Nothing new").unwrap());
    assert_eq!(untouched(&project), before);
    project.close().unwrap();
    // With its rows, as a reset and a stash on the command line leave it, beside a table that is not
    // the model's.
    for left in ["CALL DOLT_RESET('--hard')", "CALL DOLT_STASH('push', 'aside')"] {
        let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
        project.prepare_model(&schema).unwrap();
        project.write_model(&schema, &edited).unwrap();
        let mut c = working(&project);
        c.query_drop("CREATE TABLE sketch_extra (id INT PRIMARY KEY)").unwrap();
        c.query_drop(left).unwrap();
        let rows: Option<u8> = c.query_first(format!("SELECT 1 FROM `{}` LIMIT 1", first[0])).unwrap();
        assert_eq!(rows, Some(1), "{left}: Dolt leaves a table no version has");
        drop(c);
        project.close().unwrap();
        let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
        project.prepare_model(&schema).unwrap();
        let there = tables(&project);
        assert_eq!(there.iter().filter(|table| !saved.contains(table)).collect::<Vec<_>>(), ["sketch_extra"], "{left}");
        working(&project).query_drop("DROP TABLE sketch_extra").unwrap();
        assert!(!project.has_unsaved().unwrap(), "{left}");
        assert_eq!(project.read_model(&schema).unwrap(), base, "{left}");
        project.close().unwrap();
    }
    // In a project never saved a reset leaves every table, and so the work.
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "New", "test", &timestamp(1_761_670_800)).unwrap();
    let path = project.path().to_path_buf();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &edited).unwrap();
    working(&project).query_drop("CALL DOLT_RESET('--hard')").unwrap();
    project.close().unwrap();
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.prepare_model(&schema).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), edited);
    assert!(project.commit("Saved").unwrap());
    project.close().unwrap();
}

/// Under a name of the model's somebody may have made a table of their own. It is told by its definition:
/// the project is refused with the table's name and stays as it was, whatever the table lacks or has
/// beside, staged or not, empty or not, and with it a table that would be taken away. Its columns alone
/// do not tell it: one with the model's columns and no key or another, or with a type, a default, a rule
/// or an index of its own, stays with its rows as well, also where that index or a foreign key has the name
/// Archforge gives one of its own. So it is when the table is made while the project
/// is open: no write goes through, and none takes it away. Once the person has given it another name the
/// project opens. One that Archforge left goes all the same where a merge dropped its foreign keys.
#[test]
fn a_table_somebody_else_made_under_a_name_of_the_models_stays_and_the_project_is_refused() {
    let env = Env::new("own-table");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Own", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let base = rows_of(archforge_notations::fake::NOTATIONS.new_project_session("Own", ids(1 << 30)).unwrap().doc(), &schema);
    project.write_model(&schema, &base).unwrap();
    assert!(project.commit("Saved").unwrap());
    let edited = rows_of(model().doc(), &schema);
    let first = (0..schema.tables().len()).filter(|t| base.tables[*t].is_empty() && !edited.tables[*t].is_empty());
    let first: Vec<&str> = first.map(|t| schema.tables()[t].name).collect();
    project.write_model(&schema, &edited).unwrap();
    let mut c = working(&project);
    let made = first.iter().map(|table| c.query_first::<(String, String), _>(format!("SHOW CREATE TABLE `{table}`")).unwrap().unwrap().1);
    let made: Vec<String> = made.collect();
    project.write_model(&schema, &base).unwrap();
    // The first in the order of their names, which would go before the other is come to.
    let (left, own) = (first.iter().min().unwrap(), first.iter().max().unwrap());
    let [as_left, as_own] = [left, own].map(|table| &made[first.iter().position(|t| t == table).unwrap()]);
    let theirs = format!("CREATE TABLE `{own}` (id INT PRIMARY KEY, note TEXT)");
    assert_eq!(*own, "sketch_property", "the columns below are this one's");
    // As Archforge makes it, but for the foreign keys and what `from` becomes, with a row.
    let bare = |made: &str| {
        let lines: Vec<&str> = made.lines().filter(|line| !line.contains("FOREIGN KEY")).collect();
        assert!(lines.len() < made.lines().count(), "{made}");
        let (last, lines) = lines.split_last().unwrap();
        format!("{}\n{last}", lines.join("\n").trim_end_matches(','))
    };
    let alike = |from: &str, to: &str| {
        let made = bare(as_own);
        assert_eq!(made.matches(from).count(), 1, "{from} in {made}");
        let row = "(id, is_ordered, is_unique, aggregation) VALUES (UNHEX(REPEAT('AB', 16)), 1, 1, 3)";
        vec![made.replace(from, to), format!("INSERT INTO `{own}` {row}")]
    };
    let (key, number) = ("PRIMARY KEY (`id`)", "`aggregation` int NOT NULL");
    let index = as_own.lines().find(|line| line.trim().starts_with("KEY `held_") && line.contains("(`type`)")).unwrap();
    let index = index.trim().trim_end_matches(',');
    let held_by = index.split('`').nth(1).unwrap();
    let ways: [(&str, Vec<String>); 14] = [
        ("other columns", vec![theirs.clone(), format!("INSERT INTO `{own}` VALUES (1, 'keep')")]),
        ("other columns, staged", vec![theirs.clone(), format!("INSERT INTO `{own}` VALUES (1, 'keep')"), format!("CALL DOLT_ADD('{own}')")]),
        ("other columns, empty", vec![theirs]),
        ("one column more", vec![as_own.clone(), format!("ALTER TABLE `{own}` ADD COLUMN note TEXT")]),
        ("no key", alike(&format!(",\n  {key}"), "")),
        ("another key", alike(key, "PRIMARY KEY (`id`,`is_ordered`)")),
        ("another type of number", alike(number, "`aggregation` int unsigned NOT NULL")),
        ("a default", alike(number, "`aggregation` int NOT NULL DEFAULT '7'")),
        ("a rule", alike(key, &format!("{key}, CONSTRAINT mine CHECK (`aggregation` > 0)"))),
        ("an index", alike(key, &format!("{key}, KEY mine (`aggregation`)"))),
        ("a foreign key", alike(key, &format!("{key}, CONSTRAINT mine FOREIGN KEY (`type`) REFERENCES model_part (`id`)"))),
        ("an index of Archforge's name on another column", alike(index, &format!("KEY `{held_by}` (`aggregation`)"))),
        ("one on a column more", alike(index, &index.replace(')', ",`aggregation`)"))),
        (
            "a foreign key of Archforge's name that takes rows along",
            alike(index, &format!("CONSTRAINT `{held_by}` FOREIGN KEY (`type`) REFERENCES model_part (`id`) ON DELETE CASCADE")),
        ),
    ];
    let held = |c: &mut mysql::Conn| c.query_first::<i64, _>(format!("SELECT COUNT(*) FROM `{own}`")).unwrap().unwrap();
    let refused = |said: Result<(), Error>, what: &str| match said {
        Err(Error::Damaged { why, .. }) => assert_eq!(why, format!("the table {own} does not have the shape Archforge writes"), "{what}"),
        other => panic!("{what}: {other:?}"),
    };
    for (what, statements) in ways {
        // While the project is open.
        for statement in &statements {
            c.query_drop(statement).unwrap();
        }
        let before = (untouched(&project), held(&mut c));
        for rows in [&edited, &base] {
            refused(project.write_model(&schema, rows), what);
            assert_eq!((untouched(&project), held(&mut c)), before, "{what}: nothing is written");
        }
        // As it opens, beside a table that would go.
        c.query_drop(as_left).unwrap();
        let before = (untouched(&project), held(&mut c));
        refused(project.prepare_model(&schema), what);
        refused(project.check_branch(&SafeBranch::default(), &schema).map(|_| ()), what);
        assert_eq!((untouched(&project), held(&mut c)), before, "{what}: nothing is taken away");
        // In a project whose first preparation stopped halfway.
        c.query_drop("DELETE FROM settings WHERE `key` = 'model_schema'").unwrap();
        let halfway = untouched(&project);
        refused(project.prepare_model(&schema), what);
        assert_eq!(untouched(&project), halfway, "{what}: nothing is recorded");
        c.exec_drop("INSERT INTO settings VALUES ('model_schema', ?)", (schema.fingerprint(),)).unwrap();

        c.query_drop(format!("ALTER TABLE `{own}` RENAME TO own_table")).unwrap();
        project.prepare_model(&schema).unwrap();
        assert_eq!(project.read_model(&schema).unwrap(), base, "{what}");
        let there: Vec<String> = c.query("SHOW TABLES").unwrap();
        assert!(there.iter().any(|table| table == "own_table") && !there.iter().any(|table| table == left), "{what}: {there:?}");
        c.query_drop("DROP TABLE own_table").unwrap();
        assert!(!project.has_unsaved().unwrap(), "{what}");
    }
    // One that somebody committed is as little the model's, and another name is the way out as well.
    c.query_drop(format!("CREATE TABLE `{own}` (id INT PRIMARY KEY, note TEXT)")).unwrap();
    c.query_drop(format!("INSERT INTO `{own}` VALUES (1, 'keep')")).unwrap();
    c.query_drop("CALL DOLT_COMMIT('-A', '-m', 'Theirs')").unwrap();
    refused(project.prepare_model(&schema), "committed");
    c.query_drop(format!("RENAME TABLE `{own}` TO my_table")).unwrap();
    project.prepare_model(&schema).unwrap();
    project.write_model(&schema, &edited).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), edited);
    project.write_model(&schema, &base).unwrap();
    assert_eq!(c.query_first::<String, _>("SELECT note FROM my_table").unwrap().unwrap(), "keep");
    assert!(project.commit("Another name").unwrap() && !project.has_unsaved().unwrap());
    c.query_drop(bare(as_left)).unwrap();
    project.prepare_model(&schema).unwrap();
    assert!(!project.has_unsaved().unwrap(), "one of Archforge's without its foreign keys goes");
    drop(c);
    project.close().unwrap();
}

/// Before a project's model is prepared for the first time, somebody may have made a table under the name
/// of one the project keeps beside the metamodels' own, which would be written over later. Each is told by
/// its definition as the model's are, so a table with Archforge's columns and no key, or an index more, has
/// the project refused and stays with its rows. Those an earlier preparation left halfway are taken as they
/// are, with or without their foreign keys.
#[test]
fn a_table_under_the_name_of_one_that_holds_the_model_together_is_told_before_the_first_preparation() {
    let env = Env::new("own-together");
    let schema = schema();
    let create = |name: &str| Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), name, "test", &timestamp(1_761_670_800)).unwrap();
    let project = create("Made");
    project.prepare_model(&schema).unwrap();
    let own = ["model_tables", "model_part", "model_claim", "model_order", "model_anchor", "model_rest", "model_work"];
    let mut c = working(&project);
    let made = own.map(|table| c.query_first::<(String, String), _>(format!("SHOW CREATE TABLE `{table}`")).unwrap().unwrap().1);
    drop(c);
    project.close().unwrap();
    let lines = |made: &str, wanted: &dyn Fn(&str) -> bool| {
        let lines: Vec<&str> = made.lines().filter(|line| wanted(line)).collect();
        let (last, lines) = lines.split_last().unwrap();
        format!("{}\n{last}", lines.join("\n").trim_end_matches(','))
    };
    let bare = made.each_ref().map(|made| lines(made, &|line| !line.contains("FOREIGN KEY")));

    let project = create("Theirs");
    let mut c = working(&project);
    c.query_drop("SET foreign_key_checks = 0").unwrap();
    let row = |table: &str| match table {
        "model_tables" => "VALUES ('keep')",
        "model_part" => "(id, owner_and_claim) VALUES (UNHEX(REPEAT('AB', 16)), UNHEX(REPEAT('AB', 16)))",
        "model_order" => "VALUES (UNHEX(REPEAT('AB', 16)), 'keep', UNHEX(REPEAT('AB', 16)))",
        "model_rest" => "VALUES (UNHEX(REPEAT('AB', 16)), UNHEX(REPEAT('AB', 16)), UNHEX(REPEAT('AB', 16)))",
        "model_work" => "VALUES (UNHEX(REPEAT('AB', 16)))",
        _ => "VALUES (UNHEX(REPEAT('AB', 16)), UNHEX(REPEAT('AB', 16)))",
    };
    for (table, bare) in own.iter().zip(&bare) {
        let column = if *table == "model_tables" { "name" } else { bare.split('`').nth(3).unwrap() };
        let ways = [
            ("no key", lines(bare, &|line| !line.contains(" KEY ") && !line.trim().starts_with("KEY "))),
            ("an index more", bare.replacen("PRIMARY KEY", &format!("KEY mine (`{column}`), PRIMARY KEY"), 1)),
        ];
        for (what, statement) in ways {
            assert!(statement != *bare, "{table}: {what}");
            c.query_drop(&statement).unwrap();
            c.query_drop(format!("INSERT INTO `{table}` {}", row(table))).unwrap();
            let before = untouched(&project);
            match project.prepare_model(&schema) {
                Err(Error::Damaged { why, .. }) => {
                    assert_eq!(why, format!("the table {table} does not have the shape Archforge writes"), "{what}");
                }
                other => panic!("{table}, {what}: {other:?}"),
            }
            assert_eq!(untouched(&project), before, "{table}, {what}: nothing is written");
            c.query_drop(format!("DROP TABLE `{table}`")).unwrap();
        }
    }
    // Three of them there already, as after a preparation that stopped, one without its foreign key.
    for statement in [&made[0], &made[1], &bare[3]] {
        c.query_drop(statement).unwrap();
    }
    drop(c);
    project.prepare_model(&schema).unwrap();
    let edited = rows_of(model().doc(), &schema);
    project.write_model(&schema, &edited).unwrap();
    assert_eq!(project.read_model(&schema).unwrap(), edited);
    project.close().unwrap();
}

/// The marks of the work the project holds, on its current branch.
fn marks(project: &Project) -> Vec<Vec<u8>> {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{}`", project.current_branch().stored())).unwrap();
    c.query("SELECT mark FROM model_work ORDER BY mark").unwrap()
}

/// Every write that leaves the model with unsaved work gives it another mark, also one more write of
/// the same work and a redo. Once the model is as the last version has it, the marks are that
/// version's, two where it is a merge, whatever was staged. A setting and a conversation are no work.
#[test]
fn unsaved_work_has_a_mark_of_its_own_and_the_model_as_saved_has_the_versions() {
    let env = Env::new("marked");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Marked", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = archforge_notations::fake::NOTATIONS.new_project_session("Marked", ids(1 << 30)).unwrap();
    let mut with = |name: &str| {
        run(&mut s, "sketch.package.add", json!({ "name": name }));
        rows_of(s.doc(), &schema)
    };
    let (base, more, most) = (with("shop"), with("sales"), with("stock"));
    // The first of its kind too, whose tables go with it.
    let first = rows_of(model().doc(), &schema);
    let write = |rows: &rows::Rows| {
        project.write_model(&schema, rows).unwrap();
        (marks(&project), project.has_unsaved().unwrap())
    };
    let mut seen = BTreeSet::new();
    let mut anew = |rows: &rows::Rows, what: &str| {
        let (marks, unsaved) = write(rows);
        assert!(unsaved && marks.len() == 1 && marks[0].len() == 16, "{what}: {marks:?}");
        assert!(seen.insert(marks[0].clone()), "{what}: a mark that was there before");
    };
    anew(&base, "never saved");
    anew(&base, "never saved, written again");
    assert!(project.commit("Saved").unwrap());
    let saved = write(&base);
    assert!(!saved.1 && saved.0.len() == 1);
    for (rows, what) in [(&more, "an edit"), (&more, "the same once more"), (&most, "one more"), (&first, "the first of its kind")] {
        anew(rows, what);
        assert_eq!(write(&base), saved, "{what}, undone");
        anew(rows, "redone");
        let mut c = working(&project);
        c.query_drop("CALL DOLT_ADD('-A')").unwrap();
        assert_eq!(write(&base), saved, "{what}, staged and undone");
        c.query_drop("CALL DOLT_RESET()").unwrap();
        assert!(!project.has_unsaved().unwrap());
    }
    anew(&more, "before it is discarded");
    project.discard("2026-01-01T00:00:00.000Z").unwrap();
    assert_eq!(write(&base), saved, "discarded");

    // Neither a setting nor a conversation is work on the model.
    let mut c = working(&project);
    c.query_drop("INSERT INTO settings VALUES ('own', 'x')").unwrap();
    assert_eq!(write(&base).0, saved.0, "a setting");
    c.query_drop("DELETE FROM settings WHERE `key` = 'own'").unwrap();
    c.query_drop("CREATE TABLE chat (id INT PRIMARY KEY)").unwrap();
    assert_eq!(write(&base), saved, "a conversation");
    c.query_drop("DROP TABLE chat").unwrap();

    // A merge of two versions, on a branch of its own, has the marks of both.
    for (branch, package) in [("theirs", "sales"), ("both", "stock")] {
        c.exec_drop("CALL DOLT_BRANCH(?)", (branch,)).unwrap();
        project.set_current_branch(SafeBranch::typed(branch).unwrap());
        project.prepare_model(&schema).unwrap();
        let mut s = archforge_notations::fake::NOTATIONS.session_from_rows(&base, ids(if package == "sales" { 1 << 31 } else { 1 << 32 })).unwrap();
        run(&mut s, "sketch.package.add", json!({ "name": package }));
        anew(&rows_of(s.doc(), &schema), branch);
        assert!(project.commit("A version").unwrap());
    }
    let mut both = on_branch(&project, "both");
    both.query_drop("CALL DOLT_MERGE('theirs', '--author', 'T <t@t>')").unwrap();
    project.prepare_model(&schema).unwrap();
    let merged = project.read_model(&schema).unwrap();
    let saved = write(&merged);
    assert!(!saved.1 && saved.0.len() == 2, "{saved:?}");
    for rows in [&base, &more] {
        anew(rows, "an edit after the merge");
        assert_eq!(write(&merged), saved, "undone after the merge");
    }
    project.set_current_branch(SafeBranch::default());
    project.close().unwrap();
}

/// The foreign keys of the project, each with its table.
fn keys(c: &mut mysql::Conn) -> BTreeSet<(String, String)> {
    let query = "SELECT table_name, constraint_name FROM information_schema.table_constraints
                 WHERE constraint_schema = 'project' AND constraint_type = 'FOREIGN KEY'";
    c.query(query).unwrap().into_iter().collect()
}

/// Dolt drops the foreign keys of the tables no version has yet when it merges beside them. Opening puts
/// each back as it was, which is unsaved work, and changes no row. When what one of them holds is gone
/// the project is refused, says what refers to it, and stays as it is.
#[test]
fn an_opening_puts_back_the_foreign_keys_a_merge_dropped() {
    let env = Env::new("keys");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Keys", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let written = one_of_each(&schema);
    project.write_model(&schema, &written).unwrap();
    let mut c = working(&project);
    let all = keys(&mut c);
    assert_eq!(all.len(), schema.references().count() + 1, "one for each reference, and that of the rests");
    let made = |c: &mut mysql::Conn| -> Vec<(String, String)> {
        let tables: BTreeSet<&String> = all.iter().map(|(table, _)| table).collect();
        tables.into_iter().map(|table| c.query_first(format!("SHOW CREATE TABLE `{table}`")).unwrap().unwrap()).collect()
    };
    let (as_made, before) = (made(&mut c), untouched(&project));
    project.prepare_model(&schema).unwrap();
    assert_eq!(untouched(&project), before, "nothing is missing, nothing is written");
    let drop_keys = |c: &mut mysql::Conn, wanted: &dyn Fn(&str) -> bool| {
        for (table, key) in all.iter().filter(|(table, _)| wanted(table)) {
            c.query_drop(format!("ALTER TABLE `{table}` DROP FOREIGN KEY `{key}`")).unwrap();
        }
    };
    let mark = marks(&project);
    drop_keys(&mut c, &|_| true);
    assert_eq!(keys(&mut c), BTreeSet::new());
    project.prepare_model(&schema).unwrap();
    assert_eq!(made(&mut c), as_made, "each table as it was made");
    assert_eq!(project.read_model(&schema).unwrap(), written);
    assert_ne!(marks(&project), mark, "what is put back is work of its own");
    // Saved without them, as `dolt commit` does, the project has unsaved work once they are back.
    drop_keys(&mut c, &|table| table == "sketch_property");
    c.query_drop("CALL DOLT_COMMIT('-A', '-m', 'By hand', '--author', 'T <t@t>')").unwrap();
    project.prepare_model(&schema).unwrap();
    assert_eq!((keys(&mut c), project.has_unsaved().unwrap()), (all.clone(), true));
    assert!(project.commit("Saved").unwrap());

    // What a row refers to goes, as in a merge the keys no longer stop. Others are missing as well.
    c.query_drop("INSERT INTO model_rest SELECT id, id, owner_and_claim FROM model_anchor LIMIT 1").unwrap();
    for (table, column, kind) in [
        ("sketch_property", "type", "a property"),
        ("sketch_association_member_end", "value", "an association"),
        ("core_skill_trigger", "owner", "a skill"),
        ("model_rest", "on_digest", "an element"),
    ] {
        let was: Vec<u8> = c.query_first(format!("SELECT `{column}` FROM `{table}` WHERE `{column}` IS NOT NULL LIMIT 1")).unwrap().unwrap();
        drop_keys(&mut c, &|of| of == table || of == "core_tag_element");
        c.exec_drop(format!("UPDATE `{table}` SET `{column}` = ? WHERE `{column}` = ?"), (vec![0xab_u8; 16], &was)).unwrap();
        let before = (untouched(&project), keys(&mut c));
        let refused = project.prepare_model(&schema).unwrap_err();
        assert!(matches!(refused, Error::Dangling { .. }), "{table}: {refused}");
        assert_eq!(
            refused.to_string(),
            format!("{kind} refers to something that is gone. A merge has removed it. Go back to before the last merge. The manual says how.")
        );
        assert_eq!((untouched(&project), keys(&mut c)), before, "{table}: nothing is put back");
        c.exec_drop(format!("UPDATE `{table}` SET `{column}` = ? WHERE `{column}` = ?"), (&was, vec![0xab_u8; 16])).unwrap();
        project.prepare_model(&schema).unwrap();
        assert_eq!(keys(&mut c), all, "{table}");
    }
    // A table of another shape is refused for that, as with its keys, and no other gets its keys back.
    drop_keys(&mut c, &|table| table == "sketch_property" || table == "core_tag_element");
    c.query_drop("ALTER TABLE sketch_property ADD COLUMN more INT").unwrap();
    let before = (untouched(&project), keys(&mut c));
    let refused = project.prepare_model(&schema).unwrap_err().to_string();
    assert!(refused.contains("the table sketch_property does not have the shape Archforge writes"), "{refused}");
    assert_eq!((untouched(&project), keys(&mut c)), before, "nothing is put back");
    drop(c);
    project.close().unwrap();
}

/// A merge beside unsaved work can remove what the work refers to and leave the foreign key that says
/// so. The project is refused as when the key is gone too, for every column that refers to an element,
/// and stays as it is, also when a foreign key of another table is to be put back.
#[test]
fn a_reference_to_what_is_gone_is_refused_also_where_its_foreign_key_is_there() {
    let env = Env::new("broken");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Broken", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let written = one_of_each(&schema);
    project.write_model(&schema, &written).unwrap();
    let mut c = working(&project);
    let all = keys(&mut c);
    let gone = vec![0xab_u8; 16];
    let put = |c: &mut mysql::Conn, (table, column): (&str, &str), was: &[u8], now: &[u8]| {
        c.query_drop("SET foreign_key_checks = 0").unwrap();
        c.exec_drop(format!("UPDATE `{table}` SET `{column}` = ? WHERE `{column}` = ?"), (now, was)).unwrap();
        c.query_drop("SET foreign_key_checks = 1").unwrap();
    };
    let mut said = BTreeSet::new();
    for of in schema.references().filter(|(table, _)| !table.starts_with("model_")) {
        let (table, column) = of;
        let was: Vec<u8> = c.query_first(format!("SELECT `{column}` FROM `{table}` WHERE `{column}` IS NOT NULL LIMIT 1")).unwrap().unwrap();
        put(&mut c, of, &was, &gone);
        let before = (untouched(&project), keys(&mut c));
        assert_eq!(before.1, all, "every foreign key is there");
        for refused in [
            project.prepare_model(&schema).and_then(|()| project.read_model(&schema)).unwrap_err(),
            project.check_branch(&SafeBranch::default(), &schema).unwrap_err(),
        ] {
            assert!(matches!(refused, Error::Dangling { .. }), "{table}.{column}: {refused}");
            said.insert(refused.to_string());
        }
        assert_eq!((untouched(&project), keys(&mut c)), before, "{table}.{column}");
        put(&mut c, of, &gone, &was);
    }
    assert_eq!(project.read_model(&schema).unwrap(), written);
    let way = "refers to something that is gone. A merge has removed it. Go back to before the last merge. The manual says how.";
    assert!(said.contains(&format!("a property {way}")) && said.iter().all(|said| said.ends_with(way)), "{said:?}");

    let of = ("sketch_property", "type");
    let was: Vec<u8> = c.query_first("SELECT `type` FROM sketch_property WHERE `type` IS NOT NULL LIMIT 1").unwrap().unwrap();
    put(&mut c, of, &was, &gone);
    for (table, key) in all.iter().filter(|(table, _)| table == "core_tag_element") {
        c.query_drop(format!("ALTER TABLE `{table}` DROP FOREIGN KEY `{key}`")).unwrap();
    }
    let before = (untouched(&project), keys(&mut c));
    let refused = project.prepare_model(&schema).unwrap_err();
    assert_eq!(refused.to_string(), format!("a property {way}"));
    assert_eq!((untouched(&project), keys(&mut c)), before, "nothing is put back");
    put(&mut c, of, &gone, &was);
    project.prepare_model(&schema).unwrap();
    assert_eq!((project.read_model(&schema).unwrap(), keys(&mut c)), (written, all));
    drop(c);
    project.close().unwrap();
}

/// Rows that refer to an element that is not among them are refused before anything is written, for
/// every column that refers to one: the writing asks the database's foreign keys nothing.
#[test]
fn rows_that_refer_to_no_element_are_refused_and_nothing_is_written() {
    let env = Env::new("dangling");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Dangling", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let sound = one_of_each(&schema);
    project.write_model(&schema, &sound).unwrap();
    let before = untouched(&project);
    let gone = Uuid([0xab; 16]);
    let lists = schema.junctions();
    let refused = |rows: &rows::Rows, said: &str| {
        let refused = project.write_model(&schema, rows).expect_err("refused");
        assert!(matches!(&refused, Error::Damaged { why, .. } if why.contains(said)), "{said}: {refused:?}");
    };
    for (table, column) in schema.references().filter(|(table, _)| !table.starts_with("model_")) {
        let mut rows = sound.clone();
        if let Some(at) = schema.tables().iter().position(|t| t.name == table) {
            let column = schema.tables()[at].columns.iter().position(|c| c.name == column).unwrap();
            rows.tables[at][0][column] = rows::Cell::Id(gone);
        } else {
            let entry = &mut rows.junctions[lists.iter().position(|j| j.name == table).unwrap()][0];
            if column == "owner" { entry.0 = gone } else { entry.2 = rows::Cell::Id(gone) }
        }
        refused(&rows, &format!("{table}.{column} refers to {gone}"));
    }
    // The lists without a table too, what owns their entries and the entries themselves, and a mark.
    for (at, j) in lists.iter().enumerate() {
        let [mut owner, mut entry, mut marked] = [sound.clone(), sound.clone(), sound.clone()];
        owner.junctions[at][0].0 = gone;
        refused(&owner, &format!("{}.owner refers to {gone}", j.name));
        if matches!(sound.junctions[at][0].2, rows::Cell::Id(_)) {
            entry.junctions[at][0].2 = rows::Cell::Id(gone);
            refused(&entry, &format!("{}.value refers to {gone}", j.name));
        }
        marked.order.marks[at][0].0 = gone;
        refused(&marked, &format!("model_order.{} refers to {gone}", j.name));
    }
    // One element in two lists that own it: only one of them could be kept.
    let mut twice = sound.clone();
    let [one, other] = ["core_model_member", "core_folder_member"].map(|name| lists.iter().position(|j| j.name == name).unwrap());
    twice.junctions[one][0].2 = sound.junctions[other][0].2.clone();
    refused(&twice, "is owned in two places");
    assert_eq!(untouched(&project), before);
    assert_eq!(project.read_model(&schema).unwrap(), sound);
    project.close().unwrap();
}

/// A row without a value its column must have is refused, though the column was added by an upgrade
/// and so has a default: what the model does not say is not made up.
#[test]
fn a_value_a_row_lacks_is_refused_and_never_filled_in() {
    let env = Env::new("lacks");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Lacks", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let sound = rows_of(model().doc(), &schema);
    project.write_model(&schema, &sound).unwrap();
    working(&project).query_drop("ALTER TABLE sketch_class MODIFY COLUMN is_abstract TINYINT NOT NULL DEFAULT 0").unwrap();
    project.prepare_model(&schema).unwrap();
    let class = schema.tables().iter().position(|t| t.name == "sketch_class").unwrap();
    let is_abstract = schema.tables()[class].columns.iter().position(|c| c.name == "is_abstract").unwrap();
    let mut lacking = sound.clone();
    for (n, row) in (0u8..).zip(&mut lacking.tables[class]) {
        // Rows the table does not hold yet: the same ones would be written over.
        row[0] = rows::Cell::Id(Uuid([0xcd ^ n; 16]));
        row[is_abstract] = rows::Cell::Null;
    }
    lacking.junctions.iter_mut().for_each(Vec::clear);
    for (table, column) in schema.references() {
        let Some(at) = schema.tables().iter().position(|t| t.name == table) else { continue };
        let column = schema.tables()[at].columns.iter().position(|c| c.name == column).unwrap();
        lacking.tables[at].iter_mut().for_each(|row| row[column] = rows::Cell::Null);
    }
    let before = untouched(&project);
    let refused = project.write_model(&schema, &lacking);
    assert!(matches!(&refused, Err(Error::Sql { source, .. }) if source.to_string().contains("is_abstract")), "{refused:?}");
    assert_eq!(untouched(&project), before);
    project.close().unwrap();
}

/// 1800 classes of a package of their own, each with an attribute: many more rows than one statement
/// takes.
fn many_classes(s: &mut Session) -> Vec<String> {
    let package = run(s, "sketch.package.add", json!({ "name": "sales" }));
    let class = |n| {
        let class = run(s, "sketch.class.add", json!({ "package": package, "name": format!("Order{n}") }));
        run(s, "sketch.attribute.add", json!({ "class": class, "name": "id" }));
        class
    };
    (0..1800).map(class).collect()
}

/// A large write that fails near its end, here where a trigger refuses the claim of a new class,
/// changes nothing, though the tables before had most of their rows taken out; the same rows go in
/// once it no longer fails.
#[test]
fn a_large_write_that_fails_part_way_changes_nothing() {
    let env = Env::new("half");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Half", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = model();
    let classes = many_classes(&mut s);
    let whole = rows_of(s.doc(), &schema);
    let added = run(&mut s, "sketch.package.add", json!({ "name": "more" }));
    run(&mut s, "sketch.class.add", json!({ "package": added, "name": "Added" }));
    run(&mut s, "element.remove", json!({ "ids": classes[..600] }));
    let third = rows_of(s.doc(), &schema);
    run(&mut s, "element.remove", json!({ "ids": classes[600..] }));
    let most = rows_of(s.doc(), &schema);
    for edited in [&third, &most] {
        project.write_model(&schema, &whole).unwrap();
        let mut c = working(&project);
        c.query_drop(
            "CREATE TRIGGER refused BEFORE INSERT ON model_claim FOR EACH ROW BEGIN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'refused'; END",
        )
        .unwrap();
        let before = untouched(&project);
        assert!(matches!(project.write_model(&schema, edited), Err(Error::Sql { .. })));
        assert_eq!(untouched(&project), before);
        assert_eq!(restored(&project.read_model(&schema).unwrap(), &schema), whole);
        c.query_drop("DROP TRIGGER refused").unwrap();
        project.write_model(&schema, edited).unwrap();
        assert_eq!(restored(&project.read_model(&schema).unwrap(), &schema), *edited);
    }
    project.close().unwrap();
}

/// However much of a model an edit takes out, changes or puts back, the tables hold exactly its
/// rows, every reference still held, and taking all of it out takes no longer than putting it in: for
/// each row that goes, the database is not made to look for the rows that refer to it.
#[test]
fn a_large_part_of_a_model_goes_and_comes_back_and_goes_no_slower_than_it_came() {
    let env = Env::new("large");
    let schema = schema();
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Large", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut s = model();
    let base = rows_of(s.doc(), &schema);
    let classes = many_classes(&mut s);
    let whole = rows_of(s.doc(), &schema);
    project.write_model(&schema, &whole).unwrap();
    assert!(project.commit("Saved").unwrap());
    let sorted = |mut rows: rows::Rows| {
        rows.tables.iter_mut().for_each(|t| t.sort_by_cached_key(|row| format!("{row:?}")));
        rows.junctions.iter_mut().for_each(|j| j.sort_by_cached_key(|row| format!("{row:?}")));
        rows
    };
    let timed = |rows: &rows::Rows| {
        let started = std::time::Instant::now();
        project.write_model(&schema, rows).unwrap();
        let took = started.elapsed();
        assert!(sorted(project.read_model(&schema).unwrap()) == sorted(rows.clone()), "other rows than were written");
        let mut c = working(&project);
        let broken: i64 = c.query_first("CALL DOLT_VERIFY_CONSTRAINTS('--all', '--output-only')").unwrap().unwrap();
        let parts: usize = c.query_first("SELECT COUNT(*) FROM model_part").unwrap().unwrap();
        assert_eq!((broken, parts), (0, rows.tables.iter().map(Vec::len).sum()), "references that name nothing, and elements");
        took
    };
    let (mut went, mut came) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        went.push(timed(&base));
        came.push(timed(&whole));
        assert!(!project.has_unsaved().unwrap());
    }
    // A third of the classes, scattered and then the last ones of the package's list: more rows stay
    // than go. Then every class and claim another.
    for third in [classes.iter().step_by(3).collect::<Vec<_>>(), classes[1200..].iter().collect()] {
        run(&mut s, "element.remove", json!({ "ids": third }));
        timed(&rows_of(s.doc(), &schema));
        s.undo().unwrap();
        timed(&whole);
    }
    let mut renamed = whole.clone();
    let class = schema.tables().iter().position(|t| t.name == "sketch_class").unwrap();
    let name = schema.tables()[class].columns.iter().position(|c| c.name == "name").unwrap();
    for (n, row) in renamed.tables[class].iter_mut().enumerate() {
        row[name] = rows::Cell::Text(format!("Purchase{n}").into());
    }
    timed(&renamed);
    timed(&whole);
    // Many marks, and many entries of a list without order, are told apart by more than their owner:
    // a third of either goes, while most stay.
    let at = |name: &str| schema.junctions().iter().position(|j| j.name == name).unwrap();
    let (feature, tagged) = (at("sketch_class_feature"), at("core_tag_element"));
    let ids: Vec<Uuid> = classes.iter().map(|id| Uuid::parse(id).unwrap()).collect();
    let mut many = whole.clone();
    let tags = schema.tables().iter().position(|t| t.name == "core_tag").unwrap();
    let tag = Uuid([0xee; 16]);
    many.tables[tags]
        .push(schema.tables()[tags].columns.iter().map(|c| if c.prop.is_none() { rows::Cell::Id(tag) } else { rows::Cell::Null }).collect());
    let model = many.junctions[at("core_model_member")][0].0;
    many.junctions[at("core_model_tag")].push((model, 0, rows::Cell::Id(tag)));
    many.order.ranks[at("core_model_tag")].push(Rank::none());
    let mut fewer = many.clone();
    for (rows, step) in [(&mut many, 1), (&mut fewer, 2)] {
        let kept = || ids.iter().enumerate().filter(|(n, _)| step == 1 || n % 3 != 0).map(|(_, id)| *id);
        rows.order.marks[feature] = kept().map(|id| (id, Mark([7; 16]))).collect();
        rows.junctions[tagged] = kept().zip(0..).map(|(id, at)| (tag, at, rows::Cell::Id(id))).collect();
    }
    timed(&many);
    timed(&fewer);
    timed(&many);
    timed(&whole);
    assert!(!project.has_unsaved().unwrap());
    let (went, came) = (went.iter().min().unwrap(), came.iter().min().unwrap());
    assert!(went <= came, "taken out in {went:?}, put in in {came:?}");
    project.close().unwrap();
}

/// Two elements that claim the same, as rows written past the commands may, never stop a write: the
/// one of the lower id has the claim until its name is another.
#[test]
fn two_elements_that_claim_the_same_are_written_and_one_has_the_claim() {
    let env = Env::new("claimed-twice");
    let schema = schema();
    let project = saved_project(&env, &schema);
    let mut rows = project.read_model(&schema).unwrap();
    let class = schema.tables().iter().position(|t| t.name == "sketch_class").unwrap();
    let name = schema.tables()[class].columns.iter().position(|c| c.name == "name").unwrap();
    rows.tables[class].sort_by_key(|row| id_of(row));
    let (low, high) = (0, 1);
    let both = [low, high].map(|at| id_of(&rows.tables[class][at]).0.to_vec());
    let claimed = |project: &Project| -> Vec<Vec<u8>> {
        working(project).exec("SELECT part FROM model_claim WHERE part IN (?, ?) ORDER BY part", both.to_vec()).unwrap()
    };
    assert_eq!(claimed(&project), both);
    rows.tables[class][low][name] = rows::Cell::Text("ORDER".into());
    rows.tables[class][high][name] = rows::Cell::Text("Order".into());
    project.write_model(&schema, &rows).unwrap();
    assert_eq!(claimed(&project), both[..1], "whatever the case of the names");
    rows.tables[class][low][name] = rows::Cell::Text("Purchase".into());
    project.write_model(&schema, &rows).unwrap();
    assert_eq!(claimed(&project), both, "each its own again");
    project.close().unwrap();
}

/// The id of a row, its first cell.
fn id_of(row: &[rows::Cell]) -> Uuid {
    if let rows::Cell::Id(id) = &row[0] { *id } else { panic!("a row without an id") }
}

/// An element's own row changes with its owner and with its name, and a name it has not is no
/// exception: two branches that change one each, or its owner apart, conflict in the one cell. It
/// changes with nothing else, and is what it was once both are.
#[test]
fn an_elements_row_changes_with_its_owner_whether_or_not_it_has_a_name() {
    let env = Env::new("owner-cell");
    let schema = schema();
    let mut s = model();
    for name in ["sales", "billing"] {
        run(&mut s, "sketch.package.add", json!({ "name": name }));
    }
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Owners", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let mut rows = rows_of(s.doc(), &schema);
    let table = |name: &str| schema.tables().iter().position(|t| t.name == name).unwrap();
    let column = |at: usize, name: &str| schema.tables()[at].columns.iter().position(|c| c.name == name).unwrap();
    let (class, package) = (table("sketch_class"), table("sketch_package"));
    let (name, is_abstract) = (column(class, "name"), column(class, "is_abstract"));
    let order = rows.tables[class].iter().position(|row| row[name] == rows::Cell::Text("Order".into())).unwrap();
    let id = id_of(&rows.tables[class][order]);
    let packages: Vec<Uuid> = rows.tables[package].iter().map(|row| id_of(row)).collect();
    // Both lists of a package that have the class in them name its owner.
    let owned = |rows: &mut rows::Rows, owner: Uuid| {
        let lists = schema.junctions();
        for (_, list) in lists.iter().zip(&mut rows.junctions).filter(|(j, _)| j.name.starts_with("sketch_package_")) {
            list.iter_mut().filter(|(_, _, entry)| *entry == rows::Cell::Id(id)).for_each(|(of, at, _)| (*of, *at) = (owner, 7));
        }
    };
    let own = |rows: &rows::Rows| -> Vec<u8> {
        project.write_model(&schema, rows).unwrap();
        working(&project).exec_first("SELECT owner_and_claim FROM model_part WHERE id = ?", (id.0.to_vec(),)).unwrap().unwrap()
    };
    let mut seen = Vec::new();
    for called in ["Order", "Purchase", ""] {
        for owner in &packages {
            rows.tables[class][order][name] = rows::Cell::Text(called.into());
            owned(&mut rows, *owner);
            seen.push(own(&rows));
        }
    }
    let first = seen[0].clone();
    assert_eq!(seen.into_iter().collect::<BTreeSet<_>>().len(), 9, "three owners by three names, none among them");
    rows.tables[class][order][name] = rows::Cell::Text("Order".into());
    rows.tables[class][order][is_abstract] = rows::Cell::Bool(true);
    owned(&mut rows, packages[0]);
    assert_eq!(own(&rows), first);
    project.close().unwrap();
}

/// A rule no table keeps is refused as the schema is made: what two branches each add to a list that
/// does not own its entries would stand at one position. A list's rule is part of the fingerprint, as
/// its table hangs on it.
#[test]
fn a_list_rule_no_table_keeps_is_refused() {
    let fake = &archforge_notations::fake::NOTATIONS;
    let universe = fake.universe().unwrap();
    let made = |rule: ListRule| {
        let (tables, junctions) = fake.storage();
        ModelSchema::new(&universe, tables, junctions, &fake.claims(), &ListRules::new([(toy::COMMENT_ANNOTATED_ELEMENT, rule)], [], []))
    };
    let refused = made(ListRule::Additions).err().expect("refused");
    assert!(refused.contains("annotated_element takes what each branch adds and does not own it"), "{refused}");
    let [whole, unordered] = [ListRule::Whole, ListRule::NoOrder].map(|rule| made(rule).unwrap().fingerprint().to_string());
    assert_ne!(whole, unordered);
}

/// A rule of what may exist once that the tables cannot answer is refused with its reason as the
/// schema is made, never left out of the claims: a class without a table, a property its class does
/// not store, and two rules under one word, whose claims would be taken for each other's. Every
/// rule is part of the fingerprint, as the projects written under it hold its claims.
#[test]
fn a_claim_the_tables_cannot_hold_is_refused() {
    let fake = &archforge_notations::fake::NOTATIONS;
    let universe = fake.universe().unwrap();
    let made = |more: &[Claim]| {
        let ((tables, junctions), mut claims) = (fake.storage(), fake.claims());
        claims.elements.extend(more);
        ModelSchema::new(&universe, tables, junctions, &claims, &fake.list_rules())
    };
    const ONE: Claim = Claim { of: "general", classes: &[toy::GENERALIZATION], key: &[Key::Owner, Key::One(toy::GENERALIZATION_GENERAL)] };
    let refused = |claims: &[Claim]| made(claims).err().expect("refused");
    assert!(refused(&[ONE, ONE]).contains("two rules claim the \"general\""));
    assert!(refused(&[Claim { key: &[Key::One(toy::CLASS_IS_ABSTRACT)], ..ONE }]).contains("sketch_generalization does not hold"));
    assert!(refused(&[Claim { classes: &[toy::ELEMENT], ..ONE }]).contains("Element is claimed and has no table"));
    let fingerprint = |claims: &[Claim]| made(claims).unwrap().fingerprint().to_string();
    assert_eq!(fingerprint(&[]), schema().fingerprint());
    let others = BTreeSet::from([fingerprint(&[]), fingerprint(&[ONE]), fingerprint(&[Claim { key: &[Key::Owner], ..ONE }])]);
    assert_eq!(others.len(), 3, "another rule, another fingerprint");
}
