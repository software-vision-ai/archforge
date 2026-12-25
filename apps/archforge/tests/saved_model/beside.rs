//! Work that is not saved beside a merge made on the command line: a merge that changes the model is
//! refused and changes nothing, so the work never refers to what is gone; one that leaves the model as
//! it is can go through, and the next opening puts back what Dolt took from the tables no version has.
//! So it is with a conversation that is not committed yet, which can stop a merge as well. And what
//! other commands leave: a reset, a stash, a copy of the folder, a merge that is not finished.
//!
//! The numbers are those of the table of cases (AR-995).

use super::crossed::{BY, branch, edited, save};
use super::judging::{copied, dolt, typed};
use super::merging::{crowd, sorted};
use super::way_back::{of_the_manual, with_version};
use super::*;

/// A project with [`crowd`] and a class Lone that nothing refers to, saved. It holds no sequence and no
/// generalization yet.
struct Beside {
    project: Project,
    schema: ModelSchema,
    o: Named,
    first: rows::Rows,
    // Last, as its folders go when it is dropped and the project's server has to stop first.
    env: Env,
}

/// What Dolt says when it refuses a merge beside unsaved changes.
const REFUSED: &str = "local changes would be stomped by merge";

/// The project's own work is a new sequence, the first of its kind, owned by the column c5.
fn sequence(o: &Named) -> Edit {
    ("er.sequence.add", json!({ "schema": o["shop"], "name": "seq", "owned_by": o["c5"] }))
}

fn class(o: &Named, name: &str) -> Edit {
    ("uml.class.add", json!({ "package": o["P"], "name": name }))
}

impl Beside {
    /// A project named `name`, which holds the model as its first version or, when not `saved`, as work.
    fn new(name: &str, saved: bool) -> Beside {
        let env = Env::new("merge-beside");
        let schema = schema();
        let (mut s, mut o) = crowd();
        o.insert("Lone", made(&mut s, &("uml.class.add", json!({ "package": o["Q"], "name": "Lone" }))));
        let first = rows_of(s.doc(), &schema);
        let project = Project::create(&env.dolt, &env.opts(), &env.base.join("Projects"), name, "test", &timestamp(1_761_670_800)).unwrap();
        project.prepare_model(&schema).unwrap();
        project.write_model(&schema, &first).unwrap();
        assert!(!saved || project.commit("Base").unwrap());
        Beside { project, schema, o, first, env }
    }

    fn edited(&self, rows: &rows::Rows, edits: &[Edit], from: u64) -> rows::Rows {
        edited(&self.schema, rows, edits, from)
    }

    /// Writes `rows` on `branch` and leaves them unsaved.
    fn work(&self, branch: &str, rows: &rows::Rows) {
        self.project.set_current_branch(SafeBranch::found(branch).unwrap());
        // A branch of a project never saved has no table yet.
        self.project.prepare_model(&self.schema).unwrap();
        self.project.write_model(&self.schema, rows).unwrap();
        assert!(self.project.has_unsaved().unwrap());
        self.project.set_current_branch(SafeBranch::default());
    }

    /// Starts a conversation called `title` on `branch`, which Archforge commits.
    fn talks(&self, branch: &str, title: &str) {
        goes_to(&self.project, SafeBranch::found(branch).unwrap());
        talk(&self.project, title);
        self.project.set_current_branch(SafeBranch::default());
    }

    /// Asserts that `branch` opens, with `rows` where they are given and with every foreign key.
    fn opens(&self, branch: &str, rows: Option<&rows::Rows>, what: &str) {
        opens(&self.project, &self.schema, branch, rows, what);
    }

    /// Closes the project, does `then` with its folder in a terminal of someone Dolt knows, and opens it
    /// again as a person does, but for the reading.
    fn closed<T>(self, then: impl FnOnce(&dyn Fn(&[&str]) -> (bool, String)) -> T) -> (Beside, T) {
        let Beside { project, schema, o, first, env } = self;
        let path = project.path().to_path_buf();
        project.close().unwrap();
        let folder = path.join("project");
        known(&env, &folder);
        let done = then(&|words: &[&str]| typed(&env, &folder, words));
        let project = Project::open(&env.dolt, &env.opts(), &path).unwrap();
        (Beside { project, schema, o, first, env }, done)
    }
}

/// Whoever types is known to Dolt from here on.
pub(super) fn known(env: &Env, folder: &Path) {
    dolt(env, folder, &["config", "--global", "--add", "user.name", "Me"]);
    dolt(env, folder, &["config", "--global", "--add", "user.email", "me@example.invalid"]);
}

/// Starts a conversation called `title` on the current branch and asks in it, as [`talk`] and [`ask`] do.
pub(super) fn talk_on(project: &Project, title: &str) {
    talk(project, title);
    ask(project, title);
}

/// The id of the conversation called `title`, or with another `n` of something in it.
pub(super) fn id_in(title: &str, n: u8) -> Uuid {
    let mut id = [0; 16];
    let own = title.len().min(15);
    id[..own].copy_from_slice(&title.as_bytes()[..own]);
    id[15] = n;
    Uuid(id)
}

/// Starts a conversation called `title` on the current branch, which Archforge commits.
pub(super) fn talk(project: &Project, title: &str) {
    talked(project, title).unwrap();
}

/// What the project answers to [`talk`].
pub(super) fn talked(project: &Project, title: &str) -> Result<(), archforge_project::Error> {
    let chat = archforge_project::NewChat {
        id: id_in(title, 0),
        origin: title.into(),
        title: title.into(),
        provider: archforge_project::Provider::Claude,
        model: "a model".into(),
        created_by: "test".into(),
        now: timestamp(1_761_670_800),
    };
    project.create_chat(&chat, &archforge_secrets::MemoryStore::new())
}

