//! A dependency drawn again between the same client and supplier reuses the one there is rather
//! than adding a parallel one (AR-699): one match is selected with nothing changed and no undo
//! step, several ask for a choice with nothing changed, none adds one; a stale choice is refused
//! naming the current candidates; matching goes by identities in order, never by names. With a
//! diagram and two of its nodes (AR-700), a new dependency gets its line there in the same step, a
//! match the diagram shows is selected with nothing changed, one it does not show gets its line
//! alone, and nodes that do not show the ends are refused with nothing changed. Across the steps:
//! a source, a context or a match gone since is refused, unnamed candidates are told apart by their
//! ids, and a line removed keeps its dependency while the dependency removed takes every line.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Store, Uuid, Value};
use archforge_uml::{ALONE, registry};
use serde_json::{Value as Json, json};
type S = Session<Store, ProjectView>;

/// A store over the core, the diagrams and UML, its ids counted up from `start` so two stores never
/// share one.
fn store(start: u64) -> Store {
    let mut n: u64 = start;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

/// A session over a store with the project's Model.
fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// Runs `uml.dependency.add`, which must succeed, and gives its whole result.
fn add(s: &mut S, p: Json) -> Json {
    s.execute("uml.dependency.add", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value
}

/// The session's model as the rows it would save, its revision and its undo step's name.
fn state(s: &S) -> (String, archforge_engine::Revision, Option<String>) {
    let (tables, junctions) = tables();
    (format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()), s.token(), s.undo_label().map(str::to_string))
}

/// The tables and junctions of the core, the diagrams and UML, as a project stores them.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// The element the id `id` names in the session's model.
fn obj(s: &S, id: &str) -> archforge_mof::Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The dependency `id` as a candidate: its id, name, client, supplier and an empty detail.
fn candidate(id: &str, name: &str, client: &str, supplier: &str) -> Json {
    json!({ "id": id, "name": name, "client": client, "supplier": supplier, "detail": {} })
}

/// The session `built` reloaded as a project is, each dependency of `moved` joining the client to
/// the supplier given with it instead, as a document of an earlier version may have dependencies
/// parallel to one another, which no command makes now.
fn reloaded_with(built: &S, moved: &[(&str, &str, &str)]) -> S {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(built.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    for (d, client, supplier) in moved {
        let d = at(&st, d);
        let (was_client, was_supplier) = archforge_uml::figures::ends(&st, d).unwrap();
        for (prop, was, now) in
            [(archforge_uml::dependency::CLIENT, was_client, client), (archforge_uml::dependency::SUPPLIER, was_supplier, supplier)]
        {
            let now = at(&st, now);
            st.remove_value(d, prop, &Value::Ref(was)).unwrap();
            st.push(d, prop, Value::Ref(now)).unwrap();
        }
    }
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A dependency drawn again from the same client to the same supplier returns the one there is,
/// selected, as the outcome `selected` with it as its only candidate: nothing in the model changes,
/// no undo step is added, and its name and description stay, though another name is sent. Between
/// two packages the same.
#[test]
fn one_match_is_selected_with_nothing_changed_and_no_undo_step() {
    let mut s = session();
    let [sales, billing] = ["sales", "billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let first = add(&mut s, json!({ "client": order, "supplier": line, "name": "reads" }));
    let dep = first["id"].as_str().unwrap().to_string();
    assert_eq!((&first["outcome"], &first["candidates"]), (&json!("created"), &json!([])));
    run(&mut s, "element.describe", json!({ "element": dep, "text": "Order reads its lines." }));
    let packages = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    run(&mut s, "view.select", json!({ "ids": [] }));
    let before = state(&s);
    let again = add(&mut s, json!({ "client": order, "supplier": line, "name": "writes" }));
    assert_eq!(again, json!({ "id": dep, "outcome": "selected", "candidates": [candidate(&dep, "reads", &order, &line)] }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(s.view().selection, [obj(&s, &dep)], "selected");
    let d = obj(&s, &dep);
    assert_eq!(archforge_uml::descriptions::description_of(s.doc(), d), "Order reads its lines.");
    let between = add(&mut s, json!({ "client": sales, "supplier": billing }));
    assert_eq!((between["id"].as_str(), &between["outcome"]), (Some(packages.as_str()), &json!("selected")));
    assert_eq!(state(&s), before, "nothing changed between packages either");
}

/// No dependency joins the client to the supplier in that order, so one is added as before: the
/// reverse direction, a realization of the same two, and a classifier of the same name elsewhere
/// are no match, and no name decides one, `existing` sent as null too. Each result has its id, the
/// outcome `created` and no candidates.
#[test]
fn the_reverse_direction_another_kind_or_the_same_names_elsewhere_add_a_new_dependency() {
    let mut s = session();
    let [sales, billing] = ["sales", "billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [order, priced] =
        [("Order", "uml.class.add"), ("Priced", "uml.interface.add")].map(|(n, c)| run(&mut s, c, json!({ "package": sales, "name": n })));
    let other_order = run(&mut s, "uml.class.add", json!({ "package": billing, "name": "Order" }));
    let dep = add(&mut s, json!({ "client": order, "supplier": priced, "name": "uses" }))["id"].as_str().unwrap().to_string();
    run(&mut s, "uml.realization.add", json!({ "class": other_order, "interface": priced }));
    // An explicit null `existing` is no choice, as one left out.
    for (client, supplier) in [(&priced, &order), (&other_order, &priced)] {
        let out = add(&mut s, json!({ "client": client, "supplier": supplier, "name": "uses", "existing": null }));
        assert_eq!((&out["outcome"], &out["candidates"]), (&json!("created"), &json!([])), "{client} to {supplier}");
        let id = out["id"].as_str().unwrap();
        assert!(!id.is_empty() && id != dep, "a new dependency: {out}");
        assert_eq!(s.undo_label(), Some("Add dependency"));
    }
}

/// Several dependencies joining the client to the supplier, as an earlier version may have made,
/// give the outcome `choiceRequired` with a null id and every candidate, same-named and unnamed
/// ones told apart by their ids, with nothing changed, the selection included, and no undo step;
/// `existing` then picks one, which is selected with nothing changed either, its reply listing it
/// alone. The parallel ones are never merged.
#[test]
fn several_matches_need_a_choice_and_existing_picks_one_with_nothing_changed() {
    let mut built = session();
    let sales = run(&mut built, "uml.package.add", json!({ "name": "sales" }));
    let [order, line, product] = ["Order", "Line", "Product"].map(|n| run(&mut built, "uml.class.add", json!({ "package": sales, "name": n })));
    let named = add(&mut built, json!({ "client": order, "supplier": line, "name": "reads" }))["id"].as_str().unwrap().to_string();
    let twin = add(&mut built, json!({ "client": order, "supplier": product, "name": "reads" }))["id"].as_str().unwrap().to_string();
    let unnamed = add(&mut built, json!({ "client": line, "supplier": product }))["id"].as_str().unwrap().to_string();
    let mut s = reloaded_with(&built, &[(&twin, &order, &line), (&unnamed, &order, &line)]);
    run(&mut s, "view.select", json!({ "ids": [order] }));
    let before = state(&s);
    let all = json!([candidate(&named, "reads", &order, &line), candidate(&twin, "reads", &order, &line), candidate(&unnamed, "", &order, &line)]);
    let ask = add(&mut s, json!({ "client": order, "supplier": line, "name": "reads" }));
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": all }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(s.view().selection, [obj(&s, &order)], "the selection kept");
    let picked = add(&mut s, json!({ "client": order, "supplier": line, "existing": unnamed }));
    assert_eq!(picked, json!({ "id": unnamed, "outcome": "selected", "candidates": [all[2]] }), "the one selected alone");
    assert_eq!(state(&s), before, "picked with nothing changed and no undo step");
    assert_eq!(s.view().selection, [obj(&s, &unnamed)]);
}

/// A choice under `existing` that no longer joins the client to the supplier, removed or reconnected
/// since (its id living on), or that never did, is refused as a stale choice under `existing`,
/// naming the ids of those that join them now, none when none does, with nothing changed; another
/// is never picked in its place.
#[test]
fn a_stale_choice_is_refused_naming_the_current_candidates_with_nothing_changed() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let [order, line, product] = ["Order", "Line", "Product"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let dep = add(&mut s, json!({ "client": order, "supplier": line }))["id"].as_str().unwrap().to_string();
    let other = add(&mut s, json!({ "client": product, "supplier": line }))["id"].as_str().unwrap().to_string();
    let gone = add(&mut s, json!({ "client": line, "supplier": order }))["id"].as_str().unwrap().to_string();
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    // Offered for Line to Product, then reconnected to Line to Order: its id lives on, its pair not.
    let moved = add(&mut s, json!({ "client": line, "supplier": product }))["id"].as_str().unwrap().to_string();
    let at = s.token();
    let p =
        json!({ "relationship": moved, "end": "target", "class": order, "expected_revision": { "history": at.history, "revision": at.revision } });
    s.execute("uml.relationship.reconnect", &p).unwrap();
    run(&mut s, "view.select", json!({ "ids": [order] }));
    let cases = [
        (json!({ "client": order, "supplier": line, "existing": gone }), vec![dep.clone()]),
        (json!({ "client": order, "supplier": line, "existing": other }), vec![dep.clone()]),
        (json!({ "client": line, "supplier": product, "existing": moved }), vec![]),
        (json!({ "client": order, "supplier": line, "existing": sales }), vec![dep.clone()]),
        (json!({ "client": order, "supplier": line, "existing": "no id" }), vec![dep.clone()]),
        (json!({ "client": line, "supplier": order, "existing": gone }), vec![moved.clone()]),
    ];
    for (p, now) in cases {
        let before = state(&s);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.dependency.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some("existing"), "{p}");
        let candidates = now.iter().map(|id| id.as_str().into()).collect();
        assert_eq!(error.reason, Some(Reason::StaleChoice { candidates }), "{p}");
        let says = if now.is_empty() { "none does now".to_string() } else { format!("those that do now: {}", now.join(", ")) };
        assert!(error.message.ends_with(&says), "{p}: {}", error.message);
        assert!(error.message.contains(" is no dependency from "), "{p}: named by its kind: {}", error.message);
        assert_eq!(state(&s), before, "{p} changed nothing");
        assert_eq!(s.view().selection, [obj(&s, &order)], "{p}: the selection kept");
    }
}

/// Every check a new dependency meets comes before the match: a name refused, the wrong end and a
/// dependency on itself are refused though a dependency between them exists, with nothing changed.
#[test]
fn a_call_that_would_be_refused_is_refused_though_a_match_exists() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total" }));
    add(&mut s, json!({ "client": order, "supplier": line }));
    for (p, key) in [
        (json!({ "client": order, "supplier": line, "name": " padded " }), "name"),
        (json!({ "client": order, "supplier": total }), "supplier"),
        (json!({ "client": order, "supplier": order }), "supplier"),
    ] {
        let before = state(&s);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.dependency.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some(key), "{p}");
        assert_eq!(state(&s), before, "{p} changed nothing");
    }
}

/// A stale choice among more candidates than a sentence names, as a damaged or old document may
/// hold, names the first twelve and how many more; its reason holds them all.
#[test]
fn a_stale_choice_among_many_names_the_first_twelve_and_how_many_more() {
    let mut built = session();
    let sales = run(&mut built, "uml.package.add", json!({ "name": "sales" }));
    let order = run(&mut built, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let suppliers: Vec<String> = (0..13).map(|i| run(&mut built, "uml.class.add", json!({ "package": sales, "name": format!("S{i}") }))).collect();
    let deps: Vec<String> =
        suppliers.iter().map(|su| add(&mut built, json!({ "client": order, "supplier": su }))["id"].as_str().unwrap().to_string()).collect();
    let moved: Vec<(&str, &str, &str)> = deps.iter().map(|d| (d.as_str(), order.as_str(), suppliers[0].as_str())).collect();
    let mut s = reloaded_with(&built, &moved);
    let Err(EngineError::Failed { error, .. }) =
        s.execute("uml.dependency.add", &json!({ "client": order, "supplier": suppliers[0], "existing": sales }))
    else {
        panic!("a stale choice is refused")
    };
    assert!(error.message.ends_with(&format!("those that do now: {} and 1 more", deps[..12].join(", "))), "{}", error.message);
    assert_eq!(error.reason, Some(Reason::StaleChoice { candidates: deps.iter().map(|d| d.as_str().into()).collect() }));
}

/// A dependency of one client and two suppliers, or of two clients and one supplier, as a loaded
/// document may hold, joins no single pair: drawing one of its pairs again adds a dependency of its
/// own and leaves those as they are.
#[test]
fn a_dependency_of_several_suppliers_or_clients_is_no_match_for_one_of_them() {
    let mut built = session();
    let sales = run(&mut built, "uml.package.add", json!({ "name": "sales" }));
    let [order, line, product] = ["Order", "Line", "Product"].map(|n| run(&mut built, "uml.class.add", json!({ "package": sales, "name": n })));
    let suppliers = add(&mut built, json!({ "client": order, "supplier": line, "name": "suppliers" }))["id"].as_str().unwrap().to_string();
    // Order first among its clients, so only both together decide.
    let clients = add(&mut built, json!({ "client": order, "supplier": product, "name": "clients" }))["id"].as_str().unwrap().to_string();
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(built.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (by_suppliers, by_clients, line_at, product_at) = (at(&st, &suppliers), at(&st, &clients), at(&st, &line), at(&st, &product));
    st.push(by_suppliers, archforge_uml::dependency::SUPPLIER, Value::Ref(product_at)).unwrap();
    st.remove_value(by_clients, archforge_uml::dependency::SUPPLIER, &Value::Ref(product_at)).unwrap();
    st.push(by_clients, archforge_uml::dependency::SUPPLIER, Value::Ref(line_at)).unwrap();
    st.push(by_clients, archforge_uml::dependency::CLIENT, Value::Ref(product_at)).unwrap();
    let mut s = Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE));
    let ends = |s: &S| {
        let list = |d: &str, prop| s.doc().list(obj(s, d), prop).unwrap().to_vec();
        [list(&suppliers, archforge_uml::dependency::SUPPLIER), list(&clients, archforge_uml::dependency::CLIENT)]
    };
    let before = ends(&s);
    assert_eq!(before.each_ref().map(Vec::len), [2, 2], "loaded with two suppliers and with two clients");
    let out = add(&mut s, json!({ "client": order, "supplier": line }));
    assert_eq!((&out["outcome"], &out["candidates"]), (&json!("created"), &json!([])));
    assert!(![suppliers.as_str(), clients.as_str()].contains(&out["id"].as_str().unwrap()), "a dependency of its own");
    assert_eq!(ends(&s), before, "those of several ends as they were");
}

/// A dependency drawn again on a second diagram that shows both its ends, as the canvas draws it
/// (the reuse, then its line, as one step), gets a line there for the same dependency, the first
/// diagram's line left as it is; Undo takes back the second line alone.
#[test]
fn drawn_again_on_another_diagram_it_gets_a_line_there_for_the_same_dependency() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let diagrams =
        ["first", "second"].map(|n| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": n })));
    let nodes =
        diagrams.clone().map(|d| [&order, &line].map(|c| run(&mut s, "diagram.place", json!({ "diagram": d, "element": c, "x": 0, "y": 0 }))));
    let dep = add(&mut s, json!({ "client": order, "supplier": line }))["id"].as_str().unwrap().to_string();
    run(&mut s, "diagram.connect", json!({ "diagram": diagrams[0], "element": dep, "source": nodes[0][0], "target": nodes[0][1] }));
    let lines = |s: &S| {
        diagrams.clone().map(|d| {
            let st = s.doc();
            let edges = st.list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap();
            edges.iter().filter_map(|e| e.as_ref()).filter_map(|e| st.get(e, archforge_diagram::edge::ELEMENT).ok()?.as_ref()).collect::<Vec<_>>()
        })
    };
    let before = lines(&s);
    assert_eq!(before, [vec![obj(&s, &dep)], vec![]]);
    s.batch("Add dependency", |b| {
        let reused = b.execute("uml.dependency.add", &json!({ "client": order, "supplier": line }))?;
        assert_eq!((reused["id"].as_str(), &reused["outcome"]), (Some(dep.as_str()), &json!("selected")));
        b.execute("diagram.connect", &json!({ "diagram": diagrams[1], "element": dep, "source": nodes[1][0], "target": nodes[1][1] }))?;
        Ok(())
    })
    .unwrap();
    assert_eq!(lines(&s), [vec![obj(&s, &dep)], vec![obj(&s, &dep)]], "a line on each, both for the same dependency");
    s.undo().unwrap();
    assert_eq!(lines(&s), before, "Undo takes back the second line alone");
}

/// A package with the classes Order and Line, the ids of the package, the two classes, and of a
/// structure diagram of the package placing each class once: the diagram and its Order and Line
/// nodes.
fn on_a_diagram(s: &mut S) -> ([String; 3], [String; 3]) {
    let sales = run(s, "uml.package.add", json!({ "name": "sales" }));
    let [order, line] = ["Order", "Line"].map(|n| run(s, "uml.class.add", json!({ "package": sales, "name": n })));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "overview" }));
    let [o, l] = [(&order, 0), (&line, 300)].map(|(c, x)| run(s, "diagram.place", json!({ "diagram": d, "element": c, "x": x, "y": 0 })));
    ([sales, order, line], [d, o, l])
}

/// The lines of the diagram `d`, each as its element, its two nodes and its labels' slots and
/// places.
fn lines_on(s: &S, d: &str) -> Vec<(archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj, Vec<(String, Value)>)> {
    use archforge_diagram::{diagram, edge, label};
    let st = s.doc();
    let refs = |o, prop| st.list(o, prop).unwrap().iter().filter_map(Value::as_ref).collect::<Vec<_>>();
    let one = |o, prop| st.get(o, prop).unwrap().as_ref().unwrap();
    refs(obj(s, d), diagram::EDGE)
        .into_iter()
        .map(|e| {
            let labels = refs(e, edge::LABEL)
                .into_iter()
                .map(|l| (archforge_diagram::rules::text(st, l, label::KIND), st.get(l, label::AT).unwrap()))
                .collect();
            (one(e, edge::ELEMENT), one(e, edge::SOURCE), one(e, edge::TARGET), labels)
        })
        .collect()
}

/// The number of dependencies in the session's model.
fn dependencies(s: &S) -> usize {
    s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(archforge_uml::DEPENDENCY)).count()
}

