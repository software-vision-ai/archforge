//! What a removal says before it runs against what it then does (AR-992): over every element of a
//! model that holds one of everything a removal takes along or hands up, alone and in pairs, and over
//! more of them together at random as a long run.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, Store, Uuid};
use archforge_shell_api::explorer::{Delete, HandsTo};
use archforge_shell_api::testing::TestContext;
use archforge_uml as u;
use serde_json::{Value as Json, json};

use super::{UIS, context, run};

/// One of everything a removal takes along, empties, changes or hands up, by the name each is told
/// apart by below.
fn everything() -> (TestContext, BTreeMap<&'static str, Uuid>) {
    let mut tc = context();
    let mut made = BTreeMap::new();
    let mut add = |tc: &mut TestContext, key: &'static str, cmd: &str, params: Json| -> String {
        let out = tc.session.as_mut().unwrap().execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd} {key}: {e:?}")).value;
        let id = out["id"].as_str().unwrap_or_else(|| panic!("{cmd} {key} gives no id: {out}")).to_string();
        made.insert(key, Uuid::parse(&id).unwrap());
        id
    };
    let shop = add(&mut tc, "Shop", "uml.package.add", json!({ "name": "Shop" }));
    let rooms = add(&mut tc, "Rooms", "uml.package.add", json!({ "name": "Rooms", "parent": shop }));
    let attic = add(&mut tc, "Attic", "uml.package.add", json!({ "name": "Attic", "parent": rooms }));
    let cellar = add(&mut tc, "Cellar", "uml.package.add", json!({ "name": "Cellar" }));
    // Classes with a class nested in one, in an association class and in a nested one.
    let top = add(&mut tc, "Top", "uml.class.add", json!({ "package": shop, "name": "Top" }));
    let till = add(&mut tc, "Till", "uml.class.add", json!({ "package": shop, "name": "Till" }));
    let desk = add(&mut tc, "Desk", "uml.class.add", json!({ "package": rooms, "name": "Desk" }));
    let drawer = add(&mut tc, "Drawer", "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Drawer" }));
    add(&mut tc, "Box", "uml.nested.add", json!({ "owner": drawer, "kind": "class", "name": "Box" }));
    let board = add(&mut tc, "Board", "uml.class.add", json!({ "package": attic, "name": "Board" }));
    let priced = add(&mut tc, "Priced", "uml.interface.add", json!({ "package": shop, "name": "Priced" }));
    let booking = add(&mut tc, "Booking", "uml.association-class.add", json!({ "from": desk, "to": top, "name": "Booking" }));
    add(&mut tc, "Detail", "uml.nested.add", json!({ "owner": booking, "kind": "class", "name": "Detail" }));
    // Lines of every kind, one of them at the association class.
    let till_top = add(&mut tc, "till-top", "uml.generalization.add", json!({ "specific": till, "general": top }));
    let board_top = add(&mut tc, "board-top", "uml.generalization.add", json!({ "specific": board, "general": top }));
    let uses = add(&mut tc, "uses", "uml.association.add", json!({ "from": board, "to": booking, "name": "uses" }));
    let near = add(&mut tc, "near", "uml.association.add", json!({ "from": till, "to": desk, "name": "near" }));
    add(&mut tc, "bin", "uml.qualifier.add", json!({ "association": near, "end": 0, "name": "bin", "type": "Integer" }));
    add(&mut tc, "deal", "uml.association.add-nary", json!({ "classes": [till, top, board], "name": "deal" }));
    add(&mut tc, "shows", "uml.realization.add", json!({ "class": till, "interface": priced }));
    add(&mut tc, "needs", "uml.dependency.add", json!({ "client": rooms, "supplier": cellar }));
    let now = tc.session.as_ref().unwrap().token();
    let now = json!({ "history": now.history, "revision": now.revision });
    let import = json!({ "importing_package": cellar, "imported_package": attic, "visibility": "public", "expected_revision": now });
    add(&mut tc, "import", "uml.package-import.add", import);
    let desk_board = add(&mut tc, "desk-board", "uml.generalization.add", json!({ "specific": desk, "general": board }));
    // A set of one, one of two, and one in the nested package, which hands it up.
    add(&mut tc, "Lone", "uml.generalization-set.add", json!({ "generalizations": [till_top], "name": "Lone" }));
    add(&mut tc, "Both", "uml.generalization-set.add", json!({ "generalizations": [till_top, board_top], "name": "Both" }));
    add(&mut tc, "High", "uml.generalization-set.add", json!({ "generalizations": [desk_board], "name": "High" }));
    // Constraints: on one thing, on two, and a nested package's own on what it hands up.
    for (key, context, on) in [
        ("on one", &shop, vec![&near]),
        ("on two", &shop, vec![&near, &board]),
        ("of Rooms", &rooms, vec![&desk]),
        ("of Attic", &attic, vec![&top]),
        ("of Till", &till, vec![&till]),
    ] {
        add(&mut tc, key, "uml.constraint.add", json!({ "context": context, "name": key, "expression": format!("{key} holds"), "constrained": on }));
    }
    // An enumeration with a default and a value naming its literals, and objects of classes of their own,
    // which their objects keep: values naming two of them, and a link.
    let status = add(&mut tc, "Status", "uml.enumeration.add", json!({ "package": attic, "name": "Status" }));
    add(&mut tc, "Open", "uml.literal.add", json!({ "enumeration": status, "name": "Open" }));
    add(&mut tc, "Shut", "uml.literal.add", json!({ "enumeration": status, "name": "Shut" }));
    let state = add(&mut tc, "state", "uml.attribute.add", json!({ "class": till, "name": "state", "type": status }));
    run(&mut tc, "uml.attribute.set", json!({ "attribute": state, "name": "state", "type": status, "default": "Open" })).unwrap();
    let kiosk = add(&mut tc, "Kiosk", "uml.class.add", json!({ "package": cellar, "name": "Kiosk" }));
    let chest = add(&mut tc, "Chest", "uml.class.add", json!({ "package": cellar, "name": "Chest" }));
    let beside = add(&mut tc, "Beside", "uml.association.add", json!({ "from": kiosk, "to": chest, "name": "Beside" }));
    add(&mut tc, "is", "uml.attribute.add", json!({ "class": kiosk, "name": "is", "type": status }));
    add(&mut tc, "holds", "uml.attribute.add", json!({ "class": kiosk, "name": "holds", "type": chest, "multiplicity": "0..*" }));
    let front = add(&mut tc, "front", "uml.object.add", json!({ "package": shop, "name": "front", "classifiers": [kiosk] }));
    let oak = add(&mut tc, "oak", "uml.object.add", json!({ "package": rooms, "name": "oak", "classifiers": [chest] }));
    let elm = add(&mut tc, "elm", "uml.object.add", json!({ "package": attic, "name": "elm", "classifiers": [chest] }));
    run(&mut tc, "uml.slot.set", json!({ "object": front, "feature": "is", "values": ["Shut"] })).unwrap();
    run(&mut tc, "uml.slot.set", json!({ "object": front, "feature": "holds", "values": [oak, elm] })).unwrap();
    add(&mut tc, "front-oak", "uml.link.add", json!({ "association": beside, "ends": [front, oak] }));
    // A template and what binds it.
    let stock = add(&mut tc, "Stock", "uml.class.add", json!({ "package": shop, "name": "Stock" }));
    add(&mut tc, "T", "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
    let desks = add(&mut tc, "Desks", "uml.class.add", json!({ "package": cellar, "name": "Desks" }));
    add(&mut tc, "binding", "uml.template-binding.add", json!({ "bound": desks, "template": stock, "arguments": { "T": desk } }));
    // A profile in the package of the one class that uses it, one used all over and one nothing uses, each
    // with its diagram.
    for (profile, stereotype, holder, on) in
        [("Own", "Kept", &cellar, vec![&desks]), ("Audit", "Seen", &shop, vec![&till_top, &booking, &rooms, &near])]
    {
        let p = add(&mut tc, profile, "uml.profile.add", json!({ "name": profile, "package": holder }));
        let extends = json!(["Class", "Generalization", "Association", "Package"]);
        let s = add(&mut tc, stereotype, "uml.stereotype.add", json!({ "profile": p, "name": stereotype, "extends": extends }));
        run(&mut tc, "uml.profile.apply", json!({ "package": holder, "profile": p })).unwrap();
        run(&mut tc, "uml.profile.diagram", json!({ "profile": p })).unwrap();
        for element in on {
            run(&mut tc, "uml.stereotype.apply", json!({ "element": element, "stereotype": s })).unwrap();
        }
    }
    let spare = add(&mut tc, "Spare", "uml.profile.add", json!({ "name": "Spare" }));
    run(&mut tc, "uml.profile.diagram", json!({ "profile": spare })).unwrap();
    // Diagrams: use case diagrams of what may have one, two of them unnamed, and one that draws a line.
    let of: Vec<(Uuid, String)> = {
        let st = tc.session.as_ref().unwrap().doc();
        u::contexts::all(st).into_iter().map(|o| (st.uuid(o).unwrap(), archforge_core::name_of(st, o))).collect()
    };
    for (id, name) in of {
        let name = if ["Box", "Detail"].contains(&name.as_str()) { String::new() } else { format!("Uses of {name}") };
        run(&mut tc, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": id.to_string(), "name": name })).unwrap();
    }
    let drawn = add(&mut tc, "Drawn", "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": shop, "name": "Drawn" }));
    let mut cards = BTreeMap::new();
    for (key, x) in [("Till", 40), ("Top", 400), ("Desk", 760)] {
        let element = named(&tc, key);
        cards.insert(key, run(&mut tc, "diagram.place", json!({ "diagram": drawn, "element": element, "x": x, "y": 40 })).unwrap()["id"].clone());
    }
    run(&mut tc, "diagram.connect", json!({ "diagram": drawn, "element": till_top, "source": cards["Till"], "target": cards["Top"] })).unwrap();
    let _ = uses;
    (tc, made)
}

