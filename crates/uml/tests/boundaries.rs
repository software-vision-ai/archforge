#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::BTreeMap;

use archforge_diagram::figure::{Text, Tone};
use archforge_diagram::{Depth, DiagramView, Grid, Hit, Notation, ProjectView, Rect};
use archforge_engine::{CommandError, EngineError, Options, ParticipationRule, Reason, Session, SubjectDepicted};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::boundaries::{Boundaries, drawn_inside};
use archforge_uml::{self as u, ALONE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, UmlNotation, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), u::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(u::INDEX, Box::new(u::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    let mut n = start;
    let ids = move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    };
    Store::new(universe, Box::new(slabs), Box::new(ids))
}

fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Library")).unwrap();
    over(st)
}

fn read(s: &mut S, cmd: &str, p: Json) -> Json {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    read(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

fn picture(st: &Store) -> Vec<String> {
    let universe = st.universe();
    let stored = |o: Obj| universe.info(st.class_of(o).unwrap()).unwrap().stored.clone();
    st.alive().map(|o| format!("{o:?} {:?}", stored(o).iter().map(|p| (st.list(o, *p).ok(), st.get(o, *p).ok())).collect::<Vec<_>>())).collect()
}

fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let (before, undo) = (picture(s.doc()), s.undo_revision());
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused by its own rules") };
    assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
    assert_eq!(s.undo_revision(), undo, "{cmd} {p} left the history as it was");
    error
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let id = run(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "one undo takes {cmd} back");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "one redo brings {cmd} back");
    id
}

fn schema() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(u::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(u::JUNCTIONS).copied().collect(),
    )
}

fn reopened(s: &S) -> S {
    let (tables, junctions) = schema();
    let mut opened = store(1 << 40);
    rows::restore(&mut opened, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    over(opened)
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

const SIZE: [f64; 2] = [480.0, 400.0];

fn diagram(s: &mut S, kind: &str, of: &str, name: &str) -> String {
    run(s, "diagram.add", json!({ "kind": kind, "element": of, "name": name }))
}

fn place(s: &mut S, d: &str, element: &str, (x, y): (f64, f64)) -> String {
    run(s, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": y }))
}

fn nodes(s: &mut S, d: &str) -> BTreeMap<String, Json> {
    let drawn = read(s, "diagram.get", json!({ "diagram": d }));
    drawn["nodes"].as_array().unwrap().iter().map(|n| (n["element"].as_str().or(n["id"].as_str()).unwrap().to_string(), n.clone())).collect()
}

fn edges(s: &mut S, d: &str) -> usize {
    read(s, "diagram.get", json!({ "diagram": d }))["edges"].as_array().unwrap().len()
}

fn bounds(n: &Json) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|k| n[k].as_f64().unwrap())
}

fn card(s: &S, element: &str, d: &str) -> archforge_diagram::figure::Card {
    UmlNotation.card(s.doc(), obj(s.doc(), element), obj(s.doc(), d)).unwrap()
}

fn grid(s: &S, d: &str) -> Grid {
    Grid::build_drawn(s.doc(), s.view(), obj(s.doc(), d))
}

struct Desk {
    services: String,
    rooms: String,
    desk: String,
    inner: String,
    kiosk: String,
    member: String,
    lend: String,
    goals: String,
    classes: String,
}

fn desk() -> (S, Desk) {
    let mut s = session();
    let services = run(&mut s, "uml.package.add", json!({ "name": "Services" }));
    let rooms = run(&mut s, "uml.package.add", json!({ "name": "Rooms", "parent": services }));
    let desk = run(&mut s, "uml.class.add", json!({ "package": services, "name": "Library desk" }));
    let inner = run(&mut s, "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Counter" }));
    let kiosk = run(&mut s, "uml.component.add", json!({ "package": rooms, "name": "Kiosk" }));
    let member = run(&mut s, "uml.actor.add", json!({ "package": services, "name": "Member" }));
    let lend = run(&mut s, "uml.use-case.add", json!({ "owner": desk, "name": "Lend a book" }));
    let goals = diagram(&mut s, USE_CASE_DIAGRAM, &services, "Member services");
    let classes = diagram(&mut s, STRUCTURE_DIAGRAM, &services, "Services");
    (s, Desk { services, rooms, desk, inner, kiosk, member, lend, goals, classes })
}

