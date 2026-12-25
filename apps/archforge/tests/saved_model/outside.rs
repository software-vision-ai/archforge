//! Changes made to a project's database while the project is open: a merge, a row changed by hand, a
//! version made in a terminal. Archforge writes nothing over them and says so, and the person gets both
//! what is there and the work on screen (AR-1028).
//!
//! Where a change comes in between two steps, the test acts at that very point ([`Moment`]) and does not
//! wait for a while.

use archforge_project::{
    AfterFailure, Author, BranchCreated, BranchCreationError, CreationStep, Error, JudgingFault, Moment, OutsideSession, SaveFailure, Saved, Unheard,
    Work, fail_judging, lose_the_answer, meanwhile, on_its_way,
};

use super::beside::{asked, id_in, keys, known, opens, talk_on, talked};
use super::crossed::{BY, branch, edited, save};
use super::judging::{dolt, typed};
use super::merging::{crowd, sorted};
use super::way_back::of_the_manual;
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
    env: Env,
}

/// The merge of `side` into the branch a session is on, as `dolt merge` makes it.
fn merge() -> String {
    format!("CALL DOLT_MERGE({BY}, '-m', 'Merged', 'side')")
}

/// The same begun and not finished.
fn merge_begun() -> &'static str {
    "CALL DOLT_MERGE('--no-ff', '--no-commit', 'side')"
}

/// The merge of `asked` begun and not finished, which changes nothing of the model.
const ASKED_BEGUN: &str = "CALL DOLT_MERGE('--no-ff', '--no-commit', 'asked')";

/// What a person does by hand to have a version of their own.
const VERSION: &str = "CALL DOLT_COMMIT('-am', 'By hand')";

/// What a person does by hand to the class of [`renamed_and_back`].
const ABSTRACT: &str = "UPDATE uml_class SET is_abstract = 1 WHERE name = 'Renamed'";

/// A project, its rows with a class renamed, and those with that undone and a class added.
fn renamed_and_back(name: &str) -> (Open, rows::Rows, rows::Rows) {
    let x = Open::new(name);
    let renamed = |name: &str| ("uml.class.rename", json!({ "class": x.o["List"], "name": name }));
    let edit = edited(&x.schema, &x.first, &[renamed("Renamed")], 1 << 33);
    let undone = x.with(&edited(&x.schema, &edit, &[renamed("List")], 1 << 33), "Mine", 1 << 30);
    (x, edit, undone)
}

/// What a person does to a row of the model by hand.
const BY_HAND: &str = "UPDATE uml_class SET is_abstract = 1 WHERE name = 'List'";
/// A version by hand of nothing.
const EMPTY: &str = "CALL DOLT_COMMIT('--allow-empty', '-m', 'By hand')";
/// [`BY_HAND`] taken back.
const TAKEN_BACK: &str = "UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'";
/// The row that is there after it.
const THERE: &str = "uml_class WHERE name = 'List' AND is_abstract = 1";

/// What a new branch that stays says of it.
const STAYS: &str = "\nThe new branch stays in the list, because there are changes in it.";

