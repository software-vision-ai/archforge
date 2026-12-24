//! Branches that crossed: they come from two versions that clash. In one an element was removed or
//! changed, in the other it was changed another way. Each branch took its own part of the clash back
//! and then took the other's version, so those merges were clean. Dolt compares what becomes of the
//! two with a version it makes up, in which the clash went unseen, and may take a change away without
//! a word. Archforge works the merge out again, so each of these is refused, by Dolt or by Archforge,
//! or comes out whole.
//!
//! The numbers in front of the histories are those of the table of cases (AR-995).

use archforge_mof::digest::Digest;

use super::merging::{Base, crowd, joined, sorted};
use super::random::bases_of;
use super::*;

/// Who a merge made on the command line is by.
pub(super) const BY: &str = "'--author', 'Me <me@example.invalid>'";

/// Merges `from` into `into` as `dolt merge` does, always with a version of its own, or gives Dolt's
/// refusal.
pub(super) fn takes(project: &Project, into: &str, from: &str) -> Result<(), String> {
    let taken = project.run_on_branch(into, &format!("CALL DOLT_MERGE({BY}, '--no-ff', '-m', 'Merged', '{from}')"));
    taken.inspect_err(|why| assert!(refuses(why), "the merge of {from} into {into} failed: {why}"))
}

/// Makes the branch `name` where `from` is.
pub(super) fn branch(project: &Project, name: &str, from: &str) {
    project.run_on_branch("main", &format!("CALL DOLT_BRANCH('{name}', '{from}')")).unwrap();
}

/// Writes `rows` on `branch` and saves a version, as the app does.
pub(super) fn save(project: &Project, schema: &ModelSchema, branch: &str, rows: &rows::Rows) {
    project.set_current_branch(SafeBranch::found(branch).unwrap());
    project.write_model(schema, rows).unwrap();
    project.commit("A version").unwrap();
    project.set_current_branch(SafeBranch::default());
}

/// `rows` with `edits` made to them, new elements numbered from `start`.
pub(super) fn edited(schema: &ModelSchema, rows: &rows::Rows, edits: &[Edit], start: u64) -> rows::Rows {
    let mut s = archforge_notations::NOTATIONS.session_from_rows(rows, ids(start)).unwrap();
    make(&mut s, edits);
    rows_of(s.doc(), schema)
}

/// Makes the branches `names` of the newest version of `from`, which is `first`, and crosses them:
/// each saves its part of `clash`, goes back to `first`, and takes the other's. False when Dolt
/// refuses that already. What each clashed with stays on `<name>-clashes`.
pub(super) fn cross(project: &Project, schema: &ModelSchema, from: &str, first: &rows::Rows, names: [&str; 2], clash: [&rows::Rows; 2]) -> bool {
    for (name, clash) in names.iter().zip(clash) {
        branch(project, name, from);
        save(project, schema, name, clash);
        branch(project, &format!("{name}-clashes"), name);
        save(project, schema, name, first);
    }
    let [one, other] = names;
    let taken = [(one, other), (other, one)].map(|(into, from)| takes(project, into, &format!("{from}-clashes")));
    taken.iter().all(Result::is_ok)
}

/// A project with two branches that crossed over the class Loose, which `one` had removed and `other`
/// had made abstract. By now `one` has it as it was at first, and a class Later, and `other` has it
/// removed: Dolt merges the two without a word, and Archforge refuses that.
pub(super) struct Crossed {
    pub(super) project: Project,
    pub(super) schema: ModelSchema,
    /// The elements of [`crowd`] by their names.
    pub(super) o: Named,
    /// What `main` has, what `one` has and what `other` has.
    pub(super) first: rows::Rows,
    pub(super) later: rows::Rows,
    pub(super) gone: rows::Rows,
    // Last, as its folders go when it is dropped and the project's server has to stop first.
    pub(super) env: Env,
}

