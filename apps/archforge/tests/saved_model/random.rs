//! Two people's branches made at random and merged in Dolt in both directions, and after a clean
//! merge once more, one of them on an earlier version restored. Whether a merge is refused is not
//! judged, only that both directions agree, and that a clean one keeps what every merge must
//! ([`joined`]). The gate runs few rounds; `MERGE_ROUNDS` and `MERGE_SEED` run more of them, others.

use archforge_diagram::DIAGRAM;
use archforge_mof::ClassId;
use archforge_uml::members::BUILT_IN;
use archforge_uml::{
    ASSOCIATION, ASSOCIATION_CLASS, CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DATA_TYPE, DEPENDENCY, ENUMERATION_LITERAL, INSTANCE_SPECIFICATION,
    INTERFACE, OPERATION, PACKAGE, PRIMITIVE_TYPE, STRUCTURE_DIAGRAM,
};

use super::merging::{Line, crowd, joined, kinds};
use super::*;

/// Numbers that look random and are the same for one seed.
struct Dice(std::cell::Cell<u64>);

impl Dice {
    /// One of `0..n`; 0 for none.
    fn roll(&self, n: usize) -> usize {
        let mut x = self.0.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.set(x);
        (x % n.max(1) as u64) as usize
    }

    /// One of `all`, one of the first three every other time, so that two branches meet at one.
    fn pick(&self, all: &[String]) -> Option<String> {
        let n = if self.roll(2) == 0 { all.len().min(3) } else { all.len() };
        all.get(self.roll(n)).cloned()
    }

    fn one<'a>(&self, all: &[&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }

    /// `n` of `all`, none twice, in any order.
    fn some<'a>(&self, n: usize, all: &[&'a str]) -> Vec<&'a str> {
        let mut left = all.to_vec();
        (0..n.min(all.len())).map(|_| left.remove(self.roll(left.len()))).collect()
    }
}

/// How many kinds of step there are, those of the history apart.
const KINDS: usize = 45;

/// Kinds of step that could only do harm together: those of one of these are what a round is about,
/// one time in three. A package becomes Types and gets primitive types; an object without a name is
/// moved and named; the attributes of a class are added, moved and removed; what stands inside one
/// entry of a list decided as a whole is changed.
const TOGETHER: [[usize; 4]; 4] = [[37, 38, 39, 39], [18, 19, 20, 21], [1, 3, 5, 8], [32, 33, 34, 35]];

