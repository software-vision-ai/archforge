#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::BTreeMap;

use archforge_diagram::figure::{Text, Tone};
use archforge_diagram::{Depth, DiagramView, Grid, Hit, Notation, ProjectView, Rect};
use archforge_engine::{CommandError, EngineError, Options, ParticipationRule, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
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