/// The id of the class named `name`.
fn named(tc: &TestContext, name: &str) -> String {
    super::named(tc, u::CLASS, name).to_string()
}

/// What stands in a store: each element by its id, with its class, its name, what holds it and, of a
/// diagram, what it belongs to.
#[derive(Debug, Clone, PartialEq)]
struct Stands {
    class: ClassId,
    name: String,
    holder: Option<Uuid>,
    belongs: Option<Uuid>,
    /// Every value it stores, so nothing about it can change unseen.
    values: String,
}

fn standing(st: &Store) -> BTreeMap<Uuid, Stands> {
    let id = |o: Obj| st.uuid(o).ok();
    let stands = |o: Obj| {
        let class = st.class_of(o).unwrap();
        let stored = st.universe().info(class).unwrap().stored.clone();
        let value = |p| format!("{:?}", st.list(o, p).ok().map(|l| l.to_vec()).or_else(|| st.get(o, p).ok().map(|v| vec![v])));
        Stands {
            class,
            name: archforge_core::name_of(st, o),
            holder: st.container(o).unwrap().and_then(|(h, _)| id(h)),
            belongs: st.get(o, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()).and_then(id),
            values: stored.iter().map(|p| value(*p)).collect::<Vec<_>>().join(","),
        }
    };
    st.alive().map(|o| (id(o).unwrap(), stands(o))).collect()
}

