//! Three people's branches made at random and merged in Dolt, two at a time and in both directions,
//! up to five times in a row: merged branches among themselves and with ones that have gone on since,
//! with the same step taken on both now and then and earlier versions restored in between. Whether a
//! merge is refused is not judged, only that both directions agree, and that a clean one keeps what
//! every merge must ([`joined`]). The gate runs few rounds; `MERGE_ROUNDS` and `MERGE_SEED` run more
//! of them, others, and so does the long run.

use archforge_diagram::DIAGRAM;
use archforge_er::{ATTRIBUTE, ENTITY, RELATIONSHIP};
use archforge_mof::ClassId;
use archforge_uml::members::BUILT_IN;
use archforge_uml::{
    ASSOCIATION, ASSOCIATION_CLASS, CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DATA_TYPE, DEPENDENCY, ENUMERATION_LITERAL, GENERALIZATION,
    INSTANCE_SPECIFICATION, INTERFACE, INTERFACE_REALIZATION, OPERATION, PACKAGE, PRIMITIVE_TYPE, PROFILE, PROPERTY, STEREOTYPE, STRUCTURE_DIAGRAM,
    TEMPLATE_BINDING,
};

use super::merging::{Base, Line, crowd, joined, kinds, ordered, same_step};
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
const KINDS: usize = 62;

/// The kinds of step that make something once, whoever takes them, or make it anew where another
/// stands: what two branches would both do.
const ONCE: [usize; 6] = [40, 53, 54, 55, 56, 24];

/// Kinds of step that could only do harm together, with the world they are for: those of one of these
/// are what a round is about, one time in two. A package becomes Types or is it no longer while
/// primitive types come and go and built-in ones are used first; an object without a name is moved and
/// named; the attributes of a class are added, moved and removed; what stands inside one entry of a
/// list decided as a whole is changed; stereotypes are moved, renamed and extend other metaclasses;
/// tables are taken away, collapsed and get keys and constraints; ends and qualifiers change; the entries
/// of lists decided as a whole are moved, some added and some removed.
const TOGETHER: [(usize, [usize; 4]); 10] = [
    (1, [37, 38, 39, 39]),
    (1, [6, 39, 40, 56]),
    (0, [18, 19, 20, 21]),
    (0, [1, 3, 5, 8]),
    (0, [32, 33, 34, 35]),
    (2, [55, 55, 55, 15]),
    (2, [51, 52, 53, 54]),
    (0, [28, 29, 50, 54]),
    (0, [46, 47, 49, 57]),
    (3, [59, 60, 61, 24]),
];

/// The most merges one round makes, of which as many follow each other as are clean.
const MERGES: usize = 5;