/// The answer to `commit`, which makes a version.
fn version(c: &mut mysql::Conn, commit: &str) -> Result<String, mysql::Error> {
    c.query_first(commit)?.ok_or_else(|| mysql::Error::from(std::io::Error::other("it made none")))
}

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
        Open { project, schema, o, first, side, env }
    }

    /// Makes the branch `asked`, which has the model of `main` and a conversation beside.
    fn with_only_a_conversation(&self) {
        branch(&self.project, "asked", "main");
        self.project.set_current_branch(SafeBranch::typed("asked").unwrap());
        self.project.prepare_model(&self.schema).unwrap();
        talk_on(&self.project, "Asked there");
        self.project.commit_chats().unwrap();
        self.project.set_current_branch(SafeBranch::default());
        self.project.prepare_model(&self.schema).unwrap();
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

    /// A save, as the person asks for one.
    fn saves(&self) -> Result<Saved, SaveFailure> {
        self.project.save_version("Saved", &Author::person(""))
    }

    /// Whether that answer is that the work is saved. When it is not, it has to be as the project was
    /// changed from outside, and then what is known of the version is given.
    fn is_saved(&self, said: Result<Saved, SaveFailure>) -> Result<Saved, AfterFailure> {
        said.map_err(|failure| {
            assert!(is_outside(Err::<(), _>(failure.error)));
            failure.version
        })
    }

    /// Takes `main` back to `version` with nothing unsaved, and opens it there.
    fn back_to(&self, version: &str) {
        self.other().run(&format!("CALL DOLT_RESET('--hard', '{version}')")).unwrap();
        self.project.prepare_model(&self.schema).unwrap();
    }

    /// How many classes `main` has of each name in [`renamed_and_back`], and of the one added.
    fn names_there(&self) -> [u32; 3] {
        ["Renamed", "List", "Mine"].map(|name| self.count(&format!("uml_class WHERE name = '{name}'")))
    }

    /// What a query of `main` for one number gives.
    fn count(&self, of: &str) -> u32 {
        self.project.first_on_branch("main", &format!("SELECT CAST(COUNT(*) AS CHAR) FROM {of}")).unwrap().parse().unwrap()
    }

    /// Uses New branch… for `work`, which is refused on `main`, and saves it on the new branch `name`. Gives the
    /// version that starts at.
    fn kept_on(&self, name: &str, work: &rows::Rows) -> String {
        assert!(self.refuses(work), "{name}");
        let before = state_of(&self.project, "main");
        let branch = SafeBranch::typed(name).unwrap();
        assert_eq!(self.made(name, Some(work)), Ok(BranchCreated::Listed), "{name}");
        assert_eq!(state_of(&self.project, "main"), before, "{name}: the branch it leaves stays as it is");
        let start = self.started_at(name);
        let (read, taken) = self.project.take_branch(&branch, &self.schema).unwrap();
        assert!(sorted(&read.rows) == sorted(work), "{name}: the branch has the work");
        self.project.move_to_branch(branch, taken);
        assert!(!self.noticed() && matches!(self.is_saved(self.saves()), Ok(Saved::Version { .. })), "{name}: and saves it");
        start
    }

    /// Makes the branch `name` from `work`, or from what is stored.
    fn made(&self, name: &str, work: Option<&rows::Rows>) -> Result<BranchCreated, archforge_project::BranchCreationError> {
        self.project.create_branch_from_work(&SafeBranch::typed(name).unwrap(), work, &self.schema)
    }

    /// What a query of the branch `name` for one number gives.
    fn count_on(&self, name: &str, of: &str) -> u32 {
        self.project.first_on_branch(name, &format!("SELECT CAST(COUNT(*) AS CHAR) FROM {of}")).unwrap().parse().unwrap()
    }

    /// The version the branch `name`, just made, starts at.
    fn started_at(&self, name: &str) -> String {
        self.project.first_on_branch(name, "SELECT parents FROM dolt_log('--parents', '-n', '1')").unwrap()
    }

    /// Merges the branch `name` into `main` by hand, and opens the project there.
    fn brought_back(&self, name: &str) {
        self.other().run(&format!("CALL DOLT_MERGE({BY}, '-m', 'Both', '{name}')")).unwrap_or_else(|e| panic!("{name}: {e}"));
        self.project.set_current_branch(SafeBranch::default());
        self.project.prepare_model(&self.schema).unwrap();
        self.holds();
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
/// merge the branch comes from, and one after it is a change from outside, which is not in what is read.
#[test]
fn what_comes_in_while_a_branch_is_opened_is_judged_or_noticed() {
    let x = Open::new("Opening");
    let (main, path) = (SafeBranch::default(), x.project.path().to_path_buf());
    let (at, first, mut other) = (path.clone(), head_of(&x.project), x.other());
    meanwhile(&path, Moment::ToTake, move || {
        other.run(&merge()).unwrap();
        fail_judging(&at, 0, JudgingFault::Refused);
    });
    assert!(matches!(x.project.prepare_model(&x.schema), Err(Error::MergesUnchecked { .. })), "the history looked at is the one with the merge");
    x.back_to(&first);
    let mut other = x.other();
    meanwhile(&path, Moment::ToRead, move || other.run(&merge()).unwrap());
    let (read, taken) = x.project.take_branch(&main, &x.schema).unwrap();
    assert!(sorted(&read.rows) == sorted(&x.first), "the merge was not there when the branch was looked at");
    x.project.move_to_branch(main.clone(), taken);
    assert!(x.noticed(), "but it is there now");
    let (read, taken) = x.project.take_branch(&main, &x.schema).unwrap();
    x.project.move_to_branch(main, taken);
    assert!(sorted(&read.rows) == sorted(&x.side) && !x.noticed(), "it is there from the start now");
    assert!(sorted(&x.holds()) != sorted(&x.first));
}

/// What somebody changes while the rows are read is not in them, however they are read: for an opening, for a
/// branch gone to, for a restore or an opening once more, and for a new branch with the work. When it is taken
/// back, nothing of it comes back with the next edit.
#[test]
fn what_changes_while_the_rows_are_read_is_not_in_them_and_does_not_come_back() {
    let x = Open::new("While reading");
    let (main, path) = (SafeBranch::default(), x.project.path().to_path_buf());
    let work = x.with(&x.first, "Mine", 1 << 30);
    let reads: [(&str, &dyn Fn() -> Work); 4] = [
        ("an opening", &|| x.project.open_model(&x.schema).unwrap()),
        ("a branch gone to", &|| {
            let (read, taken) = x.project.take_branch(&main, &x.schema).unwrap();
            x.project.move_to_branch(main.clone(), taken);
            read
        }),
        ("a restore", &|| x.project.read_work(&x.schema).unwrap()),
        ("a new branch", &|| {
            assert_eq!(x.made("copied", None), Ok(BranchCreated::Listed));
            assert_eq!(x.count(THERE), 1, "it came in while the work was read, not later");
            x.project.take_branch(&SafeBranch::typed("copied").unwrap(), &x.schema).unwrap().0
        }),
    ];
    for (what, read) in reads {
        assert!(!x.refuses(&work));
        let mut other = x.other();
        meanwhile(&path, Moment::ToRead, move || other.run(BY_HAND).unwrap());
        let shown = read().rows;
        assert!(sorted(&shown) == sorted(&work), "{what}: what is read is as it was looked at");
        assert!(x.count(THERE) == 1 && x.noticed(), "{what}: and the next look finds the change");
        assert!(is_outside(x.project.read_work(&x.schema)), "{what}");
        x.other().run(TAKEN_BACK).unwrap();
        assert!(!x.refuses(&x.with(&shown, "Later", 1 << 31)), "{what}");
        assert_eq!((x.count(THERE), x.count("uml_class WHERE name IN ('Mine', 'Later')")), (0, 2), "{what}: it stays taken back");
    }
}

/// Whether what is read is saved is of the state its rows are of. A save by somebody else right then, or the last
/// one put back, does not make work that no version has count as saved, nor a change what is read as unsaved.
#[test]
fn whether_what_is_read_is_saved_is_of_the_same_state_as_its_rows() {
    let x = Open::new("Saved or not");
    let (main, path, first) = (SafeBranch::default(), x.project.path().to_path_buf(), head_of(&x.project));
    let work = x.with(&x.first, "Mine", 1 << 30);
    let reads: [(&str, &dyn Fn() -> Work); 3] = [
        ("an opening", &|| x.project.open_model(&x.schema).unwrap()),
        ("a branch gone to", &|| x.project.take_branch(&main, &x.schema).unwrap().0),
        ("an opening once more", &|| x.project.read_work(&x.schema).unwrap()),
    ];
    for (what, read) in reads {
        for (rows, unsaved, change) in
            [(&work, true, vec!["CALL DOLT_RESET('--hard')"]), (&work, true, vec![BY_HAND, VERSION]), (&x.first, false, vec![BY_HAND])]
        {
            x.back_to(&first);
            assert!(!x.refuses(rows));
            let mut other = x.other();
            let changed = change.clone();
            meanwhile(&path, Moment::ToRead, move || changed.iter().for_each(|one| other.run(one).unwrap()));
            let read = read();
            assert!(sorted(&read.rows) == sorted(rows), "{what}: {change:?}");
            assert_eq!((read.unsaved, x.project.has_unsaved().unwrap()), (unsaved, !unsaved), "{what}: {change:?}");
        }
    }
}

/// The places are read over another connection than the rows. What changes between the looks of the two makes both
/// look again, so what is shown is of one state, and that is gone by. While it goes on changing, nothing is opened.
#[test]
fn the_rows_and_their_places_are_read_of_one_state() {
    /// Has `other` change a row each of the next `times` times that the rows have been looked at.
    fn changes(path: std::path::PathBuf, mut other: OutsideSession, times: u32) {
        meanwhile(&path.clone(), Moment::LookedOnce, move || {
            other.run("UPDATE uml_class SET is_abstract = 1 - is_abstract WHERE name = 'List'").unwrap();
            if times > 1 {
                changes(path, other, times - 1);
            }
        });
    }
    let x = Open::new("One state");
    let path = x.project.path().to_path_buf();
    changes(path.clone(), x.other(), 3);
    assert!(sorted(&x.project.open_model(&x.schema).unwrap().rows) == sorted(&x.holds()) && !x.noticed());
    assert_eq!(x.count(THERE), 1);
    changes(path.clone(), x.other(), 5);
    assert!(is_outside(x.project.open_model(&x.schema)));
    assert!(x.noticed() && x.count(THERE) == 0, "what was read before is still gone by");
    let mut other = x.other();
    other.run(TAKEN_BACK).unwrap();
    x.project.open_model(&x.schema).unwrap();
    meanwhile(&path, Moment::LookedOnce, move || other.run(&merge()).unwrap());
    let read = x.project.open_model(&x.schema).unwrap().rows;
    assert!(sorted(&read) == sorted(&x.side) && !x.noticed(), "the merge is there as a whole, its places too");
}

/// A table that is missing for the moment a branch is looked at leaves nothing to go by. Its rows are there when
/// they are read, but the branch is not opened with them, as no edit could be written then.
#[test]
fn a_branch_that_could_not_be_looked_at_is_not_opened() {
    let x = Open::new("Not looked at");
    let path = x.project.path().to_path_buf();
    let missing_for_a_moment = || {
        for (moment, renamed) in [(Moment::ToTake, "uml_class TO kept"), (Moment::ToRead, "kept TO uml_class")] {
            let mut other = x.other();
            meanwhile(&path, moment, move || other.run(&format!("RENAME TABLE {renamed}")).unwrap());
        }
    };
    missing_for_a_moment();
    assert!(matches!(x.project.open_model(&x.schema), Err(Error::ChangedOutside)));
    missing_for_a_moment();
    assert!(matches!(x.project.take_branch(&SafeBranch::default(), &x.schema), Err(Error::ChangedOutside)));
    assert!(sorted(&x.project.open_model(&x.schema).unwrap().rows) == sorted(&x.first), "it opens again");
    assert!(!x.refuses(&x.with(&x.first, "Mine", 1 << 30)));
}

/// An edit is not written over what came in before it: a merge, a merge that is not finished, also one that
/// brings nothing but a conversation, a row changed by hand, whether or not the edit needs a table the project does not have yet. Nothing of the
/// project changes, and the edit goes in by itself once the change was taken back.
#[test]
fn an_edit_is_not_written_over_what_came_in_before_it() {
    let x = Open::new("Before a write");
    x.with_only_a_conversation();
    let (edit, newer) = (x.with(&x.first, "Mine", 1 << 30), x.with_new_kinds());
    let back = format!("CALL DOLT_RESET('--hard', '{}')", head_of(&x.project));
    for (what, change, back) in [
        ("a merge", merge(), back.as_str()),
        ("a merge begun", merge_begun().to_string(), "CALL DOLT_MERGE('--abort')"),
        ("a conversation's merge begun", ASKED_BEGUN.to_string(), "CALL DOLT_MERGE('--abort')"),
        ("a row by hand", BY_HAND.to_string(), TAKEN_BACK),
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
    let changes = [("a merge", merge(), side, "2"), ("a row by hand", BY_HAND.to_string(), abstract_one, "1")];
    let steps = [Moment::WriteLooked, Moment::RowsWritten];
    for (step, (what, change, query, there)) in steps.iter().flat_map(|step| changes.iter().map(move |change| (*step, change.clone()))) {
        let what = format!("{what} at {step:?}");
        let mut other = x.other();
        meanwhile(&path, step, move || other.run(&change).unwrap());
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
    for step in steps {
        let mut other = x.other();
        meanwhile(&path, step, move || other.run("UPDATE uml_class SET name = 'Theirs' WHERE name = 'List'").unwrap());
        assert!(x.refuses(&renamed), "both changed one name at {step:?}");
        assert_eq!(count("SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name = 'Theirs'"), "1");
        x.other().run("UPDATE uml_class SET name = 'List' WHERE name = 'Theirs'").unwrap();
        assert!(!x.noticed(), "nothing else was written at {step:?}");
    }
}

/// A write that needs tables makes them, and is stopped by whatever comes in after that. Its own go again,
/// but for one somebody has put a row into or a name for: that one stays, and no write goes in beside the
/// row, whether or not it has to do with it.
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

    let edit = x.with(&x.first, "Mine", 1 << 30);
    assert!(!x.refuses(&edit));
    let mut other = working(&x.project);
    meanwhile(&path, Moment::TablesMade, move || row_by_hand(&mut other, NEW_TABLES[0]));
    assert!(x.refuses(&newer), "a table is first used, and is not empty");
    assert_eq!(x.has_new_tables(), [true, false], "only the one with the row stays");
    let before = state_of(&x.project, "main");
    for (what, rows) in [("the same", &newer), ("one that has nothing to do with it", &x.with(&edit, "More", 1 << 31)), ("an undo", &x.first)] {
        assert!(x.refuses(rows), "{what}");
        assert_eq!(state_of(&x.project, "main"), before, "{what}: nothing is written, and the row is there");
    }
    x.other().run("DELETE FROM er_sequence").unwrap();
    assert!(!x.refuses(&newer), "it goes in once the row is gone");
    assert!(!x.refuses(&x.first) && !x.project.has_unsaved().unwrap());

    let mut other = x.other();
    meanwhile(&path, Moment::TablesMade, move || other.run("INSERT INTO model_tables VALUES ('er_view')").unwrap());
    assert!(x.refuses(&newer));
    assert_eq!(x.has_new_tables(), [false, true], "the one somebody named stays");
    x.other().run("DELETE FROM model_tables WHERE name = 'er_view'").unwrap();
    let mut other = x.other();
    meanwhile(&path, Moment::TablesMade, move || other.run("DROP TABLE er_sequence").unwrap());
    assert!(x.refuses(&newer));
    assert_eq!(x.has_new_tables(), [false, true], "one that was there before stays for the next write to see");
    assert!(!x.refuses(&x.first));
    let mut other = x.other();
    meanwhile(&path, Moment::TablesMade, move || other.run("DROP TABLE er_sequence").unwrap());
    assert!(x.refuses(&newer));
    assert_eq!(x.has_new_tables(), [false; 2], "one that somebody took away keeps no other from going");
    assert!(!x.refuses(&newer), "nothing is left in the way");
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

/// A save makes no version beside what came in before it, whether or not there is anything to save: nothing
/// changes, no merge is finished, and nothing counts as saved.
#[test]
fn nothing_is_saved_over_what_came_in_before_it() {
    let x = Open::new("Before a save");
    x.with_only_a_conversation();
    let first = head_of(&x.project);
    let edit = x.with(&x.first, "Mine", 1 << 30);
    let version = format!("{BY_HAND}; {VERSION}");
    for (what, change) in [
        ("a merge", merge()),
        ("a merge begun", merge_begun().into()),
        ("a conversation", ASKED_BEGUN.into()),
        ("a row", BY_HAND.into()),
        ("a version", version),
    ] {
        for work in [&x.first, &edit] {
            assert!(!x.refuses(work));
            // Dolt itself takes no merge beside work that is not saved.
            let went = change.split("; ").try_for_each(|one| x.other().run(one));
            assert_eq!(went.is_err(), what.contains("merge") && std::ptr::eq(work, &edit), "{what}: {went:?}");
            if went.is_ok() {
                let before = state_of(&x.project, "main");
                assert_eq!(x.is_saved(x.saves()), Err(AfterFailure::NoVersion), "{what}");
                assert_eq!(state_of(&x.project, "main"), before, "{what}: nothing changes");
            }
            x.back_to(&first);
        }
    }
}

/// What comes in between any two steps of a save: a merge, a row by hand, and a version made by hand, which
/// changed another place than the work did and the same one. The work is saved only when the new version
/// holds exactly that, and what came in is there in any case. Dolt itself takes no merge beside work that
/// is not saved, so one comes in only once the version is made.
#[test]
fn what_comes_in_during_a_save_is_neither_saved_unseen_nor_lost() {
    let x = Open::new("During a save");
    let path = x.project.path().to_path_buf();
    let first = head_of(&x.project);
    let edit = x.with(&x.first, "Mine", 1 << 30);
    let steps = [Moment::SaveLooked, Moment::SaveUnstaged, Moment::SaveListed, Moment::SaveStaged, Moment::VersionMade];
    let list = "uml_class WHERE name = 'List' AND is_abstract = 1";
    let changes: [(&str, Vec<String>, &str); 5] = [
        ("a merge", vec![merge()], "uml_class WHERE name = 'Side'"),
        ("a merge begun", vec![merge_begun().into()], "uml_class WHERE name = 'Side'"),
        ("a row", vec![BY_HAND.into()], list),
        ("a version of another place", vec![BY_HAND.into(), VERSION.into()], list),
        (
            "a version of the same place",
            vec!["UPDATE uml_class SET name = 'Theirs' WHERE name = 'Mine'".into(), VERSION.into()],
            "uml_class WHERE name = 'Theirs'",
        ),
    ];
    for (what, statements, there) in changes {
        for step in steps {
            let at = format!("{what} at {step:?}");
            x.back_to(&first);
            assert!(!x.refuses(&edit));
            let (went, gone) = std::sync::mpsc::channel();
            let (mut other, statements) = (x.other(), statements.clone());
            meanwhile(&path, step, move || went.send(statements.iter().try_for_each(|one| other.run(one)).is_ok()).unwrap());
            let said = x.is_saved(x.saves());
            let went = gone.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|e| panic!("{at}: the save never came there: {e}"));
            assert_eq!(went, !what.contains("merge") || step == Moment::VersionMade, "{at}");
            if let Ok(saved) = &said {
                let Saved::Version { hash } = saved else { panic!("{at}: there was something to save") };
                let held = x.project.read_model_at(&x.schema, hash).unwrap();
                assert!(sorted(&held) == sorted(&edit), "{at}: the version holds exactly the work");
            }
            assert_eq!(x.count(there), u32::from(went), "{at}: what came in is there");
            assert_eq!(x.noticed(), went, "{at}: and the next look finds it");
            // A version by hand has the work in it or under it, and never alone in the newest one.
            let by_hand = what.contains("a version");
            // What comes in once the version is made is on top of it, and does not change what was saved.
            let too_late = step == Moment::VersionMade;
            assert_eq!(said.is_err(), went && !too_late && (by_hand || step == Moment::SaveLooked), "{at}: {said:?}");
            if by_hand && step == Moment::SaveLooked {
                assert_eq!(said, Err(AfterFailure::NoVersion), "{at}: there was nothing left to save");
            }
        }
    }
}

/// A save goes by the version it made, which the database names, and not by the newest one: a merge or a version by
/// hand on top of it right away takes nothing from it, and the next look finds that. A new branch for what comes
/// after it starts at the version saved, so merging back has both.
#[test]
fn a_save_is_the_version_it_made_whatever_comes_on_top_of_it() {
    let x = Open::new("On top");
    let (path, first) = (x.project.path().to_path_buf(), head_of(&x.project));
    let edit = x.with(&x.first, "Mine", 1 << 30);
    for (name, change, there) in
        [("a-merge", vec![merge()], "uml_class WHERE name = 'Side'"), ("by-hand", vec![BY_HAND.into(), VERSION.into()], THERE)]
    {
        x.back_to(&first);
        assert!(!x.refuses(&edit));
        let mut other = x.other();
        meanwhile(&path, Moment::VersionMade, move || change.iter().for_each(|one| other.run(one).unwrap()));
        let Ok(Saved::Version { hash }) = x.is_saved(x.saves()) else { panic!("{name}: it is saved") };
        assert!(hash != head_of(&x.project) && x.noticed(), "{name}");
        assert!(sorted(&x.project.read_model_at(&x.schema, &hash).unwrap()) == sorted(&edit), "{name}: the version is the work");
        assert_eq!(x.kept_on(name, &x.with(&edit, "More", 1 << 31)), hash, "{name}");
        x.brought_back(name);
        assert_eq!((x.count(there), x.count("uml_class WHERE name IN ('Mine', 'More')")), (1, 2), "{name}: both are there");
    }
}

/// A commit the server refuses proves no version of the work, though somebody else has moved the head.
#[test]
fn a_head_somebody_else_moved_is_no_version_of_a_save_that_failed() {
    let x = Open::new("Refused");
    let edit = x.with(&x.first, "Mine", 1 << 30);
    assert!(!x.refuses(&edit));
    let mut other = x.other();
    let failed = x.project.save_with(|c| {
        other.run("CALL DOLT_COMMIT('--allow-empty', '-m', 'By hand')").unwrap();
        version(c, "SELECT nothing FROM nowhere")
    });
    let failed = failed.unwrap_err();
    assert!(matches!(failed.error, Error::Sql { .. }), "{}", failed.error);
    assert_eq!(failed.version, AfterFailure::NoVersion);
    assert!(x.project.has_unsaved().unwrap());
    assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })), "and it is saved the next time");
}