#[test]
fn a_class_and_a_component_stand_on_a_use_case_diagram_as_named_rectangles() {
    let (mut s, f) = desk();
    let on_classes = place(&mut s, &f.classes, &f.desk, (30.0, 40.0));
    let of_model = read(&mut s, "uml.class.get", json!({ "class": f.desk }));
    let was = nodes(&mut s, &f.classes);
    for (i, (element, keyword, name)) in
        [(&f.desk, "«class»", "Library desk"), (&f.inner, "«class»", "Counter"), (&f.kiosk, "«component»", "Kiosk")].into_iter().enumerate()
    {
        let at = (100.0 * i as f64, 60.0);
        let node = one_step(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": element, "x": at.0, "y": at.1 }));
        let shown = nodes(&mut s, &f.goals);
        let n = &shown[element];
        assert_eq!((n["id"].as_str(), n["title"].as_str(), &n["rows"]), (Some(node.as_str()), Some(name), &Json::Null));
        assert_eq!(bounds(n), [at.0, at.1, SIZE[0], SIZE[1]], "{name}");
        let card = card(&s, element, &f.goals);
        assert_eq!((card.tone, card.eyebrow, card.title.text().as_ref()), (Tone::Boundary, Text::said(keyword), name));
        assert!(card.compartments.is_empty() && card.template.is_empty() && !card.elsewhere, "{name}: no card of a class");
    }
    assert_eq!(nodes(&mut s, &f.classes), was, "its card stays");
    assert_eq!(was[&f.desk]["id"], on_classes);
    assert_eq!(read(&mut s, "uml.class.get", json!({ "class": f.desk })), of_model);
    assert_eq!((nodes(&mut s, &f.goals).len(), edges(&mut s, &f.goals)), (3, 0), "nothing comes along with them");
    let st = s.doc();
    let [inner, desk, goals, classes] = [&f.inner, &f.desk, &f.goals, &f.classes].map(|id| obj(st, id));
    assert_eq!([goals, classes].map(|d| UmlNotation.nested_in(st, inner, d)), [None, Some(desk)], "no line says what nests");
    let mut again = reopened(&s);
    assert_eq!(nodes(&mut again, &f.goals), nodes(&mut s, &f.goals), "saved and read again");
}

#[test]
fn a_use_case_diagram_refuses_what_is_no_class_or_component_of_the_models_own() {
    let (mut s, f) = desk();
    let other = run(&mut s, "uml.class.add", json!({ "package": f.services, "name": "Loan" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let system = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "System", "extends": ["Class"] }));
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": other, "name": "T", "kind": "class" }));
    let more = [
        ("uml.association-class.add", json!({ "from": f.desk, "to": other, "name": "Lending" }), "association class"),
        ("uml.interface.add", json!({ "package": f.services, "name": "Opens" }), "interface"),
        ("uml.data-type.add", json!({ "package": f.services, "name": "Money" }), "data type"),
        ("uml.enumeration.add", json!({ "package": f.services, "name": "State" }), "enumeration"),
        ("uml.primitive-type.add", json!({ "package": f.services, "name": "Shelf mark" }), "primitive type"),
        ("uml.object.add", json!({ "package": f.services, "name": "front", "classifiers": [f.desk] }), "instance specification"),
    ];
    let more = more.map(|(cmd, p, word)| (run(&mut s, cmd, p), word));
    let before = nodes(&mut s, &f.goals);
    for (element, word) in more.iter().map(|(id, word)| (id, *word)).chain([(&f.rooms, "package"), (&system, "stereotype")]) {
        let refused = refusal(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": element }));
        assert!(matches!(refused.reason, Some(Reason::NotShown { .. })), "{word}: {:?}", refused.reason);
        assert!(refused.message.starts_with("a uml.use-case diagram does not show") && refused.message.ends_with(word), "{}", refused.message);
    }
    let st = s.doc();
    let metaclass = id_of(st, u::profiles::metaclass(st, "Class").unwrap());
    let typed = id_of(st, u::templates::element_of(st, obj(st, &parameter)).unwrap());
    for element in [&metaclass, &typed] {
        let refused = refusal(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": element }));
        assert!(matches!(refused.reason, Some(Reason::OutsideDiagram { .. })), "{:?}", refused.reason);
    }
    assert_eq!(nodes(&mut s, &f.goals), before);
    let refused = refusal(&mut s, "diagram.place", json!({ "diagram": f.classes, "element": f.kiosk }));
    assert_eq!(
        (refused.reason, refused.message.as_str()),
        (Some(Reason::NotShown { name: "Kiosk".into() }), "a uml.structure diagram does not show a component")
    );
    for (element, name) in [(&f.desk, "Library desk"), (&f.kiosk, "Kiosk")] {
        place(&mut s, &f.goals, element, (0.0, 0.0));
        let twice = refusal(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": element, "x": 900 }));
        assert_eq!(twice.reason, Some(Reason::ShownAlready { name: name.into() }));
    }
}

#[test]
fn a_boundary_lies_behind_everything_whatever_was_placed_first() {
    let (mut s, f) = desk();
    let member = place(&mut s, &f.goals, &f.member, (40.0, 60.0));
    let lend = place(&mut s, &f.goals, &f.lend, (100.0, 200.0));
    let small = run(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": f.kiosk, "x": 20, "y": 20, "width": 200, "height": 160 }));
    let large = place(&mut s, &f.goals, &f.desk, (0.0, 0.0));
    let renew = run(&mut s, "uml.use-case.add", json!({ "owner": f.desk, "name": "Renew a loan" }));
    let renew = run(&mut s, "diagram.place", json!({ "diagram": f.goals, "element": renew, "x": 100, "y": 300, "parent": small }));
    let note = run(&mut s, "diagram.note", json!({ "diagram": f.goals, "text": "Front desk", "x": 400, "y": 60, "width": 60, "height": 60 }));
    let link = run(&mut s, "diagram.link-note", json!({ "diagram": f.goals, "note": note, "target": lend }));
    let to_boundary = run(&mut s, "diagram.link-note", json!({ "diagram": f.goals, "note": note, "target": large }));
    let grid = grid(&s, &f.goals);
    let st = s.doc();
    let of = |id: &String| obj(st, id);
    let order: Vec<Obj> = grid.nodes().map(|(n, _)| n).collect();
    assert_eq!(order, [&large, &small, &renew, &member, &lend, &note].map(of), "the larger boundary lies behind the smaller, though placed later");
    assert_eq!([&large, &lend].map(|n| grid.depth(of(n))), [Depth::Ground, Depth::Front]);
    for (n, x, y) in
        [(&member, 126.0, 80.0), (&lend, 220.0, 246.0), (&renew, 220.0, 346.0), (&note, 430.0, 90.0), (&large, 300.0, 20.0), (&small, 50.0, 30.0)]
    {
        assert_eq!(grid.hit(x, y), Some(Hit::Node(of(n))), "{x}, {y}");
    }
    let (x, y) = archforge_diagram::grid::middle_of(grid.line(of(&link)).unwrap());
    assert_eq!(grid.hit(x, y), Some(Hit::Edge(of(&link))), "the line of a note runs over it");
    assert!(grid.line(of(&to_boundary)).is_some(), "and may end at it");
    let classes = diagram(&mut s, STRUCTURE_DIAGRAM, &f.rooms, "Rooms");
    place(&mut s, &classes, &f.desk, (0.0, 0.0));
    let card = nodes(&mut s, &classes)[&f.desk]["id"].as_str().unwrap().to_string();
    assert_eq!(s.view().node_depth(s.doc(), obj(s.doc(), &card)), Depth::Front, "its card is no boundary");
}

#[test]
fn no_relationship_of_a_class_is_drawn_or_joined_at_its_boundary() {
    let (mut s, f) = desk();
    let loan = run(&mut s, "uml.class.add", json!({ "package": f.services, "name": "Loan" }));
    let lines = [
        ("uml.association.add", json!({ "from": f.desk, "to": loan, "name": "loans" })),
        ("uml.generalization.add", json!({ "specific": loan, "general": f.desk })),
        ("uml.dependency.add", json!({ "client": f.desk, "supplier": loan })),
    ]
    .map(|(cmd, p)| run(&mut s, cmd, p));
    let [from, to, goal] = [(&f.desk, 0.0), (&loan, 600.0), (&f.lend, 1200.0)].map(|(e, x)| place(&mut s, &f.goals, e, (x, 0.0)));
    assert_eq!(read(&mut s, "diagram.connect-all", json!({ "diagram": f.goals }))["added"], 0);
    for (i, line) in lines.iter().enumerate() {
        for target in [&to, &goal] {
            let refused = refusal(&mut s, "diagram.connect", json!({ "diagram": f.goals, "element": line, "source": from, "target": target }));
            let between = matches!(refused.reason, Some(Reason::Participation(ParticipationRule::DrawnBetweenBoth)));
            assert!(if i == 0 { between } else { matches!(refused.reason, Some(Reason::NotShown { .. })) }, "{:?}", refused.reason);
        }
    }
    let lends = run(&mut s, "uml.association.add", json!({ "from": f.member, "to": f.lend }));
    let stick = place(&mut s, &f.goals, &f.member, (0.0, 600.0));
    for (source, target) in [(&stick, &from), (&from, &goal), (&from, &to)] {
        refusal(&mut s, "diagram.connect", json!({ "diagram": f.goals, "element": lends, "source": source, "target": target }));
    }
    assert_eq!(edges(&mut s, &f.goals), 0);
    run(&mut s, "diagram.connect", json!({ "diagram": f.goals, "element": lends, "source": stick, "target": goal }));
    assert_eq!(edges(&mut s, &f.goals), 1);
}

#[test]
fn a_boundary_is_resized_moved_and_styled_on_its_diagram_alone() {
    let (mut s, f) = desk();
    let second = diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, "More goals");
    let card = place(&mut s, &f.classes, &f.desk, (10.0, 20.0));
    for element in [&f.desk, &f.kiosk] {
        let node = place(&mut s, &f.goals, element, (100.0, 60.0));
        place(&mut s, &second, element, (0.0, 0.0));
        let looks = |s: &mut S| [&f.goals, &second, &f.classes].map(|d| nodes(s, d));
        for (cmd, p) in [
            ("diagram.move", json!({ "nodes": [node], "dx": -350, "dy": 20 })),
            ("diagram.resize", json!({ "node": node, "width": 20, "height": 20 })),
            ("diagram.resize", json!({ "node": node, "width": 10_000, "height": 10_000 })),
            ("diagram.resize", json!({ "node": node, "width": 560, "height": 430 })),
            ("diagram.style", json!({ "ids": [node], "fill": "#EAF5F0", "stroke": "#27816D", "line": 3, "text": "#345EDB" })),
        ] {
            let before = looks(&mut s);
            one_step(&mut s, cmd, p);
            let after = looks(&mut s);
            assert_ne!(after[0], before[0], "{cmd} changes its figure");
            assert_eq!(after[1..], before[1..], "{cmd} changes no other");
        }
        let kept = looks(&mut s);
        assert_eq!(bounds(&kept[0][element]), [-250.0, 80.0, 560.0, 430.0]);
        assert_eq!(looks(&mut reopened(&s)), kept, "saved and read again");
    }
    let (before, was) = (nodes(&mut s, &f.goals), nodes(&mut s, &f.classes));
    read(&mut s, "diagram.style", json!({ "ids": [card], "fill": "#112233" }));
    read(&mut s, "diagram.resize", json!({ "node": card, "width": 300, "height": 90 }));
    read(&mut s, "diagram.move", json!({ "nodes": [card], "dx": 5, "dy": 5 }));
    assert_eq!(nodes(&mut s, &f.goals), before, "nor the card the boundary");
    assert_ne!(nodes(&mut s, &f.classes), was);
}

#[test]
fn a_boundary_keeps_its_place_and_size_whatever_its_class_gains() {
    let (mut s, f) = desk();
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Access" }));
    let system = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "System", "extends": ["Class"] }));
    let level = run(&mut s, "uml.attribute.add", json!({ "class": system, "name": "level" }));
    read(&mut s, "uml.profile.apply", json!({ "package": f.services, "profile": profile }));
    place(&mut s, &f.classes, &f.desk, (0.0, 0.0));
    let low = place(&mut s, &f.goals, &f.desk, (100.0, 60.0));
    read(&mut s, "diagram.resize", json!({ "node": low, "width": 120, "height": 30 }));
    read(&mut s, "uml.stereotype.show-values", json!({ "diagram": f.classes, "show": true }));
    let kept = |s: &mut S| bounds(&nodes(s, &f.goals)[&f.desk]);
    let size = kept(&mut s);
    let height = |s: &mut S| bounds(&nodes(s, &f.classes)[&f.desk])[3];
    let mut steps = vec![("uml.stereotype.apply", json!({ "element": f.desk, "stereotype": system }))];
    steps.extend((0..8).map(|i| ("uml.attribute.add", json!({ "class": f.desk, "name": format!("shelf{i}") }))));
    steps.extend((0..4).map(|i| ("uml.operation.add", json!({ "class": f.desk, "name": format!("open{i}") }))));
    steps.extend([
        ("uml.stereotype.set-value", json!({ "element": f.desk, "stereotype": system, "property": level, "values": ["high"] })),
        ("uml.template-parameter.add", json!({ "classifier": f.desk, "name": "T", "kind": "class" })),
        ("uml.class.rename", json!({ "class": f.desk, "name": "The desk at the entrance of the city library of Ljubljana" })),
        ("uml.class.set", json!({ "class": f.desk, "abstract": true })),
        ("uml.class.move", json!({ "class": f.desk, "package": f.rooms })),
        ("uml.class.move", json!({ "class": f.desk, "package": f.services })),
        ("uml.nested.add", json!({ "owner": f.desk, "kind": "enumeration", "name": "State" })),
        ("uml.constraint.add", json!({ "context": f.desk, "expression": "opens before noon" })),
        ("uml.object.add", json!({ "package": f.services, "name": "front", "classifiers": [f.desk] })),
    ]);
    let (first, mut made) = (height(&mut s), Vec::new());
    for (cmd, p) in steps {
        made.push(one_step(&mut s, cmd, p.clone()));
        assert_eq!(kept(&mut s), size, "{cmd} {p}");
        let card = card(&s, &f.desk, &f.goals);
        assert!(card.tone == Tone::Boundary && card.eyebrow == Text::said("«class»") && card.compartments.is_empty(), "{cmd} {p}: {card:?}");
    }
    let (grown, needed) = (height(&mut s), f64::from(card(&s, &f.desk, &f.classes).height()));
    assert!(grown > first && grown >= needed, "the card of the structure diagram fits itself: {first}, {grown}, {needed}");
    read(&mut s, "element.remove", json!({ "ids": made[1..12] }));
    read(&mut s, "uml.stereotype.unapply", json!({ "element": f.desk, "stereotype": system }));
    assert_eq!(kept(&mut s), size);
    let (d, desk) = (obj(s.doc(), &f.goals), obj(s.doc(), &f.desk));
    assert_eq!(UmlNotation.fitted_size(s.doc(), desk, d), None);
    assert_eq!(UmlNotation.new_size(s.doc(), desk, d), (SIZE[0], SIZE[1]));
    assert_eq!(UmlNotation.new_size(s.doc(), desk, obj(s.doc(), &f.classes)), u::CLASS_SIZE);
}

#[test]
fn a_boundary_goes_without_its_system_and_never_stays_without_it() {
    let (mut s, f) = desk();
    let second = diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, "More goals");
    place(&mut s, &f.classes, &f.desk, (0.0, 0.0));
    place(&mut s, &f.goals, &f.lend, (40.0, 40.0));
    for element in [&f.desk, &f.kiosk] {
        for d in [&f.goals, &second] {
            place(&mut s, d, element, (0.0, 0.0));
        }
        let was = nodes(&mut s, &second);
        for (cmd, p) in [
            ("element.describe", json!({ "element": element, "text": "Where members come." })),
            (if element == &f.desk { "uml.class.move" } else { "uml.component.move" }, {
                let (key, to) = if element == &f.desk { ("class", &f.rooms) } else { ("component", &f.services) };
                json!({ key: element, "package": to })
            }),
        ] {
            one_step(&mut s, cmd, p);
            assert_eq!(nodes(&mut s, &second), was, "{cmd}: as it stood");
        }
        let node = was[element]["id"].clone();
        one_step(&mut s, "diagram.unplace", json!({ "nodes": [node] }));
        assert!(!nodes(&mut s, &second).contains_key(element) && nodes(&mut s, &f.goals).contains_key(element));
        assert!(s.doc().by_uuid(Uuid::parse(element).unwrap()).is_some(), "the element stays");
        s.undo().unwrap();
        one_step(&mut s, "element.remove", json!({ "ids": [element] }));
        assert!([&f.goals, &second, &f.classes].iter().all(|d| !nodes(&mut s, d).contains_key(element)));
        s.undo().unwrap();
    }
    let removed = one_step(&mut s, "element.remove", json!({ "ids": [f.desk] }));
    assert!(removed.is_empty() && !nodes(&mut s, &f.goals).contains_key(&f.lend), "a goal it owns goes with it");
}