/// A step of the kind `kind`, on what the model has now; none where it has nothing to do it on.
fn step(line: &Line, dice: &Dice, kind: usize, fresh: &str, o: &Named) -> Option<Edit> {
    let st = line.s.doc();
    let of = |class: ClassId| -> Vec<String> {
        let mut all: Vec<_> = st.alive().filter(|x| st.class_of(*x) == Ok(class) && st.container(*x).is_ok_and(|c| c.is_some())).collect();
        all.sort_by_key(|x| st.uuid(*x).unwrap());
        all.into_iter().map(|x| st.uuid(x).unwrap().to_string()).collect()
    };
    let (packages, classes) = (of(PACKAGE), of(CLASS));
    let attributes: Vec<String> = {
        let mut all: Vec<_> =
            st.alive().filter(|x| st.container(*x).is_ok_and(|c| c.is_some_and(|(_, list)| list == archforge_uml::class::OWNED_ATTRIBUTE))).collect();
        all.sort_by_key(|x| st.uuid(*x).unwrap());
        all.into_iter().map(|x| st.uuid(x).unwrap().to_string()).collect()
    };
    let objects = || -> Vec<String> {
        let held = |id: &String| st.by_uuid(Uuid::parse(id).unwrap()).is_some_and(|x| !archforge_uml::data_values::is_data_value(st, x));
        of(INSTANCE_SPECIFICATION).into_iter().filter(held).collect()
    };
    let there = |name: &str| o.get(name).filter(|id| st.by_uuid(Uuid::parse(id).unwrap()).is_some_and(|x| st.is_alive(x))).cloned();
    // A name others give too, now and then in another case, or one of its own.
    let few = dice.one(&["Same", "same", "Other", "Third"]).to_string();
    let name = if dice.roll(3) == 0 { few.clone() } else { fresh.to_string() };
    let maybe = if dice.roll(3) == 0 { String::new() } else { few.clone() };
    let builtin = if dice.roll(4) == 0 { dice.one(&["integer", "Text", "More"]) } else { dice.one(&BUILT_IN[..3]) };
    let digit = |dice: &Dice| (1 + dice.roll(4)).to_string();
    let money = |amount: &str| json!({ "fields": { "amount": amount, "currency": "EUR" } });
    let relates = |command: &'static str, from: (&str, String), to: (&str, String)| {
        let mut p = json!({});
        (p[from.0], p[to.0]) = (json!(from.1), json!(to.1));
        (command, p)
    };
    Some(match kind {
        0 => ("uml.class.add", json!({ "package": dice.pick(&packages)?, "name": name })),
        1 | 2 => ("uml.attribute.add", json!({ "class": dice.pick(&classes)?, "name": name, "at": dice.roll(5) as i64 - 1 })),
        3 | 4 => ("uml.attribute.move", json!({ "attribute": dice.pick(&attributes)?, "at": dice.roll(4) })),
        5 => ("uml.class.move", json!({ "class": dice.pick(&classes)?, "package": dice.pick(&packages)? })),
        6 => {
            let to = if dice.roll(3) == 0 { String::new() } else { dice.pick(&packages)? };
            ("uml.package.move", json!({ "package": dice.pick(&packages)?, "to": to }))
        }
        7 => ("uml.class.rename", json!({ "class": dice.pick(&classes)?, "name": name })),
        8 => {
            let all = [attributes, classes, objects(), of(DEPENDENCY), of(ENUMERATION_LITERAL), of(PRIMITIVE_TYPE)];
            ("element.remove", json!({ "ids": [dice.pick(&all[dice.roll(all.len())])?] }))
        }
        9 => ("element.remove", json!({ "ids": [dice.pick(&packages)?] })),
        10 => ("diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": dice.pick(&packages)?, "name": name })),
        11 => ("diagram.remove", json!({ "diagram": dice.pick(&of(DIAGRAM))? })),
        12 => ("diagram.set-type", json!({ "diagram": dice.pick(&of(DIAGRAM))?, "type": dice.one(&["class", "package", "object"]) })),
        13 => ("uml.stereotype.show-values", json!({ "diagram": dice.pick(&of(DIAGRAM))?, "show": dice.roll(3) > 0 })),
        14 => match dice.roll(3) {
            0 => relates("uml.generalization.add", ("specific", dice.pick(&classes)?), ("general", dice.pick(&classes)?)),
            1 => relates("uml.realization.add", ("class", dice.pick(&classes)?), ("interface", dice.pick(&of(INTERFACE))?)),
            _ => relates("uml.dependency.add", ("client", dice.pick(&classes)?), ("supplier", dice.pick(&classes)?)),
        },
        15 => match dice.roll(4) {
            0 => {
                let p = json!({ "importing_package": dice.pick(&packages)?, "imported_package": dice.pick(&packages)?, "visibility": "public" });
                ("uml.package-import.add", p)
            }
            1 => relates("uml.package-merge.add", ("receiving_package", dice.pick(&packages)?), ("merged_package", dice.pick(&packages)?)),
            2 => ("uml.profile.apply", json!({ "package": dice.pick(&packages)?, "profile": there("Applied")? })),
            _ => ("uml.stereotype.apply", json!({ "element": dice.pick(&classes)?, "stereotype": there("Entity")? })),
        },
        16 | 17 => match dice.pick(&of(DEPENDENCY)) {
            Some(it) => {
                let p = json!({ "relationship": it, "end": dice.one(&["source", "target"]), "class": dice.pick(&classes)? });
                ("uml.relationship.reconnect", p)
            }
            None => relates("uml.dependency.add", ("client", dice.pick(&classes)?), ("supplier", dice.pick(&classes)?)),
        },
        18 => ("uml.object.add", json!({ "package": dice.pick(&packages)?, "name": maybe })),
        19 | 20 => ("uml.object.move", json!({ "object": dice.pick(&objects())?, "package": dice.pick(&packages)? })),
        21 => ("uml.object.rename", json!({ "object": dice.pick(&objects())?, "name": maybe })),
        22 => ("uml.association-class.move", json!({ "association_class": dice.pick(&of(ASSOCIATION_CLASS))?, "package": dice.pick(&packages)? })),
        23 => ("uml.association-class.rename", json!({ "association_class": dice.pick(&of(ASSOCIATION_CLASS))?, "name": maybe })),
        24 => {
            let classifier = there("Template").or_else(|| dice.pick(&classes))?;
            ("uml.template-parameter.add", json!({ "classifier": classifier, "name": few, "kind": "class" }))
        }
        25 => ("uml.template-parameter.set", json!({ "parameter": dice.pick(&of(CLASSIFIER_TEMPLATE_PARAMETER))?, "name": few })),
        26 => ("element.remove", json!({ "ids": [dice.pick(&of(CLASSIFIER_TEMPLATE_PARAMETER))?] })),
        27 => {
            let (what, value) = (dice.one(&["default", "multiplicity"]), dice.one(&["", "1", "2..5", "3"]));
            let mut p = json!({ "attribute": there("a1").filter(|_| dice.roll(2) == 0).or_else(|| dice.pick(&attributes))? });
            p[what] = json!(value);
            ("uml.attribute.set", p)
        }
        28 => match dice.roll(3) {
            0 => ("er.primary-key.remove", json!({ "entity": there("wide")? })),
            1 => ("er.primary-key.set", json!({ "entity": there("t1")?, "columns": [there("t1 key")?], "name": maybe })),
            _ => {
                let columns: Vec<_> = dice.some(1 + dice.roll(2), &["c1", "c2", "c3"]).into_iter().filter_map(there).collect();
                ("er.primary-key.set", json!({ "entity": there("wide")?, "columns": columns, "name": maybe }))
            }
        },
        29 => match dice.roll(4) {
            0 => ("er.attribute.add", json!({ "entity": there("wide")?, "name": name, "type": "TEXT" })),
            1 => ("er.attribute.move", json!({ "attribute": there(dice.one(&["c1", "c2", "c3", "c4"]))?, "to": dice.roll(4) })),
            2 => ("er.attribute.remove", json!({ "attribute": there(dice.one(&["c2", "c3", "c4"]))? })),
            _ => ("er.entity.rename", json!({ "entity": there(dice.one(&["wide", "t1", "t2"]))?, "name": name })),
        },
        30 => {
            let columns: Vec<_> = dice.some(1 + dice.roll(3), &["c1", "c2", "c3"]).into_iter().filter_map(there).collect();
            if dice.roll(2) == 0 {
                ("er.index.set", json!({ "index": there("ix")?, "columns": columns, "name": "ix" }))
            } else {
                ("er.unique.set", json!({ "unique": there("uq")?, "columns": columns, "name": "uq", "nulls_distinct": true }))
            }
        }
        31 => {
            let values = dice.some(2, &["1", "2", "3", "4"]);
            ("uml.slot.set", json!({ "object": there("stock")?, "feature": "marks", "values": values }))
        }
        32 => {
            let (one, other) = (digit(dice), digit(dice));
            ("uml.slot.set", json!({ "object": there("stock")?, "feature": "prices", "values": [money(&one), money(&other)] }))
        }
        33 => {
            let pocket = json!({ "fields": { "held": [money(&digit(dice)), money(&digit(dice))] } });
            ("uml.slot.set", json!({ "object": there("stock")?, "feature": "pockets", "values": [pocket] }))
        }
        34 => {
            let values = dice.some(2, &["1", "2", "3", "4"]);
            (
                "uml.stereotype.set-value",
                json!({ "element": there("Graded")?, "stereotype": there("Rated")?, "property": "grades", "values": values }),
            )
        }
        35 => {
            let parameters: Vec<_> = dice.some(2, &["p", "q", "x"]).into_iter().map(|name| json!({ "name": name })).collect();
            ("uml.operation.set", json!({ "operation": dice.pick(&of(OPERATION))?, "name": few, "parameters": parameters }))
        }
        36 => ("uml.association.set-end", json!({ "association": dice.pick(&of(ASSOCIATION))?, "end": dice.roll(3), "role": few })),
        37 | 38 => {
            // Where the names of the built-in types matter: a primitive type comes, goes or gets one.
            let (package, primitive) = (dice.pick(&packages)?, dice.pick(&of(PRIMITIVE_TYPE)));
            match dice.roll(4) {
                0 | 1 => ("uml.primitive-type.add", json!({ "package": package, "name": builtin })),
                2 => ("uml.primitive-type.rename", json!({ "primitive_type": primitive?, "name": builtin })),
                _ => ("uml.classifier.set-owner", json!({ "classifier": primitive?, "owner": package })),
            }
        }
        39 => ("uml.package.rename", json!({ "package": dice.pick(&packages)?, "name": if dice.roll(2) == 0 { "Types" } else { &name } })),
        40 => ("uml.attribute.add", json!({ "class": dice.pick(&classes)?, "name": name, "type": dice.one(&BUILT_IN[..3]) })),
        41 => match dice.roll(3) {
            0 => ("uml.literal.add", json!({ "enumeration": there("Colour")?, "name": name })),
            1 => ("uml.literal.move", json!({ "literal": dice.pick(&of(ENUMERATION_LITERAL))?, "at": dice.roll(3) })),
            _ => {
                let literals = dice.some(1 + dice.roll(3), &["s", "m", "l", "xl"]);
                ("er.enum.set", json!({ "enum": there("size")?, "name": "size", "literals": literals }))
            }
        },
        42 => {
            let shown = [classes, packages, objects(), of(DATA_TYPE)];
            let p = json!({ "diagram": dice.pick(&of(DIAGRAM))?, "element": dice.pick(&shown[dice.roll(4)])?, "x": dice.roll(900), "y": 700 });
            ("diagram.place", p)
        }
        43 => ("element.describe", json!({ "element": dice.pick(&classes)?, "text": few })),
        _ => ("uml.classifier.set-owner", json!({ "classifier": dice.pick(&classes)?, "owner": dice.pick(&classes)? })),
    })
}

