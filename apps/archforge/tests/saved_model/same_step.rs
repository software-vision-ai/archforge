//! The same step on two branches (cases 84 to 89): one that makes something only where it is not
//! there yet, or that puts one element in the place of another, makes the same element on both, so
//! the merge is clean and there is one. On one branch the element can go and be made again.

use archforge_diagram::{DIAGRAM, EDGE};
use archforge_er::{ENTITY, RELATIONSHIP, UNIQUE_CONSTRAINT};
use archforge_mof::digest::Digest;
use archforge_uml::{CLASS, EXTENSION, MODEL};

use super::*;

/// A project without the UML library: a profile of three stereotypes that extend nothing, a schema of
/// two tables with a mapping table between them, drawn on two diagrams, a relationship between them
/// that is not resolved, and two columns that are not unique.
pub(crate) fn unused() -> (Session, Named) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Unused", ids(0)).unwrap();
    let mut o = Named::new();
    for name in ["Marks", "Signs"] {
        o.insert(name, run(&mut s, "uml.profile.add", json!({ "name": name })));
    }
    for name in ["First", "Second", "Third"] {
        o.insert(name, run(&mut s, "uml.stereotype.add", json!({ "profile": o["Marks"], "name": name, "extends": [] })));
    }
    o.insert("shop", run(&mut s, "er.schema.add", json!({ "name": "shop" })));
    for (table, key) in [("left", "left key"), ("right", "right key")] {
        o.insert(table, run(&mut s, "er.entity.add", json!({ "schema": o["shop"], "name": table })));
        o.insert(key, run(&mut s, "er.attribute.add", json!({ "entity": o[table], "name": "id", "type": "BIGINT", "primary_key": true })));
    }
    for name in ["mail", "phone"] {
        o.insert(name, run(&mut s, "er.attribute.add", json!({ "entity": o["left"], "name": name, "type": "TEXT" })));
    }
    let many = |name: &str| {
        let ends = json!({ "from": o["left"], "to": o["right"], "from_end": "zero-or-more", "to_end": "zero-or-more" });
        let mut p = ends;
        p["name"] = json!(name);
        ("er.relationship.add", p)
    };
    let [resolved, open] = ["resolved", "open"].map(many);
    let resolved = made(&mut s, &resolved);
    o.insert("open", made(&mut s, &open));
    o.insert("between", run(&mut s, "er.relationship.resolve", json!({ "relationship": resolved, "name": "between" })));
    for name in ["drawn", "drawn too"] {
        o.insert(name, run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": o["shop"], "name": name })));
        for (x, table) in [(0, "left"), (400, "right"), (200, "between")] {
            run(&mut s, "diagram.place", json!({ "diagram": o[name], "element": o[table], "x": x, "y": 0 }));
        }
        run(&mut s, "diagram.connect-all", json!({ "diagram": o[name] }));
    }
    assert!(archforge_uml::profiles::library(s.doc()).is_none(), "no library yet");
    (s, o)
}

fn extends(e: &Do, stereotype: &str, metaclasses: &[&str]) -> Edit {
    ("uml.stereotype.set", json!({ "stereotype": e.id(stereotype), "extends": metaclasses }))
}

fn unique(e: &Do, column: &str, unique: bool) -> Edit {
    ("er.attribute.set-flags", json!({ "attribute": e.id(column), "primary_key": false, "nullable": "auto", "unique": unique }))
}

/// The id the flag of `column` gives its constraint, which the step fixes.
fn flagged(e: &Do, column: &str) -> Json {
    let column = Uuid::parse(e.id(column).as_str().unwrap()).unwrap();
    json!(Digest::of("er unique").with(&column.0).element().to_string())
}

/// Gives the constraint `of` the `columns` and the `name`; it is `$given` from then on.
fn constraint(e: &Do, of: Json, columns: &[&str], name: &str) -> Edit {
    ("er.unique.set", json!({ "unique": of, "columns": e.ids(columns), "name": name, "nulls_distinct": true, "as": "given" }))
}