/// Asks the conversation called `title` its title. Archforge commits a question with its answer, so this
/// is what it leaves when it ends while the answer is written.
pub(super) fn ask(project: &Project, title: &str) {
    asked(project, title, 1).unwrap();
}

/// What the project answers to [`ask`], for the question `n`, which is odd.
pub(super) fn asked(project: &Project, title: &str, n: u8) -> Result<u32, archforge_project::Error> {
    let now = timestamp(1_761_670_860);
    let turn = archforge_project::NewTurn { id: id_in(title, n), chat: id_in(title, 0), model: "a model".into(), allow_changes: false, now };
    let question = archforge_project::NewQuestion { id: id_in(title, n + 1), body: title.into(), anchors: Vec::new() };
    project.start_turn(&turn, &question, &archforge_secrets::MemoryStore::new())
}

/// The foreign keys on `branch`, each with its table.
pub(super) fn keys(project: &Project, branch: &str) -> BTreeSet<(String, String)> {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{branch}`")).unwrap();
    let query = "SELECT table_name, constraint_name FROM information_schema.table_constraints
                 WHERE constraint_schema = DATABASE() AND constraint_type = 'FOREIGN KEY'";
    c.query(query).unwrap().into_iter().collect()
}

/// How many foreign keys the tables on `branch` must have, by what a table made there names. A table that
/// has lost all of its own is there all the same.
fn wanted_keys(project: &Project, schema: &ModelSchema, branch: &str) -> usize {
    let mut c = project.server().connect().unwrap();
    c.query_drop(format!("USE `project/{branch}`")).unwrap();
    let tables: BTreeSet<String> = c.query("SHOW TABLES").unwrap().into_iter().collect();
    schema.references().filter(|(table, _)| tables.contains(*table)).count() + usize::from(tables.contains("model_rest"))
}

/// Asserts that `branch` opens, with `rows` where they are given and with every foreign key.
pub(super) fn opens(project: &Project, schema: &ModelSchema, branch: &str, rows: Option<&rows::Rows>, what: &str) {
    let branch = SafeBranch::found(branch).unwrap();
    let (read, taken) = project.take_branch(&branch, schema).unwrap_or_else(|e| panic!("{what}: {branch:?} does not open: {e}"));
    if project.current_branch() == branch {
        project.move_to_branch(branch.clone(), taken);
    }
    let branch = branch.stored();
    archforge_notations::NOTATIONS.session_from_rows(&read.rows, ids(1 << 50)).unwrap_or_else(|e| panic!("{what}: {branch} does not open: {e}"));
    assert!(rows.is_none_or(|rows| sorted(&read.rows) == sorted(rows)), "{what}: {branch} has other rows");
    assert_eq!(keys(project, branch).len(), wanted_keys(project, schema, branch), "{what}: {branch}");
}

/// The ways one branch comes to have what another saved.
const WAYS: [&str; 3] = ["forward", "no-ff", "both"];

/// Unsaved work beside a merge that changes the model, whatever the two change: a class the work refers
/// to is removed or the other way round, or they have nothing to do with each other (cases 104 and 105).
/// As a fast-forward, with a version of its own, and where both went on; by SQL and on the command line.
/// Dolt refuses each, and the branch is as it was. So it is however the work came about: by a restore,
/// on a branch made from work, after a discard, and in a project that was never saved.
#[test]
fn a_merge_of_the_model_beside_unsaved_work_is_refused_and_changes_nothing() {
    let x = Beside::new("Work", true);
    let o = &x.o;
    let gone = |what: &str| ("element.remove", json!({ "ids": [o[what]] }));
    let typed_lone = || ("uml.attribute.set", json!({ "attribute": o["a1"], "type": o["Lone"] }));
    let drawn = || ("diagram.place", json!({ "diagram": o["Untyped"], "element": o["Lone"], "x": 900 }));
    let pairs = [
        ("104: a type that goes", typed_lone(), gone("Lone")),
        ("104: goes, and is a type by now", gone("Lone"), typed_lone()),
        ("104: what is drawn goes", drawn(), gone("Lone")),
        ("104: goes, and is drawn by now", gone("Lone"), drawn()),
        ("105: the first sequence, whose column goes", sequence(o), gone("c5")),
        ("105: the first sequence", sequence(o), ("uml.attribute.set", json!({ "attribute": o["a1"], "type": "String" }))),
        ("105: the first generalization", ("uml.generalization.add", json!({ "specific": o["A"], "general": o["B"] })), sequence(o)),
        (
            "nothing in common",
            ("uml.class.rename", json!({ "class": o["List"], "name": "Renamed" })),
            ("er.sequence.add", json!({ "schema": o["shop"], "name": "seq" })),
        ),
    ];
    // The branches that take, each with who it takes from and the work on it.
    let mut all: Vec<(String, String, &str, rows::Rows)> = Vec::new();
    for (n, (what, mine, theirs)) in pairs.iter().enumerate() {
        let from = format!("theirs-{n}");
        branch(&x.project, &from, "main");
        save(&x.project, &x.schema, &from, &x.edited(&x.first, std::slice::from_ref(theirs), 1 << 41));
        for way in WAYS {
            let into = format!("mine-{n}-{way}");
            branch(&x.project, &into, "main");
            let mut has = x.first.clone();
            if way == "both" {
                has = x.edited(&has, &[class(o, "Saved")], 1 << 42);
                save(&x.project, &x.schema, &into, &has);
            }
            let work = x.edited(&has, std::slice::from_ref(mine), 1 << 43);
            x.work(&into, &work);
            all.push((into, from.clone(), what, work));
        }
    }
    // The same work, come about in other ways. It takes from the first, whose class goes.
    let work = x.edited(&x.first, &[typed_lone()], 1 << 43);
    let on = |name: &str, does: &dyn Fn(&Project)| {
        branch(&x.project, name, "main");
        goes_to(&x.project, SafeBranch::found(name).unwrap());
        does(&x.project);
        x.project.set_current_branch(SafeBranch::default());
    };
    on("restored", &|p| {
        // A version that has the work is restored over one that has it no more.
        for rows in [&work, &x.first] {
            p.write_model(&x.schema, rows).unwrap();
            assert!(p.commit("A version").unwrap());
        }
        let version: String = p.first_on_branch("restored", "SELECT HASHOF('HEAD~1')").unwrap();
        p.write_model(&x.schema, &p.read_model_at(&x.schema, &version).unwrap()).unwrap();
    });
    on("made", &|p| {
        p.write_model(&x.schema, &work).unwrap();
        _ = p.create_branch_from_work(&SafeBranch::typed("from-work").unwrap(), None, &x.schema).unwrap();
    });
    on("discarded", &|p| {
        p.write_model(&x.schema, &x.edited(&x.first, &[class(o, "Discarded")], 1 << 44)).unwrap();
        p.discard(&timestamp(1_761_670_900)).unwrap();
        p.write_model(&x.schema, &work).unwrap();
    });
    for (name, what) in [("restored", "a version restored"), ("from-work", "a branch made from work"), ("discarded", "after a discard")] {
        all.push((name.into(), "theirs-0".into(), what, work.clone()));
    }

    let before: Vec<Vec<String>> = all.iter().map(|(into, ..)| state_of(&x.project, into)).collect();
    let as_it_was = |x: &Beside, how: &str| {
        for ((into, _, what, work), before) in all.iter().zip(&before) {
            assert_eq!(&state_of(&x.project, into), before, "{what}, {into}, {how}");
            x.opens(into, Some(work), &format!("{what}, {how}"));
            assert_eq!(&state_of(&x.project, into), before, "{what}, {into}, {how}: opening changed something");
        }
    };
    let mut wrong = Vec::new();
    for (into, from, what, _) in &all {
        let no_ff = if into.ends_with("no-ff") { "'--no-ff', " } else { "" };
        let said = x.project.run_on_branch(into, &format!("CALL DOLT_MERGE({BY}, {no_ff}'-m', 'Merged', '{from}')"));
        if !said.as_ref().is_err_and(|e| e.contains(REFUSED)) {
            wrong.push(format!("{what}, {into}: {said:?}"));
        }
    }
    assert!(wrong.is_empty(), "by SQL:\n{}", wrong.join("\n"));
    as_it_was(&x, "by SQL");
    let (x, ()) = x.closed(|types| {
        for (into, from, what, _) in &all {
            let no_ff: &[&str] = if into.ends_with("no-ff") { &["--no-ff"] } else { &[] };
            let (well, said) = types(&[&[&format!("--branch={into}"), "merge", "-m", "Merged"][..], no_ff, &[from]].concat());
            assert!(!well && said.contains(REFUSED), "{what}, {into}, typed: {said}");
        }
    });
    as_it_was(&x, "typed");
    // Discarded without new work, the merge goes through.
    goes_to(&x.project, SafeBranch::found("discarded").unwrap());
    x.project.discard(&timestamp(1_761_671_000)).unwrap();
    x.project.set_current_branch(SafeBranch::default());
    x.project.run_on_branch("discarded", &format!("CALL DOLT_MERGE({BY}, '--no-ff', '-m', 'Merged', 'theirs-0')")).unwrap();
    x.opens("discarded", Some(&rows_on(&x.project, &x.schema, "theirs-0")), "the work discarded");
    x.project.close().unwrap();

    // Never saved: the other branch has the same work and saved it, without the class.
    let x = Beside::new("New", false);
    x.project.create_branch_from_work(&SafeBranch::typed("side").unwrap(), None, &x.schema).unwrap();
    save(&x.project, &x.schema, "side", &x.edited(&x.first, &[("element.remove", json!({ "ids": [x.o["Lone"]] }))], 1 << 41));
    let before = state_of(&x.project, "main");
    let (x, ()) = x.closed(|types| {
        for how in [&["--branch=main", "merge", "side"][..], &["--branch=main", "merge", "--no-ff", "-m", "Merged", "side"]] {
            let (well, said) = types(how);
            assert!(!well && said.contains(REFUSED), "never saved: {said}");
        }
    });
    assert_eq!(state_of(&x.project, "main"), before);
    x.opens("main", Some(&x.first), "never saved");
    x.project.close().unwrap();
}

/// Unsaved work with the first element of a kind, beside a merge that brings only a conversation or an
/// empty version (case 106): it goes through while the branch has no version of its own since the two
/// parted, and the work stays, unsaved. Dolt drops the foreign keys of the tables no version has, and
/// opening the branch puts each back. Then it is saved as ever.
#[test]
fn a_merge_that_leaves_the_model_goes_through_beside_work_and_opening_puts_the_foreign_keys_back() {
    for saved in [true, false] {
        let x = Beside::new(if saved { "Talk" } else { "New talk" }, saved);
        let work = x.edited(&x.first, &[sequence(&x.o), class(&x.o, "Begun")], 1 << 43);
        for from in ["talk", "empty"] {
            branch(&x.project, from, "main");
        }
        x.talks("talk", "A question");
        x.project.run_on_branch("empty", &format!("CALL DOLT_COMMIT({BY}, '--allow-empty', '-m', 'Nothing')")).unwrap();
        let mut all = Vec::new();
        for from in ["talk", "empty"] {
            for how in ["forward", "no-ff"] {
                let into = format!("beside-{from}-{how}");
                branch(&x.project, &into, "main");
                x.work(&into, &work);
                all.push((into, from, how));
            }
        }
        let (all_keys, marks) = (keys(&x.project, &all[0].0), |x: &Beside, b: &str| x.project.first_on_branch(b, "SELECT HEX(mark) FROM model_work"));
        assert!(all_keys.iter().any(|(table, _)| table == "er_sequence"));
        let (x, ()) = x.closed(|types| {
            for (into, from, how) in &all {
                let no_ff: &[&str] = if *how == "no-ff" { &["--no-ff"] } else { &[] };
                let (well, said) = types(&[&[&format!("--branch={into}"), "merge", "-m", "Merged"][..], no_ff, &[from]].concat());
                assert!(well, "{into}: {said}");
            }
        });
        for (into, from, _) in &all {
            let what = format!("saved before: {saved}, {into}");
            assert_eq!(x.head(into) == x.head(from), into.ends_with("forward"), "{what}: it has what was merged");
            let mark = marks(&x, into);
            x.opens(into, Some(&work), &what);
            assert_eq!(keys(&x.project, into), all_keys, "{what}: every foreign key is back");
            assert_ne!(marks(&x, into), mark, "{what}: what opening writes is new work");
            goes_to(&x.project, SafeBranch::found(into).unwrap());
            assert!(x.project.has_unsaved().unwrap() && x.project.commit("Saved").unwrap() && !x.project.has_unsaved().unwrap(), "{what}");
            assert_eq!(x.project.list_chats().unwrap().len(), usize::from(*from == "talk"), "{what}: the conversation came along");
            x.project.set_current_branch(SafeBranch::default());
            x.opens(into, Some(&work), &what);
        }
        x.project.close().unwrap();
    }
}

/// The same merges into a branch that has saved a version since the two parted: Dolt compares the last
/// versions of both, in which the tables of the model differ then, and refuses a merge beside unsaved
/// work though it brings nothing for the model. The branch is as it was. Once the work is saved in
/// Archforge the merge goes through.
#[test]
fn a_merge_that_leaves_the_model_waits_for_the_work_to_be_saved_when_the_branch_has_a_version_of_its_own() {
    for saved in [true, false] {
        let x = Beside::new(if saved { "Own" } else { "New own" }, saved);
        for from in ["talk", "empty"] {
            branch(&x.project, from, "main");
        }
        x.talks("talk", "A question");
        x.project.run_on_branch("empty", &format!("CALL DOLT_COMMIT({BY}, '--allow-empty', '-m', 'Nothing')")).unwrap();
        let own = x.edited(&x.first, &[class(&x.o, "Own")], 1 << 42);
        let work = x.edited(&own, &[sequence(&x.o), class(&x.o, "Begun")], 1 << 43);
        let all = ["talk", "empty"].map(|from| (format!("beside-{from}"), from));
        for (into, _) in &all {
            branch(&x.project, into, "main");
            // A branch of a project never saved has no table yet.
            x.work(into, &own);
            save(&x.project, &x.schema, into, &own);
            x.work(into, &work);
        }
        let before = all.each_ref().map(|(into, _)| state_of(&x.project, into));
        let (x, ()) = x.closed(|types| {
            for (into, from) in &all {
                let (well, said) = types(&[&format!("--branch={into}"), "merge", "-m", "Merged", from]);
                assert!(!well && said.contains(REFUSED), "saved before: {saved}, {into}: {said}");
            }
        });
        for ((into, _), before) in all.iter().zip(&before) {
            let what = format!("saved before: {saved}, {into}");
            assert_eq!(&state_of(&x.project, into), before, "{what}");
            x.opens(into, Some(&work), &what);
            save(&x.project, &x.schema, into, &work);
        }
        let (x, ()) = x.closed(|types| {
            for (into, from) in &all {
                let (well, said) = types(&[&format!("--branch={into}"), "merge", "-m", "Merged", from]);
                assert!(well, "saved before: {saved}, {into}, saved: {said}");
            }
        });
        for (into, from) in &all {
            x.opens(into, Some(&work), &format!("saved before: {saved}, {into}, merged"));
            assert_eq!(x.talk_of(into).len(), usize::from(*from == "talk"), "{into}: the conversation came along");
        }
        x.project.close().unwrap();
    }
}

/// Archforge ended while an answer was written: the conversation is committed and its question is not
/// yet. Nothing of the model is unsaved, so there is no version to save. Dolt refuses a merge of every
/// branch whose conversations are others, whether it brings a class, a conversation or nothing at all,
/// and the branch is as it was. A branch with the same conversations goes through, and the question
/// stays. Opening or closing the project commits the question, and then none is refused for it any more:
/// the others go through and the question is there. Only the branch made in Archforge, which took the
/// conversation away, conflicts with it then, as the manual says (AR-1030).
#[test]
fn a_question_that_is_not_committed_can_stop_a_merge_until_the_project_is_opened_and_closed() {
    let x = Beside::new("Asked", true);
    let theirs = x.edited(&x.first, &[class(&x.o, "Theirs")], 1 << 41);
    for from in ["class", "talk", "empty"] {
        branch(&x.project, from, "main");
    }
    save(&x.project, &x.schema, "class", &theirs);
    x.talks("talk", "Another");
    x.project.run_on_branch("empty", &format!("CALL DOLT_COMMIT({BY}, '--allow-empty', '-m', 'Nothing')")).unwrap();
    goes_to(&x.project, SafeBranch::default());
    talk(&x.project, "A question");
    branch(&x.project, "same", "main");
    save(&x.project, &x.schema, "same", &theirs);
    // Opened with the conversation there, so the branch starts with it and takes it away.
    goes_to(&x.project, SafeBranch::default());
    x.project.create_branch_from_work(&SafeBranch::typed("made").unwrap(), None, &x.schema).unwrap();
    save(&x.project, &x.schema, "made", &theirs);

    // Each merged into a branch of its own, on which the question waits.
    let into = |from: &str| format!("asked-{from}");
    let stopped = ["class", "talk", "empty", "made"];
    let on = |x: &Beside, from: &str, does: &dyn Fn(&Project)| {
        goes_to(&x.project, SafeBranch::found(&into(from)).unwrap());
        does(&x.project);
        x.project.set_current_branch(SafeBranch::default());
    };
    for from in stopped.iter().chain(&["same"]) {
        branch(&x.project, &into(from), "main");
        on(&x, from, &|p| {
            ask(p, "A question");
            assert!(!p.has_unsaved().unwrap() && !p.commit("Nothing to save").unwrap(), "{from}");
        });
    }
    let waits = |x: &Beside, from: &str| state_of(&x.project, &into(from)).iter().any(|line| line.starts_with("chat_turn"));
    let before = stopped.map(|from| state_of(&x.project, &into(from)));
    assert!(stopped.iter().all(|from| waits(&x, from)), "{before:?}");
    let merge = |types: &dyn Fn(&[&str]) -> (bool, String), from: &str| types(&[&format!("--branch={}", into(from)), "merge", "-m", "Merged", from]);
    let (x, ()) = x.closed(|types| {
        for from in stopped {
            let (well, said) = merge(types, from);
            assert!(!well && said.contains(REFUSED) && said.contains("\tchat"), "{from}: {said}");
        }
        let (well, said) = merge(types, "same");
        assert!(well, "same: {said}");
    });
    assert_eq!(stopped.map(|from| state_of(&x.project, &into(from))), before, "nothing is merged");
    assert!(waits(&x, "same"));
    x.opens(&into("same"), Some(&theirs), "the same conversations");

    for (n, from) in stopped.into_iter().enumerate() {
        x.opens(&into(from), Some(&x.first), from);
        // Opening commits it on the branch the project opens on, and closing on the one it is on.
        on(&x, from, &|p| {
            if n % 2 == 0 { p.open_chats(&timestamp(1_761_670_900)).unwrap() } else { assert!(p.commit_chats().unwrap()) }
        });
        assert!(!waits(&x, from), "{from}: still not committed");
    }
    let (x, ()) = x.closed(|types| {
        for from in stopped {
            let (well, said) = merge(types, from);
            assert!(!said.contains(REFUSED) && well == (from != "made"), "{from}, opened before: {said}");
            assert_eq!(said.contains("CONFLICT"), from == "made", "{from}: {said}");
        }
    });
    for (from, rows, talks) in [("class", &theirs, 1), ("talk", &x.first, 2), ("empty", &x.first, 1)] {
        x.opens(&into(from), Some(rows), &format!("{from}, merged"));
        let has = x.talk_of(&into(from));
        assert!(has.len() == talks && has.contains(&("A question".into(), 1)), "{from}: {has:?}");
    }
    x.project.close().unwrap();
}

impl Beside {
    fn head(&self, branch: &str) -> String {
        self.project.head_of(branch).unwrap()
    }

    /// The conversations on `branch`, by their titles, each with how many questions and replies it has.
    fn talk_of(&self, branch: &str) -> Vec<(String, u32)> {
        self.project.set_current_branch(SafeBranch::found(branch).unwrap());
        let listed = self.project.list_chats().unwrap();
        self.project.set_current_branch(SafeBranch::default());
        listed.into_iter().map(|listed| listed.entry.unwrap()).map(|entry| (entry.chat.title, entry.messages)).collect()
    }
}

/// What `dolt reset --hard` and `dolt stash` leave of unsaved work with the first element of a kind: its
/// table, which no version has and which Dolt leaves alone (case 107). Opening takes it away and the
/// project is as it was saved, also after a second opening; the same work can be done again and saved.
/// In a project never saved a reset drops nothing, and the work is there.
#[test]
fn what_a_reset_or_a_stash_leaves_of_unsaved_work_goes_on_the_next_opening() {
    let mut x = Beside::new("Reset", true);
    let work = x.edited(&x.first, &[sequence(&x.o), class(&x.o, "Begun")], 1 << 43);
    let of_sequences = |x: &Beside| working(&x.project).query::<String, _>("SHOW TABLES").unwrap().iter().any(|table| table == "er_sequence");
    for command in [&["reset", "--hard"][..], &["stash"], &["--branch=main", "reset", "--hard", "HEAD"]] {
        x.work("main", &work);
        x = x.closed(|types| assert!(types(command).0, "{command:?}")).0;
        assert!(of_sequences(&x), "{command:?}: Dolt leaves the table");
        x.opens("main", Some(&x.first), &format!("{command:?}"));
        assert!(!of_sequences(&x) && !x.project.has_unsaved().unwrap(), "{command:?}: the table is gone, and nothing is unsaved");
        x.opens("main", Some(&x.first), &format!("{command:?}, opened once more"));
        x.project.write_model(&x.schema, &work).unwrap();
        assert!(x.project.commit("Saved").unwrap());
        x.opens("main", Some(&work), &format!("{command:?}, done again and saved"));
        x.project.run_on_branch("main", "CALL DOLT_RESET('--hard', 'HEAD~1')").unwrap();
        x.opens("main", Some(&x.first), "back to the first version");
    }
    x.project.close().unwrap();

    let x = Beside::new("Never", false);
    let x = x.closed(|types| assert!(types(&["reset", "--hard"]).0)).0;
    x.opens("main", Some(&x.first), "never saved");
    assert!(x.project.commit("Saved").unwrap());
    x.opens("main", Some(&x.first), "never saved, and saved then");
    x.project.close().unwrap();
}

/// A merge that is not finished is looked for before anything is taken away or put back: a table of the
/// model that nothing names stays then, and with it whatever the merge has brought. Given up, the
/// branch opens as it was.
#[test]
fn nothing_is_taken_away_from_a_branch_whose_merge_is_not_finished() {
    let x = Beside::new("Unfinished", true);
    let renamed = |to: &str| ("uml.class.rename", json!({ "class": x.o["List"], "name": to }));
    branch(&x.project, "theirs", "main");
    save(&x.project, &x.schema, "theirs", &x.edited(&x.first, &[renamed("Theirs"), sequence(&x.o)], 1 << 41));
    let ours = x.edited(&x.first, &[renamed("Ours")], 1 << 42);
    save(&x.project, &x.schema, "main", &ours);
    let (x, ()) = x.closed(|types| {
        let (well, said) = types(&["--branch=main", "merge", "-m", "Merged", "theirs"]);
        assert!(!well && said.contains("CONFLICT"), "{said}");
    });
    // The table the merge has brought, as a reset would leave one.
    x.project.run_on_branch("main", "DELETE FROM model_tables WHERE name = 'er_sequence'").unwrap();
    let count = || x.project.first_on_branch("main", "SELECT CAST(COUNT(*) AS CHAR) FROM er_sequence").unwrap();
    let before = (state_of(&x.project, "main"), count());
    assert_eq!(before.1, "1");
    let main = SafeBranch::default();
    for said in [x.project.prepare_model(&x.schema), x.project.check_branch(&main, &x.schema).map(|_| ())] {
        assert!(matches!(said, Err(archforge_project::Error::MergeUnfinished { .. })), "{said:?}");
    }
    assert_eq!((state_of(&x.project, "main"), count()), before, "nothing went");
    x.project.run_on_branch("main", "CALL DOLT_MERGE('--abort')").unwrap();
    x.opens("main", Some(&ours), "given up");
    x.project.close().unwrap();
}

/// A project's folder is copied with unsaved work in it, and both people go on (case 114). Ben removes a
/// class and saves; Ana saves something else and then has that class as a type, unsaved. She fetches
/// Ben's version and merges it: Dolt refuses, and her project opens with her work. Were the mark of the
/// work not a new one at each write, both had saved under the one they had copied, and the merge would
/// have gone through. So it is also when the project was never saved before it was copied.
#[test]
fn the_copies_of_a_project_with_unsaved_work_do_not_merge_beside_it() {
    for saved in [true, false] {
        let x = Beside::new(if saved { "Copied" } else { "Copied new" }, saved);
        let mut begun = x.first.clone();
        if saved {
            begun = x.edited(&begun, &[class(&x.o, "Begun")], 1 << 40);
            x.work("main", &begun);
        }
        let Beside { project, schema, o, env, .. } = x;
        let ana = project.path().to_path_buf();
        project.close().unwrap();
        let bens = env.base.join("Bens projects");
        std::fs::create_dir(&bens).unwrap();
        let ben = bens.join(ana.file_name().unwrap());
        copied(&ana, &ben, "");
        // Each saves an edit, and then makes another where there is one.
        let goes_on = |path: &Path, saves: Edit, unsaved: Option<Edit>, from: u64| {
            let project = Project::open(&env.dolt, &env.opts(), path).unwrap();
            opens(&project, &schema, "main", Some(&begun), "copied");
            let mut rows = edited(&schema, &begun, &[saves], from);
            project.write_model(&schema, &rows).unwrap();
            assert!(project.commit("A version").unwrap());
            if let Some(unsaved) = unsaved {
                rows = edited(&schema, &rows, &[unsaved], from + (1 << 20));
                project.write_model(&schema, &rows).unwrap();
            }
            let state = state_of(&project, "main");
            project.close().unwrap();
            (rows, state)
        };
        goes_on(&ben, ("element.remove", json!({ "ids": [o["Lone"]] })), None, 1 << 41);
        let described = ("element.describe", json!({ "element": o["Moves"], "text": "By Ana" }));
        let typed_lone = ("uml.attribute.set", json!({ "attribute": o["a1"], "type": o["Lone"] }));
        let (work, before) = goes_on(&ana, described, Some(typed_lone), 1 << 42);
        let shared = env.base.join("shared");
        std::fs::create_dir(&shared).unwrap();
        for of in [&ben, &ana] {
            known(&env, &of.join("project"));
            dolt(&env, &of.join("project"), &["remote", "add", "shared", &format!("file://{}", shared.display())]);
        }
        dolt(&env, &ben.join("project"), &["push", "shared", "main"]);
        dolt(&env, &ana.join("project"), &["fetch", "shared"]);
        let (well, said) = typed(&env, &ana.join("project"), &["--branch=main", "merge", "-m", "Merged", "shared/main"]);
        assert!(!well && said.contains(REFUSED), "saved before: {saved}: {said}");
        let project = Project::open(&env.dolt, &env.opts(), &ana).unwrap();
        assert_eq!(state_of(&project, "main"), before, "saved before: {saved}");
        opens(&project, &schema, "main", Some(&work), &format!("saved before: {saved}"));
        project.close().unwrap();
    }
}

/// Unsaved work has the first sequence, owned by a column; a merge brings a conversation, and Dolt drops
/// the foreign keys of the table no version has; another merge would remove that column (case 115). It
/// is refused beside the work, and as well once the work is saved in Archforge, as opening has put the
/// foreign keys back. Saved with `dolt commit` in place of that, against the manual, it goes through:
/// the project stays closed and says what refers to what is gone, every time. The manual's way back,
/// with its own commands, brings the whole work back, also with another merge and a conversation on
/// top, which stay on `later`; saved in Archforge, the merge is refused.
#[test]
fn work_saved_on_the_command_line_after_a_merge_has_a_way_back() {
    let manual = of_the_manual();
    fn words(command: &[String]) -> Vec<&str> {
        command.iter().map(String::as_str).collect()
    }
    for by_hand in [None, Some(false), Some(true)] {
        let what = format!("saved with dolt commit, and more on top: {by_hand:?}");
        let mut x = Beside::new("Owned", true);
        for name in ["talk", "gone", "third"] {
            branch(&x.project, name, "main");
        }
        x.talks("talk", "A question");
        save(&x.project, &x.schema, "gone", &x.edited(&x.first, &[("er.attribute.remove", json!({ "attribute": x.o["c5"] }))], 1 << 41));
        save(&x.project, &x.schema, "third", &x.edited(&x.first, &[class(&x.o, "Third")], 1 << 42));
        let work = x.edited(&x.first, &[sequence(&x.o)], 1 << 43);
        x.work("main", &work);
        let takes = |from: &'static str| ["--branch=main", "merge", "-m", "Merged", from];
        (x, ()) = x.closed(|types| {
            assert!(types(&takes("talk")).0, "{what}");
            let (well, said) = types(&takes("gone"));
            assert!(!well && said.contains(REFUSED), "{what}: {said}");
        });
        if by_hand.is_none() {
            x.opens("main", Some(&work), &what);
            assert!(x.project.commit("Saved in Archforge").unwrap());
        } else {
            let more = by_hand == Some(true);
            (x, ()) = x.closed(|types| {
                assert!(types(&["--branch=main", "commit", "-A", "-m", "By hand"]).0, "{what}");
                let (well, said) = types(&takes("gone"));
                assert!(well, "{what}: nothing keeps the column any more: {said}");
                if more {
                    assert!(types(&takes("third")).0, "{what}");
                }
            });
            if more {
                goes_to(&x.project, SafeBranch::default());
                talk_on(&x.project, "On top");
            }
            // As many times as the message comes: once for each merge since.
            let mut told = 0;
            loop {
                let said = match x.project.check_branch(&SafeBranch::default(), &x.schema) {
                    Ok(_) => break,
                    Err(e @ archforge_project::Error::Dangling { .. }) => e.to_string(),
                    Err(e) => panic!("{what}: {e}"),
                };
                assert_eq!(
                    said,
                    "a sequence refers to something that is gone. A merge has removed it. Go back to before the last merge. The manual says how."
                );
                (x, ()) = x.closed(|types| {
                    if told == 0 {
                        let (well, said) = types(&words(&manual.keep_first[0]));
                        assert!(well == more && (more || said.contains("no changes added to commit")), "{what}: {said}");
                        assert!(types(&words(&manual.keep_first[1])).0, "{what}");
                    }
                    let (_, log) = types(&words(&manual.last_merge));
                    let merge = log.lines().find_map(|line| line.strip_prefix("Merge:")).unwrap_or_else(|| panic!("{what}: {log}"));
                    let before = merge.split_whitespace().next().unwrap();
                    assert!(types(&words(&with_version(&manual.reset, before))).0, "{what}");
                });
                told += 1;
            }
            assert_eq!(told, if more { 2 } else { 1 }, "{what}");
            x.opens("main", Some(&work), &what);
            let has = |query: &str| x.project.first_on_branch("later", query).unwrap();
            assert_eq!(has("SELECT GROUP_CONCAT(title ORDER BY title) FROM chat"), if more { "A question,On top" } else { "A question" }, "{what}");
            assert_eq!(has("SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name = 'Third'"), if more { "1" } else { "0" }, "{what}");
            // What was not committed as well: the question of the conversation on top.
            let talks: BTreeMap<String, u32> = x.talk_of("later").into_iter().collect();
            let on_top = more.then(|| ("On top".to_string(), 1));
            assert_eq!(talks, [("A question".to_string(), 0)].into_iter().chain(on_top).collect(), "{what}");
            goes_to(&x.project, SafeBranch::default());
            assert!(x.project.commit("Saved in Archforge").unwrap(), "{what}: the foreign keys are saved");
        }
        let before = state_of(&x.project, "main");
        (x, ()) = x.closed(|types| {
            let (well, said) = types(&takes("gone"));
            assert!(!well && said.contains("constraint violation"), "{what}: {said}");
            assert!(types(&["--branch=main", "merge", "--abort"]).0, "{what}");
        });
        assert_eq!(state_of(&x.project, "main"), before, "{what}");
        x.opens("main", Some(&work), &what);
        x.project.close().unwrap();
    }
}

/// Branches that were merged back and forth in another order can have the marks of the same versions, though
/// a class is there in the one and gone in the other. Dolt lets the two merge beside unsaved work then, also
/// when that has the class as a type. The foreign key that says so stays, and what it holds is gone: the
/// project is refused with the message there is for this, each time, and stays as it is. The manual's way
/// back, with its own commands, keeps every version and all of the work, the question that is not committed
/// among it. The branch opens again as it was before the merge, or as the other one where it had only moved
/// forward to a merge made there. The work made again and saved in Archforge, the merge is refused.
///
/// What such a history comes to hangs on the hashes of its versions, so here the one mark is copied.
#[test]
fn a_merge_that_removes_what_unsaved_work_refers_to_has_the_same_way_back() {
    let manual = of_the_manual();
    fn words(command: &[String]) -> Vec<&str> {
        command.iter().map(String::as_str).collect()
    }
    for (what, from) in [("a merge of its own", "theirs"), ("forward to its own line", "ours"), ("forward to the other's line", "back")] {
        let mut x = Beside::new("Same marks", true);
        talk(&x.project, "A question");
        branch(&x.project, "theirs", "main");
        let own = x.edited(&x.first, &[class(&x.o, "Own")], 1 << 41);
        save(&x.project, &x.schema, "main", &own);
        let gone = x.edited(&x.first, &[("element.remove", json!({ "ids": [x.o["Lone"]] }))], 1 << 42);
        x.work("theirs", &gone);
        let commit = format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'A version')");
        for sql in ["DELETE FROM model_work", "INSERT INTO model_work SELECT * FROM model_work AS OF 'main'", &commit] {
            x.project.run_on_branch("theirs", sql).unwrap();
        }
        for (name, of, other) in [("ours", "main", "theirs"), ("back", "theirs", "main")] {
            branch(&x.project, name, of);
            super::crossed::takes(&x.project, name, other).unwrap();
        }
        x.opens(from, None, what);

        let work = x.edited(&own, &[("uml.attribute.set", json!({ "attribute": x.o["a1"], "type": x.o["Lone"] }))], 1 << 43);
        x.work("main", &work);
        ask(&x.project, "A question");
        let (mine, theirs) = (x.head("main"), x.head("theirs"));
        (x, ()) = x.closed(|types| {
            let (well, said) = types(&["--branch=main", "merge", "-m", "Merged", from]);
            assert!(well, "{what}: {said}");
        });
        let before = (state_of(&x.project, "main"), keys(&x.project, "main"));
        for _ in 0..2 {
            let main = SafeBranch::default();
            for refused in [
                x.project.check_branch(&main, &x.schema).unwrap_err(),
                x.project.prepare_model(&x.schema).and_then(|()| x.project.read_model(&x.schema)).unwrap_err(),
            ] {
                assert!(matches!(refused, archforge_project::Error::Dangling { .. }), "{what}: {refused}");
                assert_eq!(
                    refused.to_string(),
                    "a property refers to something that is gone. A merge has removed it. Go back to before the last merge. The manual says how.",
                    "{what}"
                );
            }
            assert_eq!((state_of(&x.project, "main"), keys(&x.project, "main")), before, "{what}: it stays as it is");
        }

        let diff;
        (x, diff) = x.closed(|types| {
            let goes = |command: &[String]| {
                let (well, said) = types(&words(command));
                assert!(well, "{what}: {command:?}: {said}");
                said
            };
            manual.keep_first.iter().for_each(|command| _ = goes(command));
            let log = goes(&manual.last_merge);
            let merge = log.lines().find_map(|line| line.strip_prefix("Merge:")).unwrap_or_else(|| panic!("{what}: {log}"));
            goes(&with_version(&manual.reset, merge.split_whitespace().next().unwrap()));
            goes(&manual.diffs[1])
        });
        let (back, rows) = if from == "back" { (&theirs, &gone) } else { (&mine, &own) };
        assert_eq!(&x.head("main"), back, "{what}");
        x.opens("main", Some(rows), what);
        assert!(!x.project.has_unsaved().unwrap(), "{what}");
        for version in [&mine, &theirs] {
            let has = format!("SELECT CAST(COUNT(*) AS CHAR) FROM DOLT_LOG('later') WHERE commit_hash = '{version}'");
            assert_eq!(x.project.first_on_branch("main", &has).unwrap(), "1", "{what}: a version is lost");
        }
        let typed = "SELECT CAST(COUNT(*) AS CHAR) FROM uml_property AS OF 'HEAD' WHERE type IS NOT NULL AND name = 'a1'";
        assert_eq!(["later", "main"].map(|branch| x.project.first_on_branch(branch, typed).unwrap()), ["1", "0"], "{what}: the work");
        assert_eq!(x.talk_of("later"), [("A question".to_string(), 1)], "{what}: the question");
        assert!(diff.contains("uml_property") && diff.contains("A question"), "{what}: {diff}");

        if back == &mine {
            x.work("main", &work);
            assert!(x.project.commit("Saved in Archforge").unwrap(), "{what}");
            (x, ()) = x.closed(|types| {
                let (well, said) = types(&["--branch=main", "merge", "-m", "Merged", from]);
                assert!(!well && said.contains("constraint violation"), "{what}: {said}");
                assert!(types(&words(&manual.abort)).0, "{what}");
            });
            x.opens("main", Some(&work), what);
        }
        x.project.close().unwrap();
    }
}