#[test]
fn one_class_is_a_card_here_and_a_boundary_there() {
    let (mut s, f) = desk();
    let as_card = place(&mut s, &f.classes, &f.desk, (0.0, 0.0));
    let as_boundary = place(&mut s, &f.goals, &f.desk, (0.0, 0.0));
    one_step(&mut s, "uml.attribute.add", json!({ "class": f.desk, "name": "opens" }));
    one_step(&mut s, "uml.class.rename", json!({ "class": f.desk, "name": "Front desk" }));
    let titles = [&f.classes, &f.goals].map(|d| nodes(&mut s, d)[&f.desk]["title"].clone());
    assert_eq!(titles, ["Front desk", "Front desk"]);
    assert_eq!([&f.classes, &f.goals].map(|d| card(&s, &f.desk, d).compartments.iter().flatten().count()), [1, 0]);
    for (gone, stays) in [(&as_card, &f.goals), (&as_boundary, &f.classes)] {
        let was = nodes(&mut s, stays);
        one_step(&mut s, "diagram.unplace", json!({ "nodes": [gone] }));
        assert_eq!(nodes(&mut s, stays), was, "the other stands");
        s.undo().unwrap();
    }
}

#[test]
fn arranging_keeps_every_boundary_and_its_size() {
    let (mut s, f) = desk();
    for (i, element) in [&f.desk, &f.member, &f.lend, &f.kiosk, &f.inner].into_iter().enumerate() {
        place(&mut s, &f.goals, element, (10.0 * i as f64, 0.0));
    }
    let was = nodes(&mut s, &f.goals);
    one_step(&mut s, "diagram.arrange", json!({ "diagram": f.goals }));
    let laid = nodes(&mut s, &f.goals);
    assert!(laid.keys().eq(was.keys()));
    let boxes: Vec<(&String, [f64; 4])> = laid.iter().map(|(k, n)| (k, bounds(n))).collect();
    for (i, (a, [ax, ay, aw, ah])) in boxes.iter().enumerate() {
        assert_eq!(bounds(&was[*a])[2..], [*aw, *ah], "{a} keeps its size");
        for (b, [bx, by, bw, bh]) in boxes.iter().skip(i + 1) {
            let (one, other) = (Rect::new(*ax, *ay, *aw, *ah), Rect::new(*bx, *by, *bw, *bh));
            assert!(!one.intersects(&other), "{a} and {b} overlap: {boxes:?}");
        }
    }
}