/// What the removal of `ids` says before it runs against what it then does, one undo bringing all of
/// it back: every sentence with the count and the names of what went, nothing that went unsaid, and
/// each thing that moved said to move where it did. Gives the sentences said, by what each counts, or
/// none when the model refuses the removal.
fn told(tc: &mut TestContext, what: &str, ids: &[Uuid]) -> Option<BTreeSet<&'static str>> {
    let session = tc.session.as_mut().unwrap();
    let before = standing(session.doc());
    let at = (session.revision(), session.undo_label().map(str::to_string));
    let count = session.doc().changes();
    let objs: Vec<Obj> = ids.iter().map(|i| session.doc().by_uuid(*i).unwrap()).collect();
    let asked = Delete::of(UIS, session, &objs, Vec::new());
    assert_eq!(standing(session.doc()), before, "{what}: asking changes nothing");
    assert_eq!((session.revision(), session.undo_label().map(str::to_string)), at, "{what}: and leaves no step behind");
    assert_eq!(session.doc().changes(), count, "{what}: and what a reader keeps by the count of changes still holds");
    let texts: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    let removed = run(tc, "element.remove", json!({ "ids": texts }));
    let asked = match (asked, removed) {
        (Ok(asked), Ok(_)) => asked,
        (Err(why), Err(refused)) => {
            assert!(ids.len() == 1 || why == refused, "{what}: refused with {refused:?}, but said {why:?}");
            return None;
        }
        (asked, removed) => panic!("{what}: asked {asked:?}, but the removal {removed:?}"),
    };
    let after = standing(tc.session.as_ref().unwrap().doc());
    let session = tc.session.as_mut().unwrap();
    session.undo().unwrap();
    assert_eq!(standing(session.doc()), before, "{what}: one undo brings it back");
    let st = session.doc();
    let obj = |i: &Uuid| st.by_uuid(*i).unwrap();
    let gone: BTreeSet<Uuid> = before.keys().filter(|i| !after.contains_key(*i)).copied().collect();
    assert!(ids.iter().all(|i| gone.contains(i)), "{what}: all of them go");
    let hands_up = |i: &Uuid| before[i].class == u::PACKAGE && before[i].holder.is_some_and(|h| before[&h].class == u::PACKAGE);

    // Each thing that went besides them, under the sentence that has to say it.
    let mut said: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let name_or = |i: &Uuid, or: &str| if before[i].name.is_empty() { or.to_string() } else { before[i].name.clone() };
    for i in gone.iter().filter(|i| !ids.contains(i)) {
        let Stands { class, holder, .. } = &before[i];
        // What goes as a part of something that goes, and is said with it.
        let part = holder.is_some_and(|h| gone.contains(&h) && !(ids.contains(&h) && hands_up(&h)));
        let is = |of: ClassId| st.universe().conforms(*class, archforge_mof::TypeRef::Class(of));
        if [archforge_diagram::NODE, archforge_diagram::EDGE].contains(class) {
            // A box or a line: the diagrams it disappears from are counted.
        } else if *class == archforge_core::LINK {
            let source = st.get(obj(i), archforge_core::link::SOURCE).unwrap().as_ref().unwrap();
            assert!(u::applications::is_application(st, source), "{what}: a core Link goes with its application, said there");
        } else if *class == archforge_diagram::DIAGRAM {
            let of_use_cases = before[i].values.contains(u::USE_CASE_DIAGRAM);
            let sentence = if of_use_cases { "use case diagram" } else { "UML structure diagram" };
            said.entry(sentence).or_default().push(name_or(i, "Unnamed diagram"));
        } else if is(u::RELATIONSHIP) {
            said.entry("relationship").or_default().push(String::new());
            if *class == u::ASSOCIATION_CLASS && holder.is_some_and(|h| u::is_classifier(before[&h].class)) {
                said.entry("nested classifier").or_default().push(before[i].name.clone());
            }
        } else if u::links::is_link(st, obj(i)) {
            said.entry("link").or_default().push(String::new());
        } else if let Some(element) = u::profiles::element_of(st, obj(i)) {
            assert!(gone.contains(&st.uuid(element).unwrap()), "{what}: an application goes with its element alone");
            said.entry("stereotype application").or_default().push(archforge_core::name_of(st, u::applications::stereotype_of(st, obj(i)).unwrap()));
        } else if u::objects::object_of(st, obj(i)).is_some_and(|o| gone.contains(&st.uuid(o).unwrap())) {
            said.entry("slot").or_default().push(String::new());
        } else if u::is_classifier(*class) && holder.is_some_and(|h| u::is_classifier(before[&h].class)) {
            said.entry("nested classifier").or_default().push(before[i].name.clone());
        } else if holder.is_some_and(|h| before[&h].class == u::SLOT && !gone.contains(&before[&h].holder.unwrap())) {
            // Of a slot whose object stays, left with a value or not.
            said.entry("value").or_default().push(String::new());
        } else if part {
        } else if *class == u::GENERALIZATION_SET {
            said.entry("generalization set").or_default().push(before[i].name.clone());
        } else if *class == u::CONSTRAINT {
            said.entry("constraint").or_default().push(before[i].name.clone());
        } else if let Some(p) = holder.filter(|h| before[h].class == u::PROPERTY) {
            said.entry("default value").or_default().push(before[&p].name.clone());
        } else if *class == u::SLOT || is(u::TEMPLATE_SIGNATURE) {
            // What held the last value or template parameter that went: that is what is said.
        } else {
            panic!("{what}: {} {:?} goes, and nothing says so", st.universe().class_name(*class), before[i].name);
        }
    }
    let lines: Vec<&String> = asked.consequences.iter().chain(&asked.removal.along).collect();
    let with = if ids.len() == 1 { "it" } else { "them" };
    for (sentence, names) in &said {
        let n = names.len();
        let (s, goes) = if n == 1 { ("", "goes") } else { ("s", "go") };
        let start = format!("{n} {sentence}{s} {goes} with {with}");
        let line = lines.iter().find(|l| l.starts_with(&start)).unwrap_or_else(|| panic!("{what}: nothing says \"{start}\" of {names:?}: {lines:?}"));
        assert!(names.iter().all(|name| line.contains(name.as_str())), "{what}: {line:?} names each of {names:?}");
    }
    assert_eq!(lines.len(), said.len(), "{what}: nothing is said that does not happen: {lines:?} of {said:?}");
    // The sets left with no member are what the toast names after it.
    assert_eq!(asked.removal.went.len(), said.get("generalization set").map_or(0, Vec::len), "{what}: {:?}", asked.removal.went);

    // What moved, by what handed it up, and where to, each by its id.
    let handed = |of: fn(&Stands) -> Option<Uuid>| -> Vec<(Uuid, Uuid)> {
        let stays = before.iter().filter_map(|(i, was)| Some((of(was)?, of(after.get(i)?)?)));
        stays.filter(|(from, to)| from != to).collect()
    };
    let (moved, belong) = (handed(|s| s.holder), handed(|s| s.belongs));
    // What the sentences call them: by the path of each where another of them has its name.
    let ends: BTreeSet<Uuid> = moved.iter().chain(&belong).flat_map(|(from, to)| [*from, *to]).collect();
    let called = |i: &Uuid| {
        let name = &before[i].name;
        if ends.iter().filter(|o| before[*o].name.to_lowercase() == name.to_lowercase()).count() < 2 {
            return name.clone();
        }
        let up = std::iter::successors(Some(*i), |i| before[i].holder.filter(|h| before[h].class != archforge_core::MODEL));
        let names: Vec<&str> = up.map(|i| before[&i].name.as_str()).collect();
        names.into_iter().rev().collect::<Vec<_>>().join(" › ")
    };
    let hands = |i: &Uuid| {
        let to = |all: &[(Uuid, Uuid)]| all.iter().find(|(from, _)| from == i).map(|(_, to)| *to);
        let (held, to) = to(&moved).map(|to| (true, to)).or_else(|| to(&belong).map(|to| (false, to)))?;
        let rest = ids.iter().any(|o| before[o].holder == Some(*i));
        Some(HandsTo { name: called(i), to_id: to, to: called(&to), held, rest })
    };
    assert_eq!(asked.hands_to, ids.iter().filter_map(hands).collect::<Vec<_>>(), "{what}: what moves, and where");
    assert!(moved.iter().chain(&belong).all(|(from, _)| ids.contains(from)), "{what}: nothing else moves");
    let mut diagrams: BTreeMap<Uuid, usize> = BTreeMap::new();
    for (_, to) in &belong {
        *diagrams.entry(*to).or_default() += 1;
    }
    let mut lines: Vec<String> =
        diagrams.iter().map(|(to, n)| format!("{n} diagram{} to {}.", if *n == 1 { " moves" } else { "s move" }, called(to))).collect();
    let mut handed_up = asked.removal.handed_up.clone();
    lines.sort();
    handed_up.sort();
    assert_eq!(handed_up, lines, "{what}: the diagrams that move, and where");
    // Whether something held goes with one of them, or could.
    assert_eq!(asked.takes, !ids.iter().all(hands_up), "{what}: whether what one holds goes with it");

    // Constraints that lost something and stay, and those that went with their last one: said after it.
    let on = |i: &Uuid| u::constraints::constrained(st, obj(i)).into_iter().map(|o| st.uuid(o).unwrap()).collect::<Vec<_>>();
    let rule = |i: &&Uuid| before[*i].class == u::CONSTRAINT && !before[*i].holder.is_some_and(|h| gone.contains(&h)) && !ids.contains(i);
    let changed = before.keys().filter(rule).filter(|i| on(i).iter().any(|e| gone.contains(e))).count();
    assert_eq!(asked.removal.after.is_some(), changed > 0, "{what}: {:?} of {changed} constraints changed", asked.removal.after);
    let more =
        [("moves", !moved.is_empty()), ("diagrams move", !belong.is_empty()), ("the rest moves", asked.hands_to.iter().any(|h| h.held && h.rest))];
    let more = more.into_iter().chain([("constraint changed", changed > 0)]).filter(|(_, is)| *is).map(|(kind, _)| kind);
    Some(said.into_keys().chain(more).collect())
}