/// A write of Archforge's own whose answer was lost is no change from outside, whether it arrived or not,
/// and also when it takes tables away. What somebody changes after it is one.
#[test]
fn a_write_whose_answer_was_lost_is_no_change_from_outside() {
    let x = Open::new("Lost answers");
    let (path, newer) = (x.project.path().to_path_buf(), x.with_new_kinds());
    let lost = |how: Unheard, rows: &rows::Rows| {
        lose_the_answer(&path, how);
        let said = x.project.write_model(&x.schema, rows);
        assert!(matches!(&said, Err(Error::Sql { source: mysql::Error::IoError(_), .. })), "{said:?}");
    };
    for (n, before) in [&x.first, &newer].into_iter().enumerate() {
        let after = x.with(&x.first, "Mine", 1 << (30 + n));
        let later = x.with(&after, "Later", 1 << (32 + n));
        for (arrives, how) in [(true, Unheard::Arrives), (false, Unheard::Goes)] {
            assert!(!x.refuses(before));
            lost(how, &after);
            assert!(sorted(&x.holds()) == sorted(if arrives { &after } else { before }));
            assert!(!x.noticed(), "arrived: {arrives}");
            assert!(!x.refuses(&later) && sorted(&x.holds()) == sorted(&later), "arrived: {arrives}: the next goes in");
        }
        for how in [Unheard::Arrives, Unheard::Goes] {
            assert!(!x.refuses(before));
            lost(how, &after);
            x.other().run(BY_HAND).unwrap();
            let there = state_of(&x.project, "main");
            assert!(x.noticed() && x.refuses(&later));
            assert_eq!(state_of(&x.project, "main"), there);
            x.other().run("UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'").unwrap();
            assert!(!x.noticed(), "taken back, it is again what the lost write left or found");
        }
    }
}

