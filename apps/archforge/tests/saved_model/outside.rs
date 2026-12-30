use archforge_project::{
    AfterFailure, Author, BranchCreated, BranchCreationError, CreationStep, Error, JudgingFault, Moment, OutsideSession, SaveFailure, Saved, Unheard,
    Work, fail_judging, lose_the_answer, meanwhile, on_its_way,
};

use super::beside::{asked, id_in, known, opens, talk_on, talked};
use super::crossed::{BY, branch, edited, save};
use super::judging::{dolt, typed};
use super::merging::{crowd, sorted};
use super::way_back::of_the_manual;
use super::*;

struct Open {
    project: Project,
    schema: ModelSchema,
    o: Named,
    first: rows::Rows,
    side: rows::Rows,
    env: Env,
}

fn merge() -> String {
    format!("CALL DOLT_MERGE({BY}, '-m', 'Merged', 'side')")
}

fn merge_begun() -> &'static str {
    "CALL DOLT_MERGE('--no-ff', '--no-commit', 'side')"
}

const ASKED_BEGUN: &str = "CALL DOLT_MERGE('--no-ff', '--no-commit', 'asked')";

const VERSION: &str = "CALL DOLT_COMMIT('-am', 'By hand')";

const ABSTRACT: &str = "UPDATE uml_class SET is_abstract = 1 WHERE name = 'Renamed'";

fn renamed_and_back(name: &str) -> (Open, rows::Rows, rows::Rows) {
    let x = Open::new(name);
    let renamed = |name: &str| ("uml.class.rename", json!({ "class": x.o["List"], "name": name }));
    let edit = edited(&x.schema, &x.first, &[renamed("Renamed")], 1 << 33);
    let undone = x.with(&edited(&x.schema, &edit, &[renamed("List")], 1 << 33), "Mine", 1 << 30);
    (x, edit, undone)
}

const BY_HAND: &str = "UPDATE uml_class SET is_abstract = 1 WHERE name = 'List'";
const EMPTY: &str = "CALL DOLT_COMMIT('--allow-empty', '-m', 'By hand')";
const TAKEN_BACK: &str = "UPDATE uml_class SET is_abstract = 0 WHERE name = 'List'";
const THERE: &str = "uml_class WHERE name = 'List' AND is_abstract = 1";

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

    fn with_only_a_conversation(&self) {
        branch(&self.project, "asked", "main");
        self.project.set_current_branch(SafeBranch::typed("asked").unwrap());
        self.project.prepare_model(&self.schema).unwrap();
        talk_on(&self.project, "Asked there");
        self.project.commit_chats().unwrap();
        self.project.set_current_branch(SafeBranch::default());
        self.project.prepare_model(&self.schema).unwrap();
    }

    fn with(&self, rows: &rows::Rows, name: &str, from: u64) -> rows::Rows {
        edited(&self.schema, rows, &[("uml.class.add", json!({ "package": self.o["P"], "name": name }))], from)
    }

    fn other(&self) -> OutsideSession {
        self.project.outside_session_on("main").unwrap()
    }

    fn holds(&self) -> rows::Rows {
        self.project.read_model(&self.schema).unwrap()
    }

    fn refuses(&self, rows: &rows::Rows) -> bool {
        is_outside(self.project.write_model(&self.schema, rows))
    }

    fn saves(&self) -> Result<Saved, SaveFailure> {
        self.project.save_version("Saved", &Author::person(""))
    }

    fn is_saved(&self, said: Result<Saved, SaveFailure>) -> Result<Saved, AfterFailure> {
        said.map_err(|failure| {
            assert!(is_outside(Err::<(), _>(failure.error)));
            failure.version
        })
    }

    fn back_to(&self, version: &str) {
        self.other().run(&format!("CALL DOLT_RESET('--hard', '{version}')")).unwrap();
        self.project.prepare_model(&self.schema).unwrap();
    }

    fn names_there(&self) -> [u32; 3] {
        ["Renamed", "List", "Mine"].map(|name| self.count(&format!("uml_class WHERE name = '{name}'")))
    }

    fn count(&self, of: &str) -> u32 {
        self.project.first_on_branch("main", &format!("SELECT CAST(COUNT(*) AS CHAR) FROM {of}")).unwrap().parse().unwrap()
    }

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

    fn made(&self, name: &str, work: Option<&rows::Rows>) -> Result<BranchCreated, archforge_project::BranchCreationError> {
        self.project.create_branch_from_work(&SafeBranch::typed(name).unwrap(), work, &self.schema)
    }

    fn count_on(&self, name: &str, of: &str) -> u32 {
        self.project.first_on_branch(name, &format!("SELECT CAST(COUNT(*) AS CHAR) FROM {of}")).unwrap().parse().unwrap()
    }

    fn started_at(&self, name: &str) -> String {
        self.project.first_on_branch(name, "SELECT parents FROM dolt_log('--parents', '-n', '1')").unwrap()
    }

    fn brought_back(&self, name: &str) {
        self.other().run(&format!("CALL DOLT_MERGE({BY}, '-m', 'Both', '{name}')")).unwrap_or_else(|e| panic!("{name}: {e}"));
        self.project.set_current_branch(SafeBranch::default());
        self.project.prepare_model(&self.schema).unwrap();
        self.holds();
    }

    fn with_new_kinds(&self) -> rows::Rows {
        let of = |more: serde_json::Value| {
            let mut all = json!({ "schema": self.o["shop"] });
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            all
        };
        let edits = [("er.sequence.add", of(json!({ "name": "seq" }))), ("er.view.add", of(json!({ "name": "seen", "query": "SELECT 0" })))];
        edited(&self.schema, &self.first, &edits, 1 << 22)
    }

    fn has_new_tables(&self) -> [bool; 2] {
        let there: Vec<String> = working(&self.project).query("SHOW TABLES").unwrap();
        NEW_TABLES.map(|table| there.iter().any(|t| t == table))
    }

    fn noticed(&self) -> bool {
        is_outside(self.project.check_outside())
    }
}