/// A new dependency with a diagram and its client's and supplier's nodes is added with its line
/// there, from the client's node to the supplier's, its name at the middle, as one undo step,
/// `created` as without a diagram; Undo takes the dependency and its line back together.
#[test]
fn on_a_diagram_a_new_dependency_gets_its_named_line_in_the_same_undo_step() {
    let mut s = session();
    let ([_, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let before = state(&s);
    let out = add(&mut s, json!({ "client": order, "supplier": line, "name": "reads", "diagram": d, "source": o, "target": l }));
    let dep = out["id"].as_str().unwrap().to_string();
    assert_eq!((&out["outcome"], &out["candidates"]), (&json!("created"), &json!([])));
    let middle = Value::Enum(archforge_diagram::LabelPlace::Middle.index());
    assert_eq!(lines_on(&s, &d), [(obj(&s, &dep), obj(&s, &o), obj(&s, &l), vec![("name".to_string(), middle)])]);
    assert_eq!(s.view().selection, [obj(&s, &dep)], "the dependency selected");
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "one undo step takes the dependency and its line back");
    assert_eq!(s.undo_label(), before.2.as_deref());
}

/// A dependency drawn again on a diagram that shows it already is selected, as `selected` with its
/// candidate `shown`: nothing changes, no undo step is added, and its line keeps its route.
#[test]
fn on_a_diagram_that_shows_the_match_it_is_selected_its_route_untouched() {
    let mut s = session();
    let ([_, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let dep = add(&mut s, json!({ "client": order, "supplier": line, "name": "reads", "diagram": d, "source": o, "target": l }))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let edge = s.doc().uuid(s.doc().list(obj(&s, &d), archforge_diagram::diagram::EDGE).unwrap()[0].as_ref().unwrap()).unwrap().to_string();
    run(&mut s, "diagram.route", json!({ "edge": edge, "points": [{ "x": 150, "y": 120 }, { "x": 220, "y": 120 }] }));
    run(&mut s, "view.select", json!({ "ids": [] }));
    let waypoints = |s: &S| format!("{:?}", s.doc().list(obj(s, &edge), archforge_diagram::edge::WAYPOINT).unwrap());
    let (before, route) = (state(&s), waypoints(&s));
    let again = add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }));
    let mut chosen = candidate(&dep, "reads", &order, &line);
    chosen["shown"] = json!(true);
    assert_eq!(again, json!({ "id": dep, "outcome": "selected", "candidates": [chosen] }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(waypoints(&s), route, "the line's route untouched");
    assert_eq!(s.view().selection, [obj(&s, &dep)], "selected");
}

/// A dependency drawn again on a diagram that does not show it gets its line there and nothing
/// else, as `appearanceAdded` with its candidate not `shown` before, one undo step; Undo takes the
/// line back and the model keeps its dependencies.
#[test]
fn on_a_diagram_that_does_not_show_the_match_only_its_line_is_added() {
    let mut s = session();
    let ([_, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let dep = add(&mut s, json!({ "client": order, "supplier": line, "name": "reads" }))["id"].as_str().unwrap().to_string();
    let (before, count) = (state(&s), dependencies(&s));
    let out = add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }));
    let mut chosen = candidate(&dep, "reads", &order, &line);
    chosen["shown"] = json!(false);
    assert_eq!(out, json!({ "id": dep, "outcome": "appearanceAdded", "candidates": [chosen] }));
    let middle = Value::Enum(archforge_diagram::LabelPlace::Middle.index());
    assert_eq!(lines_on(&s, &d), [(obj(&s, &dep), obj(&s, &o), obj(&s, &l), vec![("name".to_string(), middle)])]);
    assert_eq!((dependencies(&s), s.undo_label()), (count, Some("Add dependency")), "the line alone, as one undo step");
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "Undo takes the line back");
    assert_eq!(dependencies(&s), count, "the relationships as they were");
}