/// The first look after a write whose answer was lost sees whether it arrived. The other of the two states is a
/// change from outside from then on.
#[test]
fn a_look_after_a_lost_answer_leaves_one_state_to_go_by() {
    let x = Open::new("Seen since");
    let path = x.project.path().to_path_buf();
    let edit = x.with(&x.first, "Mine", 1 << 30);
    lose_the_answer(&path, Unheard::Arrives);
    assert!(matches!(x.project.write_model(&x.schema, &edit), Err(Error::Sql { .. })));
    assert!(!x.noticed(), "it arrived");
    x.other().run("CALL DOLT_RESET('--hard')").unwrap();
    assert!(sorted(&x.holds()) == sorted(&x.first));
    assert!(x.noticed() && x.refuses(&edit), "what was there before the write is not Archforge's doing any more");
}

/// A write whose answer was lost can still be on its way. It never arrives once the next one has looked, also
/// when another one had no answer since, as one to a new branch. Nor does the version of a save.
#[test]
fn a_write_that_is_still_on_its_way_never_arrives_after_the_next_look() {
    let x = Open::new("On its way");
    let path = x.project.path().to_path_buf();
    let (mine, later) = (x.with(&x.first, "Mine", 1 << 30), x.with(&x.first, "Later", 1 << 31));
    lose_the_answer(&path, Unheard::OnItsWay(Box::new(working(&x.project))));
    assert!(matches!(x.project.write_model(&x.schema, &mine), Err(Error::Sql { .. })));
    let mut late = on_its_way(&path).unwrap();
    lose_the_answer(&path, Unheard::Goes);
    let made = x.made("no-answer", Some(&mine));
    assert!(matches!(made, Err(BranchCreationError::Failed { .. })), "{made:?}");
    assert!(!x.refuses(&later));
    assert!(late.query_drop("COMMIT").is_err(), "its connection is gone");
    assert!(sorted(&x.holds()) == sorted(&later) && !x.noticed());

    let commit = "CALL DOLT_COMMIT('-m', 'Late', '--author', 'T <t@t>')";
    let mut late = None;
    let failed = x.project.save_with(|c| {
        late = Some(std::mem::replace(c, working(&x.project)));
        Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()))
    });
    assert_eq!(failed.unwrap_err().version, AfterFailure::CannotTell);
    assert!(late.unwrap().query_drop(commit).is_err(), "its connection is gone as well");
    assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
    assert_eq!(x.project.newest_commit_messages(2).unwrap(), ["Saved", "Base"], "one version of it");

    // Nor does the version of a conversation.
    talk_on(&x.project, "Asked");
    let mut late = None;
    let failed = x.project.commit_chats_with(|c| {
        late = Some(std::mem::replace(c, working(&x.project)));
        Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()))
    });
    assert!(matches!(failed, Err(Error::Sql { .. })), "{failed:?}");
    assert!(!x.noticed());
    assert!(late.unwrap().query_drop(commit).is_err(), "its connection is gone as well");
    assert!(x.project.commit_chats().unwrap() && !x.noticed(), "it is kept the next time");
}

/// A save whose answer was lost is one when its version arrived, unless something from outside came in too: its hash
/// is not known, so the newest version counts. The work stays on screen then, and a new branch for it starts at the
/// version all the same.
#[test]
fn a_save_whose_answer_was_lost_counts_only_with_the_work_alone_in_it() {
    let x = Open::new("Lost saves");
    let first = head_of(&x.project);
    let edit = x.with(&x.first, "Mine", 1 << 30);
    let lost = || Err(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()));
    let commit = "CALL DOLT_COMMIT('-m', 'Saved', '--author', 'T <t@t>')";
    assert!(!x.refuses(&edit));
    let made = x.project.save_with(|c| c.query_drop(commit).and_then(|()| lost())).unwrap_err();
    assert!(matches!(made.error, Error::Sql { .. }));
    assert_eq!(made.version, AfterFailure::Version(head_of(&x.project)));
    assert_eq!(x.is_saved(x.saves()), Ok(Saved::NothingNew));
    for (name, change) in [("a-merge", merge()), ("by-hand", BY_HAND.to_string())] {
        x.project.set_current_branch(SafeBranch::default());
        x.back_to(&first);
        assert!(!x.refuses(&edit));
        let mut other = x.other();
        let mut own = None;
        let made = x.project.save_with(|c| {
            own = Some(version(c, commit)?);
            other.run(&change).unwrap();
            lost()
        });
        assert_eq!(x.is_saved(made), Err(AfterFailure::CannotTell), "{change}");
        assert!(x.noticed());
        assert_eq!(Some(x.kept_on(name, &x.with(&edit, "More", 1 << 31))), own, "{change}");
    }
}

/// While a merge somebody began is not finished, no conversation starts or goes on: it would be gone when that
/// merge is given up. What a running answer still writes goes on. It is not kept as a version, which would finish
/// the merge, but waits: once the merge is finished the next chat commit takes it, and with a merge that is given
/// up it goes, as the manual says. Neither chat commit is a change from outside.
#[test]
fn a_conversation_waits_for_a_merge_that_is_not_finished() {
    let keys = archforge_secrets::MemoryStore::new();
    let now = || timestamp(1_761_670_900);
    for finished in [true, false] {
        let x = Open::new(if finished { "Finished" } else { "Given up" });
        let begun = "SELECT CONCAT_WS(' ', is_merging, HASHOF('HEAD')) FROM dolt_merge_status";
        let stands = || x.project.first_on_branch("main", begun).unwrap();
        let waits = || state_of(&x.project, "main").iter().any(|line| line.starts_with("chat"));
        let rerun =
            || archforge_project::Rerun { turn: id_in("Before", 1), model: "a model".into(), allow_changes: false, question: None, now: now() };
        talk_on(&x.project, "Before");
        x.project.commit_chats().unwrap();
        assert!(!waits() && !x.noticed(), "a conversation kept is no change from outside");
        let first = head_of(&x.project);
        x.other().run(merge_begun()).unwrap();
        let before = stands();
        assert_eq!(before, format!("1 {first}"));

        let refused = |answer: Result<(), Error>, what: &str| assert!(matches!(answer, Err(Error::ChangedOutside)), "{what}: {answer:?}");
        refused(talked(&x.project, "Beside"), "a new conversation");
        refused(asked(&x.project, "Before", 3).map(|_| ()), "a new question");
        let reply = archforge_project::NewReply {
            id: id_in("Before", 5),
            turn: id_in("Before", 1),
            body: "An answer".into(),
            complete: false,
            shortened: false,
            now: now(),
        };
        x.project.append_reply(&reply).unwrap();
        let error = archforge_project::TurnError::Network;
        let end = archforge_project::TurnEnd {
            turn: id_in("Before", 1),
            outcome: archforge_project::TurnOutcome::Failed,
            error: Some(error),
            now: now(),
            changes: None,
        };
        x.project.end_turn(&end).unwrap();
        refused(x.project.rerun_turn(&rerun(), &keys), "a repeated question");
        assert!(matches!(x.project.commit_chats(), Err(Error::MergeUnfinished { .. })));
        x.project.rename_chat(id_in("Before", 0), "Renamed", &now(), &keys).unwrap();
        assert!(x.project.delete_chat(id_in("Before", 0)).is_err());
        assert_eq!(stands(), before, "the merge is as it was");
        assert!(waits(), "and the conversation waits");
        let written = || (x.project.list_chats().unwrap().len(), x.project.load_chat(id_in("Before", 0)).unwrap().messages.len());
        assert_eq!(written(), (1, 2), "the question and its answer");

        x.other().run(if finished { "CALL DOLT_COMMIT('-m', 'Merged')" } else { "CALL DOLT_MERGE('--abort')" }).unwrap();
        if finished {
            refused(talked(&x.project, "Beside"), "a new conversation above the merge");
            assert!(x.project.commit_chats().unwrap() || !waits());
            x.project.prepare_model(&x.schema).unwrap();
            assert!(sorted(&x.holds()) == sorted(&x.side), "the person's merge has all of theirs");
            assert_eq!(written(), (1, 2), "nothing of it is lost");
            x.project.rerun_turn(&rerun(), &keys).unwrap();
        } else {
            assert_eq!(written(), (1, 1), "what came in after the merge began is gone with it");
        }
        assert!(!waits() || finished);
        talk_on(&x.project, "After");
        x.project.commit_chats().unwrap();
        assert!(!waits() && !x.noticed());
    }
}