/// A step of the kind `kind`, on what the model has now; none where it has nothing to do it on.
fn step(st: &Store, dice: &Dice, kind: usize, fresh: &str, o: &Named) -> Option<Edit> {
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
    let qualifiers = || -> Vec<String> {
        let held = |id: &String| {
            let x = st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
            st.container(x).is_ok_and(|c| c.is_some_and(|(_, list)| list == archforge_uml::property::QUALIFIER))
        };
        of(PROPERTY).into_iter().filter(held).collect()
    };
    let there = |name: &str| o.get(name).filter(|id| st.by_uuid(Uuid::parse(id).unwrap()).is_some_and(|x| st.is_alive(x))).cloned();
    // A name others give too, now and then in another case, or one of its own.
    let few = dice.one(&["Same", "same", "Other", "Third"]).to_string();
    let name = if dice.roll(3) == 0 { few.clone() } else { fresh.to_string() };
    let maybe = if dice.roll(3) == 0 { String::new() } else { few.clone() };
    let builtin = if dice.roll(4) == 0 { dice.one(&["integer", "Text", "More"]) } else { dice.one(&BUILT_IN) };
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
        40 => ("uml.attribute.add", json!({ "class": dice.pick(&classes)?, "name": name, "type": dice.one(&BUILT_IN) })),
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
        44 => ("uml.classifier.set-owner", json!({ "classifier": dice.pick(&classes)?, "owner": dice.pick(&classes)? })),
        45 => {
            let parent = if dice.roll(2) == 0 { String::new() } else { dice.pick(&packages)? };
            ("uml.package.add", json!({ "parent": parent, "name": name }))
        }
        46 => {
            let association = dice.pick(&[of(ASSOCIATION), of(ASSOCIATION_CLASS)].concat());
            let ty = if dice.roll(2) == 0 { "" } else { dice.one(&BUILT_IN) };
            match dice.pick(&qualifiers()) {
                Some(it) if dice.roll(2) == 0 => ("uml.qualifier.set", json!({ "qualifier": it, "name": few, "type": ty })),
                _ => ("uml.qualifier.add", json!({ "association": association?, "end": dice.roll(2), "name": few, "type": ty })),
            }
        }
        47 => {
            let (one, two) = (dice.pick(&classes)?, dice.pick(&classes)?);
            match dice.pick(&of(TEMPLATE_BINDING)) {
                Some(it) if dice.roll(3) > 0 => ("uml.template-binding.set", json!({ "binding": it, "arguments": { "T": one } })),
                _ => {
                    let (template, arguments) =
                        if dice.roll(2) == 0 { ("Pair", json!({ "T": one, "V": two })) } else { ("Template", json!({ "T": one })) };
                    ("uml.template-binding.add", json!({ "bound": dice.pick(&classes)?, "template": there(template)?, "arguments": arguments }))
                }
            }
        }
        48 => {
            let (diagram, target) = (there("Objects")?, there(dice.one(&["seen don", "seen A", "seen B", "line"]))?);
            match dice.roll(3) {
                0 => ("diagram.note", json!({ "diagram": diagram, "text": few })),
                _ => ("diagram.link-note", json!({ "diagram": diagram, "note": there("note")?, "target": target })),
            }
        }
        49 => {
            let (association, end) = (dice.pick(&of(ASSOCIATION))?, dice.roll(4));
            match dice.roll(4) {
                0 => ("uml.association.add-end", json!({ "association": association, "class": dice.pick(&classes)? })),
                1 => ("uml.association.remove-end", json!({ "association": association, "end": end, "binary": dice.roll(2) == 0 })),
                _ => ("uml.association.reconnect-end", json!({ "association": association, "end": end, "class": dice.pick(&classes)? })),
            }
        }
        50 => ("er.entity.remove", json!({ "entity": dice.pick(&of(ENTITY))? })),
        51 => {
            let many =
                json!({ "from": dice.pick(&of(ENTITY))?, "to": dice.pick(&of(ENTITY))?, "from_end": "zero-or-more", "to_end": "zero-or-more" });
            ("er.relationship.add", many)
        }
        52 => ("er.relationship.resolve", json!({ "relationship": dice.pick(&of(RELATIONSHIP))?, "name": maybe })),
        53 => ("er.relationship.collapse", json!({ "entity": dice.pick(&of(ENTITY))? })),
        54 => {
            let (key, unique) = (dice.roll(5) == 0, dice.roll(3) > 0);
            let p = json!({ "attribute": dice.pick(&of(ATTRIBUTE))?, "primary_key": key, "nullable": "auto", "unique": unique });
            ("er.attribute.set-flags", p)
        }
        55 => {
            let mut p = json!({ "stereotype": dice.pick(&of(STEREOTYPE))? });
            match dice.roll(5) {
                0 => p["name"] = json!(few),
                1 => p["profile"] = json!(dice.pick(&of(PROFILE))?),
                _ => p["extends"] = json!(dice.some(dice.roll(3), &["Class", "Package", "Association"])),
            }
            ("uml.stereotype.set", p)
        }
        56 => {
            let own = [classes, of(PRIMITIVE_TYPE), vec![String::new()]];
            let ty = if dice.roll(2) == 0 { dice.one(&BUILT_IN).to_string() } else { dice.pick(&own[dice.roll(3)])? };
            ("uml.attribute.set", json!({ "attribute": dice.pick(&attributes)?, "type": ty }))
        }
        57 => {
            let all = [ASSOCIATION, GENERALIZATION, INTERFACE_REALIZATION, TEMPLATE_BINDING].map(&of);
            let p = json!({ "relationship": dice.pick(&all[dice.roll(4)])?, "end": dice.one(&["source", "target"]), "class": dice.pick(&classes)? });
            ("uml.relationship.reconnect", p)
        }
        58 => {
            let parameter = json!({ "classifier": dice.pick(&classes)?, "name": dice.one(&BUILT_IN), "kind": "primitive-type" });
            ("uml.template-parameter.add", parameter)
        }
        59 => ("uml.qualifier.move", json!({ "qualifier": dice.pick(&qualifiers())?, "at": dice.roll(4) })),
        60 => {
            let parameter = dice.pick(&of(CLASSIFIER_TEMPLATE_PARAMETER))?;
            ("uml.template-parameter.move", json!({ "parameter": parameter, "at": dice.roll(4) }))
        }
        _ => ("element.remove", json!({ "ids": [dice.pick(&qualifiers())?] })),
    })
}

