//! The way back after a merge that is not taken: the commands of the message, followed as they stand,
//! leave the branch as it was before the merge and every good version on some branch, whoever
//! follows them, in whatever order. And going on from there ends in a model with the work of both.

use super::beside::{ask, talk, talk_on};
use super::crossed::{BY, Crossed, cross, edited, save, takes};
use super::judging::{dolt, merge, typed};
use super::merging::{crowd, sorted};
use super::*;

/// What a message tells the person to do.
struct Told {
    /// The versions that get a branch, each with that branch's name.
    kept: Vec<(String, String)>,
    /// The versions that are on a branch already, each with that branch's name.
    there: Vec<(String, String)>,
    branch: String,
    back: String,
    /// The merge that is taken back.
    merge: String,
    /// The commands as they stand.
    lines: Vec<String>,
}

/// Reads `said`, whose commands must be the branches first and then the reset.
fn told(said: &str) -> Told {
    let of = |line: &str, between: &str| line.split_once(between).map(|(a, b)| (a.to_string(), b.to_string()));
    let lines: Vec<String> = said.lines().filter(|line| line.starts_with("dolt ")).map(String::from).collect();
    let (reset, branches) = lines.split_last().unwrap_or_else(|| panic!("no command: {said}"));
    let (branch, back) = of(reset.strip_prefix("dolt --branch=").unwrap(), " reset --hard ").unwrap();
    let kept = branches.iter().map(|line| of(line.strip_prefix("dolt branch ").unwrap(), " ").unwrap()).map(|(name, version)| (version, name));
    let there = said.lines().filter_map(|line| of(line.strip_prefix("The version ")?.strip_suffix('.')?, " is already on the branch "));
    Told { kept: kept.collect(), there: there.collect(), branch, back, merge: merge(said).to_string(), lines: lines.clone() }
}

impl Crossed {
    /// Does what `told` says, without the branches when not `whole`.
    fn follow(&self, told: &Told, whole: bool) {
        for (version, name) in told.kept.iter().filter(|_| whole) {
            self.on("main", &format!("CALL DOLT_BRANCH('{name}', '{version}')"));
        }
        self.on(&told.branch, &format!("CALL DOLT_RESET('--hard', '{}')", told.back));
    }

    /// Asserts that `branch` is taken and what is on it opens.
    fn opens(&self, branch: &str, what: &str) {
        self.judged(branch).unwrap_or_else(|e| panic!("{what}: {branch} is not taken: {e}"));
        archforge_notations::NOTATIONS.session_from_rows(&rows_on(&self.project, &self.schema, branch), ids(1 << 50)).unwrap();
    }

    /// Every version `branch` comes from with those before it.
    fn log(&self, branch: &str) -> BTreeMap<String, Vec<String>> {
        let query = format!("SELECT commit_hash, parents FROM DOLT_LOG('{}', '--parents')", self.head(branch));
        let all: Vec<(String, Option<String>)> = working(&self.project).query(query).unwrap();
        let parents = |p: Option<String>| p.unwrap_or_default().split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        all.into_iter().map(|(commit, before)| (commit, parents(before))).collect()
    }

    fn branches(&self) -> Vec<String> {
        working(&self.project).query("SELECT name FROM dolt_branches ORDER BY name").unwrap()
    }

    /// Adds a class called `name` on `branch` and saves.
    pub(super) fn adds(&self, branch: &str, name: &str, from: u64) {
        let rows = rows_on(&self.project, &self.schema, branch);
        self.save(branch, &edited(&self.schema, &rows, &[("uml.class.add", json!({ "package": self.o["Q"], "name": name }))], from));
    }

    fn has_class(&self, branch: &str, name: &str) -> bool {
        let query = format!("SELECT CAST(COUNT(*) AS CHAR) FROM uml_class WHERE name = '{name}'");
        self.project.first_on_branch(branch, &query).unwrap() == "1"
    }
}

type Edits = Vec<Edit>;

/// A kind of element two branches cross over.
struct Kind {
    name: &'static str,
    before: Edits,
    /// The two versions that clash, and what the two branches have at the end.
    clash: [Edits; 2],
    ends: [Edits; 2],
    /// What makes in the first what only the second has, and the other way round.
    again: [Edits; 2],
    /// What then has the same answer in both.
    asks: String,
}

