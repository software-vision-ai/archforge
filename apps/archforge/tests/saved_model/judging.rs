//! How Archforge judges the merges a branch comes from before it reads it: every way a bad merge
//! may come into a project, every way a branch is read, versions that come from many, copies whose
//! history was cut, reads that fail, and what is remembered.

use archforge_project::{Error, JudgingFault, fail_judging, judging_goes_well};

use super::crossed::{BY, Crossed, edited};
use super::merging::sorted;
use super::*;

/// The number of the rule the merges are judged by, as the file of what is remembered begins.
const RULE: &str = "2";

/// The commit `dolt --branch=… reset --hard` in the message `said` goes back to.
fn back(said: &str) -> &str {
    let after = said.split_once(" reset --hard ").unwrap_or_else(|| panic!("no way back: {said}")).1;
    after.lines().next().unwrap()
}

/// The merge the message `said` names.
pub(super) fn merge(said: &str) -> &str {
    let named = said.lines().find_map(|line| line.strip_prefix("That takes the branch back to before the merge ")?.strip_suffix('.'));
    named.unwrap_or_else(|| panic!("no merge is named: {said}"))
}

/// Goes every way Archforge has to what `branch` holds, and gives what each said; what `head`, its
/// newest version, holds is asked for in the last two.
fn ways(x: &Crossed, branch: &str) -> [(&'static str, Result<(), String>); 5] {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let name = |of: &str| SafeBranch::typed(&format!("{of} {}", MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).unwrap();
    let (p, schema) = (&x.project, &x.schema);
    let (at, head) = (SafeBranch::typed(branch).unwrap(), x.head(branch));
    p.set_current_branch(at.clone());
    let opened = p.prepare_model(schema).map_err(|e| e.to_string());
    // With work of its own, as when that came in while the project was open: the version the new branch starts at
    // is judged. Beside a merge that is not finished that is the one before it, which may be good when the merge
    // is what keeps the branch from being read.
    p.go_by_what_is_there().unwrap();
    let made = name("work");
    let from_work = p.create_branch_from_work(&made, Some(&x.first), schema).map(|_| ()).map_err(|e| e.to_string());
    match (&from_work, &opened) {
        (Ok(()), Ok(())) => {}
        (Ok(()), Err(why)) if why.contains("is not finished") => {
            let start = p.version_reader().read_model_on(schema, &made, &x.head(made.stored()));
            assert!(start.is_ok(), "a branch from the work starts at a bad version: {:?}", start.err());
        }
        (Err(said), Err(why)) => assert_eq!(said, &format!("CheckVersion failed: {why}")),
        _ => panic!("from work {from_work:?}, opened {opened:?}"),
    }
    p.set_current_branch(SafeBranch::default());
    let left_on = p.open_on_stored(branch, schema).map_err(|e| e.to_string());
    assert_eq!(p.current_branch().stored(), if left_on.is_ok() { branch } else { "main" });
    p.set_current_branch(SafeBranch::default());
    [
        ("opening on it", opened),
        ("opening where it was left", left_on),
        ("switching to it", p.check_branch(&at, schema).map(|_| ()).map_err(|e| e.to_string())),
        ("comparing with it", p.version_reader().read_model_on(schema, &at, &head).map(|_| ()).map_err(|e| e.to_string())),
        ("a branch from its version", p.create_branch(&name("version"), &head, schema).map(|_| ()).map_err(|e| e.to_string())),
    ]
}

/// The names of the branches there are.
fn branches(project: &Project) -> Vec<String> {
    working(project).query("SELECT name FROM dolt_branches ORDER BY name").unwrap()
}

/// Case 102: however a bad merge comes into a branch, no way reads the branch, each says how to go
/// back, to the branch's own version from before it, and nothing changes. Taken back, or given up
/// before it was finished, the branch is read by every way.
#[test]
fn a_bad_merge_is_refused_by_whatever_way_it_comes_in_and_whoever_reads_it() {
    let x = Crossed::new("Ways");
    let (one, main) = (x.head("one"), x.head("main"));
    let refused = |what: &str, branch: &str, to: &str| {
        let (before, there) = (state_of(&x.project, branch), branches(&x.project));
        assert_eq!(back(&x.refused(branch)), to, "{what}: the version to go back to");
        assert_eq!(x.before(merge(&x.refused(branch)))[0], to, "{what}: the merge taken back");
        for (way, said) in ways(&x, branch) {
            let said = said.expect_err(&format!("{what}: {way} reads it"));
            // A version is of every branch that comes from it, so its way back is the one of any of them.
            let right = way == "a branch from its version" || back(&said) == to;
            assert!(said.contains("had changed Loose.") && right, "{what}: {way} says {said}");
        }
        assert_eq!(branches(&x.project), there, "{what}: a branch was made");
        assert_eq!(state_of(&x.project, branch), before, "{what}: something changed");
    };
    let taken = |what: &str, branch: &str, rows: &rows::Rows| {
        x.has(branch, rows, what);
        for (way, said) in ways(&x, branch) {
            said.unwrap_or_else(|e| panic!("{what}: {way} does not read it: {e}"));
        }
    };
    taken("one side", "one", &x.later);
    taken("the other side", "other", &x.gone);

    x.branch("bad", "one");
    x.takes("bad", "other");
    refused("the merge itself", "bad", &one);
    let bad = x.head("bad");
    x.save("bad", &x.first);
    refused("a save on top", "bad", &one);
    assert_eq!(merge(&x.refused("bad")), bad);
    x.branch("forward", "main");
    x.on("forward", "CALL DOLT_MERGE('bad')");
    assert_eq!(x.head("forward"), x.head("bad"), "it only moved forward");
    refused("a fast-forward", "forward", &one);
    x.branch("aside", "main");
    x.save("aside", &edited(&x.schema, &x.first, &[("uml.class.add", json!({ "package": x.o["P"], "name": "Aside" }))], 1 << 42));
    let aside = x.head("aside");
    x.takes("bad", "aside");
    refused("a clean merge on top", "bad", &one);
    x.takes("aside", "forward");
    refused("merged into another branch", "aside", &aside);
    x.branch("from-it", "forward");
    refused("a branch made from it", "from-it", &one);

    x.on("forward", &format!("CALL DOLT_RESET('--hard', '{one}')"));
    taken("taken back", "forward", &x.later);
    x.on("forward", &format!("CALL DOLT_RESET('--hard', '{main}')"));
    taken("taken back further", "forward", &x.first);

    // A merge that is not finished: what stands on the branch is of no version yet, so its versions
    // can be read and the branch cannot.
    x.branch("open", "one");
    x.on("open", "CALL DOLT_MERGE('--no-commit', '--no-ff', 'other')");
    let before = state_of(&x.project, "open");
    assert!(matches!(x.judged("open"), Err(Error::MergeUnfinished { .. })), "{:?}", x.judged("open"));
    for (way, said) in &ways(&x, "open")[..3] {
        let said = said.as_ref().expect_err(way);
        let expected = "a merge in it is not finished. Finish it, or give it up with this command in the project's database folder:\n\
                        dolt --branch=open merge --abort";
        assert!(said.contains(expected), "{way} says {said}");
    }
    assert_eq!(state_of(&x.project, "open"), before, "the unfinished merge changed");
    x.on("open", "CALL DOLT_MERGE('--abort')");
    taken("given up", "open", &x.later);
    x.project.close().unwrap();
}

/// A branch that comes from a bad merge has another one on it that is not finished. The way back ends in a
/// reset, which would throw that one away. So whatever reads the branch or a version of it says to finish
/// or give up that one first, by the branch's name, and gives no way back. Another branch at the same
/// version has its own way back all the while, and once the merge is given up so has the first.
#[test]
fn no_way_back_is_given_while_a_merge_on_the_branch_is_not_finished() {
    let x = Crossed::new("Not finished");
    let one = x.head("one");
    x.branch("bad", "one");
    x.takes("bad", "other");
    let bad = x.head("bad");
    x.adds("main", "Aside", 1 << 42);
    x.on("bad", "CALL DOLT_MERGE('--no-commit', '--no-ff', 'main')");
    let before = state_of(&x.project, "bad");
    for (way, said) in ways(&x, "bad") {
        let said = said.expect_err(way);
        assert!(said.contains("a merge in it is not finished.") && said.contains("\ndolt --branch=bad merge --abort"), "{way} says {said}");
        assert!(!said.contains("reset"), "{way} says {said}");
    }
    x.branch("also", "bad");
    let version = |on: &str| {
        let read = x.project.version_reader().read_model_on(&x.schema, &SafeBranch::typed(on).unwrap(), &bad);
        read.expect_err("a version of a bad merge").to_string()
    };
    let said = version("also");
    assert!(said.contains(&format!("\ndolt --branch=also reset --hard {one}\n")), "{said}");
    assert!(version("bad").contains("\ndolt --branch=bad merge --abort"), "{}", version("bad"));
    assert_eq!(state_of(&x.project, "bad"), before, "the unfinished merge changed");
    x.on("bad", "CALL DOLT_MERGE('--abort')");
    for said in [x.refused("bad"), version("bad")] {
        assert_eq!(back(&said), one, "{said}");
    }
    x.project.close().unwrap();
}

/// The project's settings are judged as the model is. Two branches crossed over the project's name, which
/// one had taken out and the other changed, and one has the old name by now. Only by hand, as Archforge
/// never takes a setting out; where both change one, Dolt refuses the merge itself.
#[test]
fn a_clash_over_the_projects_settings_is_refused_and_named() {
    let x = Crossed::new("Settings");
    let first = x.head("main");
    let save = |branch: &str, edit: &str| {
        x.on(branch, edit);
        x.on(branch, &format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'By hand')"));
    };
    let old = format!("REPLACE INTO settings SELECT * FROM settings AS OF '{first}' WHERE `key` = 'name'");
    let edits = ["DELETE FROM settings WHERE `key` = 'name'", "UPDATE settings SET `value` = 'Two' WHERE `key` = 'name'"];
    for (branch, edit) in ["first", "second"].into_iter().zip(edits) {
        x.branch(branch, "main");
        save(branch, edit);
        x.branch(&format!("{branch}-named"), branch);
        save(branch, &old);
    }
    x.takes("first", "second-named");
    x.takes("second", "first-named");
    save("first", &old);
    let mut by_archforge = 0;
    for (into, from) in [("first", "second"), ("second", "first")] {
        let copy = format!("{into}-takes");
        x.branch(&copy, into);
        if super::crossed::takes(&x.project, &copy, from).is_ok() {
            by_archforge += 1;
            let said = x.refused(&copy);
            assert!(said.contains("both had changed the project's settings."), "{said}");
            assert_eq!(back(&said), x.head(into));
        }
    }
    assert!(by_archforge > 0, "Dolt refused both, so nothing was judged");
    x.project.close().unwrap();
}

/// Makes branches named `{name}-0` and on from the newest version of `main`, one for each of `clash`:
/// it saves that and goes back to what `main` has. What it saved stays on `{name}-0-saved` and on. The
/// branches from the number `first` on then take what every other had saved.
fn crossed_by_all(x: &Crossed, name: &str, clash: &[rows::Rows], first: usize) {
    let all: Vec<String> = (0..clash.len()).map(|n| format!("{name}-{n}")).collect();
    for (branch, clash) in all.iter().zip(clash) {
        x.branch(branch, "main");
        x.save(branch, clash);
        x.branch(&format!("{branch}-saved"), branch);
        x.save(branch, &x.first);
    }
    for into in &all[first..] {
        all.iter().filter(|from| *from != into).for_each(|from| x.takes(into, &format!("{from}-saved")));
    }
}

/// How many newest versions both `one` and `other` come from.
fn common(x: &Crossed, one: &str, other: &str) -> usize {
    let query = format!("SELECT COUNT(*) FROM DOLT_MERGE_BASES('{}', '{}')", x.head(one), x.head(other));
    working(&x.project).query_first(query).unwrap().unwrap()
}

/// Of more than two common versions each two are merged, and so are common versions that come from
/// several themselves. Where nothing clashes among them the merge is taken; where something does, it is
/// taken when both sides have that alike and refused when they do not.
#[test]
fn a_merge_with_many_common_versions_is_worked_out_from_all_of_them() {
    let x = Crossed::new("Many");
    let class = |name: &str, n: u64| edited(&x.schema, &x.first, &[("uml.class.add", json!({ "package": x.o["P"], "name": name }))], n << 42);
    let changed = edited(&x.schema, &x.first, &[("uml.class.set", json!({ "class": x.o["Loose"], "abstract": true }))], 1 << 45);
    // Three that do not clash.
    crossed_by_all(&x, "calm", &[class("C0", 1), class("C1", 2), class("C2", 3)], 0);
    assert_eq!(common(&x, "calm-0", "calm-1"), 3);
    // Each has taken back what it had made itself and has what the two others made.
    let made = |of: &str| {
        let names = "SELECT GROUP_CONCAT(name ORDER BY name) FROM uml_class WHERE name IN ('C0', 'C1', 'C2')";
        x.project.first_on_branch(of, names).unwrap()
    };
    assert_eq!(["calm-0", "calm-1"].map(made), ["C1,C2", "C0,C2"]);
    x.takes("calm-0", "calm-1");
    let looked = x.judged("calm-0").unwrap();
    assert_eq!((looked.several, looked.clashing), (1, 0), "{looked:?}");
    assert_eq!(made("calm-0"), "C2", "what either took back is gone");
    // Three of which the last two clash.
    crossed_by_all(&x, "loud", &[class("L0", 4), x.gone.clone(), changed.clone()], 1);
    assert_eq!(common(&x, "loud-1", "loud-2"), 3);
    x.save("loud-1", &x.first);
    x.branch("alike", "loud-1");
    x.branch("apart", "loud-1");
    x.save("loud-2", &x.first);
    x.takes("alike", "loud-2");
    let looked = x.judged("alike").unwrap();
    assert_eq!((looked.several, looked.clashing), (1, 1), "{looked:?}");
    x.save("loud-2", &x.gone);
    x.takes("apart", "loud-2");
    assert!(x.refused("apart").contains("had changed Loose."), "{}", x.refused("apart"));

    // Two that crossed twice, so that the two versions they come from come from two themselves: over
    // Loose and then over Moves, or over nothing.
    for (name, clashes) in [("deep", true), ("still", false)] {
        crossed_by_all(&x, name, &if clashes { [x.gone.clone(), changed.clone()] } else { [class("D0", 5), class("D1", 6)] }, 0);
        let [one, other] = [0, 1].map(|n| format!("{name}-{n}"));
        let moves = json!({ "ids": [x.o["Moves"]] });
        let second = [("element.remove", moves), ("uml.class.set", json!({ "class": x.o["Moves"], "abstract": true }))];
        let mut has = Vec::new();
        for (n, (branch, clash)) in [&one, &other].into_iter().zip(second).enumerate() {
            // Something of its own, so that neither only moves forward to the other.
            let own = class(&format!("Own{n}"), 7 + n as u64);
            let marked = if clashes { edited(&x.schema, &own, &[clash], 1 << 46) } else { class(&format!("Owned{n}"), 9 + n as u64) };
            x.save(branch, &marked);
            x.branch(&format!("{branch}-mark"), branch);
            x.save(branch, &own);
            has.push(own);
        }
        x.takes(&one, &format!("{other}-mark"));
        x.takes(&other, &format!("{one}-mark"));
        assert_eq!(common(&x, &one, &other), 2, "{name}");
        assert_eq!(common(&x, &format!("{one}-mark"), &format!("{other}-mark")), 2, "{name}: and these have two");
        x.save(&one, &has[0]);
        x.branch(&format!("{name}-alike"), &one);
        x.save(&other, &has[1]);
        x.takes(&format!("{name}-alike"), &other);
        let looked = x.judged(&format!("{name}-alike")).unwrap();
        assert_eq!((looked.several, looked.clashing), (3, if clashes { 3 } else { 0 }), "{name}: {looked:?}");
        if clashes {
            x.save(&other, &edited(&x.schema, &has[1], &[("element.remove", json!({ "ids": [x.o["Moves"]] }))], 1 << 46));
            x.takes(&one, &other);
            let said = x.refused(&one);
            assert!(said.contains("had changed Moves") && !said.contains("Loose"), "{said}");
        }
    }
    x.project.close().unwrap();
}

/// Three branches take one another round after round, so any two come from the three of the round before,
/// and each two of those from the three before them, by twice as many ways every round. What three come to
/// is worked out once. A bad merge on top is still refused, and a good one taken.
#[test]
fn versions_that_branches_come_from_by_many_ways_are_worked_out_once() {
    let x = Crossed::new("Rounds");
    for (n, from) in (0..3).zip(42..) {
        x.branch(&format!("0-{n}"), "main");
        x.adds(&format!("0-{n}"), &format!("Of {n}"), 1 << from);
    }
    const ROUNDS: usize = 5;
    for round in 1..=ROUNDS {
        for n in 0..3 {
            let [own, next, last] = [0, 1, 2].map(|k| format!("{}-{}", round - 1, (n + k) % 3));
            let into = format!("{round}-{n}");
            x.branch(&into, &own);
            x.takes(&into, &next);
            x.takes(&into, &last);
        }
    }
    let [one, other] = [0, 1].map(|n| format!("{ROUNDS}-{n}"));
    assert_eq!(common(&x, &one, &other), 3);
    let looked = x.judged(&one).unwrap();
    // Its own two of the last round, and all six of each before that but the first, where two come from one.
    assert_eq!((looked.several, looked.clashing), (2 + 6 * (ROUNDS - 2), 0), "{looked:?}");
    assert_eq!(looked.folded, 4 * (ROUNDS - 1), "the three of each round but the last, and each two of them, once: {looked:?}");

    x.branch("good", &one);
    x.takes("good", &other);
    x.judged("good").unwrap();
    x.branch("bad", &one);
    x.on("bad", &format!("CALL DOLT_MERGE({BY}, '--no-ff', '--no-commit', '{other}')"));
    x.on("bad", "UPDATE uml_class SET name = 'Lost' WHERE name = 'Loose'");
    x.on("bad", &format!("CALL DOLT_COMMIT({BY}, '-a', '-m', 'Merged')"));
    assert!(x.refused("bad").contains("had changed Loose."), "{}", x.refused("bad"));
    x.project.close().unwrap();
}

/// Commits what the three `branches` hold again and again, each time by another message, until the names
/// of three of these versions, one of each branch, have stood in every one of the six orders. Gives a
/// branch at each of the three for every order. The first branch's versions are the oldest and the last
/// one's the newest, whatever their names, as Dolt goes by that.
fn in_every_order(x: &Crossed, branches: [&str; 3]) -> Vec<[String; 3]> {
    let mut made: [Vec<(String, String)>; 3] = Default::default();
    let mut orders = BTreeMap::new();
    for n in 0.. {
        for (at, (branch, made)) in branches.iter().zip(&mut made).enumerate() {
            let date = format!("2040-01-0{}T00:00:00", at + 1);
            x.on(branch, &format!("CALL DOLT_COMMIT({BY}, '--amend', '--date', '{date}', '-m', 'Version {n}')"));
            let name = format!("{branch}-{n}");
            x.branch(&name, branch);
            made.push((x.head(&name), name));
        }
        for a in &made[0] {
            for b in &made[1] {
                for c in &made[2] {
                    let order = [a.0 < b.0, a.0 < c.0, b.0 < c.0];
                    orders.entry(order).or_insert_with(|| [a, b, c].map(|(_, name)| name.clone()));
                }
            }
        }
        if orders.len() == 6 {
            break;
        }
    }
    orders.into_values().collect()
}

/// Merges `from` into a copy of `into`; what Archforge says to it when Dolt takes it, and none when Dolt
/// refuses it. Neither refusal changes anything.
fn copy_takes(x: &Crossed, into: &str, from: &str) -> Option<Result<rows::Rows, String>> {
    let copy = format!("{into}-takes-{from}");
    x.branch(&copy, into);
    let as_it_is = || [&copy, into, from].map(|branch| state_of(&x.project, branch));
    let before = as_it_is();
    if super::crossed::takes(&x.project, &copy, from).is_err() {
        assert!(as_it_is() == before, "the refused merge of {from} into {into} changed something");
        return None;
    }
    let made = as_it_is();
    let judged = x.judged(&copy);
    assert!(as_it_is() == made && made[1..] == before[1..], "the judging of {from} into {into} changed something");
    Some(match judged {
        Ok(looked) => {
            assert_eq!(looked.several, 1, "{copy}: {looked:?}");
            Ok(rows_on(&x.project, &x.schema, &copy))
        }
        Err(Error::BadMerge { why }) => Err(why),
        Err(e) => panic!("{copy}: {e}"),
    })
}

/// Case 121: a clash of two of three common versions is not hidden by the third, whatever their names.
/// One changed a view's text and what it is kept as, the two others came from one that changed the text
/// alone and changed it back and once more. Merged one after the other the first two make what the third
/// then changes without a clash, and the outcome is what one side has by now: so its work on the view
/// would count as none, and the other side's removal be taken.
#[test]
fn a_clash_of_two_of_three_common_versions_is_seen_whatever_their_names() {
    let mut x = Crossed::new("Three");
    let mut s = archforge_notations::NOTATIONS.session_from_rows(&x.first, ids(1 << 42)).unwrap();
    let view = made(&mut s, &("er.view.add", json!({ "schema": x.o["shop"], "name": "seen", "query": "SELECT 0" })));
    x.first = rows_of(s.doc(), &x.schema);
    x.save("main", &x.first);
    let set = |rows: &rows::Rows, query: &str, kept: bool| {
        edited(&x.schema, rows, &[("er.view.set", json!({ "view": view, "name": "seen", "query": query, "materialized": kept }))], 1 << 43)
    };
    let then = set(&x.first, "SELECT 1", false);
    x.branch("then", "main");
    x.save("then", &then);
    let further = set(&then, "SELECT 2", false);
    for (name, from, rows) in
        [("a", "main", set(&x.first, "SELECT 1", true)), ("b", "then", set(&then, "SELECT 0", false)), ("c", "then", further.clone())]
    {
        x.branch(name, from);
        x.save(name, &rows);
    }
    let mut by_archforge = 0;
    for (n, [a, b, c]) in in_every_order(&x, ["a", "b", "c"]).iter().enumerate() {
        let [changes, removes] = ["changes", "removes"].map(|name| format!("{name}-{n}"));
        for name in [&changes, &removes] {
            x.branch(name, c);
            x.save(name, &set(&further, "SELECT 0", false));
            x.takes(name, a);
            x.takes(name, b);
        }
        let has = rows_on(&x.project, &x.schema, &changes);
        x.save(&changes, &set(&has, "SELECT 2", true));
        x.save(&removes, &edited(&x.schema, &has, &[("er.view.remove", json!({ "view": view }))], 1 << 44));
        assert_eq!(common(&x, &changes, &removes), 3);
        for (into, from) in [(&changes, &removes), (&removes, &changes)] {
            if let Some(said) = copy_takes(&x, into, from) {
                by_archforge += 1;
                let said = said.map(|_| ()).expect_err("the view was changed on one side and is gone without a word");
                assert!(said.contains("had changed seen."), "{said}");
            }
        }
    }
    assert!(by_archforge > 0, "Dolt refused all of them, so nothing was judged");
    x.project.close().unwrap();
}

/// Cases 122 and 123: three common versions that each changed another element have one state, and what
/// either side does since is taken, with all three changes there. Where two of them changed different
/// parts of one element it has none: the merge is taken while both sides have that element alike and
/// refused once one has changed it further. So it is whatever the names of the versions.
#[test]
fn three_common_versions_have_one_state_where_one_of_them_has_the_last_word() {
    let x = Crossed::new("Last word");
    let of = |rows: &rows::Rows, edit: Edit, n: u64| edited(&x.schema, rows, &[edit], n << 42);
    let set = |class: &str, what: &str, to: Json| {
        let mut p = json!({ "class": x.o[class] });
        p[what] = to;
        ("uml.class.set", p)
    };
    let renamed = |class: &str, to: &str| ("uml.class.rename", json!({ "class": x.o[class], "name": to }));
    let class = |name: &str| ("uml.class.add", json!({ "package": x.o[if name == "Theirs" { "Q" } else { "P" }], "name": name }));
    for (what, second, apart) in [("apart", renamed("Moves", "Moved"), true), ("one", renamed("Loose", "Tight"), false)] {
        let names = ["a", "b", "c"].map(|name| format!("{what}-{name}"));
        for (name, edit) in names.iter().zip([set("Loose", "abstract", json!(true)), second.clone(), class("Third")]) {
            x.branch(name, "main");
            x.save(name, &of(&x.first, edit, 1));
        }
        let wanted = [set("Loose", "abstract", json!(true)), second.clone(), class("Third")];
        for (n, versions) in in_every_order(&x, names.each_ref().map(String::as_str)).iter().enumerate() {
            let [one, other] = ["one", "other"].map(|name| format!("{what}-{name}-{n}"));
            for name in [&one, &other] {
                x.branch(name, "main");
                versions.iter().for_each(|version| x.takes(name, version));
            }
            let has = rows_on(&x.project, &x.schema, &one);
            assert!(
                sorted(&has) == sorted(&wanted.iter().fold(x.first.clone(), |rows, edit| of(&rows, edit.clone(), 1))),
                "{what}: each has all three"
            );
            x.save(&one, &of(&has, class("Mine"), 2));
            x.save(&other, &of(&has, class("Theirs"), 3));
            assert_eq!(common(&x, &one, &other), 3);
            let both = |mine: Edit| sorted(&of(&of(&has, mine, 2), class("Theirs"), 3));
            for (into, from) in [(&one, &other), (&other, &one)] {
                let taken = copy_takes(&x, into, from).expect("Dolt takes it").unwrap_or_else(|e| panic!("{what} {n}: {e}"));
                assert!(sorted(&taken) == both(class("Mine")), "{what} {n}: another result");
            }
            // Now the element at stake.
            let further = format!("{what}-further-{n}");
            x.branch(&further, &one);
            let mine = rows_on(&x.project, &x.schema, &one);
            x.save(&further, &of(&mine, set("Loose", "abstract", json!(false)), 4));
            for (into, from) in [(&further, &other), (&other, &further)] {
                match copy_takes(&x, into, from).expect("Dolt takes it") {
                    Ok(taken) if apart => {
                        let wanted = of(&of(&of(&has, class("Mine"), 2), set("Loose", "abstract", json!(false)), 4), class("Theirs"), 3);
                        assert!(sorted(&taken) == sorted(&wanted), "{what} {n}: another result");
                    }
                    Err(said) if !apart => assert!(said.contains("had changed Tight."), "{said}"),
                    Ok(_) => panic!("{what} {n}: taken, though no version says what the class was"),
                    Err(said) => panic!("{what} {n}: {said}"),
                }
            }
        }
    }
    x.project.close().unwrap();
}

/// A merge whose versions hold other columns than this Archforge's, or a table of the person's own,
/// cannot be worked out again and is refused, though the branch has the right tables by now.
#[test]
fn a_merge_that_cannot_be_worked_out_is_refused() {
    for (n, (change, back_again, why)) in [
        ("ALTER TABLE uml_class ADD COLUMN extra INT", "ALTER TABLE uml_class DROP COLUMN extra", "the table uml_class has other columns"),
        ("CREATE TABLE notes (id INT PRIMARY KEY)", "DROP TABLE notes", "the table notes is not one of this Archforge's"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = Crossed::new(&format!("Shape {n}"));
        x.save("one", &x.gone);
        let commit = format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'By hand')");
        x.on("one", change);
        x.on("one", &commit);
        let one = x.head("one");
        x.takes("one", "other");
        x.on("one", back_again);
        x.on("one", &commit);
        let said = x.refused("one");
        assert!(said.contains("a merge in it cannot be worked out again, as ") && said.contains(why), "{said}");
        assert_eq!(back(&said), one, "{said}");
        x.project.close().unwrap();
    }
}

/// A table that only one of the two sides has is compared with no other, and is refused all the same
/// when it has a column too many: Archforge could not read it either.
#[test]
fn a_table_only_one_side_has_is_refused_with_a_column_too_many() {
    let x = Crossed::new("One side");
    let class = |name: &str, n: u64| edited(&x.schema, &x.first, &[("uml.class.add", json!({ "package": x.o["P"], "name": name }))], n << 42);
    crossed_by_all(&x, "calm", &[class("C0", 1), class("C1", 2)], 0);
    let has = rows_on(&x.project, &x.schema, "calm-0");
    x.save("calm-0", &edited(&x.schema, &has, &[("er.sequence.add", json!({ "schema": x.o["shop"], "name": "seq" }))], 1 << 45));
    x.branch("as-made", "calm-0");
    x.takes("as-made", "calm-1");
    assert_eq!(x.judged("as-made").unwrap().several, 1);
    x.on("calm-0", "ALTER TABLE er_sequence ADD COLUMN extra INT");
    x.on("calm-0", &format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'By hand')"));
    let before = x.head("calm-0");
    x.takes("calm-0", "calm-1");
    let said = x.refused("calm-0");
    assert!(said.contains("cannot be worked out again, as the table er_sequence has other columns"), "{said}");
    assert_eq!(back(&said), before, "{said}");
    x.project.close().unwrap();
}

/// A view the person made in the project's database is no table of the model: Dolt lists it with every
/// version, also with those that never had it. A good merge stays good, with the view committed or not,
/// and a bad one stays bad.
#[test]
fn a_view_of_the_persons_own_changes_nothing_in_the_judging() {
    let x = Crossed::new("View");
    let class = |name: &str, n: u64| edited(&x.schema, &x.first, &[("uml.class.add", json!({ "package": x.o["P"], "name": name }))], n << 42);
    crossed_by_all(&x, "calm", &[class("C0", 1), class("C1", 2)], 0);
    x.takes("calm-0", "calm-1");
    x.takes("one", "other");
    let memory = x.project.path().join("judged");
    let looked = x.judged("calm-0").unwrap();
    assert_eq!(looked.several, 1);
    for (how, sql) in [
        ("there", "CREATE VIEW v_report AS SELECT name FROM uml_class".to_string()),
        ("committed", format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'A view')")),
    ] {
        for branch in ["calm-0", "one"] {
            x.on(branch, &sql);
        }
        std::fs::remove_file(&memory).unwrap();
        let now = x.judged("calm-0").unwrap_or_else(|e| panic!("{how}: {e}"));
        assert_eq!(now.several, 1, "{how}");
        assert!(x.refused("one").contains("had changed Loose."), "{how}: {}", x.refused("one"));
        x.project.check_branch(&SafeBranch::found("calm-0").unwrap(), &x.schema).unwrap_or_else(|e| panic!("{how}: {e}"));
    }
    x.project.close().unwrap();
}

/// The read to fail after the one that came after `well` good ones: each of the first, which look at the
/// history, and then some of those of the tables, which are many and alike. With `EVERY_READ` set, each.
fn next_read(well: usize) -> usize {
    if well < 8 || std::env::var_os("EVERY_READ").is_some() { well + 1 } else { well + 53 }
}

/// Runs Dolt's command line in `dir` with settings of its own; the answer and what it wrote.
pub(super) fn typed(env: &Env, dir: &Path, args: &[&str]) -> (bool, String) {
    let home = Home::prepare(&env.base.join("typed")).unwrap();
    let mut command = Command::new(env.dolt.path());
    command.current_dir(dir).args(args).env("DOLT_ROOT_PATH", home.path()).env("DOLT_DISABLE_EVENT_FLUSH", "true");
    let out = command.stdin(Stdio::null()).output().unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// [`typed`], which must go well.
pub(super) fn dolt(env: &Env, dir: &Path, args: &[&str]) {
    let (well, said) = typed(env, dir, args);
    assert!(well, "dolt {}: {said}", args.join(" "));
}

/// The folder `from` with all it holds, copied to `to`, but for `but` at its top.
pub(super) fn copied(from: &Path, to: &Path, but: &str) {
    std::fs::create_dir(to).unwrap();
    std::fs::set_permissions(to, std::fs::metadata(from).unwrap().permissions()).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap).filter(|entry| entry.file_name() != but) {
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() { copied(&entry.path(), &to, "") } else { _ = std::fs::copy(entry.path(), to).unwrap() }
    }
}

/// The depth a clone of `branch` needs to have every version it comes from: how far the farthest is,
/// each by its shortest way.
fn depth(project: &Project, branch: &str) -> usize {
    let head = project.head_of(branch).unwrap();
    let log: Vec<(String, Option<String>)> =
        working(project).query(format!("SELECT commit_hash, parents FROM DOLT_LOG('{head}', '--parents')")).unwrap();
    let parents: BTreeMap<&str, &str> = log.iter().map(|(commit, parents)| (&commit[..], parents.as_deref().unwrap_or_default())).collect();
    let (mut seen, mut now) = (BTreeSet::from([&head[..]]), vec![&head[..]]);
    let mut depth = 0;
    while !now.is_empty() {
        now = now.iter().flat_map(|commit| parents[commit].split(',').map(str::trim)).filter(|p| !p.is_empty() && seen.insert(p)).collect();
        depth += 1;
    }
    assert_eq!(seen.len(), log.len());
    depth
}

/// What a copy says of itself: good, a bad merge, or that its history was cut. Anything else fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Says {
    Taken,
    Bad,
    Cut,
}