#[test]
fn a_boundary_stays_under_a_line_that_a_goal_as_large_steps_off() {
    let passed = |in_the_way: &str| {
        let (mut s, f) = desk();
        let goals = ["Reserve", "Check", "Find"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": f.services, "name": name })));
        for (from, to) in [(0, 1), (1, 2)] {
            run(&mut s, "uml.include.add", json!({ "including": goals[from], "included": goals[to] }));
        }
        let [_, _, find] = goals.each_ref().map(|goal| place(&mut s, &f.goals, goal, (0.0, 0.0)));
        let big = place(&mut s, &f.goals, if in_the_way == "a boundary" { &f.desk } else { &f.lend }, (0.0, 0.0));
        run(&mut s, "diagram.resize", json!({ "node": big, "width": SIZE[0], "height": SIZE[1] }));
        let note = run(&mut s, "diagram.note", json!({ "diagram": f.goals, "text": "Both are new" }));
        run(&mut s, "diagram.connect-all", json!({ "diagram": f.goals }));
        let links = [&big, &find].map(|to| run(&mut s, "diagram.link-note", json!({ "diagram": f.goals, "note": note, "target": to })));
        one_step(&mut s, "diagram.arrange", json!({ "diagram": f.goals }));
        let grid = grid(&s, &f.goals);
        let (figure, past) = (grid.outline(obj(s.doc(), &big)).unwrap(), grid.line(obj(s.doc(), &links[1])).unwrap());
        past.windows(2).any(|leg| figure.first_met(leg[0], leg[1]).is_some())
    };
    assert_eq!(["a goal", "a boundary"].map(passed), [false, true], "a line is seen over a boundary");
}

const GOAL: [f64; 2] = [240.0, 92.0];

fn put(s: &mut S, d: &str, element: &str, [x, y, width, height]: [f64; 4]) -> String {
    run(s, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": y, "width": width, "height": height }))
}

fn goal_around((x, y): (f64, f64)) -> Rect {
    Rect::new(x - GOAL[0] / 2.0, y - GOAL[1] / 2.0, GOAL[0], GOAL[1])
}

fn drawn(s: &S, d: &str) -> Boundaries {
    Boundaries::drawn(s.doc(), s.view(), obj(s.doc(), d))
}

fn around(s: &S, d: &str, middle: (f64, f64)) -> Option<String> {
    drawn(s, d).around(&goal_around(middle)).map(|b| archforge_core::name_of(s.doc(), b.system))
}

fn inside(s: &S, goal: &str, system: &str) -> Vec<String> {
    let st = s.doc();
    drawn_inside(st, s.view(), obj(st, goal), obj(st, system)).into_iter().map(|a| a.name).collect()
}

#[test]
fn a_goal_is_drawn_inside_the_boundary_that_holds_its_middle() {
    let (mut s, f) = desk();
    put(&mut s, &f.goals, &f.desk, [100.0, 50.0, 480.0, 400.0]);
    for (middle, system) in [
        ((340.0, 250.0), Some("Library desk")),
        ((100.0, 50.0), Some("Library desk")),
        ((580.0, 450.0), Some("Library desk")),
        ((99.5, 250.0), None),
        ((580.5, 250.0), None),
        ((340.0, 49.5), None),
        ((340.0, 450.5), None),
    ] {
        assert_eq!(around(&s, &f.goals, middle).as_deref(), system, "{middle:?}");
    }
}

#[test]
fn the_innermost_boundary_holds_a_goal_and_of_equal_ones_the_one_in_front() {
    let (mut s, f) = desk();
    put(&mut s, &f.goals, &f.kiosk, [200.0, 200.0, 300.0, 200.0]);
    put(&mut s, &f.goals, &f.desk, [0.0, 0.0, 1000.0, 800.0]);
    assert_eq!(around(&s, &f.goals, (350.0, 300.0)).as_deref(), Some("Kiosk"), "nested, and placed before the one around it");
    assert_eq!(around(&s, &f.goals, (700.0, 300.0)).as_deref(), Some("Library desk"), "beside the nested one");
    put(&mut s, &f.goals, &f.inner, [450.0, 200.0, 200.0, 200.0]);
    assert_eq!(around(&s, &f.goals, (480.0, 300.0)).as_deref(), Some("Counter"), "the smaller of two that overlap");
    assert_eq!(around(&s, &f.goals, (440.0, 300.0)).as_deref(), Some("Kiosk"));
    let second = diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, "More goals");
    let first = put(&mut s, &second, &f.desk, [0.0, 0.0, 400.0, 400.0]);
    put(&mut s, &second, &f.kiosk, [200.0, 0.0, 400.0, 400.0]);
    assert_eq!(around(&s, &second, (300.0, 200.0)).as_deref(), Some("Kiosk"), "of equal ones the one in front");
    run(&mut s, "diagram.resize", json!({ "node": first, "width": 399, "height": 400 }));
    assert_eq!(around(&s, &second, (300.0, 200.0)).as_deref(), Some("Library desk"));
}

#[test]
fn only_what_is_drawn_says_where_a_goal_is() {
    let (mut s, f) = desk();
    let desk = put(&mut s, &f.goals, &f.desk, [0.0, 0.0, 480.0, 400.0]);
    let kiosk = put(&mut s, &f.goals, &f.kiosk, [600.0, 0.0, 480.0, 400.0]);
    let at = json!({ "diagram": f.goals, "element": f.lend, "x": 700, "y": 100, "parent": desk });
    let lend = run(&mut s, "diagram.place", at);
    assert_eq!((inside(&s, &f.lend, &f.desk), inside(&s, &f.lend, &f.kiosk)), (vec![], vec!["Member services".to_string()]));
    run(&mut s, "diagram.note", json!({ "diagram": f.goals, "text": "Front desk", "x": 760, "y": 100, "width": 120, "height": 90 }));
    put(&mut s, &f.goals, &f.member, [760.0, 100.0, 120.0, 92.0]);
    let find = run(&mut s, "uml.use-case.add", json!({ "owner": f.services, "name": "Find a book" }));
    put(&mut s, &f.goals, &find, [700.0, 100.0, 240.0, 92.0]);
    assert_eq!(around(&s, &f.goals, (820.0, 146.0)).as_deref(), Some("Kiosk"), "no note, actor or goal is a boundary");
    place(&mut s, &f.classes, &f.desk, (0.0, 0.0));
    assert_eq!(drawn(&s, &f.classes), Boundaries::default(), "nor a card of a structure diagram");
    run(&mut s, "diagram.move", json!({ "nodes": [kiosk], "dx": 0, "dy": 500 }));
    assert_eq!(around(&s, &f.goals, (820.0, 146.0)), None);
    run(&mut s, "diagram.move", json!({ "nodes": [lend], "dx": -580, "dy": 0 }));
    assert_eq!((inside(&s, &f.lend, &f.desk), inside(&s, &f.lend, &f.kiosk)), (vec!["Member services".to_string()], vec![]));
    run(&mut s, "element.remove", json!({ "ids": [f.kiosk] }));
    assert_eq!(around(&s, &f.goals, (820.0, 646.0)), None, "a removed system holds nothing");
}

#[test]
fn a_goal_and_a_system_name_every_diagram_where_one_is_drawn_inside_the_other() {
    let (mut s, f) = desk();
    let more = ["Zoo", "atlas", "Member services", "Apart", "Alone"].map(|name| diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, name));
    for (d, x) in [(&f.goals, 100.0), (&more[0], 100.0), (&more[1], 100.0), (&more[2], 100.0), (&more[3], 900.0)] {
        put(&mut s, d, &f.desk, [0.0, 0.0, 480.0, 400.0]);
        put(&mut s, d, &f.lend, [x, 100.0, 240.0, 92.0]);
    }
    put(&mut s, &more[4], &f.lend, [100.0, 100.0, 240.0, 92.0]);
    assert_eq!(inside(&s, &f.lend, &f.desk), ["atlas", "Member services", "Member services", "Zoo"]);
    let st = s.doc();
    for a in drawn_inside(st, s.view(), obj(st, &f.lend), obj(st, &f.desk)) {
        assert_eq!(archforge_diagram::diagram_of(st, a.figure), Some(a.diagram));
        assert_eq!(st.get(a.figure, archforge_diagram::node::ELEMENT).unwrap().as_ref(), Some(obj(st, &f.lend)));
        assert_eq!(a.path, if a.diagram == obj(st, &f.goals) { vec!["Library", "Services"] } else { vec!["Library", "Services", "Rooms"] });
    }
    put(&mut s, &f.goals, &f.kiosk, [50.0, 50.0, 400.0, 300.0]);
    assert_eq!(inside(&s, &f.lend, &f.desk), ["atlas", "Member services", "Zoo"], "inside Kiosk, which stands inside the desk, it is Kiosk's");
    assert_eq!(inside(&s, &f.lend, &f.kiosk), ["Member services"]);
}