/// What the person asks for in Chat is written in the transaction that looked. So a merge begun right after the look
/// does not take it along when it is given up: a new conversation, the first one too, a question and a question sent
/// again. One begun while the first conversation gets its tables refuses it, and one refused before that leaves none.
#[test]
fn what_is_asked_in_chat_stays_when_a_merge_begun_beside_it_is_given_up() {
    let x = Open::new("Asked beside");
    let (path, keys) = (x.project.path().to_path_buf(), archforge_secrets::MemoryStore::new());
    let begun = |moment: Moment| {
        let mut other = x.other();
        meanwhile(&path, moment, move || other.run(merge_begun()).unwrap());
    };
    // Whether there was one to give up.
    let given_up = || x.other().run("CALL DOLT_MERGE('--abort')").is_ok();

    x.other().run(BY_HAND).unwrap();
    let before = state_of(&x.project, "main");
    assert!(is_outside(talked(&x.project, "First")));
    assert_eq!(state_of(&x.project, "main"), before, "nothing is made for one that is refused");
    x.other().run(TAKEN_BACK).unwrap();
    begun(Moment::TablesMade);
    assert!(is_outside(talked(&x.project, "First")));
    assert!(given_up() && !x.noticed());
    assert_eq!(x.count("chat"), 0);

    let body = "Once more";
    let again = archforge_project::Rerun {
        turn: id_in("First", 1),
        model: "a model".into(),
        allow_changes: false,
        question: Some((body.into(), Vec::new())),
        now: timestamp(1_761_670_900),
    };
    let asks: [(&str, &dyn Fn() -> Result<(), Error>, &str); 3] = [
        ("a new conversation", &|| talked(&x.project, "First"), "chat WHERE title = 'First'"),
        ("a question", &|| asked(&x.project, "First", 1).map(|_| ()), "chat_message WHERE body = 'First'"),
        ("a question sent again", &|| x.project.rerun_turn(&again, &keys), "chat_message WHERE body = 'Once more'"),
    ];
    for (what, ask, there) in asks {
        begun(Moment::WriteLooked);
        ask().unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(x.count("uml_class WHERE name = 'Side'"), 1, "{what}: the merge came in meanwhile");
        assert!(!given_up(), "{what}: the write that was on its way has ended it for Dolt");
        assert_eq!(x.count(there), 1, "{what} is there");
        // As it was before the merge, with what was asked.
        x.project.commit_chats().unwrap();
        x.back_to(&head_of(&x.project));
        assert!(x.count(there) == 1 && sorted(&x.holds()) == sorted(&x.first), "{what}");
        if what == "a question" {
            let failed = archforge_project::TurnEnd {
                turn: again.turn,
                outcome: archforge_project::TurnOutcome::Failed,
                error: Some(archforge_project::TurnError::Network),
                now: timestamp(1_761_670_890),
                changes: None,
            };
            x.project.end_turn(&failed).unwrap();
            x.project.commit_chats().unwrap();
        }
    }
}

/// A merge somebody begins on the new branch while it is made refuses it. The refusal names that branch, not
/// the one the project is on, and the new one stays with the merge on it.
#[test]
fn a_merge_begun_on_a_branch_that_is_made_is_named_there() {
    let x = Open::new("Begun there");
    let named = |name: &str| format!("dolt_branches WHERE name = '{name}'");
    let mut there = x.other();
    meanwhile(x.project.path(), Moment::BranchFilled, move || {
        there.run("CALL DOLT_CHECKOUT('made')").unwrap();
        there.run(merge_begun()).unwrap();
    });
    let refused = x.made("made", None).unwrap_err().to_string();
    let said = Error::MergeUnfinished { branch: "made".into() }.to_string();
    assert!(refused.contains(&said) && refused.ends_with(STAYS) && !refused.contains("main"), "{refused}");
    assert_eq!((x.count(&named("made")), x.count(&named("main"))), (1, 1));
    let merging = |branch: &str| x.project.first_on_branch(branch, "SELECT CAST(is_merging AS CHAR) FROM dolt_merge_status").unwrap();
    assert_eq!((merging("made"), merging("main")), ("1".into(), "0".into()));
}

/// No work goes in beside a row that somebody puts into a table Archforge has just made in a new branch, as it goes
/// in nowhere beside one. The branch stays with that row, the one it was made from stays as it is, and the next try
/// under another name has the work.
#[test]
fn a_row_by_hand_in_a_branch_that_is_made_refuses_the_work_there() {
    let x = Open::new("Copied beside");
    let newer = x.with_new_kinds();
    let before = state_of(&x.project, "main");
    let mut there = working(&x.project);
    meanwhile(x.project.path(), Moment::TablesMade, move || {
        there.query_drop("CALL DOLT_CHECKOUT('made')").unwrap();
        row_by_hand(&mut there, NEW_TABLES[0]);
    });
    let refused = BranchCreationError::Failed { step: CreationStep::CopyWork, why: format!("{}{STAYS}", Error::ChangedOutside) };
    assert_eq!(x.made("made", Some(&newer)), Err(refused));
    assert_eq!(x.count_on("made", NEW_TABLES[0]), 1, "the row is there");
    assert_eq!(state_of(&x.project, "main"), before);
    assert_eq!(x.made("made", Some(&newer)), Err(BranchCreationError::NameTaken));
    assert_eq!(x.made("next", Some(&newer)), Ok(BranchCreated::Listed));
}

/// A version can lack foreign keys: somebody drops them, or commits what a merge beside unsaved work has left. They
/// are put back on a new branch before the work goes there. That is no change from outside, and hides none: a row
/// changed by hand there meanwhile refuses the work, as on any other new branch.
#[test]
fn a_row_by_hand_in_a_new_branch_whose_keys_are_put_back_refuses_the_work_there() {
    for by_a_merge in [false, true] {
        let x = Open::new("Keys put back");
        x.with_only_a_conversation();
        let had = if by_a_merge { x.with_new_kinds() } else { x.first.clone() };
        assert!(!x.refuses(&had));
        let whole = keys(&x.project, "main");
        if by_a_merge {
            x.other().run("CALL DOLT_MERGE('--no-ff', '-m', 'Merged', 'asked')").unwrap();
        } else {
            whole.iter().for_each(|(table, key)| x.other().run(&format!("ALTER TABLE `{table}` DROP FOREIGN KEY `{key}`")).unwrap());
        }
        x.other().run("CALL DOLT_COMMIT('-A', '-m', 'By hand')").unwrap();
        assert!(keys(&x.project, "main").len() < whole.len(), "the version lacks some");
        x.project.open_model(&x.schema).unwrap();
        assert_eq!(keys(&x.project, "main"), whole);
        let work = x.with(&had, "Mine", 1 << 30);
        assert!(!x.refuses(&work));
        let made = |name: &str, changes: &[&str]| {
            x.project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &x.schema, |step| {
                if step == CreationStep::CopyWork {
                    let mut other = x.project.outside_session_on(name).unwrap();
                    changes.iter().for_each(|one| other.run(one).unwrap());
                }
                Ok(())
            })
        };
        let refused = BranchCreationError::Failed { step: CreationStep::CopyWork, why: format!("{}{STAYS}", Error::ChangedOutside) };
        assert_eq!(made("a-row", &[BY_HAND]), Err(refused));
        assert_eq!((x.count_on("a-row", THERE), x.count_on("a-row", "uml_class WHERE name = 'Mine'")), (1, 0));
        assert_eq!(made("alone", &[]), Ok(BranchCreated::Listed));
        opens(&x.project, &x.schema, "alone", Some(&work), "alone");
    }
}

/// Whatever somebody changes on a new branch while it is made stays there: before the work is copied, which is then
/// not written over it, before the conversations are taken out of it, and once it is filled. The branch is listed, and
/// the refusal says why it stays.
#[test]
fn what_comes_in_on_a_branch_that_is_made_stays_there() {
    let x = Open::new("Made beside");
    talk_on(&x.project, "Before");
    x.project.commit_chats().unwrap();
    let work = x.with(&x.first, "Mine", 1 << 30);
    assert!(!x.refuses(&work));
    let listed = |name: &str| x.project.branches(50).unwrap().listed.iter().any(|b| b.name == name);
    let titled = "UPDATE chat SET title = 'Theirs'";
    let steps: [(&str, CreationStep, &[&str], &str, bool); 6] = [
        ("a-row", CreationStep::CopyWork, &[BY_HAND], THERE, true),
        ("a-version", CreationStep::CopyWork, &[BY_HAND, VERSION], THERE, true),
        ("a-commit", CreationStep::CopyWork, &[EMPTY], "dolt_log WHERE message = 'By hand'", true),
        ("a-merge", CreationStep::CopyWork, &[merge_begun()], "uml_class WHERE name = 'Side'", true),
        ("a-title", CreationStep::RemoveConversations, &[titled], "chat WHERE title = 'Theirs'", true),
        ("too-late", CreationStep::ChatCommit, &[BY_HAND], THERE, false),
    ];
    for (name, at, changes, there, refused) in steps {
        let made = x.project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &x.schema, |step| {
            if step == at {
                let mut other = x.project.outside_session_on(name).unwrap();
                changes.iter().for_each(|one| other.run(one).unwrap());
            }
            Ok(())
        });
        let why = format!("{}{STAYS}", Error::ChangedOutside);
        assert_eq!(made, if refused { Err(BranchCreationError::Failed { step: at, why }) } else { Ok(BranchCreated::Listed) }, "{name}");
        assert!(listed(name) && x.count_on(name, there) == 1, "{name}: the branch and the change are there");
        let copied = at != CreationStep::CopyWork;
        assert_eq!(x.count_on(name, "uml_class WHERE name = 'Mine'"), u32::from(copied), "{name}: the work is beside nothing");
    }
}

/// A new branch that is made of nothing but its start goes when making it fails, unless somebody changed something
/// there or is on it: then it stays, and the answer says why. A session of the project's own does not count.
#[test]
fn a_new_branch_that_fails_goes_only_with_nothing_in_it_and_nobody_on_it() {
    let x = Open::new("Fails");
    let there = |name: &str| x.count(&format!("dolt_branches WHERE name = '{name}'")) == 1;
    let on = |name: &str| x.project.outside_session_on(name).unwrap();
    for (name, stays) in [("nothing", ""), ("a-row", STAYS), ("a-table", STAYS), ("a-commit", STAYS), ("ourselves", ""), ("somebody", "somebody")] {
        let (mut others, mut own) = (Vec::new(), Vec::new());
        let made = x.project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &x.schema, |step| {
            if step != CreationStep::ChatCommit {
                return Ok(());
            }
            match name {
                "a-row" => on(name).run(BY_HAND).unwrap(),
                "a-table" => on(name).run("CREATE TABLE theirs (id INT PRIMARY KEY)").unwrap(),
                "a-commit" => on(name).run(EMPTY).unwrap(),
                "ourselves" => own.push(x.project.own_session_on(name).unwrap()),
                "somebody" => others.push(on(name)),
                _ => {}
            }
            Err("it fails".into())
        });
        let Err(BranchCreationError::Failed { why, .. }) = made else { panic!("{name}: {made:?}") };
        if stays == "somebody" {
            assert!(why.starts_with("it fails\nThe new branch stays in the list, because it could not be deleted (") && there(name), "{why}");
        } else {
            assert_eq!((why, there(name)), (format!("it fails{stays}"), !stays.is_empty()), "{name}");
        }
        assert!(!x.project.path().join(".creating-branch").exists(), "{name}: the record is gone in any case");
    }
}