/// The kinds: those both have changed, and those one has put back and the other removed or changed
/// further. Dolt refuses the first, and takes some of the others, which Archforge then refuses.
fn all_kinds(o: &Named) -> Vec<Kind> {
    let e = |command: &'static str, p: Json| vec![(command, p)];
    let gone = |what: &str| e("element.remove", json!({ "ids": [o[what]] }));
    let unseen = || e("diagram.unplace", json!({ "nodes": [o["seen don"]] }));
    let name = |to: &str| e("uml.class.rename", json!({ "class": o["Moves"], "name": to }));
    let values = |values: &[&str]| e("uml.slot.set", json!({ "object": o["stock"], "feature": "marks", "values": values }));
    let column = |to: usize| e("er.attribute.move", json!({ "attribute": o["c3"], "to": to }));
    let package = |to: &str| e("uml.class.move", json!({ "class": o["Moves"], "package": o[to] }));
    let node = |dx: i64| e("diagram.move", json!({ "nodes": [o["seen don"]], "dx": dx, "dy": 0 }));
    let ty = |ty: &str| e("diagram.set-type", json!({ "diagram": o["Typed"], "type": ty }));
    let made_abstract = || e("uml.class.set", json!({ "class": o["Moves"], "abstract": true }));
    let parameters = |all: &[&str]| {
        let all: Vec<Json> = all.iter().map(|name| json!({ "name": name, "type": "Integer" })).collect();
        e("uml.operation.set", json!({ "operation": o["f"], "name": "f", "parameters": all }))
    };
    let class = || e("uml.class.add", json!({ "package": o["R"], "name": "Moves" }));
    let of = |table: &str, what: &str, id: &str| {
        let id = o[id].replace('-', "");
        format!("SELECT CONCAT_WS(' ', {what}) FROM {table} WHERE id = UNHEX('{id}')")
    };
    let named = |table: &str, name: &str| format!("SELECT CAST(COUNT(*) AS CHAR) FROM {table} WHERE name = '{name}'");
    let owner = |table: &str, id: &str| of(table, "HEX(owner)", id);
    let marks = "SELECT GROUP_CONCAT(value ORDER BY value) FROM uml_literal_integer".to_string();
    let columns = "SELECT CAST(GROUP_CONCAT(name ORDER BY name) AS CHAR) FROM er_attribute WHERE name LIKE 'c_'".to_string();
    // As the table lists them: a place is the owner, the list and the rank in it.
    let order = "SELECT CAST(GROUP_CONCAT(name ORDER BY place, id) AS CHAR) FROM er_attribute JOIN model_part USING (id) WHERE name LIKE 'c_'";
    let shown =
        format!("SELECT t.name FROM core_tag t JOIN core_tag_element e ON e.owner = t.id WHERE e.value = UNHEX('{}')", o["Typed"].replace('-', ""));
    let drawn = "SELECT CAST(COUNT(*) AS CHAR) FROM diagram_node".to_string();
    // Both have changed it: each has what it had saved in the clash.
    let both = |name, before, [one, other]: [Edits; 2], again, asks| Kind {
        name,
        before,
        clash: [one.clone(), other.clone()],
        ends: [one, other],
        again,
        asks,
    };
    // The first has it as it was, the second has not.
    let put_back = |name, before, removed: Edits, changed, again, asks| Kind {
        name,
        before,
        clash: [removed.clone(), changed],
        ends: [Edits::new(), removed.clone()],
        again: [removed, again],
        asks,
    };
    let none = Edits::new;
    let object = || e("uml.object.add", json!({ "package": o["R"], "name": "stock", "classifiers": [o["List"]] }));
    let drawn_again = || e("diagram.place", json!({ "diagram": o["Objects"], "element": o["don"], "x": 0 }));
    let column_again = || e("er.attribute.add", json!({ "entity": o["wide"], "name": "c3", "type": "TEXT" }));
    vec![
        both("a name", none(), [name("Red"), name("Blue")], [name("Blue"), name("Red")], of("uml_class", "name", "Moves")),
        both("slot values", values(&["1", "2", "3"]), [values(&["1"]), values(&["7", "2", "3"])], [values(&["7", "2", "3"]), values(&["1"])], marks),
        both("the order of columns", none(), [column(0), column(4)], [column(4), column(0)], order.to_string()),
        both("a class moved", none(), [package("P"), package("Q")], [package("Q"), package("P")], owner("model_part", "Moves")),
        both("a node moved", none(), [node(100), node(300)], [node(200), node(-200)], of("diagram_node", "x, y", "seen don")),
        both("a diagram's type", none(), [ty("package"), ty("object")], [ty("object"), ty("package")], shown),
        both(
            "parameters",
            none(),
            [parameters(&["x"]), parameters(&["y", "z"])],
            [parameters(&["y", "z"]), parameters(&["x"])],
            named("uml_parameter", "y"),
        ),
        put_back("a class removed, once abstract", none(), gone("Moves"), made_abstract(), class(), named("uml_class", "Moves")),
        put_back("a class removed, once renamed", none(), gone("Moves"), name("Red"), class(), named("uml_class", "Moves")),
        put_back("a class removed, once moved", none(), gone("Moves"), package("P"), class(), named("uml_class", "Moves")),
        put_back("a column removed, once reordered", none(), gone("c3"), column(0), column_again(), columns),
        put_back(
            "an object removed, its values once changed",
            values(&["1", "2"]),
            gone("stock"),
            values(&["7", "2"]),
            object(),
            named("uml_instance_specification", "stock"),
        ),
        put_back("a node removed, once moved", none(), unseen(), node(900), drawn_again(), drawn),
        Kind {
            name: "a class changed further",
            before: none(),
            clash: [gone("Moves"), package("P")],
            ends: [none(), package("Q")],
            again: [package("Q"), package("R")],
            asks: owner("model_part", "Moves"),
        },
    ]
}