/// Several dependencies joining the client to the supplier, asked with a diagram that shows one,
/// give `choiceRequired` with each candidate saying whether the diagram shows it, nothing changed;
/// `existing` then picks the one not shown, whose line alone is added.
#[test]
fn several_matches_on_a_diagram_each_say_whether_it_shows_them() {
    let mut built = session();
    let ([_, order, line], [d, o, l]) = on_a_diagram(&mut built);
    let stock = run(&mut built, "uml.package.add", json!({ "name": "stock" }));
    let product = run(&mut built, "uml.class.add", json!({ "package": stock, "name": "Product" }));
    let shown = add(&mut built, json!({ "client": order, "supplier": line, "name": "reads", "diagram": d, "source": o, "target": l }))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let hidden = add(&mut built, json!({ "client": order, "supplier": product }))["id"].as_str().unwrap().to_string();
    let mut s = reloaded_with(&built, &[(&hidden, &order, &line)]);
    let before = state(&s);
    let ask = add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }));
    let mut all = [candidate(&shown, "reads", &order, &line), candidate(&hidden, "", &order, &line)];
    all[0]["shown"] = json!(true);
    all[1]["shown"] = json!(false);
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": all }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    let picked = add(&mut s, json!({ "client": order, "supplier": line, "existing": hidden, "diagram": d, "source": o, "target": l }));
    assert_eq!(picked, json!({ "id": hidden, "outcome": "appearanceAdded", "candidates": [all[1]] }));
    let drawn: Vec<_> = lines_on(&s, &d).into_iter().map(|(e, ..)| e).collect();
    assert_eq!(drawn, [obj(&s, &shown), obj(&s, &hidden)], "the chosen one's line added beside the other");
}

