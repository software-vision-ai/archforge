//! Changes made to a project's database while the project is open: a merge, a row changed by hand, a
//! version made in a terminal. Archforge writes nothing over them and says so, and the person gets both
//! what is there and the work on screen (AR-1028).
//!
//! Where a change comes in between two steps, the test acts at that very point ([`Moment`]) and does not
//! wait for a while.

use archforge_project::{Error, JudgingFault, Moment, OutsideSession, fail_judging, meanwhile};

use super::crossed::{BY, branch, edited, save};
use super::merging::{crowd, sorted};
use super::*;

/// An open project on `main`, which holds [`crowd`] as its first version, and a branch `side` whose
/// newest version has the class Side beside.
struct Open {
    project: Project,
    schema: ModelSchema,
    o: Named,
    first: rows::Rows,
    side: rows::Rows,
    // Last, as its folders go when it is dropped and the project's server has to stop first.
    _env: Env,
}

/// The merge of `side` into the branch a session is on, as `dolt merge` makes it.
fn merge() -> String {
    format!("CALL DOLT_MERGE({BY}, '-m', 'Merged', 'side')")
}

/// The same begun and not finished.
fn merge_begun() -> &'static str {
    "CALL DOLT_MERGE('--no-ff', '--no-commit', 'side')"
}

/// What a person does to a row of the model by hand.
const BY_HAND: &str = "UPDATE uml_class SET is_abstract = 1 WHERE name = 'List'";

impl Open {
    fn new(name: &str) -> Open {
        let env = Env::new("outside");
        let schema = schema();
        let (s, o) = crowd();
        let first = rows_of(s.doc(), &schema);
        let project = project_of(&env, &schema, name, &first);
        branch(&project, "side", "main");
        let class = |name: &str| ("uml.class.add", json!({ "package": o["Q"], "name": name }));
        let side = edited(&schema, &first, &[class("Side")], 1 << 20);
        save(&project, &schema, "side", &side);
        project.prepare_model(&schema).unwrap();
        Open { project, schema, o, first, side, _env: env }
    }

    /// `rows` with the class `name` beside, as the person draws it.
    fn with(&self, rows: &rows::Rows, name: &str, from: u64) -> rows::Rows {
        edited(&self.schema, rows, &[("uml.class.add", json!({ "package": self.o["P"], "name": name }))], from)
    }

    /// Somebody else on `main`.
    fn other(&self) -> OutsideSession {
        self.project.outside_session_on("main").unwrap()
    }

    /// What `main` holds now, taken over or not.
    fn holds(&self) -> rows::Rows {
        self.project.read_model(&self.schema).unwrap()
    }

    /// Writes `rows` as an edit; true when nothing was written, as the project was changed from outside.
    fn refuses(&self, rows: &rows::Rows) -> bool {
        is_outside(self.project.write_model(&self.schema, rows))
    }

    /// The first rows with a sequence and a view, of which the project has none yet: a table for each.
    fn with_new_kinds(&self) -> rows::Rows {
        let of = |more: serde_json::Value| {
            let mut all = json!({ "schema": self.o["shop"] });
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            all
        };
        let edits = [("er.sequence.add", of(json!({ "name": "seq" }))), ("er.view.add", of(json!({ "name": "seen", "query": "SELECT 0" })))];
        edited(&self.schema, &self.first, &edits, 1 << 22)
    }

    /// Whether `main` has the tables of those two.
    fn has_new_tables(&self) -> [bool; 2] {
        let there: Vec<String> = working(&self.project).query("SHOW TABLES").unwrap();
        NEW_TABLES.map(|table| there.iter().any(|t| t == table))
    }

    /// Whether the project says it was changed from outside.
    fn noticed(&self) -> bool {
        is_outside(self.project.check_outside())
    }
}

/// The tables of a sequence and of a view.
const NEW_TABLES: [&str; 2] = ["er_sequence", "er_view"];

/// Puts a row into `table`, which is one of the model's, as somebody does by hand.
fn row_by_hand(c: &mut mysql::Conn, table: &str) {
    let columns: Vec<(String, String)> = c
        .exec(
            "SELECT column_name, CAST(data_type AS CHAR) FROM information_schema.columns \
             WHERE table_schema = DATABASE() AND table_name = ? AND is_nullable = 'NO'",
            (table,),
        )
        .unwrap();
    let value = |ty: &str| match ty {
        "binary" => "UNHEX(REPEAT('7', 32))",
        "varchar" | "text" | "mediumtext" | "longtext" => "'by hand'",
        _ => "1",
    };
    let (names, values): (Vec<&str>, Vec<&str>) = columns.iter().map(|(name, ty)| (name.as_str(), value(ty))).unzip();
    c.query_drop("SET foreign_key_checks = 0").unwrap();
    c.query_drop(format!("INSERT INTO `{table}` (`{}`) VALUES ({})", names.join("`, `"), values.join(", "))).unwrap();
}

/// Whether `said` is that the project was changed from outside; any other failure fails the test.
fn is_outside<T>(said: Result<T, Error>) -> bool {
    match said {
        Ok(_) => false,
        Err(Error::ChangedOutside) => true,
        Err(e) => panic!("{e}"),
    }
}