/// For every kind of element and in both directions: after the message is followed, the branch opens
/// with the rows it had before the merge, and the kept one with those of the other. Then the person
/// makes in one what only the other has, saves and opens, and a branch from there merges cleanly
/// with it, both ways, with the work of both.
#[test]
fn after_the_way_back_the_work_goes_on_for_every_kind_of_element() {
    let (s, o) = crowd();
    let env = Env::new("merge-back");
    let schema = schema();
    let start = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Back", &start);
    let x = Crossed { project, schema, first: start.clone(), later: start.clone(), gone: start.clone(), o, env };
    let differ = |one: &rows::Rows, other: &rows::Rows| {
        archforge_notations::differences::classified(&archforge_notations::NOTATIONS, one, other, |_| {}).unwrap().len()
    };
    let rows = |branch: &str| rows_on(&x.project, &x.schema, branch);
    let mut by_archforge = 0;
    for (n, kind) in all_kinds(&x.o).iter().enumerate() {
        let from = 1 << 40 | (n as u64) << 32;
        let first = edited(&x.schema, &start, &kind.before, from);
        let world = format!("world-{n}");
        x.branch(&world, "main");
        x.save(&world, &first);
        let of = |edits: &Edits, more: u64| edited(&x.schema, &first, edits, from | more << 24);
        let names = [format!("one-{n}"), format!("other-{n}")];
        let [one, other] = names.each_ref().map(String::as_str);
        assert!(cross(&x.project, &x.schema, &world, &first, [one, other], [&of(&kind.clash[0], 1), &of(&kind.clash[1], 2)]), "{}", kind.name);
        for (name, end) in [one, other].into_iter().zip(&kind.ends) {
            save(&x.project, &x.schema, name, &of(end, 3));
        }
        assert!(differ(&rows(one), &rows(other)) > 0, "{}: Compare shows nothing", kind.name);
        for (side, (into, from)) in [(one, other), (other, one)].into_iter().enumerate() {
            let what = format!("{}, {from} into {into}", kind.name);
            let (was, theirs) = (rows(into), rows(from));
            let goes_on = format!("{into}-goes-on");
            x.branch(&goes_on, into);
            if takes(&x.project, &goes_on, from).is_ok() {
                by_archforge += 1;
                let told = told(&x.refused(&goes_on));
                assert_eq!((&told.branch, &told.back), (&goes_on, &x.head(into)), "{what}");
                let [(version, kept)] = &told.kept[..] else { panic!("{what}: {:?}", told.kept) };
                assert_eq!(version, &x.head(from), "{what}");
                x.follow(&told, true);
                x.has(kept, &theirs, &what);
                x.opens(kept, &what);
            }
            x.has(&goes_on, &was, &what);
            x.opens(&goes_on, &what);
            // What only the other has, made here: the question tells the two apart until it is.
            let ask = |branch: &str| x.project.first_on_branch(branch, &kind.asks).unwrap();
            assert_ne!(ask(&goes_on), ask(from), "{what}: {}", kind.asks);
            x.save(&goes_on, &edited(&x.schema, &rows(&goes_on), &kind.again[side], 1 << 52));
            x.opens(&goes_on, &what);
            assert_eq!(ask(&goes_on), ask(from), "{what}: {}", kind.asks);
            // A branch from it, with work on both.
            let next = format!("{into}-next");
            x.branch(&next, &goes_on);
            for (i, (branch, class)) in [(&goes_on, "A"), (&next, "B")].into_iter().enumerate() {
                let rename = ("uml.class.rename", json!({ "class": x.o[class], "name": format!("Named{i}") }));
                let add = ("uml.class.add", json!({ "package": x.o["Q"], "name": format!("Of{i}") }));
                x.save(branch, &edited(&x.schema, &rows(branch), &[add, rename], 1 << 53 | (i as u64) << 20));
            }
            let mut merged = Vec::new();
            for (into, from) in [(&goes_on, &next), (&next, &goes_on)] {
                let copy = format!("{into}-both");
                x.branch(&copy, into);
                x.takes(&copy, from);
                x.opens(&copy, &what);
                assert!(["Of0", "Of1", "Named0", "Named1"].iter().all(|name| x.has_class(&copy, name)), "{what}: the work of both");
                merged.push(sorted(&rows(&copy)));
            }
            assert!(merged[0] == merged[1], "{what}: the two ways differ");
        }
    }
    assert!(by_archforge > 0, "Dolt refused them all, so no message was followed");
    x.project.close().unwrap();
}

/// One person merges the other's branch, badly, and the other then only moves forward to it. Each
/// follows the message, in either order: both have their own branch back or a branch with it, and
/// it is still there after Dolt has collected what no branch has.
#[test]
fn both_people_follow_the_message_and_neither_loses_a_version() {
    for (n, (ben, ana, ana_first)) in
        [("one", "other", false), ("other", "one", false), ("one", "other", true), ("other", "one", true)].into_iter().enumerate()
    {
        let what = format!("{ana} moves forward, she goes first: {ana_first}");
        let x = Crossed::new(&format!("Both {n}"));
        x.adds(ana, "OnlyAna", 1 << 44);
        x.adds(ben, "OnlyBen", 1 << 45);
        let (anas, bens) = (x.head(ana), x.head(ben));
        x.takes(ben, ana);
        x.on(ana, &format!("CALL DOLT_MERGE('{ben}')"));
        assert_eq!(x.head(ana), x.head(ben), "{what}: she only moves forward");
        let order = if ana_first { [ana, ben] } else { [ben, ana] };
        for (turn, branch) in order.into_iter().enumerate() {
            let told = told(&x.refused(branch));
            assert_eq!((&told.branch[..], &told.back), (branch, &bens), "{what}");
            // The second is told that Ana's version is on a branch by now.
            let on_a_branch = if turn == 0 { &told.kept } else { &told.there };
            assert_eq!(on_a_branch, &[(anas.clone(), format!("kept-{}", &anas[..8]))], "{what}");
            assert_eq!(told.kept.len() + told.there.len(), 1, "{what}");
            x.follow(&told, true);
        }
        x.on("main", "CALL DOLT_GC('--full')");
        let kept = format!("kept-{}", &anas[..8]);
        for (branch, head, class) in [(ana, &bens, "OnlyBen"), (ben, &bens, "OnlyBen"), (&kept, &anas, "OnlyAna")] {
            assert_eq!(&x.head(branch), head, "{what}: {branch}");
            x.opens(branch, &what);
            assert!(x.has_class(branch, class), "{what}: {branch} has no {class}");
        }
        x.project.close().unwrap();
    }
}