/// Nodes that do not show the client and the supplier, in that order, are refused as
/// `diagram.connect` refuses them, and so are a diagram that is none, a node of another diagram,
/// a node missing and nodes without a diagram: with no match, with one shown and with one not
/// shown, with nothing changed and no line drawn.
#[test]
fn nodes_that_do_not_show_the_ends_are_refused_with_nothing_changed() {
    let mut s = session();
    let ([sales, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "other" }));
    let elsewhere = run(&mut s, "diagram.place", json!({ "diagram": other, "element": order, "x": 0, "y": 0 }));
    let product = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Product" }));
    let p = run(&mut s, "diagram.place", json!({ "diagram": d, "element": product, "x": 600, "y": 0 }));
    let cases = |client: &str, supplier: &str| {
        let call = |extra: Json| {
            let mut p = json!({ "client": client, "supplier": supplier });
            p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            p
        };
        [
            (call(json!({ "diagram": d, "source": l, "target": o })), "source", Some(Reason::NotAtEnd { end: archforge_engine::End::Source })),
            (call(json!({ "diagram": d, "source": o, "target": p })), "target", Some(Reason::NotAtEnd { end: archforge_engine::End::Target })),
            (call(json!({ "diagram": d, "source": elsewhere, "target": l })), "source", Some(Reason::OtherDiagram)),
            (call(json!({ "diagram": order, "source": o, "target": l })), "diagram", Some(Reason::NotA { kind: "diagram", name: "Order".into() })),
            (call(json!({ "diagram": d, "source": o })), "target", Some(Reason::IdEmpty { kind: "node" })),
            (call(json!({ "source": o, "target": l })), "diagram", Some(Reason::IdEmpty { kind: "diagram" })),
            (call(json!({ "diagram": null, "target": l })), "diagram", Some(Reason::IdEmpty { kind: "diagram" })),
        ]
    };
    let refused = |s: &mut S, client: &str, supplier: &str, what: &str| {
        for (p, key, reason) in cases(client, supplier) {
            let before = (state(s), lines_on(s, &d).len(), s.view().selection.clone());
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.dependency.add", &p) else { panic!("{what}: {p} is refused") };
            assert_eq!((error.key.as_deref(), error.reason), (Some(key), reason), "{what}: {p}");
            assert_eq!((state(s), lines_on(s, &d).len(), s.view().selection.clone()), before, "{what}: {p} changed nothing");
        }
    };
    refused(&mut s, &order, &line, "no match");
    assert_eq!(dependencies(&s), 0, "none added");
    add(&mut s, json!({ "client": order, "supplier": line }));
    refused(&mut s, &order, &line, "a match not shown");
    add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }));
    refused(&mut s, &order, &line, "a match shown");
}