impl Crossed {
    pub(super) fn new(name: &str) -> Crossed {
        let env = Env::new("merge-crossed");
        let schema = schema();
        let (s, o) = crowd();
        let first = rows_of(s.doc(), &schema);
        let project = project_of(&env, &schema, name, &first);
        let made_abstract = ("uml.class.set", json!({ "class": o["Loose"], "abstract": true }));
        let [gone, named] = [Of(&o).gone("Loose"), vec![made_abstract]].map(|edits| edited(&schema, &first, &edits, 1 << 40));
        assert!(cross(&project, &schema, "main", &first, ["one", "other"], [&gone, &named]));
        // Each has the other's part of the clash since it took it.
        let later = edited(&schema, &first, &[("uml.class.add", json!({ "package": o["Q"], "name": "Later" }))], 1 << 41);
        save(&project, &schema, "one", &first);
        save(&project, &schema, "one", &later);
        save(&project, &schema, "other", &gone);
        Crossed { project, schema, o, first, later, gone, env }
    }

    pub(super) fn on(&self, branch: &str, sql: &str) {
        self.project.run_on_branch(branch, sql).unwrap_or_else(|e| panic!("{sql} on {branch}: {e}"));
    }

    pub(super) fn branch(&self, name: &str, from: &str) {
        branch(&self.project, name, from);
    }

    pub(super) fn save(&self, branch: &str, rows: &rows::Rows) {
        save(&self.project, &self.schema, branch, rows);
    }

    /// Merges `from` into `into`, which Dolt does without a word, always with a version of its own.
    pub(super) fn takes(&self, into: &str, from: &str) {
        takes(&self.project, into, from).unwrap_or_else(|e| panic!("Dolt refuses {from} into {into}: {e}"));
    }

    pub(super) fn head(&self, branch: &str) -> String {
        self.project.head_of(branch).unwrap()
    }

    /// The versions right before `version`, that of its own branch first.
    pub(super) fn before(&self, version: &str) -> Vec<String> {
        let query = format!("SELECT parents FROM DOLT_LOG('{version}', '--parents', '-n', '1')");
        let parents: Option<Option<String>> = working(&self.project).query_first(query).unwrap();
        parents.flatten().unwrap_or_default().split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
    }

    pub(super) fn judged(&self, branch: &str) -> Result<archforge_project::Looked, archforge_project::Error> {
        judged(&self.project, &self.schema, branch)
    }

    /// What the person is told of `branch`, which comes from a bad merge.
    pub(super) fn refused(&self, branch: &str) -> String {
        match self.judged(branch) {
            Err(archforge_project::Error::BadMerge { why }) => why,
            other => panic!("{branch} is not refused for a bad merge: {other:?}"),
        }
    }

    /// Asserts that `branch` is taken and has `rows`.
    pub(super) fn has(&self, branch: &str, rows: &rows::Rows, what: &str) {
        self.judged(branch).unwrap_or_else(|e| panic!("{what}: {branch} is not taken: {e}"));
        assert!(sorted(&rows_on(&self.project, &self.schema, branch)) == sorted(rows), "{what}: {branch} has other rows");
    }
}

type Edits = Vec<Edit>;

/// What becomes of the last merge of a history, in both directions.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ends {
    /// Dolt or Archforge refuses it.
    Refused,
    /// It is refused, or keeps what every merge must.
    RefusedOrRight,
}