/// What the model keeps, as an object, a value or a stereotype application on something else needs it:
/// two of these are never asked about together.
const KEPT: [&str; 11] = ["Kiosk", "Chest", "Beside", "is", "holds", "Status", "Shut", "Audit", "Seen", "Own", "Kept"];

/// Everything a removal may say, each of one element and of several.
const SAID: [&str; 15] = [
    "UML structure diagram",
    "constraint",
    "constraint changed",
    "default value",
    "diagrams move",
    "generalization set",
    "link",
    "moves",
    "nested classifier",
    "relationship",
    "slot",
    "stereotype application",
    "the rest moves",
    "use case diagram",
    "value",
];

/// Every element of the model alone, and every two of them: what the dialog and the toast say is what
/// the removal does.
#[test]
fn what_a_removal_says_is_what_it_does() {
    let (mut tc, made) = everything();
    let all: Vec<(&str, Uuid)> = made.iter().filter(|(k, _)| **k != "Drawn").map(|(k, i)| (*k, *i)).collect();
    let (mut removed, mut refused) = (0, 0);
    let mut met: [BTreeSet<&str>; 2] = Default::default();
    for (n, (name, id)) in all.iter().enumerate() {
        let mut sets = vec![(name.to_string(), vec![*id])];
        let others = all[n + 1..].iter().filter(|(other, _)| !(KEPT.contains(name) && KEPT.contains(other)));
        sets.extend(others.map(|(other, o)| (format!("{name} and {other}"), vec![*id, *o])));
        for (what, ids) in sets {
            match told(&mut tc, &what, &ids) {
                Some(said) => {
                    met[usize::from(ids.len() > 1)].extend(said);
                    removed += 1;
                }
                None => refused += 1,
            }
        }
    }
    assert!(removed > 600 && refused > 20, "most go and some are refused: {removed} and {refused}");
    assert_eq!(met[1], SAID.into(), "of two, everything was met");
    assert_eq!(met[0], SAID.into_iter().filter(|s| *s != "the rest moves").collect(), "of one too, which holds no other");
}