fn settles(drawn: &Boundaries, cases: &[((f64, f64), (f64, f64), &str)]) {
    for (middle, at, why) in cases {
        let (asked, got) = (goal_around(*middle), drawn.settled(goal_around(*middle)));
        assert_eq!((got.x, got.y), *at, "{middle:?}: {why}");
        assert_eq!((got.width, got.height), (GOAL[0], GOAL[1]));
        assert_eq!(drawn.around(&got), drawn.around(&asked), "{middle:?}: in the same system");
    }
}

#[test]
fn a_new_goal_settles_wholly_inside_the_boundary_its_middle_is_in() {
    let (mut s, f) = desk();
    put(&mut s, &f.goals, &f.desk, [0.0, 0.0, 480.0, 400.0]);
    let small = run(&mut s, "uml.class.add", json!({ "package": f.rooms, "name": "Locker" }));
    put(&mut s, &f.goals, &small, [600.0, 0.0, 200.0, 300.0]);
    let tiny = run(&mut s, "uml.class.add", json!({ "package": f.rooms, "name": "Shelf" }));
    put(&mut s, &f.goals, &tiny, [1000.0, 0.0, 60.0, 50.0]);
    let wide = run(&mut s, "uml.class.add", json!({ "package": f.rooms, "name": "Hall" }));
    put(&mut s, &f.goals, &wide, [0.0, 1000.0, 1000.0, 400.0]);
    put(&mut s, &f.goals, &f.kiosk, [100.0, 1000.0, 300.0, 400.0]);
    settles(
        &drawn(&s, &f.goals),
        &[
            ((240.0, 200.0), (120.0, 154.0), "where it was asked for"),
            ((240.4, 200.4), (120.0, 154.0), "on whole numbers"),
            ((0.0, 0.0), (0.0, 0.0), "shifted in from the corner"),
            ((480.0, 400.0), (240.0, 308.0), "and from the far one"),
            ((610.0, 10.0), (490.0, 0.0), "shifted the one way that has room"),
            ((1010.0, 20.0), (890.0, -26.0), "no room at all"),
            ((480.4, 200.0), (360.4, 154.0), "outside, and never rounded inside"),
            ((-500.0, 200.0), (-620.0, 154.0), "outside"),
            ((90.0, 1200.0), (-30.0, 1154.0), "the one shift it needs would bring it into another system"),
            ((50.0, 1010.0), (-70.0, 1000.0), "of the two it needs the longer one would, and the other is made"),
        ],
    );
}