/// Does one step at random: of a kind in `focus` more often than not, so that two branches meet, and
/// about one in three a step of the history. Says what it did in `log`.
fn act(line: &mut Line, dice: &Dice, focus: &[usize], names: &mut u64, o: &Named, log: &mut Vec<String>) {
    let history = match dice.roll(16) {
        0 | 1 => Some(line.watched(|s| s.undo().ok()).0.map(|_| "undo".to_string())),
        2 => Some(line.watched(|s| s.redo().ok()).0.map(|_| "redo".to_string())),
        3 => {
            line.save();
            Some(Some("save".to_string()))
        }
        4 => {
            let n = dice.roll(line.versions.len());
            line.restore(n);
            Some(Some(format!("restore {n}")))
        }
        _ => None,
    };
    if let Some(done) = history {
        log.extend(done.map(|done| format!("{}: {done}", line.branch)));
        return;
    }
    // What the app refuses is tried as something else, a few times.
    for _ in 0..4 {
        let kind = if dice.roll(3) > 0 { focus[dice.roll(focus.len())] } else { dice.roll(KINDS) };
        *names += 1;
        let Some((command, mut p)) = step(line, dice, kind, &format!("N{names}"), o) else { continue };
        if command.starts_with("uml.package-") || command == "uml.relationship.reconnect" {
            p["expected_revision"] = json!({ "history": line.s.history(), "revision": line.s.revision() });
        }
        if line.watched(|s| s.execute(command, &p).is_ok()).0 {
            log.push(format!("{}: {command} {p}", line.branch));
            return;
        }
    }
}