/// When a branch of the name comes in just before the new one is made, it is somebody else's: nothing of it is
/// deleted, whether something was changed there or not, and nothing is said of one that stays.
#[test]
fn a_branch_somebody_else_made_first_is_left_alone() {
    let x = Open::new("Theirs");
    for (name, change) in [("untouched", None), ("changed", Some(BY_HAND))] {
        let made = x.project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &x.schema, |step| {
            if step == CreationStep::MakeBranch {
                x.other().run(&format!("CALL DOLT_BRANCH('{name}')")).unwrap();
                change.iter().for_each(|one| x.project.outside_session_on(name).unwrap().run(one).unwrap());
            }
            Ok(())
        });
        let Err(BranchCreationError::Failed { step: CreationStep::MakeBranch, why }) = made else { panic!("{name}: {made:?}") };
        assert!(why.contains("already exists") && !why.contains("stays"), "{why}");
        assert_eq!(x.count_on(name, THERE), u32::from(change.is_some()), "{name}: it is there as it was");
        assert!(!x.project.path().join(".creating-branch").exists(), "{name}: and listed");
    }
}

/// In a project never saved the new branch starts with no table of the model. Those just made for the work have to
/// be empty then, or the work is not written.
#[test]
fn a_row_by_hand_in_the_first_tables_of_a_new_branch_refuses_the_work_there() {
    let (env, schema) = (Env::new("outside-first"), schema());
    let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "First", "test", &timestamp(1_761_670_800)).unwrap();
    project.prepare_model(&schema).unwrap();
    let work = rows_of(crowd().0.doc(), &schema);
    project.write_model(&schema, &work).unwrap();
    let made = |name: &str, change: Option<&str>| {
        project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &schema, |step| {
            if step == CreationStep::CopyWork {
                change.iter().for_each(|one| project.outside_session_on(name).unwrap().run(one).unwrap());
            }
            Ok(())
        })
    };
    let refused = BranchCreationError::Failed { step: CreationStep::CopyWork, why: format!("{}{STAYS}", Error::ChangedOutside) };
    assert_eq!(made("beside", Some("INSERT INTO model_work VALUES (UNHEX(REPEAT('1', 32)))")), Err(refused));
    assert_eq!(made("alone", None), Ok(BranchCreated::Listed));
    assert!(sorted(&project.check_branch(&SafeBranch::typed("alone").unwrap(), &schema).unwrap()) == sorted(&work));
    project.close().unwrap();
}

/// Don't save throws nothing away beside a change from outside, whenever it came in before the project goes
/// back: neither what came in nor the work, and the tables made since the last save stay too. Without one it
/// goes back to that save, and that is no change from outside, also when its answer is lost.
#[test]
fn dont_save_throws_nothing_away_beside_a_change_from_outside() {
    let x = Open::new("Not saved");
    let path = x.project.path().to_path_buf();
    let work = x.with_new_kinds();
    let discard = || x.project.discard(&timestamp(1_761_670_900));
    for moment in [None, Some(Moment::ChatsKept)] {
        assert!(!x.refuses(&work));
        talk_on(&x.project, &format!("{moment:?}"));
        let mut other = x.other();
        let changed = state_of(&x.project, "main");
        match moment {
            None => other.run(BY_HAND).unwrap(),
            Some(moment) => meanwhile(&path, moment, move || other.run(BY_HAND).unwrap()),
        }
        assert!(is_outside(discard()), "{moment:?}");
        assert_eq!(x.has_new_tables(), [true; 2], "{moment:?}: the work is there");
        assert_eq!(x.count("uml_class WHERE name = 'List' AND is_abstract = 1"), 1, "{moment:?}: and what came in");
        x.other().run(TAKEN_BACK).unwrap();
        if moment.is_none() {
            assert_eq!(state_of(&x.project, "main"), changed, "nothing else had changed, not even the conversations");
        }
        assert!(sorted(&x.holds()) == sorted(&work));
        discard().unwrap();
        assert_eq!(x.has_new_tables(), [false; 2], "{moment:?}: taken back, it goes through");
        assert!(!x.noticed() && !x.project.has_unsaved().unwrap() && sorted(&x.holds()) == sorted(&x.first));
    }
    // A table that comes in once it looked is somebody else's.
    assert!(!x.refuses(&work));
    let mut other = x.other();
    meanwhile(&path, Moment::WentBack, move || other.run("CREATE TABLE theirs (id INT PRIMARY KEY)").unwrap());
    discard().unwrap();
    assert_eq!((x.has_new_tables(), x.count("theirs")), ([false; 2], 0));
    x.other().run("DROP TABLE theirs").unwrap();
    for (arrives, how) in [(true, Unheard::Arrives), (false, Unheard::Goes)] {
        assert!(!x.refuses(&work));
        lose_the_answer(&path, how);
        assert!(matches!(discard(), Err(Error::Sql { .. })));
        assert!(!x.noticed(), "arrived: {arrives}");
        discard().unwrap();
        assert!(!x.noticed() && !x.project.has_unsaved().unwrap() && sorted(&x.holds()) == sorted(&x.first), "arrived: {arrives}");
        assert_eq!(x.has_new_tables(), [false; 2], "arrived: {arrives}");
    }
}

/// Whatever becomes of the answer to one of its two steps, Don't save leaves nothing that the next step takes for
/// a change from outside: the work goes in again, with the tables made for it, and so does a save of it. Once it
/// has gone back it has worked, and what it could not take away goes later. So it is also in a project that was
/// never saved, whose newest version has no table of the model.
#[test]
fn whatever_dont_save_leaves_is_no_change_from_outside() {
    let now = timestamp(1_761_670_900);
    let left = |project: &Project| -> Vec<String> {
        let there: Vec<String> = working(project).query("SHOW TABLES").unwrap();
        there.into_iter().filter(|table| table != "settings").collect()
    };
    for saved in [true, false] {
        let env = Env::new("left");
        let (schema, (s, o)) = (schema(), crowd());
        let first = rows_of(s.doc(), &schema);
        let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), "Left", "test", &timestamp(1_761_670_800)).unwrap();
        project.prepare_model(&schema).unwrap();
        if saved {
            project.write_model(&schema, &first).unwrap();
            project.commit("First").unwrap();
        }
        let before = if saved { left(&project) } else { Vec::new() };
        let sequence = ("er.sequence.add", json!({ "schema": o["shop"], "name": "seq" }));
        let work = edited(&schema, &first, &[sequence], 1 << 22);
        for (step, how, arrives) in
            [(None, Unheard::Goes, false), (None, Unheard::Arrives, true), (Some(()), Unheard::Goes, false), (Some(()), Unheard::Arrives, true)]
        {
            let what = format!("saved {saved}, second step {}, arrives {arrives}", step.is_some());
            project.write_model(&schema, &work).unwrap_or_else(|e| panic!("{what}: {e}"));
            let path = project.path().to_path_buf();
            match step {
                None => lose_the_answer(&path, how),
                Some(()) => meanwhile(&path.clone(), Moment::WentBack, move || lose_the_answer(&path, how)),
            }
            assert_eq!(project.discard(&now).is_ok(), step.is_some(), "{what}");
            project.check_outside().unwrap_or_else(|e| panic!("{what}: {e}"));
            if step.is_some() && arrives {
                // All of it went through, and the project closes after that.
                assert_eq!(left(&project), before, "{what}");
                project.prepare_model(&schema).unwrap();
            }
            project.write_model(&schema, &work).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(sorted(&project.read_model(&schema).unwrap()) == sorted(&work), "{what}");
            project.discard(&now).unwrap();
            assert_eq!(left(&project), before, "{what}: and without a fault nothing is left");
            project.prepare_model(&schema).unwrap();
            let back = project.read_model(&schema).unwrap();
            assert!(if saved { sorted(&back) == sorted(&first) } else { back.is_empty() }, "{what}");
        }
        // What the second step could not take away is empty. The next opening takes it away, and in a project
        // never saved the first write after that.
        project.write_model(&schema, &work).unwrap();
        let path = project.path().to_path_buf();
        meanwhile(&path.clone(), Moment::WentBack, move || lose_the_answer(&path, Unheard::Goes));
        project.discard(&now).unwrap();
        assert!(left(&project).iter().any(|table| table == NEW_TABLES[0]));
        project.prepare_model(&schema).unwrap();
        if !saved {
            project.write_model(&schema, &first).unwrap();
        }
        assert!(!left(&project).iter().any(|table| table == NEW_TABLES[0]), "saved {saved}");
        // After one that did not go through, the work handed over again is what the next save has.
        project.write_model(&schema, &work).unwrap();
        lose_the_answer(project.path(), Unheard::Arrives);
        project.discard(&now).unwrap_err();
        project.write_model(&schema, &work).unwrap();
        assert!(matches!(project.save_version("Saved", &Author::person("")), Ok(Saved::Version { .. })), "saved {saved}");
        let hash = head_of(&project);
        assert!(sorted(&project.read_model_at(&schema, &hash).unwrap()) == sorted(&work), "saved {saved}");
        project.close().unwrap();
    }
}