fn collapse(e: &Do, table: &str) -> Edit {
    ("er.relationship.collapse", json!({ "entity": e.id(table) }))
}

/// 84 to 86: what a step makes once is there once when both branches took it, whatever each did
/// around it: undone and redone, undone and taken again, taken back and taken again, a version
/// restored in between. Where what it makes would differ in anything, the merge is refused.
#[test]
fn the_same_step_on_two_branches_makes_one_thing() {
    let all = unused();
    let e = Do(&all.1);
    // Each of the two diagrams shows the open relationship as well, by a line of its own.
    let one_relationship = || Want::Count(vec![(RELATIONSHIP, 2), (ENTITY, 2), (EDGE, 2 * 2)]);
    let one_constraint = || Want::Count(vec![(UNIQUE_CONSTRAINT, 1), (RELATIONSHIP, 3), (EDGE, 2 * 3)]);
    // Two stereotypes each extend every metaclass there is.
    let library = |classes: usize| Want::Count(vec![(MODEL, 1), (CLASS, classes), (EXTENSION, 2 * classes)]);
    let one_library = || library(1);
    let step = |n: usize, side: usize| match n {
        0 => collapse(&e, "between"),
        1 => unique(&e, "mail", true),
        _ => extends(&e, if side == 0 { "First" } else { "Second" }, &["Class"]),
    };
    let wants: [&dyn Fn() -> Want; 3] = [&one_relationship, &one_constraint, &one_library];
    let mut pairs: Vec<Pair> = Vec::new();
    for (n, want) in wants.into_iter().enumerate() {
        let what = ["84 a mapping table collapsed", "85 a column made unique by its flags", "86 the first extension"][n];
        let step = |side: usize| step(n, side);
        let ways = [
            vec![step(0)],
            vec![step(0), save(), undo(), save(), redo()],
            vec![step(0), save(), undo(), save(), step(0)],
            vec![step(0), undo(), step(0)],
            vec![step(0), save(), restore(0), step(0)],
            // The version that has it is restored, after one that has not.
            vec![step(0), save(), restore(0), restore(1)],
        ];
        for way in ways {
            pairs.push((what, vec![], [way, vec![step(1)]], want()));
        }
    }
    let on = |yes: bool| unique(&e, "mail", yes);
    pairs.extend([
        ("85 unique on, off and on / on", vec![], [vec![on(true), save(), on(false), save(), on(true)], vec![on(true)]], one_constraint()),
        (
            "85 a version that has the constraint restored, then off and on / on",
            vec![],
            [vec![on(true), save(), on(false), save(), restore(1), on(false), save(), on(true)], vec![on(true)]],
            one_constraint(),
        ),
        ("85 unique on and off / on", vec![], [vec![on(true), save(), on(false)], vec![on(true)]], one_constraint()),
        (
            "85 a column each made unique by its flags",
            vec![],
            [vec![on(true)], vec![unique(&e, "phone", true)]],
            Want::Count(vec![(UNIQUE_CONSTRAINT, 2)]),
        ),
        // Made anew, the constraint stands behind the other's, and no mark says so.
        (
            "85 unique off and on, so it stands last / a column added",
            vec![on(true), unique(&e, "phone", true)],
            [vec![on(false), save(), on(true)], vec![e.column("left", "more")]],
            Want::Count(vec![(UNIQUE_CONSTRAINT, 2)]),
        ),
        (
            "86 two metaclasses / the same of another stereotype",
            vec![],
            [vec![extends(&e, "First", &["Class", "Package"])], vec![extends(&e, "Second", &["Class", "Package"])]],
            library(2),
        ),
    ]);
    // A cell of what the step makes differs: its place, or what it says.
    let more = json!({ "from": e.id("right"), "to": e.id("left"), "name": "more" });
    let described = vec![e.describe("between", "Who knows whom"), collapse(&e, "between")];
    let by_hand = json!({ "entity": e.id("left"), "columns": e.ids(&["left key", "mail"]), "name": "both" });
    pairs.extend([
        (
            "84 a relationship added, then collapsed / collapsed",
            vec![],
            [vec![("er.relationship.add", more), collapse(&e, "between")], vec![collapse(&e, "between")]],
            Want::Refused("model_part"),
        ),
        ("84 described, then collapsed / collapsed", vec![], [described, vec![collapse(&e, "between")]], Want::Refused("er_relationship")),
        (
            "85 another constraint added, then unique by its flags / unique by its flags",
            vec![],
            [vec![("er.unique.add", by_hand), on(true)], vec![on(true)]],
            Want::Refused("model_part"),
        ),
        // The metaclass Association stands second in one library and first in the other. Fixed places
        // are for AR-998.
        (
            "86 Class and then Association / Association",
            vec![],
            [vec![extends(&e, "First", &["Class"]), extends(&e, "Third", &["Association"])], vec![extends(&e, "Second", &["Association"])]],
            Want::Refused("model_part"),
        ),
        (
            "86 the same stereotype on both",
            vec![],
            [vec![extends(&e, "First", &["Class"])], vec![extends(&e, "First", &["Class"])]],
            Want::Refused("model_claim"),
        ),
    ]);
    // 87 and 88 make a second one, which the spec accepts.
    let profile_diagram = || vec![("uml.profile.diagram", json!({ "profile": e.id("Marks") }))];
    let resolved = |name: &str| vec![("er.relationship.resolve", json!({ "relationship": e.id("open"), "name": name }))];
    pairs.extend([
        (
            "87 a profile's diagram made on both",
            vec![extends(&e, "First", &["Class"])],
            [profile_diagram(), profile_diagram()],
            Want::Count(vec![(DIAGRAM, 4)]),
        ),
        ("88 a relationship resolved into N / into M", vec![], [resolved("N"), resolved("M")], Want::Count(vec![(ENTITY, 5), (RELATIONSHIP, 6)])),
        ("88 a relationship resolved under no name on both", vec![], [resolved(""), resolved("")], Want::Refused("model_claim")),
    ]);
    hold("same-step", &all, &pairs);
}