const NEW_TABLES: [&str; 2] = ["er_sequence", "er_view"];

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

fn is_outside<T>(said: Result<T, Error>) -> bool {
    match said {
        Ok(_) => false,
        Err(Error::ChangedOutside) => true,
        Err(e) => panic!("{e}"),
    }
}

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

#[test]
fn the_rows_and_their_places_are_read_of_one_state() {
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
            let by_hand = what.contains("a version");
            let too_late = step == Moment::VersionMade;
            assert_eq!(said.is_err(), went && !too_late && (by_hand || step == Moment::SaveLooked), "{at}: {said:?}");
            if by_hand && step == Moment::SaveLooked {
                assert_eq!(said, Err(AfterFailure::NoVersion), "{at}: there was nothing left to save");
            }
        }
    }
}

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

#[test]
fn what_is_asked_in_chat_stays_when_a_merge_begun_beside_it_is_given_up() {
    let x = Open::new("Asked beside");
    let (path, keys) = (x.project.path().to_path_buf(), archforge_secrets::MemoryStore::new());
    let begun = |moment: Moment| {
        let mut other = x.other();
        meanwhile(&path, moment, move || other.run(merge_begun()).unwrap());
    };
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

#[test]
fn a_merge_begun_on_a_branch_that_is_made_is_named_there() {
    let x = Open::new("Begun there");
    let made = x.project.create_branch_meanwhile(&SafeBranch::typed("made").unwrap(), None, &x.schema, |step| {
        if step == CreationStep::ChatCommit {
            x.project.outside_session_on("made").unwrap().run(merge_begun()).unwrap();
        }
        Ok(())
    });
    let why = Error::MergeUnfinished { branch: "made".into() }.to_string();
    assert_eq!(made, Err(BranchCreationError::Failed { step: CreationStep::ChatCommit, why }));
    assert_eq!((x.count("dolt_branches WHERE name = 'made'"), x.count("dolt_branches WHERE name = 'main'")), (0, 1));
}

#[test]
fn a_new_branch_that_fails_goes_unless_it_has_a_version_of_its_own() {
    let x = Open::new("Fails");
    let work = x.with(&x.first, "Mine", 1 << 30);
    assert!(!x.refuses(&work));
    let last = CreationStep::ChatCommit;
    for (name, at, change) in [
        ("nothing", last, None),
        ("a-row", last, Some(BY_HAND)),
        ("a-table", last, Some("CREATE TABLE theirs (id INT PRIMARY KEY)")),
        ("a-version", CreationStep::CopyWork, Some(EMPTY)),
        ("answer-lost", last, Some(EMPTY)),
    ] {
        let (mut others, mut own) = (Vec::new(), Vec::new());
        let made = x.project.create_branch_meanwhile(&SafeBranch::typed(name).unwrap(), None, &x.schema, |step| {
            if step != at {
                return Ok(());
            }
            own.push(x.project.own_session_on(name).unwrap());
            let mut other = x.project.outside_session_on(name).unwrap();
            change.iter().for_each(|one| other.run(one).unwrap());
            others.push(other);
            Err("it fails".into())
        });
        let made_anyway = name == "answer-lost";
        assert_eq!(made, if made_anyway { Ok(BranchCreated::Listed) } else { Err(BranchCreationError::Failed { step: at, why: "it fails".into() }) });
        let listed = x.project.branches(50).unwrap().listed.iter().any(|b| b.name == name);
        assert_eq!((listed, x.project.path().join(".creating-branch").exists()), (change == Some(EMPTY), false), "{name}");
        if made_anyway {
            opens(&x.project, &x.schema, name, Some(&work), name);
        }
    }
}

#[test]
fn a_new_branch_goes_when_the_answer_to_its_making_is_lost() {
    let x = Open::new("Unheard");
    let name = SafeBranch::typed("draft").unwrap();
    let there = || x.project.branches(50).unwrap().listed.iter().any(|b| b.name == "draft") || x.project.path().join(".creating-branch").exists();
    for (how, arrives) in [(Unheard::Arrives, true), (Unheard::Goes, false)] {
        lose_the_answer(x.project.path(), how);
        let mut held = None;
        let made = x.project.create_branch_meanwhile(&name, None, &x.schema, |step| {
            held = Some(step);
            Ok(())
        });
        assert!(matches!(&made, Err(BranchCreationError::Failed { step: CreationStep::MakeBranch, .. })), "{arrives}: {made:?}");
        assert!(held == Some(CreationStep::MakeBranch) && !there(), "{arrives}");
    }
    assert_eq!(x.project.create_branch_meanwhile(&name, None, &x.schema, |_| Ok(())), Ok(BranchCreated::Listed));
    assert!(there());
}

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

#[test]
fn dont_save_takes_no_row_away_that_somebody_put_into_a_new_table() {
    let x = Open::new("Rows stay");
    let (path, first) = (x.project.path().to_path_buf(), head_of(&x.project));
    let table = NEW_TABLES[0];
    for moment in [None, Some(Moment::BackLooked), Some(Moment::WentBack)] {
        let mut other = working(&x.project);
        match moment {
            None => {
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
            continue;
        }
        x.brought_back("kept");
        assert_eq!(x.count("uml_class WHERE name IN ('Mine', 'More')"), 2, "{what}");
    }
}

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