/// For the move of an entry of a list decided as a whole by one place, the move of the entry whose place it
/// takes, which gives the list of `st` the same order; none for any other edit.
fn by_the_other(st: &Store, (command, p): &Edit) -> Option<Edit> {
    let key = match *command {
        "uml.qualifier.move" => "qualifier",
        "uml.template-parameter.move" => "parameter",
        _ => return None,
    };
    let entry = st.by_uuid(Uuid::parse(p[key].as_str()?)?)?;
    let (owner, list) = st.container(entry).ok()??;
    let all = st.list(owner, list).ok()?;
    let (from, to) = (all.iter().position(|e| e.as_ref() == Some(entry))?, usize::try_from(p["at"].as_u64()?).ok()?);
    let other = all.get(to).filter(|_| from.abs_diff(to) == 1)?.as_ref()?;
    let mut p = json!({ "at": from });
    p[key] = json!(st.uuid(other).ok()?.to_string());
    Some((command, p))
}

/// `edit` on `line`; whether the app takes it.
fn does(line: &mut Line, (command, p): &Edit) -> bool {
    let mut p = p.clone();
    if command.starts_with("uml.package-") || *command == "uml.relationship.reconnect" {
        p["expected_revision"] = json!({ "history": line.s.history(), "revision": line.s.revision() });
    }
    line.watched(|s| s.execute(command, &p).is_ok()).0
}

/// The steps made so far, for a failure to say, and how often each kind was.
#[derive(Default)]
struct Log {
    steps: Vec<String>,
    kinds: BTreeMap<usize, u32>,
    names: u64,
}

/// Does one step at random: of a kind in `focus` more often than not, so that two branches meet, and
/// about one in three a step of the history. Gives the edit, if it was one, and says what it did in
/// `log`.
fn act(line: &mut Line, dice: &Dice, focus: &[usize], o: &Named, log: &mut Log) -> Option<Edit> {
    let history = match dice.roll(16) {
        0 | 1 => Some(line.watched(|s| s.undo().ok()).0.map(|_| "undo".to_string())),
        2 => Some(line.watched(|s| s.redo().ok()).0.map(|_| "redo".to_string())),
        3 => {
            line.save();
            Some(Some("save".to_string()))
        }
        4 => {
            let n = dice.roll(line.versions.len());
            Some(line.restore(n).then(|| format!("restore {n}")))
        }
        _ => None,
    };
    if let Some(done) = history {
        log.steps.extend(done.map(|done| format!("{}: {done}", line.branch)));
        return None;
    }
    // What the app refuses is tried as something else, a few times.
    for _ in 0..6 {
        let kind = if dice.roll(3) > 0 { focus[dice.roll(focus.len())] } else { dice.roll(KINDS) };
        log.names += 1;
        let Some(edit) = step(line.s.doc(), dice, kind, &format!("N{}", log.names), o) else { continue };
        if does(line, &edit) {
            *log.kinds.entry(kind).or_default() += 1;
            log.steps.push(format!("{}: {} {}", line.branch, edit.0, edit.1));
            return Some(edit);
        }
    }
    None
}

/// The worlds a round starts from.
fn worlds() -> [(Session, Named); 4] {
    [crowd(), kinds(), same_step::unused(), ordered()]
}