/// 108 to 110 and 113: an id fixed by a step stands for what the step acts on. The constraint a
/// column's flag made goes on under a new id once it is given other columns, so what one branch made
/// anew by the flag never meets the other's constraint over several columns under one id.
#[test]
fn a_flags_constraint_given_other_columns_is_another_one_on_every_branch() {
    let all = unused();
    let e = Do(&all.1);
    let on = |yes: bool| unique(&e, "mail", yes);
    let removed = |what: Json| ("element.remove", json!({ "ids": [what] }));
    let set = |of: Json, columns: &[&str], name: &str| constraint(&e, of, columns, name);
    let flags = || flagged(&e, "mail");
    let widened = || set(flags(), &["mail", "phone"], "");
    let given = || json!("$given");
    let there = |n: usize| Want::Count(vec![(UNIQUE_CONSTRAINT, n), (RELATIONSHIP, 3), (EDGE, 2 * 3)]);
    let was_widened = || vec![on(true), widened()];
    hold(
        "flag-columns",
        &all,
        &[
            (
                "108 removed and set by the flag again / renamed",
                was_widened(),
                [vec![removed(given()), save(), on(true)], vec![set(given(), &["mail", "phone"], "other")]],
                Want::Refused("er_unique_constraint"),
            ),
            (
                "108 removed and set by the flag again / set by the flag",
                was_widened(),
                [vec![removed(given()), save(), on(true)], vec![on(true)]],
                Want::Refused("model_part"),
            ),
            ("109 given a column / the flag turned off", vec![on(true)], [vec![widened()], vec![on(false)]], there(1)),
            ("109 given a column / removed", vec![on(true)], [vec![widened()], vec![removed(flags())]], there(1)),
            ("110 given a column / given the same", vec![on(true)], [vec![widened()], vec![widened()]], there(2)),
            ("110 given a column / given another", vec![on(true)], [vec![widened()], vec![set(flags(), &["left key", "mail"], "")]], there(2)),
            (
                "113 renamed / the flag set again",
                vec![on(true)],
                [vec![set(flags(), &["mail"], "other")], vec![on(false), save(), on(true)]],
                there(1),
            ),
            (
                "113 renamed / the flag set again, so it stands last",
                vec![on(true), unique(&e, "phone", true)],
                [vec![set(flags(), &["mail"], "other")], vec![on(false), save(), on(true)]],
                there(2),
            ),
        ],
    );
}