fn says(project: &Project, schema: &ModelSchema, what: &str) -> Says {
    match judged(project, schema, "main") {
        Ok(_) => Says::Taken,
        Err(Error::BadMerge { .. }) => Says::Bad,
        Err(e @ Error::HistoryCut) => {
            assert_eq!(e.to_string(), "its history was cut, so its merges cannot be checked. Make a full copy with `dolt clone`.");
            Says::Cut
        }
        Err(e) => panic!("{what}: {e}"),
    }
}

/// Copies made with `dolt clone --depth`, at every depth, of a branch with a bad merge and of one with
/// a good merge, both with a save on top, with everything that could be remembered in them: nothing,
/// one version alone, both sides of the merge without the merge, and all that is good. A cut copy is
/// refused as such unless its newest version was judged with its whole history. It never calls the
/// good merge bad and never takes the bad one. Read after read is made to fail in them as well, in each
/// way, and says the same or that the history was cut.
#[test]
fn a_copy_whose_history_was_cut_says_so() {
    let x = Crossed::new("Cut");
    // A good merge of two branches that crossed: by then both have Loose as it was at first.
    x.branch("bad", "one");
    x.branch("good", "one");
    x.branch("side", "other");
    x.save("side", &x.first);
    x.takes("bad", "other");
    x.takes("good", "side");
    let judged = x.judged("good").unwrap();
    assert_eq!((judged.several, judged.clashing), (1, 1), "{judged:?}");
    x.refused("bad");
    let good_ones: Vec<String> = ["one", "other", "side", "good"].iter().map(|b| x.head(b)).collect();
    for branch in ["bad", "good"] {
        x.save(branch, &x.first);
        x.save(branch, &x.later);
    }
    let whole = x.judged("good").unwrap();
    let everything: Vec<String> = {
        let bad: String =
            working(&x.project).query_first(format!("SELECT parents FROM DOLT_LOG('{}', '--parents')", x.head("bad"))).unwrap().unwrap();
        let query = |b: &str| format!("SELECT commit_hash FROM DOLT_LOG('{}')", x.head(b));
        let mut all: Vec<String> = ["good", "one", "other"].iter().flat_map(|b| working(&x.project).query::<String, _>(query(b)).unwrap()).collect();
        assert!(!all.contains(&bad) && whole.versions > 0);
        all.sort();
        all.dedup();
        all
    };
    let deepest = ["bad", "good"].map(|branch| depth(&x.project, branch));
    let newest = ["bad", "good"].map(|branch| x.head(branch));
    let (path, opts) = (x.project.path().to_path_buf(), x.env.opts());
    let Crossed { project, schema, env, .. } = x;
    project.close().unwrap();
    let mut seen: BTreeMap<(&str, Says), usize> = BTreeMap::new();
    for ((branch, deepest), newest) in ["bad", "good"].into_iter().zip(deepest).zip(newest) {
        let from = env.base.join(format!("remote {branch}"));
        std::fs::create_dir(&from).unwrap();
        let url = format!("file://{}", from.display());
        dolt(&env, &path.join("project"), &["remote", "add", branch, &url]);
        dolt(&env, &path.join("project"), &["push", branch, &format!("{branch}:main")]);
        let depths: Vec<Option<usize>> = (1..=deepest + 1).map(Some).chain([None]).collect();
        for depth in depths {
            let what = format!("{branch} at {depth:?} of {deepest}");
            let copy = env.base.join(format!("Copy of {branch} {}.archforge", depth.unwrap_or(0)));
            copied(&path, &copy, "project");
            _ = std::fs::remove_file(copy.join("judged"));
            let deep = depth.unwrap_or(0).to_string();
            let args: Vec<&str> =
                ["clone"].into_iter().chain(depth.map(|_| ["--depth", &deep]).into_iter().flatten()).chain([&url[..], "project"]).collect();
            dolt(&env, &copy, &args);
            let project = Project::open(&env.dolt, &opts, &copy).unwrap();
            let is_whole = depth.is_none_or(|depth| depth >= deepest);
            let right = if branch == "good" { Says::Taken } else { Says::Bad };
            let remembered = |commits: &[String]| {
                let text = format!("{RULE}\n{}\n", commits.join("\n"));
                std::fs::write(copy.join("judged"), if commits.is_empty() { "" } else { &text }).unwrap();
            };
            let mut sets: Vec<Vec<String>> =
                vec![vec![], good_ones[..2].to_vec(), vec![good_ones[0].clone(), good_ones[2].clone()], good_ones.clone()];
            sets.push(everything.iter().take(64).cloned().collect());
            sets.extend(everything.iter().map(|commit| vec![commit.clone()]));
            for set in &sets {
                remembered(set);
                let said = says(&project, &schema, &format!("{what}, {set:?} remembered"));
                *seen.entry((branch, said)).or_default() += 1;
                let known = branch == "good" && set.contains(&newest);
                let allowed = if is_whole || known { vec![right] } else { vec![right, Says::Cut] };
                assert!(allowed.contains(&said), "{what}, {set:?} remembered: {said:?}");
                if set.is_empty() && !is_whole {
                    assert_eq!(said, Says::Cut, "{what}, nothing remembered");
                }
                if branch == "bad" {
                    let now = std::fs::read_to_string(copy.join("judged")).unwrap();
                    assert!(!now.contains(&newest), "{what}: the bad branch is remembered as good");
                }
            }
            // A read that fails in a cut copy is the cut history's, whatever is remembered. An answer may
            // be empty anyway, and then it is no failure.
            if !is_whole && depth.is_some_and(|depth| depth % 3 == 1 || std::env::var_os("EVERY_READ").is_some()) {
                for set in &sets[..3] {
                    for fault in [JudgingFault::Refused, JudgingFault::Lost, JudgingFault::Empty] {
                        let mut well = 0;
                        loop {
                            remembered(set);
                            fail_judging(&copy, well, fault);
                            let case = format!("{what}, {set:?} remembered, read {well} {fault:?}");
                            let said = says(&project, &schema, &case);
                            if judging_goes_well(&copy) {
                                break;
                            }
                            assert!(said == Says::Cut || said == right && fault == JudgingFault::Empty, "{case}: {said:?}");
                            well = next_read(well);
                        }
                    }
                }
            }
            project.close().unwrap();
        }
    }
    for of in [("bad", Says::Bad), ("bad", Says::Cut), ("good", Says::Taken), ("good", Says::Cut)] {
        assert!(seen.contains_key(&of), "{of:?} never happened: {seen:?}");
    }
}

