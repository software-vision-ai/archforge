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

    /// Whether the project says it was changed from outside.
    fn noticed(&self) -> bool {
        is_outside(self.project.check_outside())
    }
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