/// A row somebody put into a table made since the last save stays, and its table with it, whenever it came in:
/// before Don't save looked, before it went back, and before the tables go. The other tables go.
#[test]
fn dont_save_takes_no_row_away_that_somebody_put_into_a_new_table() {
    let x = Open::new("Rows stay");
    let (path, first) = (x.project.path().to_path_buf(), head_of(&x.project));
    let table = NEW_TABLES[0];
    for moment in [None, Some(Moment::BackLooked), Some(Moment::WentBack)] {
        let mut other = working(&x.project);
        match moment {
            None => {
                // Named by nothing: what a write that made the table and failed has left.
                meanwhile(&path, Moment::TablesMade, move || row_by_hand(&mut other, table));
                assert!(x.refuses(&x.with_new_kinds()));
            }
            Some(moment) => {
                assert!(!x.refuses(&x.with_new_kinds()));
                meanwhile(&path, moment, move || row_by_hand(&mut other, table));
            }
        }
        x.project.discard(&timestamp(1_761_670_900)).unwrap();
        assert_eq!((x.count(table), x.has_new_tables()), (1, [true, false]), "{moment:?}");
        assert!(x.refuses(&x.with(&x.first, "Mine", 1 << 30)), "{moment:?}: and nothing is written beside it");
        x.other().run(&format!("DROP TABLE {table}")).unwrap();
        x.back_to(&first);
    }
}

/// New branch… keeps work that is refused beside what came in: it starts at the last version before that, so a
/// merge of the two has both, whichever came first and however it came. The branch it leaves stays as it is, also
/// with a merge on it that is not finished, and work that is not handed over is not read from it.
#[test]
fn a_new_branch_keeps_the_work_and_a_merge_of_the_two_has_both() {
    let x = Open::new("Both");
    let path = x.project.path().to_path_buf();
    let first = head_of(&x.project);
    let mine = x.with(&x.first, "Mine", 1 << 30);
    let more = x.with(&mine, "More", 1 << 31);
    let theirs = || vec![BY_HAND.to_string(), VERSION.to_string()];
    let (list, side) = ("uml_class WHERE name = 'List' AND is_abstract = 1", "uml_class WHERE name = 'Side'");
    let taken_back = "UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'".to_string();
    let and_back = [theirs(), vec![taken_back, VERSION.to_string(), merge()]].concat();
    let taken_away = [vec![format!("CALL DOLT_RESET('--hard', '{first}')")], theirs()].concat();
    // What comes in, in which moment of a save when it is one, the work, and what the merge then has of theirs.
    let cases = [
        ("a merge", vec![merge()], None, &mine, side),
        ("a merge not finished", vec![merge_begun().to_string()], None, &mine, side),
        ("a merge after a save", vec![merge()], None, &more, side),
        ("a merge after a write without an answer", vec![merge()], None, &more, side),
        ("a merge after a change that was taken back", and_back, None, &mine, side),
        ("a version in a save", theirs(), Some(Moment::SaveLooked), &mine, list),
        ("a version in the middle of a save", theirs(), Some(Moment::SaveStaged), &mine, list),
        ("the version taken away", taken_away, None, &more, list),
        ("a row by hand", vec![BY_HAND.to_string()], None, &more, list),
    ];
    for (n, (what, statements, during, work, there)) in cases.into_iter().enumerate() {
        x.back_to(&first);
        if ["the version taken away", "a row by hand", "a merge after a save"].contains(&what) {
            assert!(!x.refuses(&mine));
        }
        if ["the version taken away", "a merge after a save"].contains(&what) {
            assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
        }
        if what == "the version taken away" {
            assert!(!x.noticed());
        }
        if what == "a merge after a write without an answer" {
            lose_the_answer(&path, Unheard::Arrives);
            assert!(matches!(x.project.write_model(&x.schema, &mine), Err(Error::Sql { .. })));
            x.other().run(VERSION).unwrap();
        }
        let start = head_of(&x.project);
        let mut other = x.other();
        let mut come = move || statements.iter().for_each(|one| other.run(one).unwrap());
        match during {
            None => come(),
            Some(moment) => {
                assert!(!x.refuses(work));
                meanwhile(&path, moment, come);
                x.is_saved(x.saves()).unwrap_err();
            }
        }
        let name = format!("kept-{n}");
        assert!(x.noticed(), "{what}");
        assert_eq!(x.made(&name, None), Err(BranchCreationError::ChangedOutside), "{what}");
        assert_eq!(x.count(&format!("dolt_branches WHERE name = '{name}'")), 0, "{what}");
        assert_eq!(x.kept_on(&name, work), start, "{what}");
        if what == "a row by hand" {
            x.project.move_to_branch(SafeBranch::default(), x.project.take_branch(&SafeBranch::default(), &x.schema).unwrap().1);
            assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })), "{what}: what is there now is saved");
        }
        if what == "a merge not finished" {
            x.other().run("CALL DOLT_COMMIT('-m', 'Merged')").unwrap();
        }
        let newest = "uml_class WHERE name = 'More'";
        assert_eq!(x.count(newest), 0, "{what}: the branch left has not got what was refused");
        x.brought_back(&name);
        assert_eq!((x.count(there), x.count("uml_class WHERE name = 'Mine'")), (1, 1), "{what}: both are there");
        assert_eq!(x.count(newest), u32::from(*work == more), "{what}: so is the edit that was refused");
    }
}

/// The conversations take part in where it starts: one that goes on after a save, or after somebody changed a
/// row, is on both sides then, so the merge back has no conflict over it. In normal use the start is the newest
/// version. One that goes on above what came in is not on the new branch.
#[test]
fn a_new_branch_starts_with_the_conversations_kept_before_the_change() {
    for (n, what) in ["normal use", "a merge after it", "a row before it", "a merge before it"].into_iter().enumerate() {
        let x = Open::new(&format!("Conversations {n}"));
        let mine = x.with(&x.first, "Mine", 1 << 30);
        talk_on(&x.project, "Goes on");
        x.project.commit_chats().unwrap();
        assert!(!x.refuses(&mine));
        assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
        let goes_on = || {
            let before = head_of(&x.project);
            let secrets = archforge_secrets::MemoryStore::new();
            x.project.rename_chat(id_in("Goes on", 0), &format!("Later {n}"), &timestamp(1_761_670_900), &secrets).unwrap();
            assert_ne!(head_of(&x.project), before, "{what}: it is kept as a version");
        };
        let mut work = x.with(&mine, "More", 1 << 31);
        let mut start = None;
        match what {
            "normal use" => goes_on(),
            "a merge after it" => {
                goes_on();
                start = Some(head_of(&x.project));
                x.other().run(&merge()).unwrap();
            }
            "a row before it" => {
                // With an edit stored and not saved, which no version has.
                assert!(!x.refuses(&work));
                work = x.with(&work, "Most", 1 << 32);
                x.other().run(BY_HAND).unwrap();
                goes_on();
            }
            _ => {
                start = Some(head_of(&x.project));
                x.other().run(&merge()).unwrap();
                goes_on();
            }
        }
        let start = start.unwrap_or_else(|| head_of(&x.project));
        if what == "normal use" {
            assert!(!x.refuses(&work));
            let name = SafeBranch::typed("kept").unwrap();
            assert_eq!(x.made("kept", None), Ok(BranchCreated::Listed));
            assert_eq!(x.started_at("kept"), start, "{what}");
            x.project.move_to_branch(name.clone(), x.project.take_branch(&name, &x.schema).unwrap().1);
            assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
            x.other().run("CALL DOLT_RESET('--hard')").unwrap();
        } else {
            assert_eq!(x.kept_on("kept", &work), start, "{what}");
        }
        if what == "a row before it" {
            x.other().run(VERSION).unwrap();
        }
        if what == "a merge before it" {
            // Left open (AR-1030): what went on above the merge is not on the new branch, which has no conversations.
            continue;
        }
        x.brought_back("kept");
        assert_eq!(x.count("uml_class WHERE name IN ('Mine', 'More')"), 2, "{what}");
    }
}

/// It is looked for in the newest 200 versions. With more by hand since then it starts at the last one that a save
/// made or a look found the work in, so merging back does not bring back an edit undone since.
#[test]
fn a_new_branch_starts_at_the_last_version_proven_when_that_is_long_ago() {
    for (saved, more) in [(true, 200), (true, 201), (false, 201)] {
        let what = format!("saved {saved}, {more} by hand");
        let (x, edit, undone) = renamed_and_back(&format!("Long ago {saved} {more}"));
        assert!(!x.refuses(&edit));
        if saved {
            assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
        } else {
            x.other().run(VERSION).unwrap();
            assert!(!x.noticed());
        }
        let proven = head_of(&x.project);
        let mut other = x.other();
        (0..more).for_each(|_| other.run("CALL DOLT_COMMIT('--allow-empty', '-m', 'Again')").unwrap());
        let newest = head_of(&x.project);
        x.other().run(ABSTRACT).unwrap();
        assert_eq!(x.kept_on("kept", &undone), if more == 200 { newest } else { proven }, "{what}");
        x.other().run(VERSION).unwrap();
        x.brought_back("kept");
        assert_eq!(x.names_there(), [0, 1, 1], "{what}");
    }
}