/// What is there when a project opens is no change from outside. Whatever comes after that is one, until
/// the project is opened again: a merge, a row changed by hand, a table of the model's by hand, and a merge
/// that is not finished, which an opening refuses too.
#[test]
fn an_opening_takes_over_what_is_there_and_every_change_after_it_is_noticed() {
    let x = Open::new("Notices");
    assert!(!x.noticed(), "nothing has happened yet");
    let opened = || x.project.prepare_model(&x.schema);
    for (what, change) in [
        ("a merge", merge()),
        ("a row by hand", BY_HAND.to_string()),
        ("a mark beside the model", "INSERT INTO model_work VALUES (UNHEX(REPEAT('1', 32)))".to_string()),
    ] {
        x.other().run(&change).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(x.noticed(), "{what} is noticed");
        assert!(x.noticed(), "{what}: looking takes nothing over");
        opened().unwrap();
        assert!(!x.noticed(), "{what}: the project is opened again");
    }
    x.other().run("CALL DOLT_COMMIT('-am', 'By hand')").unwrap();
    assert!(!x.noticed(), "a version of the same work changes nothing");
    x.other().run("CREATE TABLE theirs (id INT PRIMARY KEY)").unwrap();
    assert!(!x.noticed(), "a table of somebody's own is not the model's");
    save(&x.project, &x.schema, "side", &x.with(&x.side, "Later", 1 << 21));
    opened().unwrap();
    x.other().run("DROP TABLE theirs").unwrap();
    x.other().run(merge_begun()).unwrap();
    assert!(x.noticed(), "a merge that is not finished");
    assert!(matches!(opened(), Err(Error::MergeUnfinished { .. })));
    x.other().run("CALL DOLT_MERGE('--abort')").unwrap();
    assert!(!x.noticed(), "it was given up, so everything is as it was");
    x.other().run("DROP TABLE uml_class").unwrap();
    assert!(x.noticed(), "a table taken away");
    opened().unwrap();
    assert!(matches!(x.project.check_outside(), Err(Error::NotTaken)), "what cannot be read is not taken over");
    assert!(matches!(x.project.read_model(&x.schema), Err(Error::Damaged { why, .. }) if why.contains("uml_class")));
}

/// What comes in while a branch is read for the screen: a merge before the look is looked at as any other
/// merge the branch comes from, and one after it is a change from outside, though its rows are read already.
#[test]
fn what_comes_in_while_a_branch_is_opened_is_judged_or_noticed() {
    let x = Open::new("Opening");
    let (main, path) = (SafeBranch::default(), x.project.path().to_path_buf());
    let at = path.clone();
    meanwhile(&path, Moment::ToTake, move || fail_judging(&at, 0, JudgingFault::Refused));
    assert!(matches!(x.project.prepare_model(&x.schema), Err(Error::MergesUnchecked { .. })), "the history is looked at after the look");
    let mut other = x.other();
    meanwhile(&path, Moment::ToRead, move || other.run(&merge()).unwrap());
    let (read, taken) = x.project.take_branch(&main, &x.schema).unwrap();
    assert!(sorted(&read) == sorted(&x.side), "the merge was there when the rows were read");
    x.project.move_to_branch(main.clone(), taken);
    assert!(x.noticed(), "but not when the branch was looked at");
    let (read, taken) = x.project.take_branch(&main, &x.schema).unwrap();
    x.project.move_to_branch(main, taken);
    assert!(sorted(&read) == sorted(&x.side) && !x.noticed(), "it is there from the start now");
    assert!(sorted(&x.holds()) != sorted(&x.first));
}

/// An edit is not written over what came in before it: a merge, a merge that is not finished, a row
/// changed by hand, whether or not the edit needs a table the project does not have yet. Nothing of the
/// project changes, and the edit goes in by itself once the change was taken back.
#[test]
fn an_edit_is_not_written_over_what_came_in_before_it() {
    let x = Open::new("Before a write");
    let (edit, newer) = (x.with(&x.first, "Mine", 1 << 30), x.with_new_kinds());
    let back = format!("CALL DOLT_RESET('--hard', '{}')", head_of(&x.project));
    for (what, change, back) in [
        ("a merge", merge(), back.as_str()),
        ("a merge begun", merge_begun().to_string(), "CALL DOLT_MERGE('--abort')"),
        ("a row by hand", BY_HAND.to_string(), "UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'"),
    ] {
        x.other().run(&change).unwrap();
        let before = state_of(&x.project, "main");
        assert!(x.refuses(&edit) && x.refuses(&newer) && x.refuses(&x.first), "{what}");
        assert_eq!(state_of(&x.project, "main"), before, "{what}: nothing is written, and no table made");
        x.other().run(back).unwrap();
        assert!(!x.refuses(&edit) && sorted(&x.holds()) == sorted(&edit), "{what}, taken back");
        assert!(!x.refuses(&x.first) && !x.project.has_unsaved().unwrap(), "{what}: as it was");
    }
}