/// Every kind of step can be taken in some world, so no round only seems to try it.
#[test]
fn every_kind_of_step_at_random_is_one_the_app_takes() {
    let mut taken = BTreeSet::new();
    for (n, (mut s, o)) in (1..).zip(worlds()) {
        let dice = Dice(std::cell::Cell::new(n));
        for round in 0..40 {
            for kind in 0..KINDS {
                let Some((command, mut p)) = step(s.doc(), &dice, kind, &format!("N{round} {kind}"), &o) else { continue };
                if command.starts_with("uml.package-") || command == "uml.relationship.reconnect" {
                    p["expected_revision"] = json!({ "history": s.history(), "revision": s.revision() });
                }
                // Undone, so that no kind takes away what another needs.
                let revision = s.revision();
                if s.execute(command, &p).is_ok() && s.revision() != revision {
                    taken.insert((kind, command));
                    s.undo().unwrap();
                }
            }
        }
    }
    let kinds: BTreeSet<usize> = taken.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, (0..KINDS).collect(), "each kind was taken");
    let commands: BTreeSet<&str> = taken.iter().map(|(_, command)| *command).collect();
    for command in [
        "diagram.link-note",
        "er.attribute.set-flags",
        "er.entity.remove",
        "er.primary-key.set",
        "er.relationship.add",
        "er.relationship.collapse",
        "er.relationship.resolve",
        "uml.association.add-end",
        "uml.association.reconnect-end",
        "uml.association.remove-end",
        "uml.qualifier.add",
        "uml.qualifier.move",
        "uml.relationship.reconnect",
        "uml.stereotype.set",
        "uml.template-binding.add",
        "uml.template-binding.set",
        "uml.template-parameter.move",
    ] {
        assert!(commands.contains(command), "{command} was taken");
    }
}

/// What Dolt compares two branches with as it merges them, and how many versions that is made of: the
/// newest ones both come from. Mostly there is one. Branches that were merged both ways before and
/// have gone on since have two, neither older than the other, and Dolt compares with what those merge
/// into. (Its `DOLT_MERGE_BASE` names one of them all the same, and which one is chance: against that
/// one alone, what a version restored since brought back or took away reads as a fault.) The two may
/// clash, as each branch may have taken its part of a clash back before it took the other's version.
/// Then there is no such version, and each of them is given, with what they come from in turn. So it is
/// with three versions and more, which Dolt merges one after the other.
pub(super) fn bases_of(project: &Project, schema: &ModelSchema, branches: [&str; 2]) -> (Base, usize) {
    let from = common(project, branches);
    (made_of(project, schema, branches[0], &from), from.len())
}

/// The newest versions both of `two` come from, each named by a branch or as a version.
fn common(project: &Project, two: [&str; 2]) -> Vec<String> {
    working(project).query(format!("SELECT CAST(merge_base AS CHAR) FROM DOLT_MERGE_BASES('{}', '{}')", two[0], two[1])).unwrap()
}