/// A history: its name; what is made before both; the two versions that clash and what the two
/// branches have at the end, each made of that; and how it ends.
type History = (&'static str, Edits, [Edits; 2], [Edits; 2], Ends);

/// Plays each of `histories` in one project. Each must cross, so that it tries what it says.
fn play(name: &str, histories: &[History]) {
    let env = Env::new("merge-crossed");
    let schema = schema();
    let start = rows_of(crowd().0.doc(), &schema);
    let project = project_of(&env, &schema, name, &start);
    let mut wrong = Vec::new();
    for (n, (what, before, clash, ends, wanted)) in histories.iter().enumerate() {
        let from = 1 << 40 | (n as u64) << 24;
        let first = edited(&schema, &start, before, from);
        let of = |edits: &Edits, more: u64| edited(&schema, &first, edits, from | more << 20);
        let world = format!("world-{n}");
        branch(&project, &world, "main");
        save(&project, &schema, &world, &first);
        let names = [format!("one-{n}"), format!("other-{n}")];
        let names = names.each_ref().map(String::as_str);
        let clash = [of(&clash[0], 1), of(&clash[1], 2)];
        assert!(cross(&project, &schema, &world, &first, names, clash.each_ref()), "{what}: the branches do not cross");
        let sides = [of(&ends[0], 3), of(&ends[1], 4)];
        names.iter().zip(&sides).for_each(|(name, side)| save(&project, &schema, name, side));
        let (base, from) = bases_of(&project, &schema, names);
        assert!(matches!(base, Base::Clash(..)) && from == 2, "{what}: both come from two versions, and those clash");
        match joined(&project, &schema, &base, sides.each_ref(), names) {
            Ok(None) => {}
            Ok(Some(_)) if *wanted == Ends::RefusedOrRight => {}
            Ok(Some(_)) => wrong.push(format!("{what}: taken")),
            Err(why) => wrong.push(format!("{what}: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    project.close().unwrap();
}

/// The edits of the histories, over the elements `o` of [`crowd`].
struct Of<'a>(&'a Named);

impl Of<'_> {
    fn gone(&self, what: &str) -> Edits {
        vec![("element.remove", json!({ "ids": [self.0[what]] }))]
    }

    fn unseen(&self) -> Edits {
        vec![("diagram.unplace", json!({ "nodes": [self.0["seen don"]] }))]
    }

    fn moved(&self, x: i64) -> Edits {
        vec![("diagram.move", json!({ "nodes": [self.0["seen don"]], "dx": x, "dy": 7 }))]
    }

    fn made_abstract(&self) -> Edits {
        vec![("uml.class.set", json!({ "class": self.0["Moves"], "abstract": true }))]
    }

    fn class_named(&self, name: &str) -> Edits {
        vec![("uml.class.rename", json!({ "class": self.0["Moves"], "name": name }))]
    }

    fn class_to(&self, package: &str) -> Edits {
        vec![("uml.class.move", json!({ "class": self.0["Moves"], "package": self.0[package] }))]
    }

    fn described(&self, text: &str) -> Edits {
        vec![("element.describe", json!({ "element": self.0["Moves"], "text": text }))]
    }

    fn column_named(&self, column: &str, name: &str) -> Edits {
        vec![("er.attribute.rename", json!({ "attribute": self.0[column], "name": name }))]
    }

    fn column_at(&self, n: usize) -> Edits {
        vec![("er.attribute.move", json!({ "attribute": self.0["t1 more"], "to": n }))]
    }

    fn values(&self, values: &[&str]) -> Edits {
        vec![("uml.slot.set", json!({ "object": self.0["stock"], "feature": "marks", "values": values }))]
    }

    fn typed(&self, ty: &str) -> Edits {
        vec![("diagram.set-type", json!({ "diagram": self.0["Typed"], "type": ty }))]
    }

    fn no_diagram(&self, diagram: &str) -> Edits {
        vec![("diagram.remove", json!({ "diagram": self.0[diagram] }))]
    }

    fn stereotype(&self, key: &str, value: Json) -> Edits {
        vec![("uml.stereotype.set", json!({ "stereotype": self.0["Rated"], key: value }))]
    }

    fn unique(&self, unique: bool) -> Edits {
        vec![("er.attribute.set-flags", json!({ "attribute": self.0["c5"], "primary_key": false, "nullable": "auto", "unique": unique }))]
    }

    /// The constraint [`Of::unique`] makes, under its fixed id, given `name` and `columns`.
    fn constraint(&self, name: &str, columns: &[&str]) -> Edits {
        let id = Digest::of("er unique").with(&Uuid::parse(&self.0["c5"]).unwrap().0).element();
        let columns: Vec<&String> = columns.iter().map(|c| &self.0[*c]).collect();
        vec![("er.unique.set", json!({ "unique": id.to_string(), "columns": columns, "name": name, "nulls_distinct": true }))]
    }
}

/// `one` and then `other`.
fn both(one: Edits, other: Edits) -> Edits {
    one.into_iter().chain(other).collect()
}

#[test]
fn an_element_put_back_on_one_branch_and_removed_on_the_other_is_refused() {
    let (_, o) = crowd();
    let (e, none) = (Of(&o), Edits::new);
    let ends = |gone: Edits| [none(), gone];
    let class = || ends(e.gone("Moves"));
    let column = || ends(e.gone("t1 more"));
    use Ends::Refused;
    play(
        "Removed",
        &[
            ("90: a class made abstract", none(), [e.gone("Moves"), e.made_abstract()], class(), Refused),
            ("91: a column reordered", none(), [e.gone("t1 more"), e.column_at(0)], column(), Refused),
            ("92: a class renamed", none(), [e.gone("Moves"), e.class_named("Renamed")], class(), Refused),
            ("93: a class moved", none(), [e.gone("Moves"), e.class_to("P")], class(), Refused),
            ("94: a column renamed", none(), [e.gone("t1 more"), e.column_named("t1 more", "other")], column(), Refused),
        ],
    );
}

#[test]
fn an_element_put_back_on_one_branch_and_changed_further_on_the_other_is_refused() {
    let (_, o) = crowd();
    let (e, none) = (Of(&o), Edits::new);
    use Ends::Refused;
    let further = |edits: Edits| [none(), edits];
    let removed_or = |edits: Edits| [e.gone("Moves"), edits];
    play(
        "Further",
        &[
            ("95: abstract, then described", none(), removed_or(e.made_abstract()), further(e.described("Further")), Refused),
            (
                "95: abstract, then described as well",
                none(),
                removed_or(e.made_abstract()),
                further(both(e.made_abstract(), e.described("Further"))),
                Refused,
            ),
            ("95: renamed, then again", none(), removed_or(e.class_named("Renamed")), further(e.class_named("Further")), Refused),
            (
                "95: a column renamed, then again",
                none(),
                [e.gone("t1 more"), e.column_named("t1 more", "other")],
                further(e.column_named("t1 more", "further")),
                Refused,
            ),
            ("95: moved, then again", none(), removed_or(e.class_to("P")), further(e.class_to("Q")), Refused),
            (
                "95: a column reordered, then renamed",
                none(),
                [e.gone("t1 more"), e.column_at(0)],
                further(e.column_named("t1 more", "further")),
                Refused,
            ),
        ],
    );
}

#[test]
fn what_an_element_holds_and_what_rests_on_it_crosses_as_the_element_does() {
    let (_, o) = crowd();
    let (e, none) = (Of(&o), Edits::new);
    let ends = |gone: Edits| [none(), gone];
    let extends = |of: &[&str]| e.stereotype("extends", json!(of));
    use Ends::{Refused, RefusedOrRight};
    play(
        "Holds",
        &[
            ("97: values shortened", e.values(&["1", "2", "3"]), [e.gone("stock"), e.values(&["1"])], ends(e.gone("stock")), Refused),
            ("97: values changed", e.values(&["1", "2"]), [e.gone("stock"), e.values(&["7", "2"])], ends(e.gone("stock")), Refused),
            (
                "97: values changed twice, both objects there",
                e.values(&["1", "2", "3"]),
                [e.values(&["1"]), e.values(&["7", "2", "3"])],
                ends(e.values(&["1"])),
                Refused,
            ),
            ("98: a node moved", none(), [e.unseen(), e.moved(900)], ends(e.unseen()), Refused),
            ("98: a node moved, its diagram removed", none(), [e.no_diagram("Objects"), e.moved(900)], ends(e.no_diagram("Objects")), Refused),
            ("98: a diagram given a type", none(), [e.no_diagram("Typed"), e.typed("package")], ends(e.no_diagram("Typed")), RefusedOrRight),
            ("99: a stereotype renamed", e.gone("Graded"), [e.gone("Rated"), e.stereotype("name", json!("Other"))], ends(e.gone("Rated")), Refused),
            (
                "99: a stereotype renamed, its extension replaced",
                e.gone("Graded"),
                [extends(&["Package"]), e.stereotype("name", json!("Other"))],
                ends(extends(&["Package"])),
                Refused,
            ),
        ],
    );
}

#[test]
fn a_constraint_under_a_fixed_id_and_a_name_passed_on_cross_as_well() {
    let (_, o) = crowd();
    let (e, none) = (Of(&o), Edits::new);
    let ends = |gone: Edits| [none(), gone];
    let free = || e.column_named("t1 more", "free");
    let passed = || e.column_named("t1 key", "more");
    let taken = || vec![("uml.class.rename", json!({ "class": o["Loose"], "name": "Moves" }))];
    use Ends::{Refused, RefusedOrRight};
    play(
        "Once",
        &[
            ("99: renamed", e.unique(true), [e.unique(false), e.constraint("other", &["c5"])], ends(e.unique(false)), Refused),
            (
                "99: made on both, and one goes",
                none(),
                [e.unique(true), both(e.unique(true), e.constraint("other", &["c5"]))],
                [e.unique(true), none()],
                Refused,
            ),
            ("96: a column's name passed on", none(), [both(free(), passed()), free()], ends(free()), RefusedOrRight),
            (
                "96: a class's name passed on",
                none(),
                [both(e.class_named("Free"), taken()), e.class_named("Free")],
                ends(e.class_named("Free")),
                RefusedOrRight,
            ),
            (
                "96: the name of what was removed passed on",
                none(),
                [e.gone("t1 more"), both(e.gone("t1 more"), passed())],
                ends(e.gone("t1 more")),
                RefusedOrRight,
            ),
        ],
    );
}

/// The constraint a column's flag makes under a fixed id, given another column on one branch, is
/// another constraint from then on and has an id of its own (case 109). So two branches that crossed
/// over it do not clash: the two versions they come from have one merge, and what the one put back and
/// what the other took away both stand.
#[test]
fn a_flags_constraint_given_a_column_does_not_clash_when_the_branches_cross() {
    let env = Env::new("merge-crossed");
    let schema = schema();
    let (s, o) = crowd();
    let e = Of(&o);
    let of = |rows: &rows::Rows, edits: Edits| edited(&schema, rows, &edits, 1 << 41);
    let flagged = of(&rows_of(s.doc(), &schema), e.unique(true));
    let project = project_of(&env, &schema, "Given", &flagged);
    let off = of(&flagged, e.unique(false));
    let wider = of(&flagged, e.constraint("", &["c5", "c4"]));
    let names = ["one", "other"];
    assert!(cross(&project, &schema, "main", &flagged, names, [&off, &wider]));
    let has = names.map(|name| sorted(&rows_on(&project, &schema, name)));
    assert!(has == [&wider, &off].map(sorted), "each took back what it had made and has what the other made");
    // As the histories over an element that clashes end: one has it as it was, the other has not.
    save(&project, &schema, "one", &flagged);
    save(&project, &schema, "other", &off);
    let (base, from) = bases_of(&project, &schema, names);
    assert!(matches!(base, Base::One(_)) && from == 2, "they come from two versions, which do not clash");
    let taken = joined(&project, &schema, &base, [&flagged, &off], names).unwrap().expect("nothing clashes");
    assert!(sorted(&taken.rows) == sorted(&flagged), "the flag is back, and the wider constraint stays away");
    project.close().unwrap();
}

/// The first generalizations of a project stand in a table that the older version both come from has
/// not (case 100). One of them goes to a class the other version removed. The one removed since does
/// not come back unseen.
#[test]
fn rows_of_a_table_only_one_of_the_common_versions_has_do_not_come_back_unseen() {
    let env = Env::new("merge-crossed");
    let schema = schema();
    let (mut s, o) = crowd();
    let [x, u, v] = ["X", "U", "V"].map(|name| made(&mut s, &("uml.class.add", json!({ "package": o["Q"], "name": name }))));
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Table", &first);
    let session = |rows: &rows::Rows, start| archforge_notations::NOTATIONS.session_from_rows(rows, ids(start)).unwrap();
    let general = |s: &mut Session, to: &str| made(s, &("uml.generalization.add", json!({ "specific": u, "general": to })));
    let removed = |s: &mut Session, id: &str| make(s, &[("element.remove", json!({ "ids": [id] }))]);
    let saved = |name: &str, s: &Session| save(&project, &schema, name, &rows_of(s.doc(), &schema));
    let count = |name: &str| project.first_on_branch(name, "SELECT CAST(COUNT(*) AS CHAR) FROM uml_generalization").unwrap();
    for undone in [false, true] {
        let [ana, ben] = ["ana", "ben"].map(|name| format!("{name}-{undone}"));
        for name in [&ana, &ben] {
            branch(&project, name, "main");
        }
        let mut a = session(&first, 1 << 40);
        let (to_x, to_v) = (general(&mut a, &x), general(&mut a, &v));
        saved(&ana, &a);
        branch(&project, &format!("{ana}-gives"), &ana);
        removed(&mut a, &to_x);
        saved(&ana, &a);
        let mut b = session(&first, 1 << 41);
        removed(&mut b, &x);
        saved(&ben, &b);
        branch(&project, &format!("{ben}-removed"), &ben);
        save(&project, &schema, &ben, &first);
        takes(&project, &ben, &format!("{ana}-gives")).unwrap();
        takes(&project, &ana, &format!("{ben}-removed")).unwrap();
        if undone {
            // Neither has the one that broke any more, so only the other is at stake.
            let mut b = session(&rows_on(&project, &schema, &ben), 1 << 43);
            removed(&mut b, &to_x);
            removed(&mut b, &x);
            saved(&ben, &b);
        }
        let mut a = session(&rows_on(&project, &schema, &ana), 1 << 42);
        removed(&mut a, &to_v);
        saved(&ana, &a);
        for (into, from) in [(&ana, &ben), (&ben, &ana)] {
            match merged(&project, &schema, into, from) {
                Ok(_) => assert_eq!(count(&format!("{into}-takes-{from}")), "0", "{undone}: {from} into {into} brings it back"),
                // Dolt says that they do not go together, or Archforge names what is at stake.
                Err(why) => {
                    let named = if undone { "both had changed U." } else { "both had changed X and U." };
                    assert!(refuses(&why) || why.contains(named), "{undone}: {from} into {into}: {why}");
                }
            }
        }
    }
    project.close().unwrap();
}

/// Archforge says of a merge it refuses what is at stake and how to go back, as the person reads it.
#[test]
fn a_merge_archforge_refuses_is_named_by_what_is_at_stake() {
    let x = Crossed::new("Said");
    let [one, other] = ["one", "other"].map(|name| x.head(name));
    x.takes("one", "other");
    let merge = x.head("one");
    let said = x.judged("one").unwrap_err().to_string();
    let wanted = format!(
        "two branches in it were merged after they had merged each other before, and both had changed Loose. \
         The merge may have lost something. \
         To take it back, run these commands in the project's database folder, in this order. \
         Run them one at a time, and stop when one reports an error.\n\
         dolt branch kept-{} {other}\n\
         dolt --branch=one reset --hard {one}\n\
         That takes the branch back to before the merge {merge}.\n\
         Then go on with one of these branches and make there again what only the others have. \
         Do not merge them with each other again.",
        &other[..8]
    );
    assert_eq!(said, wanted);
    x.project.close().unwrap();
}