#[test]
fn beside_an_inner_boundary_a_new_goal_is_shifted_as_far_as_its_middle_stays_in_the_outer_one() {
    let (mut s, f) = desk();
    let mut beside = |outer: [f64; 4], inner: &[(&String, [f64; 4])], cases: &[((f64, f64), (f64, f64), &str)]| {
        let d = diagram(&mut s, USE_CASE_DIAGRAM, &f.services, "Beside");
        put(&mut s, &d, &f.desk, outer);
        inner.iter().for_each(|(system, at)| drop(put(&mut s, &d, system, *at)));
        settles(&drawn(&s, &d), cases);
    };
    beside(
        [0.0, 0.0, 600.0, 500.0],
        &[(&f.kiosk, [40.0, 80.0, 400.0, 380.0])],
        &[
            ((20.0, 40.0), (0.0, 0.0), "above it, wholly inside"),
            ((590.0, 490.0), (360.0, 408.0), "right of it, wholly inside"),
            ((20.0, 490.0), (0.0, 444.0), "sideways alone, the longer way of the two that are possible"),
            ((20.4, 490.4), (0.0, 444.0), "on whole numbers"),
            ((20.0, 250.0), (-100.0, 204.0), "left of it nothing but the place clicked"),
            ((20.4, 250.4), (-100.0, 204.0), "on whole numbers"),
            ((300.0, 490.0), (180.0, 444.0), "under it nothing but the place clicked"),
        ],
    );
    beside(
        [40.0, 40.0, 600.0, 460.0],
        &[(&f.kiosk, [140.0, 100.0, 320.0, 240.0])],
        &[
            ((90.0, 240.0), (-30.0, 194.0), "left of it nothing but the place clicked"),
            ((90.0, 60.0), (40.0, 40.0), "above it, wholly inside"),
            ((90.0, 350.0), (40.0, 304.0), "under it, wholly inside"),
        ],
    );
    beside(
        [0.0, 0.0, 600.0, 500.0],
        &[(&f.kiosk, [115.0, 30.0, 400.0, 400.0])],
        &[((110.0, 10.0), (-10.0, 0.0), "down alone, the longer way of the two that are possible")],
    );
    beside(
        [0.0, 0.0, 600.0, 500.0],
        &[(&f.kiosk, [5.0, 30.0, 400.0, 400.0])],
        &[((110.0, 10.0), (0.0, -36.0), "sideways alone, as the longer way down ends in the inner one")],
    );
    beside(
        [0.0, 0.0, 600.0, 500.0],
        &[(&f.kiosk, [60.0, 5.0, 400.0, 400.0]), (&f.inner, [5.0, 30.0, 50.0, 400.0])],
        &[((20.0, 10.0), (-100.0, -36.0), "each way ends in one of two inner ones")],
    );
}