/// A call whose source, context or match went since it was planned is refused with nothing changed,
/// no line drawn and the selection kept, never answered from what is there now: a client or a
/// supplier removed, a diagram removed, a node taken off its diagram, and a pick removed since,
/// with the diagram given.
#[test]
fn a_source_a_context_or_a_match_gone_since_is_refused_with_nothing_changed() {
    let mut s = session();
    let ([sales, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let dep = add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }))["id"].as_str().unwrap().to_string();
    let [gone_client, gone_supplier] = ["Gone", "Went"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let old = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "old" }));
    let [oo, ol] = [&order, &line].map(|c| run(&mut s, "diagram.place", json!({ "diagram": old, "element": c, "x": 0, "y": 0 })));
    let later = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "later" }));
    let [lo, ll] = [&order, &line].map(|c| run(&mut s, "diagram.place", json!({ "diagram": later, "element": c, "x": 0, "y": 0 })));
    let picked = add(&mut s, json!({ "client": line, "supplier": order }))["id"].as_str().unwrap().to_string();
    run(&mut s, "element.remove", json!({ "ids": [gone_client, gone_supplier, picked] }));
    run(&mut s, "diagram.remove", json!({ "diagram": old }));
    run(&mut s, "diagram.unplace", json!({ "nodes": [lo] }));
    run(&mut s, "view.select", json!({ "ids": [line] }));
    for (p, key) in [
        (json!({ "client": gone_client, "supplier": line }), "client"),
        (json!({ "client": order, "supplier": gone_supplier, "diagram": d, "source": o, "target": l }), "supplier"),
        (json!({ "client": order, "supplier": line, "diagram": old, "source": oo, "target": ol }), "diagram"),
        (json!({ "client": order, "supplier": line, "diagram": later, "source": lo, "target": ll }), "source"),
        (json!({ "client": line, "supplier": order, "existing": picked, "diagram": d, "source": l, "target": o }), "existing"),
    ] {
        let before = (state(&s), lines_on(&s, &d).len(), dependencies(&s));
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.dependency.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some(key), "{p}: {}", error.message);
        assert_eq!((state(&s), lines_on(&s, &d).len(), dependencies(&s)), before, "{p} changed nothing");
        assert_eq!(s.view().selection, [obj(&s, &line)], "{p}: the selection kept");
    }
    assert_eq!(lines_on(&s, &d).len(), 1, "only {dep}'s line");
}