/// The branch for a version is one that has it and opens, if there is one of its name; else a name
/// that is free, whatever stands at the first.
#[test]
fn a_kept_branch_is_looked_at_before_it_is_named() {
    let x = Crossed::new("Kept");
    let other = x.head("other");
    x.branch("bad", "one");
    x.takes("bad", "other");
    let kept = |n: usize| if n == 1 { format!("kept-{}", &other[..8]) } else { format!("kept-{}-{n}", &other[..8]) };
    let names = |of: &str, there: bool| {
        let told = told(&x.refused(of));
        let (names, none) = if there { (told.there, told.kept) } else { (told.kept, told.there) };
        assert!(none.is_empty(), "{none:?}");
        names
            .into_iter()
            .map(|(version, name)| {
                assert_eq!(version, other);
                name
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(names("bad", false), [kept(1)]);
    // It is there, at the version itself, and then gone on from it.
    x.branch(&kept(1), "other");
    assert_eq!(names("bad", true), [kept(1)]);
    x.adds(&kept(1), "More", 1 << 44);
    assert_eq!(names("bad", true), [kept(1)]);
    // It moved forward to the bad merge, or took it: it has the version and does not open.
    x.on(&kept(1), "CALL DOLT_RESET('--hard', 'bad')");
    assert_eq!(names("bad", false), [kept(2)]);
    // Its own way back names another as well.
    assert_eq!(names(&kept(1), false), [kept(2)]);
    // The first name is another version's, and the second is there with this one.
    x.on(&kept(1), "CALL DOLT_RESET('--hard', 'main')");
    assert_eq!(names("bad", false), [kept(2)]);
    x.branch(&kept(2), "other");
    assert_eq!(names("bad", true), [kept(2)]);
    // A merge on it that is not finished: it does not open.
    x.on(&kept(2), "CALL DOLT_MERGE('--no-commit', '--no-ff', 'one')");
    assert_eq!(names("bad", false), [kept(3)]);
    // The name in another case is the same branch to Dolt.
    x.branch(&kept(3).to_uppercase(), "main");
    assert_eq!(names("bad", false), [kept(4)]);
    x.project.close().unwrap();
}

/// The first person follows the message; then the kept branch moves forward to the bad merge, as the
/// second person's branch still has it; then both of these are opened and their messages followed. The
/// first person's version is still on a branch that opens.
#[test]
fn a_kept_branch_that_moved_forward_to_the_bad_merge_loses_nothing() {
    for (n, (into, from)) in [("one", "other"), ("other", "one")].into_iter().enumerate() {
        for kept_first in [true, false] {
            let what = format!("{from} into {into}, the kept branch first: {kept_first}");
            let x = Crossed::new(&format!("Moved {n} {kept_first}"));
            x.adds(into, "OnlyInto", 1 << 44);
            x.adds(from, "OnlyFrom", 1 << 45);
            let versions = [x.head(into), x.head(from)];
            x.takes(into, from);
            x.on(from, &format!("CALL DOLT_MERGE('{into}')"));
            x.follow(&told(&x.refused(into)), true);
            let kept = format!("kept-{}", &versions[1][..8]);
            x.on(&kept, &format!("CALL DOLT_MERGE('{from}')"));
            assert_eq!(x.head(&kept), x.head(from), "{what}: it only moves forward");
            let mut order = [&kept[..], from];
            if !kept_first {
                order.reverse();
            }
            for branch in order {
                x.follow(&told(&x.refused(branch)), true);
                x.opens(branch, &what);
            }
            for version in &versions {
                let on = x.branches().into_iter().filter(|b| x.log(b).contains_key(version) && x.judged(b).is_ok()).count();
                assert!(on > 0, "{what}: {version} is on no branch that opens");
            }
            x.project.close().unwrap();
        }
    }
}

/// Merges at random between three people's branches and the kept ones, some only moving forward, some
/// with saves on top, until several are bad and one stands inside another. Everyone then follows the
/// message, in some order. Each branch opens at the version it is told, and every good version is on
/// some branch; without the branches the message has made first, some are not. Two rounds run in the
/// gate, whose seeds have all of this; `BACK_ROUNDS` and `BACK_SEED` run others.
#[test]
fn once_everyone_followed_the_message_every_good_version_is_on_a_branch() {
    let seeds = given("BACK_ROUNDS").map_or(vec![1, 3], |rounds| (0..rounds).map(|n| given("BACK_SEED").unwrap_or(0) + n).collect());
    every_case(everyone_follows(&seeds));
}

/// Fails if a case that [`everyone_follows`] is there for was not met.
fn every_case([several, inside, lost_without]: [usize; 3]) {
    assert!(several > 0 && inside > 0, "{several} {inside}");
    assert!(lost_without > 0, "nothing is lost without the branches the message has made");
}

/// The same with other merges each time. What a few rounds meet is up to their seeds, so only many are asked for it.
#[test]
#[ignore = "a long run"]
fn long_run_once_everyone_followed() {
    let (first, rounds) = (given("LONG_SEED").unwrap_or(1028), given("LONG_ROUNDS").unwrap_or(30));
    let met = everyone_follows(&(first..first + rounds).collect::<Vec<_>>());
    if rounds >= 100 {
        every_case(met);
    }
}

/// One round for each of `seeds`. Gives how many branches had several bad merges, how many had one inside another,
/// and how many rounds lost a version without the branches the message has made first.
fn everyone_follows(seeds: &[u64]) -> [usize; 3] {
    let (mut lost_without, mut several, mut inside, mut most) = (0, 0, 0, 0);
    for &seed in seeds {
        println!("seed {seed}");
        for whole in [true, false] {
            let x = Crossed::new(&format!("Random {seed} {whole}"));
            let mut state = 0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed + 1) | 1;
            let mut roll = |n: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 20) as usize % n
            };
            x.branch("carol", "main");
            let people = ["one", "other", "carol"];
            let rows = [&x.first, &x.later, &x.gone];
            let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for step in 0..16 {
                // Half way one follows the message, and the kept branches are then worked on as well.
                let branches: Vec<String> = x.branches().into_iter().filter(|b| people.contains(&&b[..]) || b.starts_with("kept-")).collect();
                let branch = &branches[roll(branches.len())];
                match roll(10) {
                    0..3 => x.save(branch, rows[roll(3)]),
                    3 if step > 7 && x.judged(branch).is_err() => x.follow(&told(&x.refused(branch)), whole),
                    _ => {
                        let from = &branches[roll(branches.len())];
                        let forward = if roll(4) == 0 { "" } else { "'--no-ff', " };
                        _ = x.project.run_on_branch(branch, &format!("CALL DOLT_MERGE({BY}, {forward}'-m', 'Merged', '{from}')"));
                    }
                }
                all.extend(x.branches().iter().flat_map(|b| x.log(b)));
            }
            // Every merge is judged as the branch it is made on is: a version is good when a branch
            // that is at it would open. One whose merges cannot be checked is neither.
            let opens = |branch: &str| match x.judged(branch) {
                Ok(_) => Ok(()),
                Err(archforge_project::Error::BadMerge { why }) => Err(why),
                Err(e) => panic!("seed {seed}: {branch}: {e}"),
            };
            let good = |version: &String| {
                x.on("main", &format!("CALL DOLT_BRANCH('-f', 'asks', '{version}')"));
                opens("asks").is_ok()
            };
            let good: BTreeSet<String> = all.keys().filter(|version| good(version)).cloned().collect();
            x.on("main", "CALL DOLT_BRANCH('-D', 'asks')");
            let (mut left, mut turn) = (x.branches(), seed as usize);
            while !left.is_empty() {
                let branch = left.remove(turn % left.len());
                turn += 1;
                let Err(why) = opens(&branch) else { continue };
                let told = told(&why);
                let log = x.log(&branch);
                let bad = log.iter().filter(|(v, before)| !good.contains(*v) && before.len() > 1 && before.iter().all(|b| good.contains(b))).count();
                several += usize::from(bad > 1);
                inside +=
                    usize::from(log.iter().any(|(v, before)| !good.contains(v) && before.len() > 1 && before.iter().any(|b| !good.contains(b))));
                most = most.max(told.kept.len() + told.there.len());
                // Every good version right before one that is not, and no other.
                let not_good = log.iter().filter(|(v, _)| !good.contains(*v));
                let before: BTreeSet<&String> = not_good.flat_map(|(_, before)| before).filter(|b| good.contains(*b)).collect();
                let named: BTreeSet<&String> = told.kept.iter().chain(&told.there).map(|(v, _)| v).chain([&told.back]).collect();
                assert_eq!(named, before, "seed {seed}: {branch}: {why}");
                // The merge named is one, and the first on the branch's line that is not good.
                assert!(log[&told.merge].len() > 1 && log[&told.merge][0] == told.back && !good.contains(&told.merge), "seed {seed}: {why}");
                x.follow(&told, whole);
                assert_eq!(x.head(&branch), told.back, "seed {seed}");
                x.opens(&branch, &format!("seed {seed}"));
                for (version, kept) in told.kept.iter().filter(|_| whole).chain(&told.there) {
                    x.opens(kept, &format!("seed {seed}"));
                    assert!(x.log(kept).contains_key(version), "seed {seed}: {kept} has not {version}");
                }
            }
            let there: BTreeSet<String> = x.branches().iter().flat_map(|b| x.log(b).into_keys()).collect();
            let lost = good.iter().filter(|version| !there.contains(*version)).count();
            if whole {
                assert_eq!(lost, 0, "seed {seed}: good versions on no branch");
            } else {
                lost_without += usize::from(lost > 0);
            }
            x.project.close().unwrap();
        }
    }
    println!("{several} branches with several bad merges, {inside} with one inside another, at most {most} other versions named");
    [several, inside, lost_without]
}