/// A save proves the version it made, also when its answer was lost: a branch that goes on from the side of
/// another one, which had taken that version in, is not followed back to it. The new branch starts at the save, so
/// merging back does not bring back an edit undone since.
#[test]
fn a_new_branch_starts_at_the_save_when_the_branch_goes_on_from_another() {
    for lost in [false, true] {
        let (x, edit, undone) = renamed_and_back(&format!("Side line {lost}"));
        assert!(!x.refuses(&edit));
        if lost {
            let answer = |c: &mut mysql::Conn| {
                c.query_drop("CALL DOLT_COMMIT('-m', 'Saved')")?;
                Err(mysql::Error::IoError(std::io::ErrorKind::UnexpectedEof.into()))
            };
            let failure = x.project.save_with(answer).unwrap_err();
            assert_eq!(failure.version, AfterFailure::Version(head_of(&x.project)));
        } else {
            assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
        }
        let saved = head_of(&x.project);
        let mut side = x.project.outside_session_on("side").unwrap();
        side.run(&format!("CALL DOLT_MERGE({BY}, '-m', 'Up to date', 'main')")).unwrap();
        x.other().run("CALL DOLT_MERGE('side')").unwrap();
        assert_eq!(x.kept_on("kept", &undone), saved, "lost {lost}");
        x.brought_back("kept");
        assert_eq!((x.names_there(), x.count("uml_class WHERE name = 'Side'")), ([0, 1, 1], 1), "lost {lost}");
    }
}

/// A save that ends after the project moved to another branch proves nothing there: a new branch for the work starts
/// at a version of the branch the project is on.
#[test]
fn a_save_on_the_branch_left_does_not_say_where_a_new_one_starts() {
    let x = Open::new("Left");
    assert!(!x.refuses(&x.with(&x.first, "Mine", 1 << 30)));
    let side = SafeBranch::typed("side").unwrap();
    let (read, taken) = x.project.take_branch(&side, &x.schema).unwrap();
    let start = x.project.first_on_branch("side", "SELECT HASHOF('HEAD')").unwrap();
    let saved = x.project.save_with(|c| {
        x.project.move_to_branch(side, taken);
        version(c, "CALL DOLT_COMMIT('-m', 'Saved')")
    });
    assert_eq!(saved.unwrap(), Saved::Version { hash: head_of(&x.project) });
    x.project.outside_session_on("side").unwrap().run(BY_HAND).unwrap();
    let more = x.with(&read.rows, "More", 1 << 31);
    assert!(x.refuses(&more));
    assert_eq!(x.made("kept", Some(&more)), Ok(BranchCreated::Listed));
    assert_eq!(x.started_at("kept"), start);
}

/// A look does not remember a version from outside when only the stored rows were taken back from it, not the
/// version. The new branch starts before it, so its change is there after merging back.
#[test]
fn a_new_branch_starts_before_a_version_taken_back_in_the_work_only() {
    let x = Open::new("Taken back");
    let start = head_of(&x.project);
    x.other().run(BY_HAND).unwrap();
    x.other().run(VERSION).unwrap();
    x.other().run("UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'").unwrap();
    assert!(!x.noticed(), "what is stored is the work again");
    x.other().run("CALL DOLT_RESET('--hard')").unwrap();
    assert_eq!(x.kept_on("kept", &x.with(&x.first, "Mine", 1 << 30)), start);
    x.brought_back("kept");
    assert_eq!((x.count("uml_class WHERE name = 'List' AND is_abstract = 1"), x.count("uml_class WHERE name = 'Mine'")), (1, 1));
}

/// Merging back brings nothing back that was undone, when the stored work was made a version of its own by hand
/// before something else came in. When it was committed together with that, no version holds the one without the
/// other, and the undone edit is there again, without a conflict, as the manual says.
#[test]
fn merging_back_brings_an_undone_edit_back_only_when_it_was_committed_with_the_change() {
    for alone in [true, false] {
        let (x, edit, undone) = renamed_and_back(if alone { "Alone" } else { "Together" });
        let first = head_of(&x.project);
        assert!(!x.refuses(&edit));
        let start = if alone {
            x.other().run(VERSION).unwrap();
            let start = head_of(&x.project);
            x.other().run(&merge()).unwrap();
            start
        } else {
            x.other().run(ABSTRACT).unwrap();
            first
        };
        assert_eq!(x.kept_on("kept", &undone), start, "alone {alone}");
        if !alone {
            x.other().run(VERSION).unwrap();
        }
        x.brought_back("kept");
        assert_eq!(x.names_there(), if alone { [0, 1, 1] } else { [1, 0, 1] }, "alone {alone}");
    }
}

/// A row somebody put into an empty table that Don't save has left, and committed, does not show in what is
/// compared. No write goes in beside it, so New branch… starts before that version, also when a look has passed
/// over it, and the row is there after merging back.
#[test]
fn a_new_branch_starts_before_a_row_in_a_table_nobody_named() {
    for looked in [false, true] {
        let x = Open::new(if looked { "Looked" } else { "Not looked" });
        let start = head_of(&x.project);
        assert!(!x.refuses(&x.with_new_kinds()));
        lose_the_answer(x.project.path(), Unheard::Arrives);
        x.project.discard(&timestamp(1_761_670_900)).unwrap_err();
        assert!(!x.noticed());
        assert_eq!(x.has_new_tables(), [true; 2], "they are empty");
        row_by_hand(&mut working(&x.project), NEW_TABLES[0]);
        x.other().run("CALL DOLT_COMMIT('-Am', 'By hand')").unwrap();
        assert!(!looked || !x.noticed(), "it does not show in what is compared");
        assert_eq!(x.kept_on("kept", &x.with(&x.first, "Mine", 1 << 30)), start, "looked {looked}");
        x.other().run(&format!("CALL DOLT_MERGE({BY}, '-m', 'Both', 'kept')")).unwrap();
        assert_eq!((x.count(NEW_TABLES[0]), x.count("uml_class WHERE name = 'Mine'")), (1, 1), "looked {looked}");
    }
}

/// The manual's way to have both, with its command as it stands: the work goes to a new branch `my-work`
/// and is saved there, the project is closed, and `dolt merge` brings the two together. While the project
/// is open Dolt refuses that command, as the manual says, and nothing has changed then.
#[test]
fn the_manuals_way_has_both() {
    let (x, both) = (Open::new("By the manual"), of_the_manual().both);
    let command: Vec<&str> = both.iter().map(String::as_str).collect();
    let (path, folder) = (x.project.path().to_path_buf(), x.project.path().join("project"));
    let mine = x.with(&x.first, "Mine", 1 << 30);
    x.other().run(&merge()).unwrap();
    assert!(x.refuses(&mine));

    let work = SafeBranch::typed("my-work").unwrap();
    assert_eq!(x.made(work.stored(), Some(&mine)), Ok(BranchCreated::Listed));
    let taken = x.project.take_branch(&work, &x.schema).unwrap().1;
    x.project.move_to_branch(work, taken);
    assert!(matches!(x.is_saved(x.saves()), Ok(Saved::Version { .. })));
    let (well, said) = typed(&x.env, &folder, &command);
    assert!(!well && said.contains("can not currently be used when there is a local server running"), "{said}");
    assert!(!x.noticed(), "nothing is merged while the project is open");

    let Open { project, schema, env, .. } = x;
    project.close().unwrap();
    known(&env, &folder);
    dolt(&env, &folder, &command);
    let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
    project.set_current_branch(SafeBranch::default());
    project.prepare_model(&schema).unwrap();
    let count = "SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name IN ('Mine', 'Side')";
    assert_eq!(project.first_on_branch("main", count).unwrap(), "2", "both are there");
    project.read_model(&schema).unwrap();
}

/// What comes in once Don't save has looked stays: a row by hand, a version by hand, and a change of the very
/// place the work changed, beside which Dolt refuses to go back.
#[test]
fn what_comes_in_while_dont_save_goes_back_stays() {
    let x = Open::new("Going back");
    let (path, first) = (x.project.path().to_path_buf(), head_of(&x.project));
    let work = x.with(&x.first, "Mine", 1 << 30);
    let same = "UPDATE uml_class SET name = 'Theirs' WHERE name = 'Mine'";
    let by_hand = "uml_class WHERE name = 'List' AND is_abstract = 1";
    for (what, change, there, goes) in [
        ("a row", vec![BY_HAND], by_hand, true),
        ("a version", vec![BY_HAND, VERSION], by_hand, true),
        ("the same place", vec![same], "uml_class WHERE name = 'Theirs'", false),
    ] {
        assert!(!x.refuses(&work));
        let mut other = x.other();
        meanwhile(&path, Moment::BackLooked, move || change.iter().for_each(|one| other.run(one).unwrap()));
        assert_eq!(x.project.discard(&timestamp(1_761_670_900)).is_ok(), goes, "{what}");
        assert_eq!(x.count(there), 1, "{what} is there");
        assert!(x.noticed() && x.refuses(&work), "{what}: and nothing is written over it");
        x.back_to(&first);
    }
}