/// Two unnamed dependencies between the same two packages, as an earlier version may hold them, are
/// two candidates with no name, told apart by their ids alone: the one picked is selected, not the
/// first, though the one selected before was the other; renamed, it keeps its id and is still one
/// of two, the name deciding no match, and neither was merged into the other.
#[test]
fn unnamed_candidates_between_packages_are_told_apart_and_picked_by_their_ids() {
    let mut built = session();
    let [sales, billing, stock] = ["sales", "billing", "stock"].map(|n| run(&mut built, "uml.package.add", json!({ "name": n })));
    let first = add(&mut built, json!({ "client": sales, "supplier": billing }))["id"].as_str().unwrap().to_string();
    let second = add(&mut built, json!({ "client": sales, "supplier": stock }))["id"].as_str().unwrap().to_string();
    let mut s = reloaded_with(&built, &[(&second, &sales, &billing)]);
    run(&mut s, "view.select", json!({ "ids": [first] }));
    let both = json!([candidate(&first, "", &sales, &billing), candidate(&second, "", &sales, &billing)]);
    let before = state(&s);
    assert_eq!(add(&mut s, json!({ "client": sales, "supplier": billing })), json!({ "id": null, "outcome": "choiceRequired", "candidates": both }));
    let picked = add(&mut s, json!({ "client": sales, "supplier": billing, "existing": second }));
    assert_eq!(picked, json!({ "id": second, "outcome": "selected", "candidates": [both[1]] }));
    assert_eq!((state(&s), s.view().selection.clone()), (before, vec![obj(&s, &second)]), "the pick selected, nothing changed");
    run(&mut s, "uml.relationship.rename", json!({ "relationship": second, "name": "stocks" }));
    let ask = add(&mut s, json!({ "client": sales, "supplier": billing, "name": "stocks" }));
    let now = json!([candidate(&first, "", &sales, &billing), candidate(&second, "stocks", &sales, &billing)]);
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": now }), "still two, by their ids");
    assert_eq!(dependencies(&s), 2, "neither merged");
}