/// A branch with five bad merges on it: the message names each of the versions they brought in.
#[test]
fn a_message_names_every_version_that_would_be_lost() {
    let x = Crossed::new("Five");
    x.branch("bad", "one");
    let mut brought = BTreeSet::new();
    for n in 0..5 {
        let from = format!("from-{n}");
        x.branch(&from, "other");
        x.adds(&from, &format!("From{n}"), (1 << 44) + (n << 20));
        brought.insert(x.head(&from));
        x.takes("bad", &from);
    }
    let said = x.refused("bad");
    let told = told(&said);
    assert_eq!(told.kept.iter().map(|(version, _)| version.clone()).collect::<BTreeSet<_>>(), brought, "{said}");
    x.follow(&told, true);
    x.has("bad", &x.later, "taken back");
    for (version, kept) in &told.kept {
        assert_eq!(&x.head(kept), version);
        x.opens(kept, "kept");
    }
    x.project.close().unwrap();
}

/// The commands typed as the message gives them, with the project closed and the command line on
/// another branch that has unsaved work, which stays. The branch is one whose name Dolt stores in
/// another way than the person typed it. What stood on top of the bad merge, saved and not, is on
/// the branch `later` when the person has followed the manual first.
#[test]
fn the_commands_typed_as_they_stand_take_the_merge_back() {
    let x = Crossed::new("Typed");
    let shown = SafeBranch::typed("Contact details").unwrap();
    let bad = shown.stored().to_string();
    assert_ne!(bad, "Contact details");
    x.branch(&bad, "one");
    x.takes(&bad, "other");
    x.save(&bad, &edited(&x.schema, &x.first, &[("uml.class.add", json!({ "package": x.o["Q"], "name": "OnTop" }))], 1 << 44));
    let unsaved = |branch: &str, name: &str| x.on(branch, &format!("UPDATE uml_class SET name = '{name}' WHERE name = 'List'"));
    unsaved(&bad, "Unsaved");
    x.branch("aside", "main");
    unsaved("aside", "Elsewhere");
    let bad_merge = x.log(&bad)[&x.head(&bad)][0].clone();
    let said = match x.project.check_history(&shown, &x.schema) {
        Err(archforge_project::Error::BadMerge { why }) => why,
        other => panic!("{other:?}"),
    };
    assert!(said.contains("If you take it back, 1 version and unsaved work since then go with it. The manual says how to keep them. "), "{said}");
    let told = told(&said);
    let aside = state_of(&x.project, "aside");
    let versions = [x.head("one"), x.head("other")];
    let (path, opts) = (x.project.path().to_path_buf(), x.env.opts());
    let Crossed { project, schema, o, first, later, gone, env } = x;
    project.close().unwrap();
    let folder = path.join("project");
    // Whoever types is known to Dolt.
    dolt(&env, &folder, &["config", "--global", "--add", "user.name", "Me"]);
    dolt(&env, &folder, &["config", "--global", "--add", "user.email", "me@example.invalid"]);
    dolt(&env, &folder, &["checkout", "aside"]);
    // As the manual says, before the way back.
    dolt(&env, &folder, &[&format!("--branch={bad}"), "commit", "-A", "-m", "Kept"]);
    dolt(&env, &folder, &["branch", "later", &bad]);
    for line in &told.lines {
        let words: Vec<&str> = line.split(' ').skip(1).collect();
        dolt(&env, &folder, &words);
    }
    let (_, on) = typed(&env, &folder, &["branch", "--show-current"]);
    assert_eq!(on.trim(), "aside");
    assert_eq!(told.merge, bad_merge);
    let project = Project::open(&env.dolt, &opts, &path).unwrap();
    let x = Crossed { project, schema, o, first, later, gone, env };
    assert_eq!(state_of(&x.project, "aside"), aside, "the unsaved work on another branch stays");
    x.project.open_on_stored(&bad, &x.schema).unwrap();
    assert_eq!([x.head(&bad), x.head(&told.kept[0].1)], versions);
    assert!(sorted(&x.project.read_model(&x.schema).unwrap()) == sorted(&x.later), "the branch as it was before the merge");
    x.opens(&told.kept[0].1, "kept");
    assert!(x.has_class("later", "OnTop") && x.has_class("later", "Unsaved"), "what stood on top is on `later`");
    x.refused("later");
    x.project.close().unwrap();
}