/// Each read of the judging fails in turn, refused, with the connection lost or with an empty answer, in
/// a project with its whole history, on a good merge and on a bad one. The branch is not read, the
/// reason is the read's own and gives no command, the merge is not called bad, and nothing is
/// remembered. Once the read works again, the answer is the right one.
#[test]
fn a_read_that_fails_says_nothing_of_the_merge() {
    let x = Crossed::new("Reads");
    x.branch("good", "one");
    x.branch("side", "other");
    x.save("side", &x.first);
    x.takes("good", "side");
    x.takes("one", "other");
    let memory = x.project.path().join("judged");
    let mut failed = BTreeMap::new();
    for branch in ["good", "one"] {
        for fault in [JudgingFault::Refused, JudgingFault::Lost, JudgingFault::Empty] {
            let mut well = 0;
            loop {
                _ = std::fs::remove_file(&memory);
                fail_judging(x.project.path(), well, fault);
                let said = x.judged(branch);
                if judging_goes_well(x.project.path()) {
                    assert!(well > 10, "{branch} {fault:?}: only {well} reads");
                    break;
                }
                let case = format!("{branch}, read {well} {fault:?}");
                match said {
                    Err(Error::MergesUnchecked { why }) => {
                        let said = Error::MergesUnchecked { why: why.clone() }.to_string();
                        assert!(!why.is_empty() && said.contains(&why) && said.contains("could not be checked"), "{case}: {said}");
                        // Of several words each: a version's name can hold "cut", and a lost connection may
                        // have been "reset by peer".
                        let of_the_merge = ["dolt ", "reset --hard", "lost something", "history was cut"];
                        assert!(!of_the_merge.iter().any(|words| said.contains(words)), "{case}: {said}");
                        assert!(!memory.exists(), "{case}: something is remembered");
                        *failed.entry((branch, format!("{fault:?}"))).or_insert(0) += 1;
                    }
                    // A table without a row, and a list that has none, read as empty either way.
                    Ok(_) if fault == JudgingFault::Empty && branch == "good" => {}
                    Err(Error::BadMerge { .. }) if fault == JudgingFault::Empty && branch == "one" => {}
                    other => panic!("{case}: {other:?}"),
                }
                let again = x.judged(branch);
                assert_eq!(again.is_ok(), branch == "good", "{case}, and once it works again: {again:?}");
                well = next_read(well);
            }
        }
    }
    assert_eq!(failed.len(), 6, "{failed:?}");
    // On opening too: refused, and opened once the read works.
    _ = std::fs::remove_file(&memory);
    x.project.set_current_branch(SafeBranch::typed("good").unwrap());
    fail_judging(x.project.path(), 3, JudgingFault::Lost);
    assert!(matches!(x.project.prepare_model(&x.schema), Err(Error::MergesUnchecked { .. })));
    x.project.prepare_model(&x.schema).unwrap();
    assert!(memory.exists());
    x.project.close().unwrap();
}