/// A dependency shown on two diagrams loses one line when that line is removed, keeping its id,
/// its other line and both ends, and drawn again there gets its line back as the same dependency;
/// the dependency removed takes every line along and leaves its ends and their boxes, so drawn
/// again it is a new one; Undo brings back the same id with both its lines.
#[test]
fn removing_a_line_keeps_its_dependency_and_removing_the_dependency_takes_every_line() {
    let mut s = session();
    let ([sales, order, line], [d, o, l]) = on_a_diagram(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "other" }));
    let [p, oo] = [&sales, &order].map(|e| run(&mut s, "diagram.place", json!({ "diagram": other, "element": e, "x": 0, "y": 0 })));
    let dep =
        add(&mut s, json!({ "client": sales, "supplier": order, "diagram": other, "source": p, "target": oo }))["id"].as_str().unwrap().to_string();
    let on_d = add(&mut s, json!({ "client": order, "supplier": line, "diagram": d, "source": o, "target": l }))["id"].as_str().unwrap().to_string();
    let edge = |s: &S, diagram: &str| lines_on(s, diagram).into_iter().map(|(e, ..)| e).collect::<Vec<_>>();
    let line_at = s.doc().list(obj(&s, &other), archforge_diagram::diagram::EDGE).unwrap()[0].as_ref().unwrap();
    let line_id = s.doc().uuid(line_at).unwrap().to_string();
    run(&mut s, "diagram.disconnect", json!({ "edge": line_id }));
    assert_eq!((edge(&s, &other), dependencies(&s)), (vec![], 2), "the line alone went");
    let again = add(&mut s, json!({ "client": sales, "supplier": order, "diagram": other, "source": p, "target": oo }));
    assert_eq!((again["id"].as_str(), &again["outcome"]), (Some(dep.as_str()), &json!("appearanceAdded")), "the same one, its line back");
    let before = (edge(&s, &d), edge(&s, &other));
    run(&mut s, "element.remove", json!({ "ids": [on_d] }));
    let alive = |s: &S, id: &str| s.doc().by_uuid(Uuid::parse(id).unwrap()).is_some_and(|o| s.doc().is_alive(o));
    assert!(edge(&s, &d).is_empty() && !alive(&s, &on_d), "the dependency went with its line");
    assert!([&order, &line, &o, &l].iter().all(|e| s.doc().is_alive(obj(&s, e))), "its ends and their boxes stay");
    let new = add(&mut s, json!({ "client": order, "supplier": line }));
    assert_eq!(new["outcome"], json!("created"));
    assert_ne!(new["id"].as_str(), Some(on_d.as_str()), "a new one, not the one removed");
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(alive(&s, &on_d), "Undo brings back the same id");
    assert_eq!((edge(&s, &d), edge(&s, &other)), before, "with both diagrams' lines");
}