/// The commands of the manual's section on the command line, as they stand in it.
pub(super) struct Manual {
    pub(super) merge: Vec<String>,
    pub(super) abort: Vec<String>,
    /// What brings the work kept in the branch `my-work` to `main`, which was changed while it was open.
    pub(super) both: Vec<String>,
    /// What gives a person's own table another name.
    rename: Vec<String>,
    /// What keeps all that stands on a branch: a version of the unsaved work, and a branch.
    keep: [Vec<String>; 2],
    /// What shows one version, and what shows the work that was unsaved.
    pub(super) diffs: [Vec<String>; 2],
    /// What lists the versions that only the kept branch has.
    older: Vec<String>,
    /// The same as `keep`, for a branch whose work refers to something that is gone.
    pub(super) keep_first: [Vec<String>; 2],
    /// What finds the last merge there, and what goes back to before it.
    pub(super) last_merge: Vec<String>,
    pub(super) reset: Vec<String>,
}

pub(super) fn of_the_manual() -> Manual {
    let manual = include_str!("../../../../docs/manual/09-versions.md");
    let section = manual.split_once("\n## Bring branches together on the command line\n").unwrap().1;
    let blocks = section.split("```sh\n").skip(1).map(|block| block.split_once("```").unwrap().0);
    let commands = blocks.flat_map(str::lines).filter_map(|line| line.trim().strip_prefix("dolt "));
    // Every second part between quotation marks is one word, whatever is in it.
    let words = |command: &str| -> Vec<String> {
        let parts = command.split('"').enumerate();
        parts.flat_map(|(n, part)| if n % 2 == 1 { vec![part.to_string()] } else { part.split_whitespace().map(String::from).collect() }).collect()
    };
    let all: Vec<Vec<String>> = commands.map(words).collect();
    let [merge, abort, both, rename, commit, later, version, older, work, commit_first, later_first, last_merge, reset]: [Vec<String>; 13] =
        all.try_into().unwrap();
    let (keep, keep_first) = ([commit, later], [commit_first, later_first]);
    Manual { merge, abort, both, rename, keep, diffs: [version, work], older, keep_first, last_merge, reset }
}

/// The command `words` with `version` in place of the one the manual has as an example.
pub(super) fn with_version(words: &[String], version: &str) -> Vec<String> {
    let example = words.last().unwrap();
    assert_eq!(example.len(), version.len(), "a whole version: {words:?}");
    words.iter().map(|word| word.replace(example.as_str(), version)).collect()
}