/// What the versions `all`, which the branch `on` comes from, come to: one as it is, and two that go
/// together as they are merged. Two that clash, and three or more, are given each with what each two of them
/// come from, as nothing Dolt makes says what those come to.
fn made_of(project: &Project, schema: &ModelSchema, on: &str, all: &[String]) -> Base {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let read = |version: &String| project.version_reader().read_model_on(schema, &SafeBranch::typed(on).unwrap(), version).unwrap();
    if let [only] = all {
        return Base::One(read(only));
    }
    if let [one, other] = all {
        let branch = format!("made-of-{}", MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        project.run_on_branch(on, &format!("CALL DOLT_BRANCH('{branch}', '{one}')")).unwrap();
        let merge = format!("CALL DOLT_MERGE('--author', 'Test <test@example.invalid>', '-m', 'Both', '{other}')");
        // The two may have several common versions themselves, so the judging has a say here as well.
        let taken = match project.run_on_branch(&branch, &merge) {
            Ok(()) => judged(project, schema, &branch).map_err(|e| (matches!(e, archforge_project::Error::BadMerge { .. }), e.to_string())),
            Err(why) => Err((refuses(&why), why)),
        };
        match taken {
            Ok(_) => return Base::One(rows_on(project, schema, &branch)),
            Err((clash, why)) => assert!(clash, "what {all:?} come to: {why}"),
        }
    }
    let pairs = all.iter().enumerate().flat_map(|(n, one)| all[n + 1..].iter().map(move |other| [one, other]));
    let from = pairs.map(|[one, other]| made_of(project, schema, on, &common(project, [one, other]))).collect();
    Base::Several(all.iter().map(read).collect(), from)
}

/// Two branches merged both ways that go on: one restores the version from before the other's work,
/// and the other goes on with both. Merged again, what the restored version lacks stays away and what
/// it has again stays, whichever of the two versions both come from Dolt might have picked, and the
/// other's new work is there.
#[test]
fn a_version_restored_after_a_merge_both_ways_stands_when_merged_again() {
    let env = Env::new("merge-crossed");
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Crossed", &first);
    let mut lines = [("adds", 1 << 40), ("removes", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    let added = made(&mut lines[0].s, &("uml.class.add", json!({ "package": o["P"], "name": "Added" })));
    made(&mut lines[1].s, &("element.remove", json!({ "ids": [o["Loose"]] })));
    lines.iter_mut().for_each(Line::save);
    let is_there = |rows: &rows::Rows, id: &str| {
        let id = rows::Cell::Id(Uuid::parse(id).unwrap());
        rows.tables.iter().flatten().any(|row| row[0] == id)
    };
    let sides = lines.each_ref().map(|line| line.versions.last().unwrap());
    let both = joined(&project, &schema, &Base::One(first.clone()), sides, ["adds", "removes"]).unwrap().unwrap().rows;
    assert_eq!([&added, &o["Loose"]].map(|id| is_there(&both, id)), [true, false]);
    let versions = [first, both];
    let mut restores = Line::new(&project, &schema, "restores", "adds-takes-removes", &versions, 1 << 42);
    let mut goes_on = Line::new(&project, &schema, "goes-on", "removes-takes-adds", &versions, 1 << 43);
    assert!(restores.restore(0));
    let later = made(&mut goes_on.s, &("uml.class.add", json!({ "package": o["Q"], "name": "Later" })));
    goes_on.save();
    let names = ["restores", "goes-on"];
    let (base, from) = bases_of(&project, &schema, names);
    assert!(from == 2 && base == Base::One(versions[1].clone()), "both come from two versions, compared with what those merged into");
    let sides = [&restores, &goes_on].map(|line| line.versions.last().unwrap());
    let found = joined(&project, &schema, &base, sides, names).unwrap().expect("merged").rows;
    let there = [&added, &o["Loose"], &later].map(|id| is_there(&found, id));
    assert_eq!(there, [false, true, true], "as the restored version has it, and with what was added since");
    project.close().unwrap();
}

/// Two branches may come from two versions that clash: each took its own part of the clash back and
/// then took the other's version. Merged, they are refused while they differ there, and clean once
/// one says what the other does; what only one of them did beside it is kept.
#[test]
fn branches_that_come_from_two_versions_that_clash_merge_once_they_agree() {
    let env = Env::new("merge-clashing");
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Clashing", &first);
    let called = |name: &str| ("uml.class.rename", json!({ "class": o["Loose"], "name": name }));
    let was = archforge_core::name_of(s.doc(), s.doc().by_uuid(Uuid::parse(&o["Loose"]).unwrap()).unwrap());
    let mut lines = [("one", 1 << 40), ("other", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    for (line, name) in lines.iter_mut().zip(["Red", "Blue"]) {
        made(&mut line.s, &called(name));
        line.save();
        project.run_on_branch(&line.branch, &format!("CALL DOLT_BRANCH('{}-clashes')", line.branch)).unwrap();
        made(&mut line.s, &called(&was));
        line.save();
    }
    for (into, from) in [("one", "other-clashes"), ("other", "one-clashes")] {
        let merge = format!("CALL DOLT_MERGE('--author', 'Test <test@example.invalid>', '-m', 'Taken', '{from}')");
        project.run_on_branch(into, &merge).unwrap();
    }
    let both = ["one", "other"].map(|name| rows_on(&project, &schema, name));
    let mut goes_on = [("reds", "other", &both[1], 1 << 42), ("blues", "one", &both[0], 1 << 43)]
        .map(|(branch, from, rows, start)| Line::new(&project, &schema, branch, from, std::slice::from_ref(rows), start));
    let added = goes_on.each_mut().map(|line| {
        let added = made(&mut line.s, &("uml.class.add", json!({ "package": o["Q"], "name": format!("Of {}", line.branch) })));
        line.save();
        added
    });
    let names = ["reds", "blues"];
    let (base, from) = bases_of(&project, &schema, names);
    assert!(base.clashes() && from == 2, "both come from two versions, and those clash");
    let sides = goes_on.each_ref().map(|line| line.versions.last().unwrap());
    assert!(joined(&project, &schema, &base, sides, names).unwrap().is_none(), "Red and Blue");

    made(&mut goes_on[1].s, &called("Red"));
    goes_on[1].save();
    project.run_on_branch("blues", "CALL DOLT_BRANCH('agrees')").unwrap();
    let names = ["reds", "agrees"];
    let (base, _) = bases_of(&project, &schema, names);
    let sides = goes_on.each_ref().map(|line| line.versions.last().unwrap());
    let found = joined(&project, &schema, &base, sides, names).unwrap().expect("merged");
    let opened = archforge_notations::NOTATIONS.session_from_rows(&found.rows, ids(1 << 44)).unwrap();
    let st = opened.doc();
    let name = |id: &str| archforge_core::name_of(st, st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
    assert_eq!([&o["Loose"], &added[0], &added[1]].map(|id| name(id)), ["Red", "Of reds", "Of blues"]);
    project.close().unwrap();
}

/// Crosses two branches, each with a version saved since the one it had `before`: each goes back, most
/// often to that one, and takes what the other had saved. Where a `third` is given, by its branch and what
/// it has, both take that as well, so that they come from three versions. Gives the two merged branches with
/// their rows, if all these merges are taken.
fn cross_again(
    project: &Project,
    schema: &ModelSchema,
    mut lines: [&mut Line; 2],
    before: [usize; 2],
    third: Option<(String, rows::Rows)>,
    dice: &Dice,
    steps: &mut Vec<String>,
) -> Option<[(String, rows::Rows); 2]> {
    let marks = [0, 1].map(|n| {
        let line = &mut *lines[n];
        let mark = format!("{}-saved-{}", line.branch, steps.len());
        project.run_on_branch(&line.branch, &format!("CALL DOLT_BRANCH('{mark}')")).unwrap();
        let saved = line.versions.last().unwrap().clone();
        let back = if dice.roll(4) > 0 { before[n] } else { dice.roll(line.versions.len()) };
        if line.restore(back) {
            steps.push(format!("{}: restore {back} to cross", line.branch));
            line.save();
        }
        (mark, saved)
    });
    let mut taken = Vec::new();
    for (line, others) in lines.iter().zip([&marks[1], &marks[0]]) {
        let mut into = line.branch.clone();
        for (from, has) in [others].into_iter().chain(&third) {
            let names = [into.as_str(), from.as_str()];
            let (base, _) = bases_of(project, schema, names);
            let sides = [&rows_on(project, schema, names[0]), has];
            let found = joined(project, schema, &base, sides, names).unwrap_or_else(|why| panic!("{names:?} cross: {why}\n{}", steps.join("\n")));
            found?;
            into = format!("{into}-takes-{from}");
        }
        let rows = rows_on(project, schema, &into);
        taken.push((into, rows));
    }
    let with = third.map(|(third, _)| format!(", and both took {third}")).unwrap_or_default();
    steps.push(format!("{}: crossed with {}{with}", lines[0].branch, lines[1].branch));
    taken.try_into().ok()
}

/// Branches of a common version, itself made at random, each with steps of its own, versions saved
/// between them and versions restored, one of them undoing to before the common version; and what they
/// were merged into, again and again. In every third round the two that are merged have crossed before
/// ([`cross_again`]), so that some come from versions that clash and some from three. A merge Archforge
/// refuses counts as refused, and one it takes keeps every promise, whatever its branches come from.
///
/// `MERGE_SEED` and `MERGE_ROUNDS` run it with others than the gate's. No fault is known.
#[test]
fn branches_made_at_random_lose_nothing_in_a_clean_merge() {
    let rounds = given("MERGE_ROUNDS").unwrap_or(12);
    merged_at_random(rounds, given("MERGE_SEED").unwrap_or(995)).every_case(rounds);
}

/// The same with other branches each time. What a few rounds meet is up to their seed, so only many are asked for it.
#[test]
#[ignore = "a long run"]
fn long_run_branches_made_at_random() {
    let rounds = given("LONG_ROUNDS").unwrap_or(40);
    let met = merged_at_random(rounds, given("LONG_SEED").unwrap_or(1028));
    if rounds >= 100 {
        met.every_case(rounds);
    }
}

/// What the rounds of [`merged_at_random`] have met.
struct Met {
    /// The merges by how many clean ones came before them.
    clean: [u32; MERGES],
    refused: [u32; MERGES],
    /// Those of branches merged both ways before, and those that come from two versions that clash.
    crossed: u32,
    clashing: u32,
    /// Those that come from three versions or more, and how many of these were clean.
    many: [u32; 2],
    /// How many kinds of step there were.
    kinds: usize,
}

impl Met {
    /// Fails if a case that the `rounds` are there for was not met.
    fn every_case(&self, rounds: u64) {
        assert!(self.clean[2] > 0 && self.refused.iter().sum::<u32>() > 0, "three in a row were clean, and some were refused");
        assert!(self.crossed > 0, "branches merged both ways before were merged again");
        assert!(self.clashing > 0, "some of them came from two versions that clash");
        assert!(self.many[0] > 0, "some of them came from three versions or more");
        if rounds >= 100 {
            assert_eq!(self.kinds, KINDS, "every kind of step was taken");
        }
    }
}

/// `rounds` rounds of `seed`.
fn merged_at_random(rounds: u64, seed: u64) -> Met {
    println!("{rounds} rounds of seed {seed}");
    let env = Env::new("merge-random");
    let schema = schema();
    let worlds = worlds().map(|(s, o)| (rows_of(s.doc(), &schema), o));
    let project = project_of(&env, &schema, "Random", &worlds[0].0);
    for (n, (rows, _)) in worlds.iter().enumerate() {
        project.run_on_branch("main", &format!("CALL DOLT_BRANCH('world-{n}')")).unwrap();
        goes_to(&project, SafeBranch::typed(&format!("world-{n}")).unwrap());
        project.write_model(&schema, rows).unwrap();
        project.commit("The world").unwrap();
        project.set_current_branch(SafeBranch::default());
    }
    let (mut clean, mut refused, mut in_a_row) = ([0; MERGES], [0; MERGES], [0; MERGES + 1]);
    let (mut log, mut done, mut crossed, mut clashing, mut agreed) = (Log::default(), BTreeMap::<String, u32>::new(), 0, 0, 0);
    // Of the merges that come from three versions or more, how many there were and how many were clean.
    let mut many = [0; 2];
    // The clean merges of two branches that gave a list one order by moving different entries.
    let mut turned = 0;
    for round in 0..rounds {
        let dice = Dice(std::cell::Cell::new((seed << 20 | round) + 1));
        (0..8).for_each(|_| _ = dice.roll(2));
        let (world, focus) = match dice.roll(2) {
            0 => TOGETHER[dice.roll(TOGETHER.len())],
            // Two that cross are to meet.
            _ if round % 3 == 0 => TOGETHER[dice.roll(TOGETHER.len())],
            _ => (dice.roll(worlds.len()), [(); 4].map(|()| dice.roll(KINDS))),
        };
        let (start, o) = &worlds[world];
        log.steps.clear();
        let mut opened = 0;
        let mut branch = |from: &str, versions: &[rows::Rows]| {
            opened += 1;
            Line::new(&project, &schema, &format!("r{round}-{opened}"), from, versions, (round + 1) << 32 | opened << 26)
        };
        let mut shared = branch(&format!("world-{world}"), std::slice::from_ref(start));
        (0..dice.roll(6)).for_each(|_| _ = act(&mut shared, &dice, &focus, o, &mut log));
        shared.save();
        let mut lines = [(); 3].map(|()| branch(&shared.branch, &shared.versions));
        std::mem::swap(&mut lines[0].s, &mut shared.s);
        let (mut row, mut longest) = (0, 0);
        for merge in 0..MERGES {
            let one = dice.roll(3);
            let other = (one + 1 + dice.roll(2)) % 3;
            let before = [one, other].map(|n| lines[n].versions.len() - 1);
            // Where the entries of lists are moved, now and then only by both alike, or the lists never agree.
            let apart = if world == 3 && dice.roll(2) == 0 { [(); 4].map(|()| dice.roll(KINDS)) } else { focus };
            for n in [one, other] {
                (0..1 + dice.roll(5)).for_each(|_| _ = act(&mut lines[n], &dice, &apart, o, &mut log));
            }
            // The same step on both, one of those that make a thing once more often than not. An order both
            // give a list, one may give it by moving another entry.
            let mut by_another = false;
            for _ in 0..[0, 1, 1, 3][dice.roll(4)] {
                let kinds = if dice.roll(3) > 0 && world != 3 { &ONCE[..] } else { &focus };
                if let Some(edit) = act(&mut lines[one], &dice, kinds, o, &mut log) {
                    let otherwise = by_the_other(lines[other].s.doc(), &edit).filter(|_| dice.roll(2) == 0);
                    let (swapped, how) = (otherwise.is_some(), if otherwise.is_some() { "the same by the other entry" } else { "the same" });
                    if does(&mut lines[other], &otherwise.unwrap_or(edit)) {
                        by_another |= swapped;
                        log.steps.push(format!("{}: {how}", lines[other].branch));
                    }
                }
            }
            [one, other].iter().for_each(|n| lines[*n].save());
            if round % 3 == 0 {
                let third = &mut lines[3 - one - other];
                let third = (dice.roll(2) == 0).then(|| {
                    (0..1 + dice.roll(2)).for_each(|_| _ = act(third, &dice, &focus, o, &mut log));
                    third.save();
                    (third.branch.clone(), third.versions.last().unwrap().clone())
                });
                let pair = lines.get_disjoint_mut([one, other]).unwrap();
                let taken = cross_again(&project, &schema, pair, before, third, &dice, &mut log.steps);
                for ((n, before), (from, rows)) in [one, other].into_iter().zip(before).zip(taken.into_iter().flatten()) {
                    let versions = lines[n].versions.iter().cloned().chain([rows]).collect::<Vec<_>>();
                    lines[n] = branch(&from, &versions);
                    // Each puts back what it had before the two crossed, or not. Where both do, they
                    // have alike what they had clashed on.
                    if dice.roll(2) == 0 && lines[n].restore(before) {
                        log.steps.push(format!("{}: restore {before} after crossing", lines[n].branch));
                    }
                    (0..dice.roll(3)).for_each(|_| _ = act(&mut lines[n], &dice, &focus, o, &mut log));
                    lines[n].save();
                }
            }
            let branches = [lines[one].branch.clone(), lines[other].branch.clone()];
            let names = branches.each_ref().map(String::as_str);
            let sides = names.map(|name| rows_on(&project, &schema, name));
            let (base, from) = bases_of(&project, &schema, names);
            crossed += u32::from(from > 1);
            clashing += u32::from(base.clashes());
            many[0] += u32::from(from > 2);
            let found = joined(&project, &schema, &base, sides.each_ref(), names)
                .unwrap_or_else(|why| panic!("merge {merge} of round {round} of seed {seed}: {why}\nfocus {focus:?}\n{}", log.steps.join("\n")));
            let Some(found) = found else {
                refused[row.min(MERGES - 1)] += 1;
                row = 0;
                log.steps.push(format!("{}: refused with {}, which goes on from it", names[0], names[1]));
                // The one gives way: it starts anew from what the other has.
                lines[other] = branch(names[0], &lines[one].versions);
                continue;
            };
            clean[row] += 1;
            agreed += u32::from(base.clashes());
            many[1] += u32::from(from > 2);
            turned += u32::from(by_another);
            row += 1;
            longest = longest.max(row);
            let mut versions = lines[one].versions.clone();
            versions.extend(lines[other].versions.iter().cloned());
            versions.push(found.rows);
            let [there, back] = [(0, 1), (1, 0)].map(|(into, from)| format!("{}-takes-{}", names[into], names[from]));
            log.steps.push(format!("{}: merged with {}", names[0], names[1]));
            lines[one] = branch(&there, &versions);
            // The other goes on from the same merge, from its own, or as it is, with its undo steps.
            match dice.roll(3) {
                0 => lines[other] = branch(&there, &versions),
                1 => lines[other] = branch(&back, &versions),
                _ => {}
            }
            // One of them restores any version of either that is another than it has.
            if dice.roll(2) == 0 {
                let line = &mut lines[[one, other][dice.roll(2)]];
                let last = line.versions.len();
                if let Some(n) = (0..4).map(|_| dice.roll(last)).find(|n| line.restore(*n)) {
                    log.steps.push(format!("{}: restore {n}", line.branch));
                }
            }
        }
        in_a_row[longest] += 1;
        for line in &log.steps {
            *done.entry(line.split(' ').nth(1).unwrap_or_default().to_string()).or_default() += 1;
        }
    }
    println!(
        "{rounds} rounds of seed {seed}, by how many clean merges came before: clean {clean:?}, refused {refused:?}\n\
         rounds by the most clean merges in a row: {in_a_row:?}\nmerges of branches merged both ways before: {crossed}, {clashing} of them from two versions that clash, of which {agreed} were clean, and {} from three or more, of which {} were clean\n\
         clean merges of one order given by moving different entries: {turned}\n\
         steps {done:?}\nkinds {:?}",
        many[0], many[1], log.kinds
    );
    project.close().unwrap();
    Met { clean, refused, crossed, clashing, many, kinds: log.kinds.len() }
}