/// What is remembered only saves time. Lost, damaged, of another rule, a link, or naming a version that
/// is gone, it changes no answer; nor does it with more branches than it remembers.
#[test]
fn what_is_remembered_changes_no_answer() {
    let x = Crossed::new("Memory");
    x.branch("good", "one");
    x.branch("side", "other");
    x.save("side", &x.first);
    x.takes("good", "side");
    x.branch("bad", "one");
    x.takes("bad", "other");
    let memory = x.project.path().join("judged");
    std::fs::remove_file(&memory).unwrap();
    let looked = x.judged("good").unwrap();
    assert!(looked.versions > 10 && looked.several == 1, "{looked:?}");
    assert_eq!(x.judged("good").unwrap().versions, 0, "remembered");
    let whole = std::fs::read_to_string(&memory).unwrap();
    assert!(whole.starts_with(&format!("{RULE}\n")) && whole.contains(&x.head("good")), "{whole}");
    let gone = {
        x.branch("passing", "main");
        x.save("passing", &x.later);
        let gone = x.head("passing");
        x.on("main", "CALL DOLT_BRANCH('-D', 'passing')");
        x.on("main", "CALL DOLT_GC('--full')");
        gone
    };
    let bad = x.head("bad");
    let texts = [
        ("cut short", whole[..whole.len() - 5].to_string()),
        ("empty", String::new()),
        ("no text", "\u{0}\u{1}\u{2}".repeat(3000)),
        ("of the rule before", whole.replacen(RULE, "1", 1)),
        ("a version that was never there", format!("{RULE}\n{}\n", "0".repeat(32))),
        ("a version that is gone", format!("{RULE}\n{gone}\n")),
        ("something that ends the query", format!("{RULE}\n') OR ('a'='a\n")),
    ];
    let right = |what: &str| {
        x.has("good", &x.later, what);
        assert!(x.refused("bad").contains("had changed Loose."), "{what}");
        assert!(!std::fs::read_to_string(&memory).unwrap().contains(&bad), "{what}: the bad one is remembered");
    };
    for (what, text) in &texts {
        std::fs::write(&memory, text).unwrap();
        assert_eq!(x.judged("good").unwrap(), looked, "{what}: all of it is looked at again");
        std::fs::write(&memory, text).unwrap();
        right(what);
    }
    std::fs::remove_file(&memory).unwrap();
    right("lost");
    // A link is not followed, and what it points at stays.
    let elsewhere = x.env.base.join("elsewhere");
    std::fs::write(&elsewhere, &whole).unwrap();
    std::fs::remove_file(&memory).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &memory).unwrap();
    assert_eq!(x.judged("good").unwrap(), looked, "a link");
    assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), whole);

    // Seventy branches, each with a version of its own, one after the other.
    std::fs::remove_file(&memory).unwrap();
    right("before the many");
    for n in 0..70 {
        let branch = format!("many-{n}");
        x.branch(&branch, "main");
        x.on(&branch, &format!("UPDATE settings SET `value` = 'Name {n}' WHERE `key` = 'name'"));
        x.on(&branch, &format!("CALL DOLT_COMMIT({BY}, '-A', '-m', 'Many')"));
        x.judged(&branch).unwrap();
    }
    let kept: Vec<String> = std::fs::read_to_string(&memory).unwrap().lines().skip(1).map(String::from).collect();
    assert_eq!(kept.len(), 64);
    assert!(!kept.contains(&x.head("good")) && kept.contains(&x.head("many-69")), "the oldest go");
    right("after the many");
    x.has("many-0", &x.first, "the first of them");
    x.project.close().unwrap();
}