/// What a package hands up is told by where it goes: two packages of one name by their paths, as those that
/// take something or as those that hand it up, and in the sentences on what they hold and on their diagrams
/// alike. One of that name that has no part in it changes nothing.
#[test]
fn what_moves_between_packages_of_one_name_is_told_by_their_paths() {
    type Case = (&'static str, [(&'static [&'static str], bool); 2], [(&'static str, &'static str); 2], &'static [&'static str]);
    let cases: [Case; 4] = [
        (
            "to two of one name",
            [(&["North", "Shop", "Rack"], true), (&["South", "Shop", "Attic"], true)],
            [("Rack", "Commerce platform › North › Shop"), ("Attic", "Commerce platform › South › Shop")],
            &["1 diagram moves to Commerce platform › North › Shop.", "1 diagram moves to Commerce platform › South › Shop."],
        ),
        (
            "to one of them a diagram alone",
            [(&["North", "Shop", "Rack"], true), (&["South", "Shop", "Attic"], false)],
            [("Rack", "Commerce platform › North › Shop"), ("Attic", "Commerce platform › South › Shop")],
            &["1 diagram moves to Commerce platform › North › Shop.", "1 diagram moves to Commerce platform › South › Shop."],
        ),
        (
            "from two of one name",
            [(&["North", "Rack"], true), (&["South", "Rack"], true)],
            [("Commerce platform › North › Rack", "North"), ("Commerce platform › South › Rack", "South")],
            &["1 diagram moves to North.", "1 diagram moves to South."],
        ),
        (
            "to the same one",
            [(&["North", "Shop", "Rack"], true), (&["North", "Shop", "Attic"], true)],
            [("Rack", "Shop"), ("Attic", "Shop")],
            &["2 diagrams move to Shop."],
        ),
    ];
    for (what, removed, hands, diagrams) in cases {
        let mut tc = context();
        let mut made: BTreeMap<Vec<&str>, String> = BTreeMap::new();
        for path in [["North", "Shop"].as_slice(), &["South", "Shop"], removed[0].0, removed[1].0] {
            for n in 1..=path.len() {
                if !made.contains_key(&path[..n]) {
                    let mut package = json!({ "name": path[n - 1] });
                    if n > 1 {
                        package["parent"] = made[&path[..n - 1]].as_str().into();
                    }
                    let id = run(&mut tc, "uml.package.add", package).unwrap()["id"].as_str().unwrap().to_string();
                    made.insert(path[..n].to_vec(), id);
                }
            }
        }
        for (n, (path, holds)) in removed.iter().enumerate() {
            let package = &made[*path];
            let plan = json!({ "kind": u::USE_CASE_DIAGRAM, "element": package, "name": format!("Plan {n}") });
            run(&mut tc, "diagram.add", plan).unwrap();
            if *holds {
                run(&mut tc, "uml.class.add", json!({ "package": package, "name": format!("Shelf {n}") })).unwrap();
            }
        }
        let ids = removed.map(|(path, _)| Uuid::parse(&made[path]).unwrap());
        assert!(told(&mut tc, what, &ids).is_some(), "{what}");
        let session = tc.session.as_mut().unwrap();
        let objs = ids.map(|i| session.doc().by_uuid(i).unwrap());
        let asked = Delete::of(UIS, session, &objs, Vec::new()).unwrap();
        let said: Vec<(&str, &str, bool)> = asked.hands_to.iter().map(|h| (h.name.as_str(), h.to.as_str(), h.held)).collect();
        assert_eq!(said, [0, 1].map(|n| (hands[n].0, hands[n].1, removed[n].1)), "{what}");
        assert_eq!(asked.removal.handed_up, diagrams, "{what}");
    }
}

/// Numbers at random from a seed (xorshift64*), the same ones for the same seed.
struct Numbers(u64);

impl Numbers {
    fn under(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let next = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33;
        usize::try_from(next).unwrap() % n
    }
}

/// `rounds` models, a seed for each from `first` on: some packages are given the same name, a few elements
/// are taken away for good, and then up to eight of those left are asked about together, several times.
/// Gives how many removals went through.
fn removals_at_random(first: u64, rounds: u64) -> usize {
    let mut removed = 0;
    for seed in first..first + rounds {
        let mut n = Numbers(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let (mut tc, made) = everything();
        let left = |tc: &TestContext| -> Vec<(&str, Uuid)> {
            let st = tc.session.as_ref().unwrap().doc();
            made.iter().filter(|(k, i)| **k != "Drawn" && st.by_uuid(**i).is_some()).map(|(k, i)| (*k, *i)).collect()
        };
        // Two names for all the packages, so that some are called the same; refused where one beside it is.
        for package in ["Shop", "Rooms", "Attic", "Cellar"] {
            let name = ["Shop", "Commerce platform"][n.under(2)];
            let _ = run(&mut tc, "uml.package.rename", json!({ "package": made[package].to_string(), "name": name }));
        }
        for _ in 0..n.under(7) {
            let all = left(&tc);
            // Refused or not: what is left is a model either way.
            let _ = run(&mut tc, "element.remove", json!({ "ids": [all[n.under(all.len())].1.to_string()] }));
        }
        for _ in 0..20 {
            let mut all = left(&tc);
            let some: Vec<(&str, Uuid)> = (0..1 + n.under(8)).map(|_| all.swap_remove(n.under(all.len()))).collect();
            let what = format!("{:?}, again with LONG_SEED={seed} LONG_ROUNDS=1", some.iter().map(|(k, _)| *k).collect::<Vec<_>>());
            removed += usize::from(told(&mut tc, &what, &some.iter().map(|(_, i)| *i).collect::<Vec<_>>()).is_some());
        }
    }
    removed
}

/// More of them together, of models something is gone from already.
#[test]
fn what_a_removal_of_many_says_is_what_it_does() {
    assert!(removals_at_random(992, 12) > 60, "enough of them go through");
}

/// The removals of [`what_a_removal_of_many_says_is_what_it_does`], many more of them and others every
/// day.
#[test]
#[ignore = "a long run"]
fn long_run_what_a_removal_of_many_says() {
    let given = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    removals_at_random(given("LONG_SEED", 992), given("LONG_ROUNDS", 600));
}