/// What comes in once an edit has looked goes through Dolt's own comparison when the edit is committed:
/// what it does not touch stays beside it, and the next edit is refused; where both changed the same
/// place, the edit is.
#[test]
fn what_comes_in_during_an_edit_is_not_written_over() {
    let x = Open::new("During a write");
    let path = x.project.path().to_path_buf();
    let edit = x.with(&x.first, "Mine", 1 << 30);
    let back = format!("CALL DOLT_RESET('--hard', '{}')", head_of(&x.project));
    let abstract_one = "SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name = 'List' AND is_abstract = 1";
    let side = "SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name IN ('Side', 'Mine')";
    let count = |query: &str| x.project.first_on_branch("main", query).unwrap();
    for (what, change, query, there) in [("a merge", merge(), side, "2"), ("a row by hand", BY_HAND.to_string(), abstract_one, "1")] {
        let mut other = x.other();
        meanwhile(&path, Moment::RowsWritten, move || other.run(&change).unwrap());
        assert!(!x.refuses(&edit), "{what}: the edit goes in beside it");
        assert_eq!(count(query), there, "{what} is there beside the edit");
        let before = state_of(&x.project, "main");
        assert!(x.refuses(&edit) && x.refuses(&x.first), "{what}: the next edit is refused");
        assert_eq!(state_of(&x.project, "main"), before, "{what}: and writes nothing");
        x.other().run(&back).unwrap();
        x.project.prepare_model(&x.schema).unwrap();
        assert!(sorted(&x.holds()) == sorted(&x.first));
    }
    let renamed = edited(&x.schema, &x.first, &[("uml.class.rename", json!({ "class": x.o["List"], "name": "Mine" }))], 1 << 31);
    let mut other = x.other();
    meanwhile(&path, Moment::RowsWritten, move || other.run("UPDATE uml_class SET name = 'Theirs' WHERE name = 'List'").unwrap());
    assert!(x.refuses(&renamed), "both changed one name");
    assert_eq!(count("SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name = 'Theirs'"), "1");
    assert_eq!(count("SELECT CAST(COUNT(*) AS CHAR) FROM model_claim"), {
        x.other().run("UPDATE uml_class SET name = 'List' WHERE name = 'Theirs'").unwrap();
        assert!(!x.noticed(), "nothing else was written");
        count("SELECT CAST(COUNT(*) AS CHAR) FROM model_claim")
    });
}

/// A write that needs tables makes them, and is stopped by whatever comes in after that: its own go
/// again, but for one somebody put a row into, and that row is written over by no later write.
#[test]
fn what_comes_in_while_a_write_makes_tables_is_not_written_over() {
    let x = Open::new("Tables made");
    let path = x.project.path().to_path_buf();
    let newer = x.with_new_kinds();
    let mut other = x.other();
    meanwhile(&path, Moment::TablesMade, move || other.run(BY_HAND).unwrap());
    assert!(x.refuses(&newer));
    assert_eq!(x.has_new_tables(), [false; 2], "the tables made are gone again");
    x.other().run("UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'").unwrap();
    assert!(!x.noticed() && !x.project.has_unsaved().unwrap(), "nothing else is left");

    let mut other = working(&x.project);
    meanwhile(&path, Moment::TablesMade, move || row_by_hand(&mut other, NEW_TABLES[0]));
    assert!(x.refuses(&newer), "a table is first used, and is not empty");
    assert_eq!(x.has_new_tables(), [true, false], "only the one with the row stays");
    let row = || x.project.first_on_branch("main", "SELECT CAST(COUNT(*) AS CHAR) FROM er_sequence WHERE id = UNHEX(REPEAT('7', 32))").unwrap();
    assert!(x.refuses(&newer), "nor is it written over the next time");
    assert!(!x.refuses(&x.with(&x.first, "Mine", 1 << 30)), "an edit that has nothing to do with it goes in");
    assert_eq!(row(), "1", "the row is there all the while");
}

/// Two tables that go in one write go together or not at all: a row put into one of them by hand while the
/// write is under way refuses all of it.
#[test]
fn a_row_put_into_a_table_that_goes_refuses_the_whole_write() {
    let x = Open::new("Tables go");
    let newer = x.with_new_kinds();
    for table in NEW_TABLES {
        assert!(!x.refuses(&newer));
        assert_eq!(x.has_new_tables(), [true; 2]);
        let before = state_of(&x.project, "main");
        let mut other = working(&x.project);
        meanwhile(x.project.path(), Moment::RowsWritten, move || row_by_hand(&mut other, table));
        assert!(x.refuses(&x.first), "{table}");
        assert_eq!(x.has_new_tables(), [true; 2], "{table}: both stay");
        assert!(x.noticed(), "{table}");
        x.other().run(&format!("DELETE FROM `{table}` WHERE id = UNHEX(REPEAT('7', 32))")).unwrap();
        assert_eq!(state_of(&x.project, "main"), before, "{table}: nothing but the row had changed");
        assert!(!x.refuses(&x.first), "{table}: and it goes through once the row is gone");
        assert_eq!(x.has_new_tables(), [false; 2]);
        assert!(!x.noticed() && !x.project.has_unsaved().unwrap(), "{table}: as saved");
    }
}