/// 124 to 127: the relationship a mapping table is collapsed into stands for the table and its two ends,
/// and so do its lines. Both people go back to before the table was collapsed, give it ends and collapse it
/// again: with other ends it makes another relationship, so nothing said of the first passes to it and no
/// two are mixed, and with the same ends it makes the first again. The ends the other way round are other
/// ends, also where both are one table and only their roles tell them apart.
#[test]
fn a_mapping_table_given_other_ends_is_collapsed_into_another_relationship() {
    let mut all = unused();
    let (s, o) = &mut all;
    o.insert("third", run(s, "er.entity.add", json!({ "schema": o["shop"], "name": "third" })));
    run(s, "er.attribute.add", json!({ "entity": o["third"], "name": "id", "type": "BIGINT", "primary_key": true }));
    o.insert("table", run(s, "er.entity.add", json!({ "schema": o["shop"], "name": "table" })));
    for (x, table) in [(800, "third"), (600, "table")] {
        run(s, "diagram.place", json!({ "diagram": o["drawn"], "element": o[table], "x": x, "y": 0 }));
    }
    let e = Do(&all.1);
    let joins = |(end, role): (&str, &str)| {
        let p = json!({
            "from": e.id(end), "to": e.id("table"), "from_end": "exactly-one", "to_end": "zero-or-more", "from_role": role,
            "create_foreign_key": true, "identifying": true,
        });
        ("er.relationship.add", p)
    };
    let collapsed = |[from, to]: [(&str, &str); 2]| {
        let drawn = ("diagram.connect-all", json!({ "diagram": e.id("drawn") }));
        vec![joins(from), joins(to), drawn, ("er.relationship.collapse", json!({ "entity": e.id("table"), "as": "it" }))]
    };
    let ends = |from: &'static str, to: &'static str| collapsed([(from, ""), (to, "")]);
    let itself = |from: &'static str, to: &'static str| collapsed([("left", from), ("left", to)]);
    let again = |edits: Vec<Edit>| [vec![restore(0)], edits].concat();
    let named = || vec![("er.relationship.rename", json!({ "relationship": "$it", "name": "knows" }))];
    // Beside the others there are, `n` of what the table is collapsed into, each drawn by one line.
    let made = |n: usize| Want::Count(vec![(ENTITY, 4), (RELATIONSHIP, 3 + n), (EDGE, 2 * 3 + n)]);
    let first = || ends("left", "right");
    let round = || ends("right", "left");
    hold(
        "other-ends",
        &all,
        &[
            ("124 other ends / yet others", first(), [again(ends("third", "right")), again(ends("left", "third"))], made(2)),
            ("125 other ends / a new name", first(), [again(ends("third", "right")), named()], Want::Refused("er_relationship")),
            (
                "126 the ends the other way round / a role",
                first(),
                [again(round()), vec![("er.relationship.set-roles", json!({ "relationship": "$it", "from_role": "boss", "to_role": "" }))]],
                Want::Refused("er_relationship"),
            ),
            ("126 the ends the other way round on both", first(), [again(round()), again(round())], made(1)),
            (
                "126 one table at both ends, the other way round / one at an end",
                itself("boss", "worker"),
                [
                    again(itself("worker", "boss")),
                    vec![("er.relationship.set-ends", json!({ "relationship": "$it", "from_end": "zero-or-one", "to_end": "zero-or-more" }))],
                ],
                Want::Refused("er_relationship"),
            ),
            ("127 the same ends again / a new name", first(), [again(first()), named()], made(1)),
            ("127 the same ends again on both", first(), [again(first()), again(first())], made(1)),
        ],
    );
}