fn offers(s: &mut S, goal: &str, systems: &[&String]) {
    for system in systems {
        run(s, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": system }));
    }
}

fn depicted(s: &mut S, goal: &str, subject: &str) -> (SubjectDepicted, String) {
    let refused = refusal(s, "uml.use-case.subject.remove", json!({ "use_case": goal, "subject": subject }));
    assert_eq!(refused.key.as_deref(), Some("subject"));
    let Some(Reason::SubjectDepicted(why)) = refused.reason else { panic!("{:?}", refused.reason) };
    (*why, refused.message)
}

#[test]
fn a_subject_stays_while_a_diagram_draws_the_goal_inside_it() {
    let (mut s, f) = desk();
    offers(&mut s, &f.lend, &[&f.desk, &f.kiosk]);
    put(&mut s, &f.goals, &f.desk, [0.0, 0.0, 480.0, 400.0]);
    put(&mut s, &f.goals, &f.kiosk, [600.0, 0.0, 480.0, 400.0]);
    let figure = put(&mut s, &f.goals, &f.lend, [100.0, 100.0, 240.0, 92.0]);
    let (why, said) = depicted(&mut s, &f.lend, &f.desk);
    let on: Box<[String]> = Box::new(["Member services".into()]);
    assert_eq!(why, SubjectDepicted { goal: "Lend a book".into(), subject: "Library desk".into(), diagrams: on, omitted: 0 });
    assert_eq!(
        said,
        format!(
            "Lend a book is drawn inside Library desk on Member services ({}) as the node {figure}, and a system stays a subject of the use cases drawn inside it: move each node out of the boundary with diagram.move, or take it off its diagram with diagram.unplace, first or in the same batch",
            f.goals
        )
    );
    let remove = |system: &str| json!({ "use_case": f.lend, "subject": system });
    let owner = |s: &mut S| read(s, "uml.use-case.list", json!({}))["use_cases"][0]["owner"].clone();
    let (drawn, owned) = (nodes(&mut s, &f.goals), owner(&mut s));
    one_step(&mut s, "uml.use-case.subject.remove", remove(&f.kiosk));
    assert_eq!((nodes(&mut s, &f.goals), owner(&mut s)), (drawn, owned.clone()), "the boundary, the figure and the owner stay");
    s.undo().unwrap();
    for (cmd, p) in [
        ("diagram.move", json!({ "nodes": [figure], "dx": 0, "dy": 600 })),
        ("diagram.move", json!({ "nodes": [figure], "dx": 600, "dy": 0 })),
        ("diagram.unplace", json!({ "nodes": [figure] })),
    ] {
        run(&mut s, cmd, p.clone());
        one_step(&mut s, "uml.use-case.subject.remove", remove(&f.desk));
        assert_eq!(owner(&mut s), owned, "{cmd}: its owner is still the desk");
        s.undo().unwrap();
        s.undo().unwrap();
        let both = s.batch("Unlink", |b| {
            b.execute(cmd, &p)?;
            b.execute("uml.use-case.subject.remove", &remove(&f.desk))?;
            Ok(())
        });
        both.unwrap();
        s.undo().unwrap();
        depicted(&mut s, &f.lend, &f.desk);
    }
}

#[test]
fn the_refusal_names_every_diagram_and_tells_those_of_one_name_apart() {
    let (mut s, f) = desk();
    offers(&mut s, &f.lend, &[&f.desk]);
    let more = ["member services", "Atlas", "Zoo", "Zoo"].map(|name| diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, name));
    for d in [&f.goals].into_iter().chain(&more) {
        put(&mut s, d, &f.desk, [0.0, 0.0, 480.0, 400.0]);
        put(&mut s, d, &f.lend, [100.0, 100.0, 240.0, 92.0]);
    }
    let named = ["Atlas", "Member services (Library::Services)", "member services (Library::Services::Rooms)", "Zoo (1)", "Zoo (2)"];
    let (why, said) = depicted(&mut s, &f.lend, &f.desk);
    assert_eq!((why.diagrams.to_vec(), why.omitted), (named.map(String::from).to_vec(), 0));
    assert!(named.iter().all(|name| said.contains(name)) && more.iter().all(|d| said.contains(d.as_str())), "{said}");
    for i in 0..8 {
        let d = diagram(&mut s, USE_CASE_DIAGRAM, &f.rooms, &format!("Zz {i}"));
        put(&mut s, &d, &f.desk, [0.0, 0.0, 480.0, 400.0]);
        put(&mut s, &d, &f.lend, [100.0, 100.0, 240.0, 92.0]);
    }
    let (why, said) = depicted(&mut s, &f.lend, &f.desk);
    assert_eq!((why.diagrams.len(), why.omitted), (10, 3));
    assert!(said.contains(", 3 more, and a system stays"), "{said}");
}