/// Branches of a common version, itself made at random, each with steps of its own, versions saved
/// between them and versions restored, one of them undoing to before the common version.
#[test]
fn branches_made_at_random_lose_nothing_in_a_clean_merge() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let (rounds, seed) = (given("MERGE_ROUNDS").unwrap_or(12), given("MERGE_SEED").unwrap_or(995));
    let env = Env::new("merge-random");
    let schema = schema();
    let worlds = [crowd(), kinds()].map(|(s, o)| (rows_of(s.doc(), &schema), o));
    let project = project_of(&env, &schema, "Random", &worlds[0].0);
    for (n, (rows, _)) in worlds.iter().enumerate() {
        project.run_on_branch("main", &format!("CALL DOLT_BRANCH('world-{n}')")).unwrap();
        project.set_current_branch(SafeBranch::typed(&format!("world-{n}")).unwrap());
        project.write_model(&schema, rows).unwrap();
        project.commit("The world").unwrap();
        project.set_current_branch(SafeBranch::default());
    }
    let (mut clean, mut refused, mut names, mut done) = ([0, 0], [0, 0], 0, BTreeMap::<String, u32>::new());
    for round in 0..rounds {
        let dice = Dice(std::cell::Cell::new((seed << 20 | round) + 1));
        (0..8).for_each(|_| _ = dice.roll(2));
        let world = dice.roll(2);
        let (start, o) = &worlds[world];
        let mut focus: Vec<usize> = (0..4).map(|_| dice.roll(KINDS)).collect();
        if dice.roll(3) == 0 {
            focus = TOGETHER[dice.roll(TOGETHER.len())].to_vec();
        }
        let mut log = Vec::new();
        let at = |side: u64| (round + 1) << 32 | side << 28;
        let mut shared = Line::new(&project, &schema, &format!("shared-{round}"), &format!("world-{world}"), std::slice::from_ref(start), at(1));
        (0..dice.roll(6)).for_each(|_| act(&mut shared, &dice, &focus, &mut names, o, &mut log));
        shared.save();
        let mut lines = [("one", 2), ("other", 3)]
            .map(|(side, n)| Line::new(&project, &schema, &format!("{side}-{round}"), &shared.branch, &shared.versions, at(n)));
        std::mem::swap(&mut lines[0].s, &mut shared.s);
        let mut base = shared.versions.last().unwrap().clone();
        for again in 0..2 {
            for line in &mut lines {
                (0..1 + dice.roll(10)).for_each(|_| act(line, &dice, &focus, &mut names, o, &mut log));
                line.save();
            }
            let sides = lines.each_ref().map(|line| rows_on(&project, &schema, &line.branch));
            let branches = [lines[0].branch.clone(), lines[1].branch.clone()];
            let found = joined(&project, &schema, "at random", &base, sides.each_ref(), branches.each_ref().map(String::as_str))
                .unwrap_or_else(|why| panic!("round {round} of seed {seed}: {why}\nfocus {focus:?}\n{}", log.join("\n")));
            let Some(found) = found else {
                refused[again] += 1;
                break;
            };
            clean[again] += 1;
            if again == 1 {
                break;
            }
            // The merged version goes on: one edits it, the other also restores any version of either.
            let mut versions = lines[0].versions.clone();
            versions.extend(lines[1].versions.iter().cloned());
            versions.push(found.rows.clone());
            base = found.rows;
            let from = format!("{}-takes-{}", branches[0], branches[1]);
            lines = [("one-more", 4), ("other-more", 5)]
                .map(|(side, n)| Line::new(&project, &schema, &format!("{side}-{round}"), &from, &versions, at(n)));
            let n = dice.roll(versions.len());
            lines[1].restore(n);
            log.push(format!("merged; other-more restores {n}"));
        }
        for line in &log {
            *done.entry(line.split(' ').nth(1).unwrap_or_default().to_string()).or_default() += 1;
        }
    }
    println!("{rounds} rounds of seed {seed}: clean {clean:?}, refused {refused:?} (first and second merges)\n{done:?}");
    assert!(clean[0] > 0 && refused[0] > 0, "both outcomes were seen");
    project.close().unwrap();
}