/// 89: an end added to an association of three on one branch while the other places its diamond on one
/// diagram and the class of the new end on another: the merge is clean, the lines are those the diagrams had,
/// and the new end has none until all are drawn.
#[test]
fn an_end_added_while_the_other_places_the_diamond_has_no_leg_until_all_are_drawn() {
    let env = Env::new("same-legs");
    let schema = schema();
    let (mut s, o) = crowd();
    // One diagram shows the four classes and not the diamond, the other all but the fourth class.
    let diagrams = [("no diamond", ["A", "B", "C", "D"], "meet"), ("no D", ["A", "B", "C", "meet"], "D")].map(|(name, shown, missing)| {
        let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": o["P"], "name": name }));
        for (n, what) in shown.into_iter().enumerate() {
            run(&mut s, "diagram.place", json!({ "diagram": d, "element": o[what], "x": 400 * n, "y": 0 }));
        }
        run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
        (d, missing)
    });
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Legs", &first);
    // The lines of the diagram `d` at the diamond, each with the class it goes to.
    let legs = |s: &Session, d: &str| -> BTreeSet<(String, Uuid)> {
        let st = s.doc();
        let [meet, d] = [&o["meet"], d].map(|id| st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
        let shown = |line: Obj, end: PropId| {
            let node = st.get(line, end).unwrap().as_ref().unwrap();
            st.get(node, archforge_diagram::node::ELEMENT).unwrap().as_ref()
        };
        let lines = st.list(d, archforge_diagram::diagram::EDGE).unwrap();
        let to = |line: Obj| match [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET].map(|end| shown(line, end)) {
            [Some(one), Some(other)] if one == meet => Some(other),
            [Some(one), Some(other)] if other == meet => Some(one),
            _ => None,
        };
        lines.iter().filter_map(Value::as_ref).filter_map(|line| Some((archforge_core::name_of(st, to(line)?), st.uuid(line).unwrap()))).collect()
    };
    let classes = |legs: &BTreeSet<(String, Uuid)>| legs.iter().map(|(class, _)| class.clone()).collect::<Vec<_>>();
    let mut lines = [("ends", 1 << 40), ("places", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    lines[0].does(&("uml.association.add-end", json!({ "association": o["meet"], "class": o["D"] })));
    for (d, missing) in &diagrams {
        lines[1].does(&("diagram.place", json!({ "diagram": d, "element": o[*missing], "x": 400, "y": 400 })));
    }
    lines.iter_mut().for_each(Line::save);
    let sides = [&lines[0].versions[1], &lines[1].versions[1]];
    let mut found = joined(&project, &schema, &Base::One(first.clone()), sides, ["ends", "places"]).unwrap().unwrap();
    assert_eq!(found.findings, Vec::<&str>::new());
    for (d, missing) in &diagrams {
        let drawn = legs(&found.session, d);
        assert_eq!(drawn, legs(&lines[1].s, d), "{missing} placed: the lines are those the branch that placed it has");
        // A diamond just placed has no line yet; the diagram that had it has one for each end but the new.
        let had: &[&str] = if *missing == "D" { &["A", "B", "C"] } else { &[] };
        assert_eq!(classes(&drawn), had, "{missing} placed: the new end has no line yet");
        run(&mut found.session, "diagram.connect-all", json!({ "diagram": d }));
        let all = legs(&found.session, d);
        assert!(all.is_superset(&drawn), "{missing} placed: the lines that were there stay");
        assert_eq!(classes(&all), ["A", "B", "C", "D"], "{missing} placed: every end has its line");
    }
    project.close().unwrap();
}
