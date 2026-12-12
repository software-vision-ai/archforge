//! An effective result's temporary scene (398-M): its cards sized as authored nodes of their kind
//! are, grown to their rows, and placed by the pure arrangement, the same places whatever order the
//! model was built in; each line between the cards of its ends. More cards or lines than one view
//! draws give the counts, `CanvasLimit`, and so do more bytes, as soon as what is built passes
//! them; at the caps exactly it is a scene still. A cancelled request stops it, it spends for what
//! it reads and builds by its size, and its bytes count what it holds, as it counted them building.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::HashMap;

use archforge_diagram::figure::Text;
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::Reader;
use archforge_uml::effective::built::Built;
use archforge_uml::effective::render::{Plan, render};
use archforge_uml::effective::scene::{Arranged, Scene, scene};
use archforge_uml::effective::{EffectiveResult, Inspected, LocalKey, ResultContext, Role, resolve};
use archforge_uml::figures::{self, OperationValues, PropertyValues};
use archforge_uml::limits::{Budget, Limits, Resource, Stopped};
use archforge_uml::{
    ASSOCIATION, CLASS, CLASS_SIZE, DEPENDENCY, INSTANCE_SPECIFICATION, OPERATION, PACKAGE, PARAMETER, PROPERTY, STEREOTYPE, VisibilityKind,
    association, class, dependency, instance_specification, named_element, operation, package, packageable_element, profiles, typed_element,
};
use std::sync::atomic::AtomicBool;

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML.
fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// An element `[n; 16]` of `kind` named `name`, held by `owner` under `prop` when given.
fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Option<(Obj, archforge_mof::PropId)>) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    if let Some((owner, prop)) = owner {
        st.push(owner, prop, Value::Ref(e)).unwrap();
    }
    if kind != PROPERTY {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

/// P's classes A, B, C and D, A with eight attributes; P's dependencies `[20]` from A to B and
/// `[21]` from B to C; D on its own. Built in that order, or the reverse.
fn model(reversed: bool) -> Store {
    let mut st = store();
    let p = element(&mut st, PACKAGE, 1, "P", None);
    let mut classes = [(10, "A"), (11, "B"), (12, "C"), (13, "D")];
    let mut uses = [(20, 10, 11), (21, 11, 12)];
    if reversed {
        classes.reverse();
        uses.reverse();
    }
    let mut made = HashMap::new();
    for (n, name) in classes {
        made.insert(n, element(&mut st, CLASS, n, name, Some((p, package::PACKAGED_ELEMENT))));
    }
    for n in 0..8 {
        element(&mut st, PROPERTY, 30 + n, &format!("a{n}"), Some((made[&10], class::OWNED_ATTRIBUTE)));
    }
    for (n, client, supplier) in uses {
        let d = element(&mut st, DEPENDENCY, n, "uses", Some((p, package::PACKAGED_ELEMENT)));
        st.push(d, dependency::CLIENT, Value::Ref(made[&client])).unwrap();
        st.push(d, dependency::SUPPLIER, Value::Ref(made[&supplier])).unwrap();
    }
    st
}

/// The result of the package `[1; 16]` of `st`, at revision 1 of history 1 of project 1.
fn of(st: &Store) -> EffectiveResult {
    let ctx = ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(1) };
    resolve(st, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The shell's words as a test says them.
fn said(word: &'static str) -> String {
    word.to_string()
}

/// The arranged scene of `st`'s P within the design's limits.
fn arranged(st: &Store) -> Arranged {
    match scene(st, &of(st), &Limits::DESIGN, &mut Budget::new(), &said) {
        Ok(Scene::Arranged(arranged)) => arranged,
        other => panic!("{other:?}"),
    }
}

/// The place of the card made of the source `[n; 16]`.
fn card(arranged: &Arranged, n: u8) -> usize {
    arranged.rendered.map.cards.iter().position(|c| c.card.key.local.sources() == [id(n)]).unwrap_or_else(|| panic!("a card of {n}"))
}

/// The same model built in either order gives the same scene: each card a class's width and the
/// taller of a class's height and its rows', each line between its client's card and its
/// supplier's, a line's client above its supplier, and no two cards overlapping.
#[test]
fn the_scene_is_the_same_whatever_order_the_model_was_built_in() {
    let (st, reversed) = (model(false), model(true));
    let scene = arranged(&st);
    assert_eq!(scene, arranged(&reversed), "the same places, cards and lines");
    assert_eq!(scene, arranged(&st), "asked again");
    let [a, b, c] = [10, 11, 12].map(|n| card(&scene, n));
    assert_eq!(scene.places.len(), 4);
    for (at, place) in scene.places.iter().enumerate() {
        let rows = f64::from(scene.rendered.cards[at].height());
        assert_eq!((place.width, place.height), (CLASS_SIZE.0, CLASS_SIZE.1.max(rows)), "card {at}");
    }
    assert!(scene.places[a].height > CLASS_SIZE.1, "A grows to its eight rows");
    let line = |n: u8| scene.rendered.map.lines.iter().position(|l| l.key.local.sources() == [id(n)]).unwrap();
    assert_eq!((scene.ends[line(20)], scene.ends[line(21)]), (Some((a, b)), Some((b, c))));
    assert!(scene.places[a].y < scene.places[b].y && scene.places[b].y < scene.places[c].y, "{:?}", scene.places);
    for (i, p) in scene.places.iter().enumerate() {
        for q in &scene.places[i + 1..] {
            let apart = p.x + p.width <= q.x || q.x + q.width <= p.x || p.y + p.height <= q.y || q.y + q.height <= p.y;
            assert!(apart, "{p:?} and {q:?}");
        }
    }
}

/// P draws four cards and two lines: at the caps exactly it is a scene; a card or a line past
/// either is `CanvasLimit` with the counts, and the result itself keeps every record.
#[test]
fn the_canvas_caps_hold_at_their_value_and_refuse_one_past() {
    let st = model(false);
    let result = of(&st);
    let at = Limits { canvas_cards: 4, canvas_lines: 2, ..Limits::DESIGN };
    assert!(matches!(scene(&st, &result, &at, &mut Budget::new(), &said), Ok(Scene::Arranged(_))), "at both caps");
    for (past, resource) in [(Limits { canvas_cards: 3, ..at }, Resource::CanvasCards), (Limits { canvas_lines: 1, ..at }, Resource::CanvasLines)] {
        let refused = Scene::CanvasLimit { resource, cards: 4, lines: 2, bytes: 0 };
        assert_eq!(scene(&st, &result, &past, &mut Budget::new(), &said), Ok(refused), "{past:?}");
    }
    assert_eq!((result.elements.len(), result.relationships.len()), (4, 2), "the result keeps every record");
}

/// P with `n` classes `C0`, `C1`, ... each with `attributes` attributes, a dependency from each of
/// the first `uses` classes to the next, and, when `nary`, an association of the first three
/// classes, drawn as a card, not a line.
fn many(n: u16, attributes: u8, uses: u16, nary: bool) -> Store {
    let mut st = store();
    let p = element(&mut st, PACKAGE, 1, "P", None);
    let uuid = |kind: u8, n: u16, k: u8| {
        let [hi, lo] = n.to_be_bytes();
        Uuid([kind, hi, lo, k, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    };
    let made = |st: &mut Store, kind: ClassId, at: Uuid, name: &str| {
        let e = st.create_with_uuid(kind, at).unwrap();
        st.set(e, named_element::NAME, Value::str(name)).unwrap();
        if kind != PROPERTY {
            st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
        }
        e
    };
    let mut classes = Vec::new();
    for i in 0..n {
        let c = made(&mut st, CLASS, uuid(0xcc, i, 0), &format!("C{i}"));
        st.push(p, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
        for k in 0..attributes {
            let a = made(&mut st, PROPERTY, uuid(0xaa, i, k), &format!("a{k}"));
            st.push(c, class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
        }
        classes.push(c);
    }
    for i in 0..usize::from(uses) {
        let d = made(&mut st, DEPENDENCY, uuid(0xdd, u16::try_from(i).unwrap(), 0), "uses");
        st.push(p, package::PACKAGED_ELEMENT, Value::Ref(d)).unwrap();
        st.push(d, dependency::CLIENT, Value::Ref(classes[i])).unwrap();
        st.push(d, dependency::SUPPLIER, Value::Ref(classes[i + 1])).unwrap();
    }
    if nary {
        let a = made(&mut st, ASSOCIATION, uuid(0xee, 0, 0), "meets");
        st.push(p, package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
        for (k, &ty) in classes.iter().take(3).enumerate() {
            let end = made(&mut st, PROPERTY, uuid(0xee, 0, u8::try_from(k + 1).unwrap()), &format!("e{k}"));
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
            st.push(a, association::OWNED_END, Value::Ref(end)).unwrap();
        }
    }
    st
}

/// A request cancelled before its scene is arranged stops: P with 300 classes is past the work the
/// budget reads its cancel flag within, and a set flag stops the scene, never giving one.
#[test]
fn a_cancelled_request_stops_its_scene() {
    let st = many(300, 0, 0, false);
    let result = of(&st);
    let cancel = AtomicBool::new(true);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &cancel);
    assert_eq!(scene(&st, &result, &Limits::DESIGN, &mut budget, &said), Err(Stopped::Cancelled));
    let open = AtomicBool::new(false);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &open);
    assert!(matches!(scene(&st, &result, &Limits::DESIGN, &mut budget, &said), Ok(Scene::Arranged(_))), "not cancelled");
}

/// A request cancelled before its scene starts stops there, whatever the scene holds: an empty
/// package reaches no 256 units of work, and its scene is still never given.
#[test]
fn a_request_cancelled_before_an_empty_scene_stops_it() {
    let st = many(0, 0, 0, false);
    let result = of(&st);
    let cancel = AtomicBool::new(true);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &cancel);
    assert_eq!(scene(&st, &result, &Limits::DESIGN, &mut budget, &said), Err(Stopped::Cancelled));
    let mut budget = Budget::cancellable(&Limits::DESIGN, &cancel);
    assert_eq!(render(&st, &result, &mut budget, &said), Err(Stopped::Cancelled), "nor its render");
}

/// Arranging is the request's work too: it spends past what rendering does, so a budget that runs
/// out while the cards are placed stops the scene there, giving the work cap with the counts and
/// keeping the result, and a cancel is read as it spends.
#[test]
fn a_budget_that_runs_out_while_the_cards_are_arranged_stops_the_scene() {
    let st = many(300, 0, 200, false);
    let result = of(&st);
    let mut rendering = Budget::new();
    render(&st, &result, &mut rendering, &said).unwrap();
    let mut whole = Budget::new();
    assert!(matches!(scene(&st, &result, &Limits::DESIGN, &mut whole, &said), Ok(Scene::Arranged(_))));
    let arranging = whole.spent() - rendering.spent();
    assert!(arranging >= 1000, "arranging 300 cards and 200 lines spends {arranging} units");
    let open = AtomicBool::new(false);
    for work in [rendering.spent() + 1, rendering.spent() + arranging / 2, whole.spent() - 1] {
        let capped = Limits { work, ..Limits::DESIGN };
        let stopped = scene(&st, &result, &capped, &mut Budget::cancellable(&capped, &open), &said);
        let past = matches!(stopped, Ok(Scene::CanvasLimit { resource: Resource::Work, cards: 300, lines: 200, .. }));
        assert!(past, "capped at {work}: {stopped:?}");
    }
}

/// Rendering is the request's work: each entry of the tables it builds, each relationship and end
/// it considers, each card, member and line it builds and each source it reads spends a unit of the
/// budget, so a cancelled request stops while its cards are built and a capped one refuses there.
#[test]
fn rendering_spends_a_unit_per_card_member_and_line_and_stops_when_cancelled() {
    let st = many(300, 2, 10, false);
    let result = of(&st);
    let mut budget = Budget::new();
    let rendered = render(&st, &result, &mut budget, &said).unwrap();
    assert_eq!((rendered.cards.len(), rendered.lines.len()), (300, 10));
    let records = 300 + 600 + 10;
    assert_eq!(result.provenance.contributions.len(), records, "a contribution per record");
    // Planning: a unit per contribution, per relationship and each of its two ends, and per read of
    // a relationship's source and of whether it draws a line.
    let planning = records + 10 * 3 + 10 * 2;
    // Rendering: a unit per member and element tabled; a row built, its source found and read and
    // its sources paid for before they are copied, four each; a card five, its name paid for too;
    // a line read, its sources paid for and built, three, and four with its name, `uses`, paid for
    // too; and each element that refers to a card's class, walked for the stereotypes applied to
    // it: its two attributes, and each dependency's client and supplier.
    let rendering = 600 + 300 + 300 * 5 + 600 * 4 + 10 * 4 + 300 * 2 + 10 * 2;
    assert_eq!(budget.spent(), u64::try_from(planning + rendering).unwrap());
    let cancel = AtomicBool::new(true);
    assert_eq!(render(&st, &result, &mut Budget::cancellable(&Limits::DESIGN, &cancel), &said), Err(Stopped::Cancelled));
    let (capped, open) = (Limits { work: 500, ..Limits::DESIGN }, AtomicBool::new(false));
    let refused = render(&st, &result, &mut Budget::cancellable(&capped, &open), &said);
    assert!(matches!(refused, Err(Stopped::Limit(_))), "the work cap: {refused:?}");
}

/// A result past a canvas cap is refused before any card is built: the counts are the cards and
/// lines a full render gives, an n-ary association a card and each dependency a line, and the
/// refusal spends what planning does, no more, a small part of what rendering them does.
#[test]
fn a_scene_past_a_canvas_cap_is_counted_before_it_is_rendered() {
    let st = many(300, 8, 30, true);
    let result = of(&st);
    let mut full = Budget::new();
    let rendered = render(&st, &result, &mut full, &said).unwrap();
    assert_eq!((rendered.cards.len(), rendered.lines.len()), (301, 30), "the counts a full render gives");
    let mut planning = Budget::new();
    Plan::new(&mut Built::new(Reader::new(&st, &mut planning), &Limits::DESIGN), &result, &said).unwrap();
    assert!(planning.spent() * 4 < full.spent(), "planned for {} units, rendered for {}", planning.spent(), full.spent());
    let (cards, lines) = (Limits { canvas_cards: 300, ..Limits::DESIGN }, Limits { canvas_lines: 29, ..Limits::DESIGN });
    for (past, resource) in [(cards, Resource::CanvasCards), (lines, Resource::CanvasLines)] {
        let mut budget = Budget::new();
        let refused = Scene::CanvasLimit { resource, cards: 301, lines: 30, bytes: 0 };
        assert_eq!(scene(&st, &result, &past, &mut budget, &said), Ok(refused), "{past:?}");
        assert_eq!(budget.spent(), planning.spent(), "refused for what planning spends");
    }
}

/// A dependency from A to both B and C has three ends, which no one line joins: it is no line from
/// A to C leaving B out, but a generic card with an `unsupportedRendering` finding, counted as one.
#[test]
fn a_relationship_with_more_than_two_ends_is_a_card_not_a_partial_line() {
    let mut st = model(false);
    let d = st.by_uuid(id(20)).unwrap();
    let c = st.by_uuid(id(12)).unwrap();
    st.push(d, dependency::SUPPLIER, Value::Ref(c)).unwrap();
    let scene = arranged(&st);
    let line = |n: u8| scene.rendered.map.lines.iter().any(|l| l.key.local.sources() == [id(n)]);
    assert!(!line(20) && line(21), "only the two-ended dependency is a line");
    let at = card(&scene, 20);
    assert_eq!((scene.places.len(), scene.ends.len()), (5, 1), "five cards, one line");
    assert!(scene.rendered.cards[at].compartments.iter().flatten().any(|r| r.text == "P"), "a generic card");
    let unsupported: Vec<_> = scene.rendered.findings.iter().filter(|f| f.rule == "unsupportedRendering").map(|f| f.subjects.to_vec()).collect();
    assert_eq!(unsupported, [vec![id(20)]]);
    let tight = Limits { canvas_cards: 4, ..Limits::DESIGN };
    let refused = Scene::CanvasLimit { resource: Resource::CanvasCards, cards: 5, lines: 1, bytes: 0 };
    assert_eq!(scene_of(&st, &tight), Ok(refused), "counted as a card");
}

/// A generic card's finding has room for its subjects before they are copied: a result of 50,000
/// or of 500,000 sources, past a 4 KiB canvas, stops at `CanvasBytes` having spent the same, none
/// of it for copying them.
#[test]
fn a_generic_cards_subjects_are_held_before_they_are_copied() {
    let st = model(false);
    let stopped = |sources: u32| {
        let mut result = of(&st);
        let uuids = (0..sources).map(|i| {
            let [a, b, c, d] = i.to_be_bytes();
            Uuid([0xed, a, b, c, d, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
        });
        result.elements[0].key = std::sync::Arc::new(LocalKey::new(Role::Element, INSTANCE_SPECIFICATION, None, uuids));
        let mut budget = Budget::new();
        let tight = Limits { canvas_bytes: 4096, ..Limits::DESIGN };
        let resource = match scene(&st, &result, &tight, &mut budget, &said) {
            Ok(Scene::CanvasLimit { resource, .. }) => resource,
            other => panic!("{sources}: {other:?}"),
        };
        (resource, budget.spent())
    };
    let (few, many) = (stopped(50_000), stopped(500_000));
    assert_eq!(few.0, Resource::CanvasBytes);
    assert_eq!(many, few, "the resource and the units spent");
}

/// The scene of `st`'s P within `limits`.
fn scene_of(st: &Store, limits: &Limits) -> Result<Scene, Stopped> {
    scene(st, &of(st), limits, &mut Budget::new(), &said)
}

/// A scene's bytes count the strings its cards hold: a class named 10,000 bytes longer holds at
/// least that many more, on its card, beside its result's.
#[test]
fn a_scenes_bytes_count_its_cards_strings() {
    let bytes = |name: &str| {
        let mut st = model(false);
        let a = st.by_uuid(id(10)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        scene(&st, &of(&st), &Limits::DESIGN, &mut Budget::new(), &said).unwrap().accounted_bytes()
    };
    let (short, long) = (bytes("A"), bytes(&"A".repeat(10_001)));
    assert!(long >= short + 10_000, "{short} then {long}");
    let refused = Scene::CanvasLimit { resource: Resource::CanvasCards, cards: 1, lines: 0, bytes: 0 };
    assert!(refused.accounted_bytes() < short, "no cards, no bytes for them");
}

/// Planning reads the whole result before the canvas caps are checked, and pays for it: a work cap
/// that lands inside planning, on a result of many members past the card cap, stops the scene at
/// the work limit, before any count is known, rather than at the card cap.
#[test]
fn a_work_cap_inside_planning_stops_the_scene_before_its_canvas_cap_is_checked() {
    let st = many(300, 8, 0, false);
    let result = of(&st);
    let (capped, open) = (Limits { canvas_cards: 1, work: 1000, ..Limits::DESIGN }, AtomicBool::new(false));
    match scene(&st, &result, &capped, &mut Budget::cancellable(&capped, &open), &said) {
        Ok(Scene::CanvasLimit { resource: Resource::Work, cards: 0, lines: 0, bytes: 0 }) => {}
        other => panic!("planning 2,700 records within 1,000 units: {other:?}"),
    }
}

/// Every unit a scene or a render spends is metered as it goes: a budget of exactly what one spent
/// gives it again, and one unit less stops at the work limit, whether the scene is arranged or
/// refused at a canvas cap, its cards counted or its bytes built; a scene so stopped is refused at
/// the work cap, a render fails.
#[test]
fn a_scene_runs_on_exactly_the_work_it_spends_and_one_unit_less_stops_it() {
    let refused = Limits { canvas_cards: 2, ..Limits::DESIGN };
    let built_past = Limits { canvas_bytes: 3_000, ..Limits::DESIGN };
    let open = AtomicBool::new(false);
    let at = |limits: &Limits, work: u64| Limits { work, ..*limits };
    for st in [model(false), many(40, 3, 12, true)] {
        let result = of(&st);
        assert!(matches!(scene(&st, &result, &built_past, &mut Budget::new(), &said), Ok(Scene::CanvasLimit { bytes: 3_001.., .. })));
        for limits in [Limits::DESIGN, refused, built_past] {
            let mut spending = Budget::new();
            let whole = scene(&st, &result, &limits, &mut spending, &said);
            let spent = spending.spent();
            let exact = at(&limits, spent);
            assert_eq!(scene(&st, &result, &exact, &mut Budget::cancellable(&exact, &open), &said), whole, "within {spent}");
            let short = at(&limits, spent - 1);
            match scene(&st, &result, &short, &mut Budget::cancellable(&short, &open), &said) {
                Ok(Scene::CanvasLimit { resource: Resource::Work, .. }) => {}
                other => panic!("one unit short of {spent}: {other:?}"),
            }
        }
        let mut spending = Budget::new();
        let whole = render(&st, &result, &mut spending, &said);
        let spent = spending.spent();
        let (exact, short) = (at(&Limits::DESIGN, spent), at(&Limits::DESIGN, spent - 1));
        assert_eq!(render(&st, &result, &mut Budget::cancellable(&exact, &open), &said), whole, "rendered within {spent}");
        assert!(matches!(render(&st, &result, &mut Budget::cancellable(&short, &open), &said), Err(Stopped::Limit(_))), "{spent} - 1");
    }
}

/// P's class `T` named `name`, and its class `C` with `rows` attributes, each typed by `T`.
fn typed_rows(name: &str, rows: u16) -> Store {
    let mut st = store();
    let p = element(&mut st, PACKAGE, 1, "P", None);
    let t = element(&mut st, CLASS, 2, name, Some((p, package::PACKAGED_ELEMENT)));
    let c = element(&mut st, CLASS, 3, "C", Some((p, package::PACKAGED_ELEMENT)));
    for i in 0..rows {
        let [hi, lo] = i.to_be_bytes();
        let a = st.create_with_uuid(PROPERTY, Uuid([0xaa, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(a, named_element::NAME, Value::str(&format!("a{i}"))).unwrap();
        st.set(a, typed_element::TYPE, Value::Ref(t)).unwrap();
        st.push(c, class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    }
    st
}

/// One long type name over many rows passes the canvas bytes long before any count does: within
/// the bytes the short name's scene takes, the long one's two cards and no line are under both
/// count caps, and it is `CanvasLimit` naming `canvasBytes`, with the bytes built when it passed.
#[test]
fn a_long_type_name_over_many_rows_passes_the_canvas_bytes_under_the_count_caps() {
    let bytes = |st: &Store| scene_of(st, &Limits::DESIGN).unwrap().accounted_bytes();
    let (short, long) = (typed_rows("T", 400), typed_rows(&"T".repeat(10_000), 400));
    let (short_bytes, long_bytes) = (bytes(&short), bytes(&long));
    assert!(long_bytes > short_bytes + 400 * 150, "each row writes the long name, cut: {short_bytes} then {long_bytes}");
    let cap = Limits { canvas_bytes: u64::try_from(short_bytes).unwrap(), ..Limits::DESIGN };
    assert!(matches!(scene_of(&short, &cap), Ok(Scene::Arranged(_))), "the short name's scene at the cap exactly");
    match scene_of(&long, &cap) {
        Ok(Scene::CanvasLimit { resource: Resource::CanvasBytes, cards: 2, lines: 0, bytes }) => {
            assert!(bytes > cap.canvas_bytes && bytes < u64::try_from(long_bytes).unwrap(), "stopped at {bytes} as it grew past the cap");
        }
        other => panic!("{other:?}"),
    }
}

/// The bytes a scene counts as it is built are the bytes it holds: on a scene with generic cards,
/// findings and lines, a cap one byte short of its account is passed by exactly that account, at
/// the last item built, and a cap at it gives the same scene.
#[test]
fn the_bytes_a_scene_counts_building_are_its_accounted_bytes() {
    let mut st = many(40, 3, 12, true);
    let d = st.by_uuid(Uuid([0xdd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
    let third = st.by_uuid(Uuid([0xcc, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
    st.push(d, dependency::SUPPLIER, Value::Ref(third)).unwrap();
    let whole = scene_of(&st, &Limits::DESIGN).unwrap();
    let Scene::Arranged(arranged) = &whole else { panic!("{whole:?}") };
    assert!(!arranged.rendered.findings.is_empty() && !arranged.rendered.lines.is_empty(), "generic cards and lines");
    let account = u64::try_from(whole.accounted_bytes()).unwrap();
    let short = Limits { canvas_bytes: account - 1, ..Limits::DESIGN };
    let (cards, lines) = (arranged.rendered.cards.len(), arranged.rendered.lines.len());
    assert_eq!(scene_of(&st, &short), Ok(Scene::CanvasLimit { resource: Resource::CanvasBytes, cards, lines, bytes: account }));
    assert_eq!(scene_of(&st, &Limits { canvas_bytes: account, ..Limits::DESIGN }), Ok(whole));
}

/// P's class `C` with an operation `f` of `n` parameters.
fn parameters(n: u16) -> Store {
    let mut st = store();
    let p = element(&mut st, PACKAGE, 1, "P", None);
    let c = element(&mut st, CLASS, 3, "C", Some((p, package::PACKAGED_ELEMENT)));
    let f = st.create_with_uuid(OPERATION, id(4)).unwrap();
    st.set(f, named_element::NAME, Value::str("f")).unwrap();
    st.push(c, class::OWNED_OPERATION, Value::Ref(f)).unwrap();
    for i in 0..n {
        let [hi, lo] = i.to_be_bytes();
        let q = st.create_with_uuid(PARAMETER, Uuid([0xbb, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(q, named_element::NAME, Value::str(&format!("p{i}"))).unwrap();
        st.push(f, operation::OWNED_PARAMETER, Value::Ref(q)).unwrap();
    }
    st
}

/// An operation's row spends for every parameter read to write it, though it names nine at most,
/// and for each, which refers to the operation, walked for the stereotypes applied to it: a
/// thousand more parameters spend two thousand more units, and a work cap that one parameter's
/// operation is well within stops the thousand's inside the read, at the work limit.
#[test]
fn an_operation_spends_for_each_of_its_parameters() {
    let spent = |st: &Store| {
        let mut budget = Budget::new();
        render(st, &of(st), &mut budget, &said).unwrap();
        budget.spent()
    };
    let (one, many) = (parameters(1), parameters(1_001));
    let (few, more) = (spent(&one), spent(&many));
    assert_eq!(more - few, 2_000, "{few} then {more}");
    let capped = Limits { work: few + 500, ..Limits::DESIGN };
    let open = AtomicBool::new(false);
    let run = |st: &Store| render(st, &of(st), &mut Budget::cancellable(&capped, &open), &said);
    assert!(run(&one).is_ok());
    match run(&many) {
        Err(Stopped::Limit(limit)) => assert_eq!(limit.resource, Resource::Work),
        other => panic!("{other:?}"),
    }
}

/// An operation read for its row holds no more of a name than the row shows: nine parameters typed
/// by one type of a 10,000-character name keep at most 201 characters of it each, and write the
/// same row as the whole names do.
#[test]
fn an_operations_values_hold_no_more_of_a_long_type_name_than_its_row_shows() {
    let mut st = parameters(9);
    let p = st.by_uuid(id(1)).unwrap();
    let long = "T".repeat(10_000);
    let t = element(&mut st, CLASS, 2, &long, Some((p, package::PACKAGED_ELEMENT)));
    let f = st.by_uuid(id(4)).unwrap();
    let params: Vec<Obj> = st.list(f, operation::OWNED_PARAMETER).unwrap().iter().filter_map(Value::as_ref).collect();
    for q in params {
        st.set(q, typed_element::TYPE, Value::Ref(t)).unwrap();
    }
    let read = OperationValues::of(&st, f);
    assert_eq!(read.inputs.len(), 9);
    assert!(read.inputs.iter().all(|(_, ty)| ty.as_ref().is_some_and(|ty| ty.chars().count() == 201)), "{:?}", read.inputs);
    let inputs = (0..9).map(|i| (format!("p{i}"), Some(long.clone()))).collect();
    assert_eq!(read.text(), OperationValues { inputs, ..read.clone() }.text(), "the row the whole names write");
}

/// The project's Model of `st`, which holds the stereotype applications at its top level as
/// `uml.stereotype.apply` places them; made as `[0xff; 16]` when there is none.
fn root(st: &mut Store) -> Obj {
    let found = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL));
    found.unwrap_or_else(|| st.create_with_uuid(archforge_core::MODEL, Uuid([0xff; 16])).unwrap())
}

/// Applies `count` stereotypes `[100 + i; 16]`, each named by `name` repeated 10,000 times, to the
/// element `[n; 16]` of `st`.
fn stereotyped(st: &mut Store, n: u8, count: u8, name: &str) {
    let element = st.by_uuid(id(n)).unwrap();
    let model = root(st);
    for i in 0..count {
        let stereotype = st.create_with_uuid(STEREOTYPE, id(100 + i)).unwrap();
        st.set(stereotype, named_element::NAME, Value::str(&format!("{i}{}", name.repeat(10_000)))).unwrap();
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, id(140 + i)).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        let link = st.create_with_uuid(archforge_core::LINK, id(180 + i)).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
    }
}

/// A generic card's eyebrow is its metaclass, which shows no stereotype: thirty stereotypes of
/// 10,000-character names on the three-ended dependency are never read for its card, so its scene
/// spends not one unit more for them, and holds the same card in the same bytes.
#[test]
fn a_generic_card_reads_none_of_the_stereotypes_it_does_not_show() {
    let drawn = |count: u8| {
        let mut st = model(false);
        let d = st.by_uuid(id(20)).unwrap();
        let c = st.by_uuid(id(12)).unwrap();
        st.push(d, dependency::SUPPLIER, Value::Ref(c)).unwrap();
        stereotyped(&mut st, 20, count, "S");
        assert_eq!(archforge_uml::applications::applied_to(&st, d).len(), usize::from(count));
        let mut budget = Budget::new();
        let Ok(Scene::Arranged(scene)) = scene(&st, &of(&st), &Limits::DESIGN, &mut budget, &said) else { panic!("arranged") };
        (budget.spent(), scene.rendered.cards[card(&scene, 20)].clone(), Scene::Arranged(scene).accounted_bytes())
    };
    let (plain, stereotyped) = (drawn(0), drawn(30));
    assert_eq!(stereotyped.1.eyebrow, Text::Plain("Dependency".into()), "its metaclass");
    assert_eq!(stereotyped, plain, "the units spent, the card and the bytes held");
}

/// An attribute read for its row holds no more than the row shows: of its stereotypes'
/// 10,000-character names, 201 characters of the first, which fills the row, writing the same row
/// as the whole names do, and its own name and type, which the row takes from its record, not at
/// all.
#[test]
fn an_attributes_values_hold_no_more_than_its_row_shows() {
    let mut st = model(false);
    stereotyped(&mut st, 30, 2, "S");
    let a = st.by_uuid(id(30)).unwrap();
    st.set(a, named_element::NAME, Value::str(&"a".repeat(10_000))).unwrap();
    let marks = figures::clipped_stereotypes(&st, a);
    assert_eq!(marks.iter().map(|m| m.chars().count()).collect::<Vec<_>>(), [201], "the first fills the row: the second is not read");
    assert_eq!(figures::row_text(&marks, "+ a"), figures::row_text(&figures::stereotypes(&st, a), "+ a"), "the row the whole names write");
    let modifiers = PropertyValues::modifiers(&st, a);
    assert_eq!((modifiers.name.as_str(), modifiers.type_name.as_deref()), ("", None), "no name, no type");
    let whole = PropertyValues::of(&st, a);
    assert_eq!(PropertyValues { name: whole.name.clone(), type_name: whole.type_name.clone(), ..modifiers }, whole);
}

/// The time a request's scene is given is one more limit of it: drawing on a budget whose time has
/// passed is `CanvasLimit` naming the deadline, where drawing starts, and the result it draws stays
/// whole; with time left the scene is the one drawn with no time given.
#[test]
fn a_scene_past_its_time_is_a_canvas_limit_naming_the_deadline() {
    use std::time::{Duration, Instant};
    let st = model(false);
    let result = of(&st);
    let mut late = Budget::new();
    late.until(Instant::now(), Duration::ZERO);
    match scene(&st, &result, &Limits::DESIGN, &mut late, &said) {
        Ok(Scene::CanvasLimit { resource: Resource::Deadline, cards: 0, lines: 0, bytes: 0 }) => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(result, of(&st), "the result stays whole");
    let mut early = Budget::new();
    early.until(Instant::now(), Duration::from_secs(600));
    assert_eq!(scene(&st, &result, &Limits::DESIGN, &mut early, &said), scene(&st, &result, &Limits::DESIGN, &mut Budget::new(), &said));
}

/// Applies `count` stereotypes to the element `[n; 16]` of `st`, each named by its number and 65,530
/// four-byte characters, the most a name holds: a quarter of a MiB each.
fn huge_stereotypes(st: &mut Store, n: u8, count: u16) {
    let element = st.by_uuid(id(n)).unwrap();
    let model = root(st);
    let at = |kind: u8, i: u16| {
        let [hi, lo] = i.to_be_bytes();
        Uuid([0xee, kind, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    };
    for i in 0..count {
        let stereotype = st.create_with_uuid(STEREOTYPE, at(1, i)).unwrap();
        st.set(stereotype, named_element::NAME, Value::str(&format!("{i}{}", "𝔸".repeat(65_530)))).unwrap();
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, at(2, i)).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        let link = st.create_with_uuid(archforge_core::LINK, at(3, i)).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
    }
}

/// A card's eyebrow and a line's keyword name every stereotype applied, whole, so they are paid for
/// from the names' lengths before any is copied: a hundred names of a quarter of a MiB on class A,
/// or on the dependency from A to B, with almost no canvas left, stop the scene at the canvas bytes,
/// the bytes it would reach counting the 25 MiB they would write, having spent less than a unit for
/// each KiB of them: they were refused, never copied and charged as built.
#[test]
fn a_huge_eyebrow_or_keyword_is_refused_from_its_names_lengths_before_it_is_copied() {
    let written: u64 = 100 * 65_530 * 4;
    for n in [10, 20] {
        let mut st = model(false);
        huge_stereotypes(&mut st, n, 100);
        let mut budget = Budget::new();
        let nearly_full = Limits { canvas_bytes: 8_192, ..Limits::DESIGN };
        match scene(&st, &of(&st), &nearly_full, &mut budget, &said) {
            Ok(Scene::CanvasLimit { resource: Resource::CanvasBytes, bytes, .. }) => assert!(bytes > written, "{n}: {bytes}"),
            other => panic!("{n}: {other:?}"),
        }
        assert!(budget.spent() < written / 1024, "{n}: {} units before the stop", budget.spent());
    }
}

/// An attribute's default and the names in its braces are read for its row only as far as the row
/// shows them: a String default of 65,535 four-byte characters holds 201 of them in its quotes, and
/// subsetting three hundred properties of 65,531-character names reads no more names than fill a
/// row, each clipped; the row and the end's text they write are the ones the whole default and
/// names write.
#[test]
fn an_attributes_default_and_braces_hold_no_more_than_its_row_shows() {
    let mut st = model(false);
    let a = st.by_uuid(id(30)).unwrap();
    let default = st.create(archforge_uml::LITERAL_STRING).unwrap();
    st.set(default, archforge_uml::literal_string::VALUE, Value::str(&"𝔸".repeat(65_535))).unwrap();
    st.set(a, archforge_uml::property::DEFAULT_VALUE, Value::Ref(default)).unwrap();
    let c = st.by_uuid(id(12)).unwrap();
    for i in 0..300u16 {
        let [hi, lo] = i.to_be_bytes();
        let t = st.create_with_uuid(PROPERTY, Uuid([0xef, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(t, named_element::NAME, Value::str(&format!("{i}{}", "t".repeat(65_530)))).unwrap();
        st.push(c, class::OWNED_ATTRIBUTE, Value::Ref(t)).unwrap();
        st.push(a, archforge_uml::property::SUBSETTED_PROPERTY, Value::Ref(t)).unwrap();
    }
    let held = PropertyValues::modifiers(&st, a);
    assert_eq!(held.default.as_deref().map(|d| d.chars().count()), Some(203), "201 characters and their quotes");
    let lengths: Vec<usize> = held.braces.iter().map(|b| b.chars().count()).collect();
    assert!(lengths.len() < 5 && lengths.iter().all(|n| *n <= 210), "{lengths:?}");
    let whole =
        PropertyValues { default: archforge_uml::modifiers::default_shown(&st, a), braces: archforge_uml::modifiers::braces(&st, a), ..held.clone() };
    assert_eq!(whole.braces.len(), 300);
    assert_eq!(held.attribute_text(), whole.attribute_text(), "the row the whole default and names write");
    assert_eq!(held.end_text(), whole.end_text(), "and the end's text a line writes");
}

/// Applies `count` stereotypes, each named by its number, to the element `[n; 16]` of `st`, as
/// applied stereotypes are: an instance the stereotype classifies, held by the project's Model, and a
/// link from it to the element.
fn applied(st: &mut Store, n: u8, count: u16) {
    let element = st.by_uuid(id(n)).unwrap();
    let model = root(st);
    let at = |kind: u8, i: u16| {
        let [hi, lo] = i.to_be_bytes();
        Uuid([0xed, kind, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    };
    for i in 0..count {
        let stereotype = st.create_with_uuid(STEREOTYPE, at(1, i)).unwrap();
        st.set(stereotype, named_element::NAME, Value::str(&format!("S{i}"))).unwrap();
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, at(2, i)).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        let link = st.create_with_uuid(archforge_core::LINK, at(3, i)).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
    }
}

/// The stereotypes applied to a card's element are paid for as they are walked to: each of five
/// thousand on class A spends a unit for the link that refers to A, for its instance, for where
/// the instance sits, for the stereotype that classifies it and for the profile it is read up to
/// (it sits in none), five each,
/// and its eyebrow, which names them all, spends by its size;
/// with a hundred units left after what the plain model spends, the scene stops at the work cap a
/// hundred units into the walk, never walking the rest.
#[test]
fn a_class_with_many_stereotypes_and_little_budget_left_stops_before_walking_them() {
    let plain = model(false);
    let mut stereotyped = model(false);
    applied(&mut stereotyped, 10, 5_000);
    let spent = |st: &Store| {
        let mut budget = Budget::new();
        render(st, &of(st), &mut budget, &said).unwrap();
        budget.spent()
    };
    let (few, all) = (spent(&plain), spent(&stereotyped));
    assert!(all - few >= 5 * 5_000, "{few} then {all}");
    let (capped, open) = (Limits { work: few + 100, ..Limits::DESIGN }, AtomicBool::new(false));
    let result = of(&stereotyped);
    match render(&stereotyped, &result, &mut Budget::cancellable(&capped, &open), &said) {
        Err(Stopped::Limit(limit)) => assert_eq!(limit.resource, Resource::Work),
        other => panic!("{other:?}"),
    }
    let mut budget = Budget::cancellable(&capped, &open);
    match scene(&stereotyped, &result, &capped, &mut budget, &said) {
        Ok(Scene::CanvasLimit { resource: Resource::Work, .. }) => assert!(budget.spent() <= few + 100, "{}", budget.spent()),
        other => panic!("{other:?}"),
    }
}

/// An opaque expression's text is its first body: an attribute's default of a hundred thousand
/// bodies reads only that one, so its scene spends what a default of one body does and draws the
/// same cards.
#[test]
fn an_opaque_default_reads_only_its_first_body() {
    let drawn = |bodies: u32| {
        let mut st = model(false);
        let a = st.by_uuid(id(30)).unwrap();
        let expression = st.create(archforge_uml::OPAQUE_EXPRESSION).unwrap();
        for i in 0..bodies {
            st.push(expression, archforge_uml::opaque_expression::BODY, Value::str(&format!("b{i}"))).unwrap();
        }
        st.set(a, archforge_uml::property::DEFAULT_VALUE, Value::Ref(expression)).unwrap();
        let mut budget = Budget::new();
        let rendered = render(&st, &of(&st), &mut budget, &said).unwrap();
        (budget.spent(), rendered.cards)
    };
    let (one, many) = (drawn(1), drawn(100_000));
    assert!(one.1.iter().flat_map(|c| c.compartments.iter().flatten()).any(|r| r.text.ends_with("= b0")), "{:?}", one.1);
    assert_eq!(many, one, "the units spent and the cards drawn");
}

/// An element's stereotypes are listed in the order of the model's profiles and their stereotypes,
/// read up from each stereotype to the model, not across it: a package's profiles before the
/// packages it holds, whatever their places in it, and a stereotype in no profile the model lists
/// (one at the top, one in a profile in a profile, one in none) after every one it does, by its
/// application.
#[test]
fn an_elements_stereotypes_are_listed_in_the_order_of_the_models_profiles() {
    let mut st = store();
    let mut made = 0u16;
    let mut make = |st: &mut Store, kind: ClassId, owner: Obj, prop: archforge_mof::PropId| {
        made += 1;
        let [hi, lo] = made.to_be_bytes();
        let e = st.create_with_uuid(kind, Uuid([0xe1, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(e, named_element::NAME, Value::str(&format!("e{made}"))).unwrap();
        st.push(owner, prop, Value::Ref(e)).unwrap();
        e
    };
    let at = |kind: u8, i: usize| Uuid([0xe2, kind, u8::try_from(i).unwrap(), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let model = st.create_with_uuid(archforge_core::MODEL, at(0, 0)).unwrap();
    let member = archforge_core::model::MEMBER;
    let (t1, t2) = (make(&mut st, PACKAGE, model, member), make(&mut st, PACKAGE, model, member));
    let held = package::PACKAGED_ELEMENT;
    let s1 = make(&mut st, PACKAGE, t1, held);
    let p1 = make(&mut st, archforge_uml::PROFILE, t1, held);
    let p2 = make(&mut st, archforge_uml::PROFILE, t1, held);
    let p3 = make(&mut st, archforge_uml::PROFILE, s1, held);
    let p4 = make(&mut st, archforge_uml::PROFILE, t2, held);
    let top = make(&mut st, archforge_uml::PROFILE, model, member);
    let inner = make(&mut st, archforge_uml::PROFILE, p1, held);
    make(&mut st, CLASS, p1, held);
    let mut stereotypes = Vec::new();
    for p in [p4, inner, p3, top, p2, p1] {
        stereotypes.push(make(&mut st, STEREOTYPE, p, held));
        stereotypes.push(make(&mut st, STEREOTYPE, p, held));
    }
    let stray = st.create_with_uuid(STEREOTYPE, at(0, 1)).unwrap();
    stereotypes.extend([stray, stray]);
    let element = make(&mut st, CLASS, t1, held);
    for (i, s) in stereotypes.into_iter().enumerate() {
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, at(1, i)).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(s)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        let link = st.create_with_uuid(archforge_core::LINK, at(2, i)).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
    }
    let order = archforge_uml::applications::all_stereotypes(&st);
    assert_eq!(order.len(), 8, "the stereotypes of p1, p2, p3 and p4");
    let mut listed = archforge_uml::applications::applied_to(&st, element);
    assert_eq!(listed.len(), 14);
    let ranked: Vec<Obj> = listed.iter().map(|(s, _)| *s).take(8).collect();
    assert_eq!(ranked, order, "the model's order: t1's profiles, then s1's, then t2's");
    listed.sort_by_key(|(s, i)| (order.iter().position(|x| x == s).unwrap_or(usize::MAX), *i));
    assert_eq!(archforge_uml::applications::applied_to(&st, element), listed, "the rest after, by application");
}

/// P under a model, with a hundred stereotypes from one profile in another package Q that lists
/// `filler` classes before the profile, applied to each class `[n; 16]` of `on`.
fn ranked(filler: u16, on: &[u8]) -> Store {
    let mut st = model(false);
    let at = |kind: u8, i: u16| {
        let [hi, lo] = i.to_be_bytes();
        Uuid([0xec, kind, hi, lo, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    };
    let root = st.create_with_uuid(archforge_core::MODEL, at(0, 0)).unwrap();
    let p = st.by_uuid(id(1)).unwrap();
    st.push(root, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    let q = st.create_with_uuid(PACKAGE, at(0, 1)).unwrap();
    st.push(root, archforge_core::model::MEMBER, Value::Ref(q)).unwrap();
    for i in 0..filler {
        let c = st.create_with_uuid(CLASS, at(1, i)).unwrap();
        st.push(q, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
    }
    let profile = st.create_with_uuid(archforge_uml::PROFILE, at(0, 2)).unwrap();
    st.push(q, package::PACKAGED_ELEMENT, Value::Ref(profile)).unwrap();
    for i in 0..100 {
        let stereotype = st.create_with_uuid(STEREOTYPE, at(2, i)).unwrap();
        st.set(stereotype, named_element::NAME, Value::str(&format!("S{i}"))).unwrap();
        st.push(profile, package::PACKAGED_ELEMENT, Value::Ref(stereotype)).unwrap();
        for (k, &n) in (0u8..).zip(on) {
            let element = st.by_uuid(id(n)).unwrap();
            let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, at(3 + 2 * k, i)).unwrap();
            st.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
            st.push(root, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
            let link = st.create_with_uuid(archforge_core::LINK, at(4 + 2 * k, i)).unwrap();
            st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
            st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
            st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
        }
    }
    st
}

/// Ordering the stereotypes of a scene's elements walks each list it finds a place in once for
/// the whole scene: a hundred stereotypes of a profile listed after 20,000 classes, applied to
/// each of A, B, C and D, spend 20,000 units more than with none before it, once, not once for
/// each stereotype or each card.
#[test]
fn a_scenes_stereotypes_are_ranked_walking_each_list_once() {
    let spent = |st: &Store| {
        let mut budget = Budget::new();
        render(st, &of(st), &mut budget, &said).unwrap();
        budget.spent()
    };
    let all = [10, 11, 12, 13];
    let (near, far) = (spent(&ranked(0, &all)), spent(&ranked(20_000, &all)));
    assert_eq!(far - near, 20_000, "{near} then {far}");
}

/// The store as an authored diagram reads it, counting how many times each list is walked, and
/// read as stopped when `stops`.
struct Walks<'s> {
    store: &'s Store,
    walked: std::cell::RefCell<HashMap<(Obj, archforge_mof::PropId), usize>>,
    stops: bool,
}

impl archforge_uml::reads::Reads for Walks<'_> {
    fn universe(&self) -> &std::sync::Arc<archforge_mof::Universe> {
        self.store.universe()
    }
    fn class_of(&self, obj: Obj) -> Result<ClassId, archforge_mof::Invalid> {
        self.store.class_of(obj)
    }
    fn is_alive(&self, obj: Obj) -> bool {
        self.store.is_alive(obj)
    }
    fn get(&self, obj: Obj, prop: archforge_mof::PropId) -> Result<Value, archforge_mof::Invalid> {
        self.store.get(obj, prop)
    }
    fn list(&self, obj: Obj, prop: archforge_mof::PropId) -> Result<Vec<Value>, archforge_mof::Invalid> {
        self.store.list(obj, prop)
    }
    fn walk(&self, obj: Obj, prop: archforge_mof::PropId) -> impl Iterator<Item = Value> + '_ {
        *self.walked.borrow_mut().entry((obj, prop)).or_default() += 1;
        archforge_uml::reads::Reads::walk(self.store, obj, prop)
    }
    fn container(&self, obj: Obj) -> Result<Option<(Obj, archforge_mof::PropId)>, archforge_mof::Invalid> {
        self.store.container(obj)
    }
    fn referrers(&self, obj: Obj) -> Vec<(Obj, archforge_mof::PropId)> {
        self.store.referrers(obj)
    }
    fn stopped(&self) -> bool {
        self.stops
    }
}

/// Ordering an authored element's stereotypes walks each list it finds a place in once, as an
/// effective scene's does: a hundred stereotypes of a profile listed after 20,000 classes walk the
/// package's list and the profile's once each, not once for each stereotype.
#[test]
fn an_authored_elements_stereotypes_are_ranked_walking_each_list_once() {
    let st = ranked(20_000, &[10]);
    let walks = Walks { store: &st, walked: std::cell::RefCell::default(), stops: false };
    let listed = archforge_uml::applications::applied_to(&walks, st.by_uuid(id(10)).unwrap());
    assert_eq!(listed.len(), 100);
    assert_eq!(listed, archforge_uml::applications::applied_to(&st, st.by_uuid(id(10)).unwrap()), "the same order as the store's");
    let walked = walks.walked.into_inner();
    assert!(!walked.is_empty() && walked.values().all(|n| *n == 1), "{walked:?}");
}

/// A reader stopped already ranks none of an element's stereotypes and leaves them unsorted, as
/// they were found: what it reads is thrown away. Two stereotypes, listed in their profile in the
/// reverse of the order they were applied in, come back as applied, walking no list to rank them:
/// only each application's classifiers, which say it is one.
#[test]
fn a_stopped_reader_neither_ranks_nor_sorts_an_elements_stereotypes() {
    let mut st = ranked(0, &[]);
    let model = root(&mut st);
    let profile = st.by_uuid(Uuid([0xec, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
    let listed: Vec<Obj> = st.list(profile, package::PACKAGED_ELEMENT).unwrap().iter().filter_map(Value::as_ref).take(2).collect();
    let element = st.by_uuid(id(10)).unwrap();
    for (k, stereotype) in (0u8..).zip(listed.into_iter().rev()) {
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, Uuid([0xef, 1, k, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        let link = st.create_with_uuid(archforge_core::LINK, Uuid([0xef, 2, k, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(element)).unwrap();
    }
    let sorted = archforge_uml::applications::applied_to(&st, element);
    let walks = Walks { store: &st, walked: std::cell::RefCell::default(), stops: true };
    let found = archforge_uml::applications::applied_to(&walks, element);
    assert_eq!(found, sorted.iter().rev().copied().collect::<Vec<_>>(), "as applied, not in the profile's order");
    let walked = walks.walked.into_inner();
    assert!(walked.keys().all(|(_, prop)| *prop == instance_specification::CLASSIFIER), "no list walked to rank them: {walked:?}");
}

/// A map entry's sources are summed and held a bounded batch at a time: a class with 50,000 or
/// 500,000 sources on a canvas of 4 KiB is refused at the canvas bytes from its first batch, the
/// same bytes attempted and the same work spent past a unit for each contribution planned.
#[test]
fn a_long_source_list_meets_the_canvas_bytes_cap_without_being_summed_whole() {
    let st = model(false);
    let refused = |sources: usize| {
        let mut result = of(&st);
        let key = std::sync::Arc::clone(&result.elements[0].key);
        let first = result.provenance.contributions.iter().find(|c| c.result == key).unwrap().clone();
        result.provenance.contributions.extend(std::iter::repeat_n(first, sources));
        let mut budget = Budget::new();
        let tight = Limits { canvas_bytes: 4096, ..Limits::DESIGN };
        let refused = match scene(&st, &result, &tight, &mut budget, &said) {
            Ok(Scene::CanvasLimit { resource, bytes, .. }) => (resource, bytes),
            other => panic!("{sources}: {other:?}"),
        };
        (refused, budget.spent() - u64::try_from(sources).unwrap())
    };
    let (few, many) = (refused(50_000), refused(500_000));
    assert_eq!(few.0.0, Resource::CanvasBytes);
    assert!(few.0.1 < 1 << 20, "attempted {} bytes, not the whole list's", few.0.1);
    assert_eq!(many, few, "the bytes attempted and the units spent");
}

/// A model with A's attribute `[30; 16]` an end of an association to B, the other end B's, the
/// first end qualified by `count` qualifiers.
fn qualified(count: u32) -> Store {
    let mut st = model(false);
    let (p, a, b) = (st.by_uuid(id(1)).unwrap(), st.by_uuid(id(10)).unwrap(), st.by_uuid(id(11)).unwrap());
    let association = element(&mut st, ASSOCIATION, 40, "holds", Some((p, package::PACKAGED_ELEMENT)));
    let here = st.by_uuid(id(30)).unwrap();
    st.set(here, typed_element::TYPE, Value::Ref(b)).unwrap();
    let there = element(&mut st, PROPERTY, 41, "owner", Some((association, association::OWNED_END)));
    st.set(there, typed_element::TYPE, Value::Ref(a)).unwrap();
    st.push(association, association::MEMBER_END, Value::Ref(here)).unwrap();
    if !st.list(association, association::MEMBER_END).unwrap().contains(&Value::Ref(there)) {
        st.push(association, association::MEMBER_END, Value::Ref(there)).unwrap();
    }
    for i in 0..count {
        let [b0, b1, b2, b3] = i.to_be_bytes();
        let q = st.create_with_uuid(PROPERTY, Uuid([0xeb, b0, b1, b2, b3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        st.set(q, named_element::NAME, Value::str(&format!("q{i}"))).unwrap();
        st.push(here, archforge_uml::property::QUALIFIER, Value::Ref(q)).unwrap();
    }
    st
}

/// A line's qualifier box shows the first [`MAX_QUALIFIERS`] of an end's qualifiers, and reads
/// no more: an end of a hundred thousand draws the line one of one more than those does, and
/// spends a unit more for each qualifier past those only as one of the elements that refer to the
/// end, walked for the stereotypes applied to its row.
#[test]
fn a_line_reads_only_the_qualifiers_it_shows() {
    let drawn = |count| {
        let st = qualified(count);
        let mut budget = Budget::new();
        let rendered = render(&st, &of(&st), &mut budget, &said).unwrap();
        (budget.spent(), rendered.lines)
    };
    let shown = u32::try_from(archforge_uml::qualifiers::MAX_QUALIFIERS).unwrap();
    let (few, many) = (drawn(shown + 1), drawn(100_000));
    let boxed: Vec<usize> = few.1.iter().map(|l| l.line.ends[0].qualifiers.len().max(l.line.ends[1].qualifiers.len())).collect();
    assert!(boxed.contains(&archforge_uml::qualifiers::MAX_QUALIFIERS), "{boxed:?}");
    assert_eq!(many.1, few.1, "the lines drawn");
    assert_eq!(many.0 - few.0, 100_000 - u64::from(shown + 1), "{} then {}", few.0, many.0);
}