/// The manual's way to a project's folder in a terminal goes there whatever the project is called, with an
/// apostrophe typed as the manual says.
#[cfg(unix)]
#[test]
fn the_manuals_way_to_a_projects_folder_takes_every_name() {
    let manual = include_str!("../../../../docs/manual/09-versions.md");
    let command = manual.lines().find_map(|line| line.trim().strip_prefix("cd ")).unwrap();
    assert!(manual.contains(r"If the name has an apostrophe, type `'\''` in its place."));
    let env = Env::new("way-there");
    for name in ["Commerce platform", "-L", "--help me", "It's $HOME `now` \"and\" *", "~", "#1"] {
        let folder = env.base.join(format!("{name}.archforge")).join("project");
        std::fs::create_dir_all(&folder).unwrap();
        let typed = command.replace("Commerce platform", &name.replace('\'', r"'\''"));
        let out = std::process::Command::new("sh").args(["-c", &format!("cd {typed} && pwd -P")]).current_dir(&*env.base).output().unwrap();
        let there = String::from_utf8(out.stdout).unwrap();
        assert_eq!(there.trim_end(), folder.canonicalize().unwrap().to_str().unwrap(), "cd {typed}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// A person in a terminal in the folder of a closed project, which has the branches `main`,
/// `contact-details` and `aside`.
struct Terminal<'a> {
    env: &'a Env,
    schema: &'a ModelSchema,
    /// The project's own folder.
    path: PathBuf,
}

const ALL: [&str; 3] = ["main", "contact-details", "aside"];

impl Terminal<'_> {
    fn types(&self, words: &[impl AsRef<str>]) -> (bool, String) {
        typed(self.env, &self.path.join("project"), &words.iter().map(AsRef::as_ref).collect::<Vec<_>>())
    }

    fn goes(&self, words: &[impl AsRef<str>]) -> String {
        let (well, said) = self.types(words);
        assert!(well, "dolt {}: {said}", words.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(" "));
        said
    }

    fn asks(&self, branch: &str, query: &str) -> String {
        self.goes(&[&format!("--branch={branch}"), "sql", "-r", "csv", "-q", query]).lines().skip(1).collect::<Vec<_>>().join("\n")
    }

    /// All of what `branch` holds, saved, staged and not saved, and whether a merge on it is open.
    fn state(&self, branch: &str) -> String {
        let one = "SELECT DOLT_HASHOF_DB('WORKING'), DOLT_HASHOF_DB('STAGED'), HASHOF('HEAD'), is_merging FROM dolt_merge_status";
        [one, "SELECT * FROM dolt_status ORDER BY table_name"].map(|query| self.asks(branch, query)).join("\n")
    }

    /// Opens the project, does `then`, and closes it.
    fn in_archforge<T>(&self, then: impl FnOnce(&Project) -> T) -> T {
        let project = Project::open(&self.env.dolt, &self.env.opts(), &self.path).unwrap();
        let done = then(&project);
        project.close().unwrap();
        done
    }

    /// What Archforge says of `main` when it opens the project; nothing when it is taken.
    fn opening(&self) -> String {
        self.in_archforge(|p| p.check_branch(&SafeBranch::default(), self.schema).map_or_else(|e| e.to_string(), |_| String::new()))
    }

    /// Makes `edit` on `branch` in Archforge and leaves it unsaved.
    fn works(&self, p: &Project, branch: &str, edit: Edit, from: u64) {
        let rows = edited(self.schema, &rows_on(p, self.schema, branch), &[edit], from);
        goes_to(p, SafeBranch::found(branch).unwrap());
        p.write_model(self.schema, &rows).unwrap();
        assert!(p.has_unsaved().unwrap());
        p.set_current_branch(SafeBranch::default());
    }

    /// The unsaved work [`in_a_terminal`] made that is in what `branch` holds.
    fn unsaved(&self, branch: &str) -> String {
        self.asks(branch, "SELECT name FROM er_entity WHERE name LIKE 'Unsaved%'")
    }

    fn is_on(&self) -> String {
        self.goes(&["branch", "--show-current"]).trim().to_string()
    }
}

/// Does `then` in a terminal on each of the three branches, over a project whose `main` and
/// `contact-details` have what `made` leaves, with other unsaved work, made in Archforge, on each branch
/// of `working`. Gives `then` the terminal and the branch it is on.
fn in_a_terminal(name: &str, made: impl Fn(&Crossed), working: &[&str], then: impl Fn(&Terminal, &str, &Named)) {
    let x = Crossed::new(name);
    made(&x);
    x.branch("aside", "main");
    let heads = ALL.map(|branch| x.head(branch));
    let Crossed { project, schema, env, o, .. } = x;
    let terminal = Terminal { env: &env, schema: &schema, path: project.path().to_path_buf() };
    project.close().unwrap();
    // Whoever types is known to Dolt.
    terminal.goes(&["config", "--global", "--add", "user.name", "Me"]);
    terminal.goes(&["config", "--global", "--add", "user.email", "me@example.invalid"]);
    for on in ALL {
        for (branch, head) in ALL.iter().zip(&heads) {
            terminal.goes(&[&format!("--branch={branch}"), "reset", "--hard", head]);
        }
        terminal.goes(&["checkout", on]);
        terminal.in_archforge(|p| {
            for branch in working {
                terminal.works(p, branch, ("er.entity.rename", json!({ "entity": o["wide"], "name": format!("Unsaved {branch}") })), 1 << 50);
            }
        });
        for branch in working {
            assert_eq!(terminal.unsaved(branch), format!("Unsaved {branch}"));
        }
        then(&terminal, on, &o);
        assert_eq!(terminal.is_on(), on, "the command line stays on its branch");
    }
}

/// The manual's `dolt merge` as it stands, with unsaved work on every branch and the command line on
/// each of them: Dolt refuses it with the words the manual has, and no branch changes. Once the work on
/// `main` is saved in Archforge, the merge goes through, with the work of both, and the unsaved work of
/// the other branches stays where it is.
#[test]
fn a_merge_as_the_manual_has_it_leaves_unsaved_work_where_it_is() {
    let manual = of_the_manual();
    let made = |x: &Crossed| {
        x.branch("contact-details", "main");
        x.adds("contact-details", "Theirs", 1 << 44);
        x.adds("main", "Ours", 1 << 45);
    };
    in_a_terminal("Clean", made, &ALL, |t, on, _| {
        let before = ALL.map(|branch| t.state(branch));
        let (well, said) = t.types(&manual.merge);
        for words in ["local changes would be stomped by merge", "Please commit your changes before you merge"] {
            assert!(!well && said.contains(words), "on {on}: {said}");
        }
        assert_eq!(ALL.map(|branch| t.state(branch)), before, "on {on}: nothing is merged");
        assert_eq!(t.opening(), "", "on {on}");

        t.in_archforge(|p| {
            p.prepare_model(t.schema).unwrap();
            assert!(p.commit("Saved in Archforge").unwrap());
        });
        t.goes(&manual.merge);
        assert_eq!([t.state(ALL[1]), t.state(ALL[2])], before[1..], "on {on}: the other branches");
        let classes = t.asks("main", "SELECT name FROM uml_class AS OF 'HEAD' WHERE name IN ('Ours', 'Theirs') ORDER BY name");
        assert_eq!(classes, "Ours\nTheirs", "on {on}: the work of both");
        assert_eq!((t.asks("main", "SELECT table_name FROM dolt_status"), t.unsaved("main")), (String::new(), "Unsaved main".into()), "on {on}");
        assert_eq!(t.opening(), "", "on {on}");
    });
}

/// The manual's `dolt merge` where both changed the same, and then its `dolt merge --abort`: every
/// branch is as it was, its unsaved work and a question that is not committed included, in a conversation
/// both branches have. Until then the message has that command, on a line of its own.
#[test]
fn a_merge_given_up_as_the_manual_has_it_leaves_every_branch_as_it_was() {
    let manual = of_the_manual();
    let made = |x: &Crossed| {
        goes_to(&x.project, SafeBranch::default());
        talk(&x.project, "A question");
        x.branch("contact-details", "main");
        for (branch, name) in [("contact-details", "Theirs"), ("main", "Ours")] {
            x.save(branch, &edited(&x.schema, &x.first, &[("uml.class.rename", json!({ "class": x.o["List"], "name": name }))], 1 << 44));
        }
    };
    in_a_terminal("Conflict", made, &ALL[1..], |t, on, _| {
        t.in_archforge(|p| {
            goes_to(p, SafeBranch::default());
            ask(p, "A question");
        });
        let before = ALL.map(|branch| t.state(branch));
        assert!(before[0].contains("chat"), "{}", before[0]);
        let (well, said) = t.types(&manual.merge);
        assert!(!well && said.contains("CONFLICT"), "on {on}: {said}");
        assert_eq!([t.state(ALL[1]), t.state(ALL[2])], before[1..], "on {on}: the other branches");
        let said = t.opening();
        assert!(said.lines().any(|line| line == format!("dolt {}", manual.abort.join(" "))), "on {on}: {said}");
        t.goes(&manual.abort);
        assert_eq!(ALL.map(|branch| t.state(branch)), before, "on {on}");
        assert_eq!(t.opening(), "", "on {on}");
    });
}

/// Where somebody committed a table of their own under a name Archforge uses, the branch stays closed with
/// the words the manual has. The manual's command as it stands opens it again, from whichever branch it is
/// typed: the table has its rows, and the unsaved work is there, on every branch.
#[test]
fn a_persons_own_table_gets_another_name_as_the_manual_has_it() {
    let manual = of_the_manual();
    let made = |x: &Crossed| x.branch("contact-details", "main");
    in_a_terminal("Own table", made, &ALL, |t, on, _| {
        let own = "CREATE TABLE er_sequence (id INT PRIMARY KEY, note TEXT); INSERT INTO er_sequence VALUES (1, 'keep')";
        for words in [&["sql", "-q", own][..], &["add", "er_sequence"], &["commit", "-m", "Mine"]] {
            t.goes(&[&["--branch=main"], words].concat());
        }
        let others = [ALL[1], ALL[2]].map(|branch| t.state(branch));
        let said = t.opening();
        assert!(said.contains("the table er_sequence does not have the shape Archforge writes"), "on {on}: {said}");
        t.goes(&manual.rename);
        assert_eq!(t.opening(), "", "on {on}");
        assert_eq!(t.asks("main", "SELECT note FROM my_table"), "keep", "on {on}");
        assert_eq!(ALL.map(|branch| t.unsaved(branch)), ALL.map(|branch| format!("Unsaved {branch}")), "on {on}");
        assert_eq!([ALL[1], ALL[2]].map(|branch| t.state(branch)), others, "on {on}: the other branches");
        // The next branch starts anew, and a reset leaves a table no version has.
        t.goes(&["--branch=main", "sql", "-q", "DROP TABLE my_table"]);
    });
}

/// A bad merge with a save on top is merged into `main`, as the manual's `dolt merge` does, and more is
/// saved there; a conversation was started, and its question is not committed yet (case 112). The message
/// names each of the versions that go, newest first, and says that conversations and unsaved work do.
/// The manual's steps are followed with its own commands: all of it can be read on `later` afterwards,
/// and `main` opens as it was before. A comparison with the merge the message names would show none of
/// what the second merge brought.
#[test]
fn what_the_message_names_can_be_read_on_later_as_the_manual_says() {
    let manual = of_the_manual();
    let made = |x: &Crossed| {
        x.branch("contact-details", "one");
        x.takes("contact-details", "other");
        // The whole model again, as the bad merge is not.
        let on_top = ("uml.class.add", json!({ "package": x.o["Q"], "name": "OnTop" }));
        x.save("contact-details", &edited(&x.schema, &x.first, &[on_top], 1 << 44));
        x.adds("main", "Before", 1 << 45);
    };
    in_a_terminal("Refused", made, &ALL[1..], |t, on, o| {
        let (others, head) = ([1, 2].map(|n| t.state(ALL[n])), t.asks("main", "SELECT HASHOF('HEAD')"));
        t.goes(&manual.merge);
        let second = t.asks("main", "SELECT HASHOF('HEAD')");
        t.in_archforge(|p| {
            t.works(p, "main", ("uml.class.add", json!({ "package": o["Q"], "name": "After" })), 1 << 46);
            assert!(p.commit("Saved after it").unwrap());
        });
        let after = t.asks("main", "SELECT HASHOF('HEAD')");
        t.in_archforge(|p| {
            goes_to(p, SafeBranch::default());
            talk_on(p, "My question");
        });
        let on_top = t.asks("contact-details", "SELECT HASHOF('HEAD')");

        let said = t.opening();
        assert!(
            said.contains(
                "If you take it back, 3 versions, conversations and unsaved work since then go with it. The manual says how to keep them. "
            ),
            "{said}"
        );
        assert!(said.contains(&format!("\nWhat goes with it: {after}, {second}, {on_top}.\n")), "on {on}: {said}");
        let told = told(&said);
        assert_eq!((told.branch.as_str(), &told.back, &told.merge), ("main", &head, &second), "on {on}");
        for command in &manual.keep {
            t.goes(command);
        }
        let (well, again) = t.types(&manual.keep[0]);
        assert!(!well && again.contains("no changes added to commit"), "on {on}: {again}");
        for line in &told.lines {
            t.goes(&line.split(' ').skip(1).collect::<Vec<_>>());
        }
        assert_eq!([1, 2].map(|n| t.state(ALL[n])), others, "on {on}: the other branches");
        assert_eq!(t.asks("main", "SELECT HASHOF('HEAD')"), head, "on {on}: as it was saved");
        assert_eq!(t.opening(), "", "on {on}");

        let shows = |version: &str| t.goes(&with_version(&manual.diffs[0], version));
        assert!(shows(&after).contains("After") && shows(&second).contains("OnTop") && shows(&on_top).contains("OnTop"), "on {on}");
        assert!(t.goes(&manual.diffs[1]).contains("My question"), "on {on}: {}", t.goes(&manual.diffs[1]));
        assert!(!t.goes(&["diff", &told.merge, "later"]).contains("OnTop"), "on {on}: it is in the merge already");
        // A message names only so many. The list has them all, those it names in its order.
        let listed = t.goes(&manual.older);
        let at = [&after, &second, &on_top].map(|version| listed.find(&format!("commit {version}")).unwrap_or_else(|| panic!("on {on}: {listed}")));
        assert!(at.is_sorted() && !listed.contains(&format!("commit {head}")), "on {on}: {listed}");
        for branch in ["later"].into_iter().chain(told.kept.iter().map(|(_, name)| name.as_str())) {
            t.goes(&["branch", "-D", branch]);
        }
    });
}
