//! Relating classes through the engine: associations of each kind, ends set,
//! generalizations, dependencies between packages and classifiers and interface realizations
//! drawn, wrong ends refused with nothing changed, relationships reconnected with their drawn lines following, and removed with the
//! classes they touch; each one undo step; realizations saved as rows and read back; the sweep.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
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
/// Runs `cmd`, which must succeed as one undo step: undone the rows are as before, redone as after.
fn round_trip(s: &mut S, cmd: &str, p: Json) {
    let before = format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap());
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    let after = format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap());
    s.undo().unwrap();
    assert_eq!(format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap()), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap()), after, "redo of {cmd}");
}
/// The tables and junctions of the core, the diagrams and UML, as a project stores them.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// The session's model as the rows it would save.
fn snapshot(s: &S) -> String {
    format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap())
}

/// A package with classes `names`, on a UML structure diagram that shows the first `shown` of them.
fn classes(s: &mut S, names: &[&str], shown: usize) -> (String, String, Vec<String>, Vec<String>) {
    let pkg = run(s, "uml.package.add", json!({ "name": "sales" }));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "sales" }));
    let mut ids = Vec::new();
    let mut nodes = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let c = run(s, "uml.class.add", json!({ "package": pkg, "name": n }));
        if i < shown {
            nodes.push(run(s, "diagram.place", json!({ "diagram": d, "element": c, "x": 300 * i, "y": 0 })));
        }
        ids.push(c);
    }
    (pkg, d, ids, nodes)
}

/// The revision `s` is at, as `expected_revision` takes it.
fn token(s: &S) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

/// The relationships of the classifier `class`, as `uml.relationship.list` gives them.
fn relationships(s: &mut S, class: &str) -> Vec<Json> {
    s.execute("uml.relationship.list", &json!({ "class": class })).unwrap().value["relationships"].as_array().unwrap().clone()
}

/// The element with the id `id`.
fn obj(s: &S, id: &str) -> archforge_mof::Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The marks at the start and the end of the line of the relationship `id`.
fn marks(s: &S, id: &str) -> [archforge_diagram::figure::EndMark; 2] {
    let line = archforge_uml::figures::line(s.doc(), obj(s, id)).unwrap();
    [line.ends[0].mark, line.ends[1].mark]
}

/// `cmd` is refused with a message naming `key`, and the model is as it was.
/// The typed reason `cmd` is refused with, if it has one.
fn reason(s: &mut S, cmd: &str, p: Json) -> Option<Reason> {
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
    error.reason
}

fn refused(s: &mut S, cmd: &str, p: Json, key: &str) {
    let before = snapshot(s);
    let e = s.execute(cmd, &p).expect_err(&format!("{cmd} {p} is refused"));
    assert!(e.to_string().contains(key), "{cmd} {p}: {e}");
    assert_eq!(snapshot(s), before, "{cmd} {p} changed nothing");
}

#[test]
fn each_kind_of_association_draws_as_a_plain_line_its_kind_marks_and_no_class_gains_an_attribute() {
    use archforge_diagram::figure::EndMark as M;
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order", "Line"], 0);
    let mut kinds = Vec::new();
    for kind in ["association", "directed", "aggregation", "composition"] {
        round_trip(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1], "kind": kind }));
        kinds.push(relationships(&mut s, &c[0]).last().unwrap()["id"].as_str().unwrap().to_string());
    }
    assert_eq!(marks(&s, &kinds[0]), [M::None, M::None], "navigable to neither end: no arrows");
    assert_eq!(marks(&s, &kinds[1]), [M::None, M::OpenArrow], "directed to the second class");
    assert_eq!(marks(&s, &kinds[2]), [M::HollowDiamond, M::None], "the whole is the first class");
    assert_eq!(marks(&s, &kinds[3]), [M::FilledDiamond, M::None]);
    let plain = &relationships(&mut s, &c[0])[0];
    assert_eq!(plain["kind"], "association");
    for end in plain["ends"].as_array().unwrap() {
        assert_eq!((end["role"].as_str(), end["multiplicity"].as_str(), end["navigable"].as_bool()), (Some(""), Some(""), Some(false)));
    }
    // An arrow at every end it navigates to (owner decision), a diamond taking an arrow's place.
    let set = |a: &str, end: u8, nav: bool| json!({ "association": a, "end": end, "role": "", "multiplicity": "", "navigable": nav, "aggregation": if end == 1 && a == kinds[3] { "composite" } else { "none" } });
    for end in [0, 1] {
        run(&mut s, "uml.association.set-end", set(&kinds[0], end, true));
        // The composition's whole end, at Order, is never navigable; its part end is.
        run(&mut s, "uml.association.set-end", set(&kinds[3], end, end == 1));
    }
    assert_eq!(marks(&s, &kinds[0]), [M::OpenArrow, M::OpenArrow], "navigable both ways: an arrow at each end");
    assert_eq!(marks(&s, &kinds[3]), [M::FilledDiamond, M::OpenArrow], "the diamond at the whole, the arrow at the part");
    // The ends are the association's: the classes' attributes stay as they were.
    for class in &c {
        assert!(s.execute("uml.class.get", &json!({ "class": class })).unwrap().value["attributes"].as_array().unwrap().is_empty());
    }
    // A class related to itself is fine; a kind that is none is refused.
    run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[0] }));
    refused(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1], "kind": "friendship" }), "kind");
}

#[test]
fn an_association_end_takes_a_role_multiplicity_navigability_and_aggregation_and_wrong_ends_are_refused() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order", "Line"], 0);
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let end = |role: &str, m: &str, nav: bool, agg: &str| json!({ "role": role, "multiplicity": m, "navigable": nav, "aggregation": agg });
    let set = |i: u8, e: Json| {
        let mut p = e;
        p["association"] = json!(a);
        p["end"] = json!(i);
        p
    };
    round_trip(&mut s, "uml.association.set-end", set(1, end("lines", "1..*", true, "composite")));
    round_trip(&mut s, "uml.association.set-end", set(0, end("order", "1", false, "none")));
    let all = relationships(&mut s, &c[0]);
    let r = &all[0]["ends"];
    assert_eq!(r[1]["role"], "lines");
    assert_eq!(r[1]["multiplicity"], "1..*");
    assert_eq!(r[1]["aggregation"], "composite");
    assert_eq!(r[0]["navigable"], false);
    use archforge_diagram::figure::EndMark as M;
    assert_eq!(r[0]["role"], "order", "the ends keep their order");
    assert_eq!(marks(&s, &a), [M::FilledDiamond, M::OpenArrow], "the diamond at the whole, the arrow at the part it navigates to");
    // The whole's end is never navigable (owner decision): asking for it is refused.
    refused(&mut s, "uml.association.set-end", set(0, end("order", "1", true, "none")), "navigable");
    // An end that starts to aggregate makes the other end, now the whole's, not navigable.
    let both = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let set_both = |i: u8, e: Json| {
        let mut p = e;
        p["association"] = json!(both);
        p["end"] = json!(i);
        p
    };
    run(&mut s, "uml.association.set-end", set_both(0, end("", "1", true, "none")));
    run(&mut s, "uml.association.set-end", set_both(1, end("", "*", true, "none")));
    assert_eq!(marks(&s, &both), [M::OpenArrow, M::OpenArrow]);
    round_trip(&mut s, "uml.association.set-end", set_both(1, end("", "*", true, "shared")));
    assert_eq!(marks(&s, &both), [M::HollowDiamond, M::OpenArrow]);
    let row = relationships(&mut s, &c[0]).into_iter().find(|r| r["id"] == json!(both)).unwrap();
    assert_eq!((row["ends"][0]["navigable"].clone(), row["ends"][1]["navigable"].clone()), (json!(false), json!(true)));
    // The same role on both ends, both ends aggregating, a whole that allows many: refused.
    refused(&mut s, "uml.association.set-end", set(0, end("Lines", "1", true, "none")), "role");
    refused(&mut s, "uml.association.set-end", set(0, end("order", "1", true, "shared")), "aggregation");
    refused(&mut s, "uml.association.set-end", set(0, end("order", "*", true, "none")), "multiplicity");
    refused(&mut s, "uml.association.set-end", set(0, end("order", "1..2", true, "none")), "multiplicity");
    refused(&mut s, "uml.association.set-end", set(1, end("lines", "two", true, "composite")), "multiplicity");
    refused(&mut s, "uml.association.set-end", set(2, end("x", "", true, "none")), "end");
    // The whole's end allowing many first, then composite on the part, is refused too.
    run(&mut s, "uml.association.set-end", set(1, end("lines", "1..*", true, "none")));
    run(&mut s, "uml.association.set-end", set(0, end("order", "*", true, "none")));
    refused(&mut s, "uml.association.set-end", set(1, end("lines", "1..*", true, "composite")), "aggregation");
    run(&mut s, "uml.association.set-end", set(1, end("lines", "1..*", true, "shared")));
    // Renamed, and renamed to nothing.
    round_trip(&mut s, "uml.relationship.rename", json!({ "relationship": a, "name": "contains" }));
    assert_eq!(relationships(&mut s, &c[0])[0]["name"], "contains");
    run(&mut s, "uml.relationship.rename", json!({ "relationship": a, "name": "" }));
}

#[test]
fn an_end_takes_any_multiplicity_that_reads_drops_it_when_empty_and_refuses_the_rest_unchanged() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order", "Payment"], 0);
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let set = |m: &str| json!({ "association": a, "end": 1, "role": "", "multiplicity": m, "navigable": false, "aggregation": "none" });
    let shown = |s: &mut S| relationships(s, &c[0])[0]["ends"][1]["multiplicity"].clone();
    assert_eq!(shown(&mut s), "", "a new association names no multiplicity");
    for (typed, written) in [("0", "0"), ("12", "12"), (" 2..5 ", "2..5"), ("2..*", "2..*"), ("0..*", "*"), ("*", "*"), ("0..1", "0..1")] {
        round_trip(&mut s, "uml.association.set-end", set(typed));
        assert_eq!(shown(&mut s), written, "{typed:?}");
    }
    let label = |s: &S| archforge_uml::figures::slot_text(s.doc(), obj(s, &a), "to_end");
    assert_eq!(label(&s), "0..1", "the line's end text follows the model");
    for bad in ["5..2", "-1", "1.5", "abc", "..3", "3..", "1...*", "99999999999"] {
        refused(&mut s, "uml.association.set-end", set(bad), "multiplicity");
    }
    // Empty takes the multiplicity away again, one undo step.
    round_trip(&mut s, "uml.association.set-end", set(""));
    assert_eq!(shown(&mut s), "");
    assert_eq!(label(&s), "");
}

#[test]
fn generalizations_and_dependencies_are_drawn_and_a_cycle_a_repeat_or_a_class_on_itself_is_refused() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Payment", "Card", "Gift", "Pricing"], 0);
    round_trip(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    run(&mut s, "uml.generalization.add", json!({ "specific": c[2], "general": c[1] }));
    refused(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[1] }), "general");
    refused(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }), "general");
    refused(&mut s, "uml.generalization.add", json!({ "specific": c[0], "general": c[2] }), "general");
    let g = relationships(&mut s, &c[0]).into_iter().find(|r| r["kind"] == "generalization").unwrap();
    assert_eq!((g["specific"].as_str(), g["general"].as_str()), (Some(c[1].as_str()), Some(c[0].as_str())));
    round_trip(&mut s, "uml.dependency.add", json!({ "client": c[0], "supplier": c[3], "name": "uses" }));
    refused(&mut s, "uml.dependency.add", json!({ "client": c[3], "supplier": c[3] }), "supplier");
    let d = relationships(&mut s, &c[3]).into_iter().find(|r| r["kind"] == "dependency").unwrap();
    assert_eq!((d["client"].as_str(), d["name"].as_str()), (Some(c[0].as_str()), Some("uses")));
}

/// The element that owns the element `id`.
fn owner(s: &S, id: &str) -> archforge_mof::Obj {
    s.doc().container(obj(s, id)).unwrap().unwrap().0
}

/// A dependency joins packages and classifiers of every kind in each of the four mixes, one undo
/// step each: a package client owns it, a classifier client's home package does otherwise, and a
/// cycle is allowed. A project holding only packages may draw one already (AR-696).
#[test]
fn a_dependency_joins_packages_and_classifiers_of_every_kind_owned_by_a_package_client_or_a_classifier_s_package() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "billing" }));
    round_trip(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    let held = s.doc().list(obj(&s, &sales), archforge_uml::package::PACKAGED_ELEMENT).unwrap();
    assert_eq!(held.iter().filter_map(Value::as_ref).map(|o| s.doc().class_of(o).unwrap()).collect::<Vec<_>>(), [archforge_uml::DEPENDENCY]);
    let back = run(&mut s, "uml.dependency.add", json!({ "client": billing, "supplier": sales }));
    assert_eq!(owner(&s, &back), obj(&s, &billing), "a cycle is allowed, owned by its own client");
    let nested = run(&mut s, "uml.package.add", json!({ "name": "ledger", "parent": billing }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let line = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Line" }));
    let kinds = [
        order.clone(),
        run(&mut s, "uml.interface.add", json!({ "package": sales, "name": "Priced" })),
        run(&mut s, "uml.enumeration.add", json!({ "package": sales, "name": "Tier" })),
        run(&mut s, "uml.data-type.add", json!({ "package": sales, "name": "Money" })),
        run(&mut s, "uml.primitive-type.add", json!({ "package": sales, "name": "Sku" })),
        run(&mut s, "uml.association-class.add", json!({ "from": order, "to": line, "name": "Quote" })),
    ];
    for k in &kinds {
        round_trip(&mut s, "uml.dependency.add", json!({ "client": k, "supplier": nested }));
        round_trip(&mut s, "uml.dependency.add", json!({ "client": nested, "supplier": k }));
        let deps = relationships(&mut s, k).into_iter().filter(|r| r["kind"] == "dependency");
        let deps: Vec<_> = deps.map(|r| (r["client"].clone(), r["supplier"].clone(), owner(&s, r["id"].as_str().unwrap()))).collect();
        assert_eq!(deps, [(json!(k), json!(nested), obj(&s, &sales)), (json!(nested), json!(k), obj(&s, &nested))], "{k}");
    }
    let between = run(&mut s, "uml.dependency.add", json!({ "client": kinds[2], "supplier": kinds[5] }));
    assert_eq!(owner(&s, &between), obj(&s, &sales), "classifier to classifier, as before");
}

/// A dependency between packages is renamed in a project that holds only packages, and a new
/// client takes it to the package that owns its dependencies, in the same step, while a new
/// supplier leaves its owner as it is (AR-696).
#[test]
fn a_package_dependency_is_renamed_and_a_new_client_takes_it_to_its_own_package() {
    let mut s = session();
    let [sales, billing, orders] = ["sales", "billing", "orders"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    round_trip(&mut s, "uml.relationship.rename", json!({ "relationship": dep, "name": "uses" }));
    let [order, line] = [("Order", &orders), ("Line", &billing)].map(|(n, p)| run(&mut s, "uml.class.add", json!({ "package": p, "name": n })));
    let reconnect = |s: &S, end: &str, class: &str| json!({ "relationship": dep, "end": end, "class": class, "expected_revision": token(s) });
    let p = reconnect(&s, "source", &order);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(owner(&s, &dep), obj(&s, &orders), "the new client's package owns it");
    let p = reconnect(&s, "target", &line);
    run(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(owner(&s, &dep), obj(&s, &orders), "a new supplier leaves the owner");
}

/// In a project holding only packages, a dependency's ends move onto other packages, a new client
/// taking it to its own package; an association's end still moves onto a classifier only (AR-696).
#[test]
fn a_dependency_end_moves_onto_a_package_and_an_association_end_never_does() {
    let mut s = session();
    let [sales, billing, orders] = ["sales", "billing", "orders"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    let reconnect = |s: &S, r: &str, end: &str, to: &str| json!({ "relationship": r, "end": end, "class": to, "expected_revision": token(s) });
    let p = reconnect(&s, &dep, "target", &orders);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    let p = reconnect(&s, &dep, "source", &billing);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(owner(&s, &dep), obj(&s, &billing), "the new client package owns it");
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let assoc = run(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    let p = reconnect(&s, &assoc, "target", &orders);
    refused(&mut s, "uml.relationship.reconnect", p, "class: ");
}

/// Anything but a package or a classifier at either end of a dependency is refused, typed as the
/// wrong end it is, an association, a generalization and an association end by their kinds
/// (AR-807), as is the UML library, a metaclass and an element depending on itself; nothing
/// changes and no undo step is recorded (AR-696).
#[test]
fn a_dependency_end_that_is_no_package_or_classifier_is_refused_typed_with_nothing_recorded() {
    use archforge_engine::End;
    let mut s = session();
    let (pkg, d, c, _) = classes(&mut s, &["Order", "Customer"], 0);
    let attribute = run(&mut s, "uml.attribute.add", json!({ "class": c[0], "name": "total" }));
    let association = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let generalization = run(&mut s, "uml.generalization.add", json!({ "specific": c[0], "general": c[1] }));
    let end = s.doc().uuid(archforge_uml::nary::ends(s.doc(), obj(&s, &association))[0]).unwrap().to_string();
    run(&mut s, "element.describe", json!({ "element": c[0], "text": "Kept." }));
    let comment = s.doc().list(obj(&s, &c[0]), archforge_uml::element::OWNED_COMMENT).unwrap()[0].as_ref().unwrap();
    let comment = s.doc().uuid(comment).unwrap().to_string();
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let metaclass = s.doc().uuid(archforge_uml::profiles::extensions(s.doc(), obj(&s, &entity))[0].metaclass).unwrap().to_string();
    let library = s.doc().uuid(archforge_uml::profiles::library(s.doc()).unwrap()).unwrap().to_string();
    let wrong = |end, kind| Some(Reason::WrongEnd { relationship: "dependency", end, kind });
    let cases = [
        (attribute.as_str(), pkg.as_str(), wrong(End::Source, "attribute")),
        (pkg.as_str(), attribute.as_str(), wrong(End::Target, "attribute")),
        (association.as_str(), pkg.as_str(), wrong(End::Source, "association")),
        (pkg.as_str(), generalization.as_str(), wrong(End::Target, "generalization")),
        (end.as_str(), pkg.as_str(), wrong(End::Source, "association end")),
        (comment.as_str(), pkg.as_str(), wrong(End::Source, "element")),
        (c[0].as_str(), d.as_str(), wrong(End::Target, "element")),
        (profile.as_str(), c[0].as_str(), wrong(End::Source, "profile")),
        (pkg.as_str(), metaclass.as_str(), Some(Reason::UmlOwn { metaclass: Some("Class".into()) })),
        (library.as_str(), pkg.as_str(), Some(Reason::UmlOwn { metaclass: None })),
        (pkg.as_str(), pkg.as_str(), Some(Reason::DependsOnItself { kind: "package" })),
        (c[0].as_str(), c[0].as_str(), Some(Reason::DependsOnItself { kind: "class" })),
    ];
    for (client, supplier, want) in cases {
        let (before, history) = (snapshot(&s), (s.undo_label().map(str::to_string), s.revision()));
        let p = json!({ "client": client, "supplier": supplier });
        assert_eq!(reason(&mut s, "uml.dependency.add", p.clone()), want, "{p}");
        assert_eq!(snapshot(&s), before, "{p} changed nothing");
        assert_eq!((s.undo_label().map(str::to_string), s.revision()), history, "{p} recorded no undo step");
    }
}

/// A template parameter's classifier, the `element` `uml.template-parameter.add` answers, of every
/// kind a parameter takes, is its template's own: at either end of a dependency it is refused as
/// the wrong end, typed with the kind "template parameter", in the sentence every wrong end has,
/// with nothing changed and no undo step.
#[test]
fn a_template_parameter_s_classifier_at_either_dependency_end_is_refused_as_the_wrong_end() {
    use archforge_engine::End;
    let mut s = session();
    let (pkg, _, c, _) = classes(&mut s, &["Box"], 0);
    for (i, kind) in ["class", "interface", "data-type", "enumeration", "primitive-type"].into_iter().enumerate() {
        let name = format!("T{i}");
        let p = json!({ "classifier": c[0], "name": name, "kind": kind });
        let out = s.execute("uml.template-parameter.add", &p).unwrap_or_else(|e| panic!("{p}: {e}"));
        let element = out.value["element"].as_str().unwrap().to_string();
        for (client, supplier, key, end) in
            [(element.as_str(), pkg.as_str(), "client", End::Source), (pkg.as_str(), element.as_str(), "supplier", End::Target)]
        {
            let (before, history) = (snapshot(&s), (s.undo_label().map(str::to_string), s.revision()));
            let p = json!({ "client": client, "supplier": supplier });
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.dependency.add", &p) else { panic!("{p} is refused") };
            let want = Reason::WrongEnd { relationship: "dependency", end, kind: "template parameter" };
            assert_eq!((error.key.as_deref(), error.reason), (Some(key), Some(want)), "{kind} {p}: {}", error.message);
            let said = format!("{element} is the template parameter {name} of Box; a dependency here joins packages and classifiers only");
            assert_eq!(error.message, said, "{kind} {p}");
            assert_eq!(snapshot(&s), before, "{kind} {p} changed nothing");
            assert_eq!((s.undo_label().map(str::to_string), s.revision()), history, "{kind} {p} recorded no undo step");
        }
    }
}

/// A package outside the project's model is refused at either end of a dependency, joining two
/// elements of one model being Archforge's own rule, and so is a classifier client in no package;
/// a reconnect is refused for a dependency of several clients or onto a class outside the model,
/// and one held by no package is attached to its new client's package, a dependency of several
/// clients or suppliers that include its new ends being no repeat of it, while one dropped back on
/// the client it has stays as it is (AR-697). No command makes
/// these, but a loaded document may hold them (AR-696).
#[test]
fn a_package_outside_the_model_or_a_classifier_client_in_no_package_is_refused_and_a_loose_dependency_attached() {
    use archforge_uml::{CLASS, DEPENDENCY, PACKAGE, dependency, package};
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    let [sales, stray, loose, order, away] = [PACKAGE, PACKAGE, CLASS, CLASS, CLASS].map(|c| st.create(c).unwrap());
    let [d, twice, wide, spare] = [(); 4].map(|_| st.create(DEPENDENCY).unwrap());
    st.push(model, archforge_core::model::MEMBER, Value::Ref(sales)).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(loose)).unwrap();
    st.push(sales, package::PACKAGED_ELEMENT, Value::Ref(order)).unwrap();
    st.push(stray, package::PACKAGED_ELEMENT, Value::Ref(away)).unwrap();
    for (dep, client) in [(d, loose), (twice, loose), (twice, order)] {
        st.push(dep, dependency::CLIENT, Value::Ref(client)).unwrap();
    }
    st.push(d, dependency::SUPPLIER, Value::Ref(sales)).unwrap();
    st.push(twice, dependency::SUPPLIER, Value::Ref(sales)).unwrap();
    // `wide` joins order to sales and loose: one of several suppliers is no pair `d` repeats (AR-697).
    st.push(wide, dependency::CLIENT, Value::Ref(order)).unwrap();
    for supplier in [sales, loose] {
        st.push(wide, dependency::SUPPLIER, Value::Ref(supplier)).unwrap();
    }
    // `spare`, from order to loose, is held by no package either.
    st.push(spare, dependency::CLIENT, Value::Ref(order)).unwrap();
    st.push(spare, dependency::SUPPLIER, Value::Ref(loose)).unwrap();
    let [sales, stray, loose, order, away, d, twice, spare] =
        [sales, stray, loose, order, away, d, twice, spare].map(|o| st.uuid(o).unwrap().to_string());
    let mut s = Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE));
    refused(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": stray }), "supplier: ");
    refused(&mut s, "uml.dependency.add", json!({ "client": stray, "supplier": sales }), "client: ");
    refused(&mut s, "uml.dependency.add", json!({ "client": loose, "supplier": sales }), "client: the class is in no package");
    run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": loose }));
    let reconnect = |s: &S, d: &str, class: &str| json!({ "relationship": d, "end": "source", "class": class, "expected_revision": token(s) });
    let p = reconnect(&s, &twice, &order);
    refused(&mut s, "uml.relationship.reconnect", p, "does not join one client to one supplier");
    let p = reconnect(&s, &d, &away);
    refused(&mut s, "uml.relationship.reconnect", p, &format!("class: {away} is outside this project's model"));
    // Dropped back on the client it has, `spare` changes nothing in the model: it stays held
    // nowhere, with no undo step (AR-697).
    let p = reconnect(&s, &spare, &order);
    let before = (snapshot(&s), s.token(), s.undo_label().map(str::to_string));
    s.execute("uml.relationship.reconnect", &p).unwrap();
    assert_eq!((snapshot(&s), s.token(), s.undo_label().map(str::to_string)), before, "no change and no undo step");
    assert_eq!(s.doc().container(obj(&s, &spare)).unwrap(), None, "still held nowhere");
    let p = reconnect(&s, &d, &order);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(owner(&s, &d), obj(&s, &sales), "attached to the new client's package");
}

/// A reconnect checks the pair it leaves: an end that stays which is no package or classifier, or
/// is outside the model, as a loaded document may hold it, is the dependency's fault, said under
/// `relationship` with its role, and moving that end itself repairs it. The commands are open only
/// while a package or a classifier of the model exists (AR-696).
#[test]
fn a_wrong_end_that_stays_is_the_dependency_s_fault_and_only_model_elements_open_the_commands() {
    use archforge_uml::{CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DEPENDENCY, PACKAGE, PROPERTY, REDEFINABLE_TEMPLATE_SIGNATURE};
    use archforge_uml::{classifier, dependency, named_element, package, template_parameter, template_signature};
    let over = |st| Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE));
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    st.create(PACKAGE).unwrap();
    let mut s = over(st);
    for cmd in ["uml.dependency.add", "uml.relationship.rename"] {
        assert!(matches!(s.execute(cmd, &json!({})), Err(EngineError::Disabled { .. })), "{cmd}: only a package outside the model");
    }
    let mut st = store(100);
    let model = st.create(archforge_core::MODEL).unwrap();
    let [sales, stray, other, order, invoice, total, loose, t] =
        [PACKAGE, PACKAGE, PACKAGE, CLASS, CLASS, PROPERTY, CLASS, CLASS].map(|c| st.create(c).unwrap());
    let [d, e, f, g, h, twice] = [(); 6].map(|_| st.create(DEPENDENCY).unwrap());
    for top in [sales, other, loose] {
        st.push(model, archforge_core::model::MEMBER, Value::Ref(top)).unwrap();
    }
    for held in [order, invoice, d, e, f, g, h, twice] {
        st.push(sales, package::PACKAGED_ELEMENT, Value::Ref(held)).unwrap();
    }
    // `t` is the template parameter of `invoice`, the template's own classifier.
    let [sig, param] = [REDEFINABLE_TEMPLATE_SIGNATURE, CLASSIFIER_TEMPLATE_PARAMETER].map(|c| st.create(c).unwrap());
    st.set(invoice, classifier::OWNED_TEMPLATE_SIGNATURE, Value::Ref(sig)).unwrap();
    st.push(sig, template_signature::OWNED_PARAMETER, Value::Ref(param)).unwrap();
    st.set(param, template_parameter::OWNED_PARAMETERED_ELEMENT, Value::Ref(t)).unwrap();
    // `h` joins loose to invoice already: `g` moved onto invoice is still said as its client in no
    // package, not as a repeat of `h` (AR-697).
    let ends = [(d, order, total), (e, stray, sales), (f, order, t), (g, loose, sales), (h, loose, invoice), (twice, order, sales)];
    for (dep, client, supplier) in ends {
        st.push(dep, dependency::CLIENT, Value::Ref(client)).unwrap();
        st.push(dep, dependency::SUPPLIER, Value::Ref(supplier)).unwrap();
    }
    st.push(twice, dependency::CLIENT, Value::Ref(invoice)).unwrap();
    st.set(order, named_element::NAME, Value::Str("Order".into())).unwrap();
    let [sales, loose, order, invoice, other, d, e, f, g, twice] =
        [sales, loose, order, invoice, other, d, e, f, g, twice].map(|o| st.uuid(o).unwrap().to_string());
    let mut s = over(st);
    let reconnect = |s: &S, d: &str, end: &str, class: &str| json!({ "relationship": d, "end": end, "class": class, "expected_revision": token(s) });
    let p = reconnect(&s, &d, "source", &invoice);
    refused(&mut s, "uml.relationship.reconnect", p.clone(), "relationship: the dependency's supplier is");
    let why = reason(&mut s, "uml.relationship.reconnect", p);
    assert!(matches!(why, Some(Reason::WrongEnd { relationship: "dependency", end: archforge_engine::End::Target, .. })), "{why:?}");
    for (dep, end, says) in [
        (&e, "target", "relationship: the dependency's client "),
        (&f, "source", "relationship: the dependency's supplier: "),
        (&g, "target", "relationship: the class is in no package"),
    ] {
        let p = reconnect(&s, dep, end, &invoice);
        refused(&mut s, "uml.relationship.reconnect", p, says);
    }
    // Dropped back on sales, the supplier it has, `g` is still refused for its client in no package:
    // the ends it keeps are checked before a move that changes nothing (AR-697).
    let p = reconnect(&s, &g, "target", &sales);
    let label = s.undo_label().map(str::to_string);
    refused(&mut s, "uml.relationship.reconnect", p, "relationship: the class is in no package");
    assert_eq!(s.undo_label().map(str::to_string), label, "no undo step");
    // Dropped back on loose, the client it has, it is refused for that client, under `class`.
    let p = reconnect(&s, &g, "source", &loose);
    refused(&mut s, "uml.relationship.reconnect", p, "class: the class is in no package");
    assert_eq!(s.undo_label().map(str::to_string), label, "no undo step");
    // A dependency of two clients stays where it is held when one of them moves.
    round_trip(&mut s, "uml.class.move", json!({ "class": order, "package": other }));
    assert_eq!(owner(&s, &twice), owner(&s, &e), "kept in sales");
    let p = reconnect(&s, &d, "target", &invoice);
    round_trip(&mut s, "uml.relationship.reconnect", p);
}

/// The ends of the dependency `id`, as the elements it joins, and the ids of its lines on each of
/// the diagrams `diagrams`.
fn dependency_state(s: &S, id: &str, diagrams: &[&String]) -> ((archforge_mof::Obj, archforge_mof::Obj), Vec<Vec<archforge_mof::Obj>>) {
    let st = s.doc();
    let edges = archforge_diagram::views_of(st, obj(s, id)).1;
    let on = |d: &String| edges.iter().copied().filter(|e| st.container(*e).unwrap().map(|(c, _)| c) == Some(obj(s, d))).collect();
    (archforge_uml::figures::ends(st, obj(s, id)).unwrap(), diagrams.iter().map(|d| on(d)).collect())
}

/// A dependency's end moved onto a package keeps the dependency itself, its id, name and
/// description; its line follows on every diagram that shows the new end, and a diagram that
/// does not show it loses that line alone. A new client takes it to its own package in the same
/// step, and one Undo puts back its ends, its owner and its lines (AR-697).
#[test]
fn a_dependency_moved_onto_a_package_keeps_its_identity_its_lines_follow_and_undo_puts_all_back() {
    let mut s = session();
    let [sales, billing, orders] = ["sales", "billing", "orders"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": line, "name": "reads" }));
    run(&mut s, "element.describe", json!({ "element": dep, "text": "Order reads its lines" }));
    let assoc = run(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    // Two diagrams show billing too; the third shows Order and Line alone, with their association.
    let mut diagrams = Vec::new();
    for (name, shown) in [("one", vec![&order, &line, &billing]), ("two", vec![&order, &line, &billing]), ("three", vec![&order, &line])] {
        let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": name }));
        let nodes: Vec<String> = shown
            .iter()
            .enumerate()
            .map(|(i, e)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": e, "x": 300 * i, "y": 0 })))
            .collect();
        for r in [&dep, &assoc] {
            run(&mut s, "diagram.connect", json!({ "diagram": d, "element": r, "source": nodes[0], "target": nodes[1] }));
        }
        diagrams.push((d, nodes));
    }
    let ds: Vec<&String> = diagrams.iter().map(|(d, _)| d).collect();
    let (_, lines_before) = dependency_state(&s, &dep, &ds);
    let assoc_lines = archforge_diagram::views_of(s.doc(), obj(&s, &assoc)).1;
    // Dropped back on Line, the end it has, it changes nothing in the model, its three lines and
    // the bend of one included, and leaves no undo step.
    let bent = s.doc().uuid(lines_before[0][0]).unwrap().to_string();
    run(&mut s, "diagram.route", json!({ "edge": bent, "points": [{ "x": 150, "y": 200 }] }));
    let before = (snapshot(&s), s.token(), s.undo_label().map(str::to_string));
    s.execute("uml.relationship.reconnect", &json!({ "relationship": dep, "end": "target", "class": line, "expected_revision": token(&s) })).unwrap();
    assert_eq!((snapshot(&s), s.token(), s.undo_label().map(str::to_string)), before, "no change and no undo step");
    let p = json!({ "relationship": dep, "end": "target", "class": billing, "expected_revision": token(&s) });
    let out = s.execute("uml.relationship.reconnect", &p).unwrap().value;
    assert_eq!(out["id"].as_str(), Some(dep.as_str()), "the same dependency");
    let d = obj(&s, &dep);
    assert_eq!(
        (archforge_core::name_of(s.doc(), d), archforge_uml::descriptions::description_of(s.doc(), d)),
        ("reads".into(), "Order reads its lines".into())
    );
    let ((client, supplier), lines) = dependency_state(&s, &dep, &ds);
    assert_eq!((client, supplier), (obj(&s, &order), obj(&s, &billing)));
    for (i, (_, nodes)) in diagrams.iter().take(2).enumerate() {
        assert_eq!(lines[i], lines_before[i], "the same line on diagram {i}");
        let target = s.doc().get(lines[i][0], archforge_diagram::edge::TARGET).unwrap().as_ref();
        assert_eq!(target, Some(obj(&s, &nodes[2])), "it follows to billing's box on diagram {i}");
    }
    assert!(lines[2].is_empty(), "the diagram without billing loses the line");
    let (third, nodes) = &diagrams[2];
    let st = s.doc();
    assert_eq!(st.list(obj(&s, third), archforge_diagram::diagram::NODE).unwrap().len(), nodes.len(), "and keeps its boxes");
    assert!(assoc_lines.iter().all(|e| st.is_alive(*e)), "and its other lines");
    // The client moved onto the package orders: orders owns it now; one Undo puts back all.
    let before = snapshot(&s);
    let p = json!({ "relationship": dep, "end": "source", "class": orders, "expected_revision": token(&s) });
    s.execute("uml.relationship.reconnect", &p).unwrap();
    assert_eq!((owner(&s, &dep), dependency_state(&s, &dep, &ds).0), (obj(&s, &orders), (obj(&s, &orders), obj(&s, &billing))));
    assert!(dependency_state(&s, &dep, &ds).1.iter().all(Vec::is_empty), "no diagram shows orders");
    s.undo().unwrap();
    assert_eq!((owner(&s, &dep), dependency_state(&s, &dep, &ds)), (obj(&s, &sales), ((client, supplier), lines)));
    assert_eq!(snapshot(&s), before, "exactly as before");
    s.undo().unwrap();
    assert_eq!(dependency_state(&s, &dep, &ds), ((obj(&s, &order), obj(&s, &line)), lines_before), "the first move undone, every line back");
}

/// The session `built` reloaded as a project is, with the dependency `dep` depending on `supplier`
/// instead, as a document of an earlier version may have it.
fn reloaded_with_supplier(built: &S, dep: &str, supplier: &str) -> S {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(built.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let r = at(&st, dep);
    let was = archforge_uml::figures::ends(&st, r).unwrap().1;
    st.remove_value(r, archforge_uml::dependency::SUPPLIER, &Value::Ref(was)).unwrap();
    st.push(r, archforge_uml::dependency::SUPPLIER, Value::Ref(at(&st, supplier))).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A dependency dropped back on the supplier it has changes nothing in the model, its lines
/// included, though a loaded document draws its line to another box on a diagram that does not
/// show that supplier (AR-697).
#[test]
fn a_dependency_dropped_back_on_its_supplier_leaves_a_line_drawn_elsewhere_as_it_is() {
    let mut built = session();
    let (_, d, c, nodes) = classes(&mut built, &["Order", "Line", "Billing"], 2);
    let dep = run(&mut built, "uml.dependency.add", json!({ "client": c[0], "supplier": c[1] }));
    let edge = run(&mut built, "diagram.connect", json!({ "diagram": d, "element": dep, "source": nodes[0], "target": nodes[1] }));
    // Loaded: the dependency depends on Billing now, which the diagram does not show, while its line
    // still ends at Line's box.
    let mut s = reloaded_with_supplier(&built, &dep, &c[2]);
    let before = (snapshot(&s), s.token(), s.undo_label().map(str::to_string));
    s.execute("uml.relationship.reconnect", &json!({ "relationship": dep, "end": "target", "class": c[2], "expected_revision": token(&s) })).unwrap();
    assert_eq!((snapshot(&s), s.token(), s.undo_label().map(str::to_string)), before, "no change and no undo step");
    assert!(s.doc().is_alive(obj(&s, &edge)), "the line stays");
}

/// A dependency's reconnect is refused, typed, with nothing changed and no undo step: onto the
/// client and supplier another dependency has already, by either end, naming that one, by its name
/// or its id, and keeping its own client and owner; onto its other end; onto
/// what is no package or classifier; and for a revision other than the one it runs on, or none or null,
/// a revision read before the dependency went included.
/// The same two ends the other way round, those of a realization or of a dependency removed are no
/// repeat, and a dependency dropped back on its own end changes nothing in the model and leaves no
/// undo step, though another has its ends, and is selected (AR-697).
#[test]
fn a_dependency_moved_onto_a_pair_another_has_onto_itself_a_wrong_end_or_a_stale_revision_is_refused_unchanged() {
    use archforge_engine::{End, Revision};
    let mut s = session();
    let [sales, billing] = ["sales", "billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let priced = run(&mut s, "uml.interface.add", json!({ "package": sales, "name": "Priced" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total" }));
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": sales }));
    run(&mut s, "uml.dependency.add", json!({ "client": billing, "supplier": order }));
    run(&mut s, "uml.realization.add", json!({ "class": order, "interface": priced }));
    let moved = |s: &S, class: &str| json!({ "relationship": dep, "end": "target", "class": class, "expected_revision": token(s) });
    for to in [&billing, &priced] {
        let p = moved(&s, to);
        round_trip(&mut s, "uml.relationship.reconnect", p);
        s.undo().unwrap();
    }
    // One removed joins those ends no longer; a reconnect of it on the revision read before it went
    // hears that the model changed.
    let gone = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": billing }));
    let read = s.token();
    let p = json!({ "relationship": gone, "end": "target", "class": sales, "expected_revision": token(&s) });
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let late = reason(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(late, Some(Reason::StaleRevision { expected: Some(read), current: s.token() }));
    let p = moved(&s, &billing);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    s.undo().unwrap();
    let other = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": billing }));
    let from_billing = run(&mut s, "uml.dependency.add", json!({ "client": billing, "supplier": sales, "name": "settles" }));
    let at = s.token();
    let mut without = moved(&s, &billing);
    without.as_object_mut().unwrap().remove("expected_revision");
    let later = Revision { revision: at.revision + 1, ..at };
    let cases = [
        (
            moved(&s, &billing),
            Reason::ConnectionExists { relationship: "dependency", existing: other.as_str().into() },
            format!("depends on a package through the dependency {other} already"),
        ),
        (
            json!({ "relationship": dep, "end": "source", "class": billing, "expected_revision": token(&s) }),
            Reason::ConnectionExists { relationship: "dependency", existing: "settles".into() },
            format!("depends on a package through the dependency {from_billing} already"),
        ),
        (moved(&s, &order), Reason::DependsOnItself { kind: "class" }, "a class cannot depend on itself".into()),
        (moved(&s, &total), Reason::WrongEnd { relationship: "dependency", end: End::Target, kind: "attribute" }, "class: ".into()),
        (
            json!({ "relationship": dep, "end": "target", "class": billing, "expected_revision": { "history": later.history, "revision": later.revision } }),
            Reason::StaleRevision { expected: Some(later), current: at },
            "expected_revision: ".into(),
        ),
        (without, Reason::StaleRevision { expected: None, current: at }, "expected_revision: ".into()),
        (
            json!({ "relationship": dep, "end": "target", "class": billing, "expected_revision": null }),
            Reason::StaleRevision { expected: None, current: at },
            "expected_revision: ".into(),
        ),
    ];
    for (p, why, says) in cases {
        let label = s.undo_label().map(str::to_string);
        refused(&mut s, "uml.relationship.reconnect", p.clone(), &says);
        assert_eq!((reason(&mut s, "uml.relationship.reconnect", p), s.undo_label().map(str::to_string)), (Some(why), label));
    }
    // Dropped back on billing, the end it has, `other` changes nothing in the model, though `twin`
    // has its ends too, as a document of an earlier version may have it: no command repeats a
    // dependency now (AR-699).
    let twin = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": priced, "name": "twin" }));
    let mut s = reloaded_with_supplier(&s, &twin, &billing);
    run(&mut s, "view.select", json!({ "ids": [twin] }));
    let p = json!({ "relationship": other, "end": "target", "class": billing, "expected_revision": token(&s) });
    let before = (snapshot(&s), s.token(), s.undo_label().map(str::to_string));
    s.execute("uml.relationship.reconnect", &p).unwrap();
    assert_eq!((snapshot(&s), s.token(), s.undo_label().map(str::to_string)), before, "no change and no undo step");
    assert_eq!(s.view().selection, [obj(&s, &other)], "selected, as after any reconnect");
}

/// Every other relationship keeps its released call: reconnected without a revision, or with a null
/// one, as before, and, given one, only on the revision it runs on (AR-697).
#[test]
fn an_association_reconnects_without_a_revision_and_given_one_only_on_the_current_one() {
    use archforge_engine::Revision;
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order", "Line", "Product"], 0);
    let assoc = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": assoc, "end": "target", "class": c[2] }));
    let at = s.token();
    let stale = Revision { revision: at.revision + 1, ..at };
    let p = json!({ "relationship": assoc, "end": "target", "class": c[1], "expected_revision": { "history": stale.history, "revision": stale.revision } });
    refused(&mut s, "uml.relationship.reconnect", p.clone(), "expected_revision: ");
    assert_eq!(reason(&mut s, "uml.relationship.reconnect", p), Some(Reason::StaleRevision { expected: Some(stale), current: at }));
    let p = json!({ "relationship": assoc, "end": "target", "class": c[1], "expected_revision": token(&s) });
    round_trip(&mut s, "uml.relationship.reconnect", p);
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": assoc, "end": "target", "class": c[2], "expected_revision": null }));
}

/// A classifier client moved to another package, or nested in a classifier there, takes its
/// dependencies to the package that owns its dependencies now, a classifier nested in it too, in
/// the same step (AR-696).
#[test]
fn a_classifier_client_moved_or_nested_elsewhere_takes_its_dependencies_along() {
    let mut s = session();
    let [sales, billing] = ["sales", "billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [order, line, invoice] =
        [("Order", &sales), ("Line", &sales), ("Invoice", &billing)].map(|(n, p)| run(&mut s, "uml.class.add", json!({ "package": p, "name": n })));
    run(&mut s, "uml.classifier.set-owner", json!({ "classifier": line, "owner": order }));
    let [on_billing, from_line] =
        [(&order, &billing), (&line, &invoice)].map(|(c, su)| run(&mut s, "uml.dependency.add", json!({ "client": c, "supplier": su })));
    assert_eq!([owner(&s, &on_billing), owner(&s, &from_line)], [obj(&s, &sales); 2]);
    round_trip(&mut s, "uml.class.move", json!({ "class": order, "package": billing }));
    assert_eq!([owner(&s, &on_billing), owner(&s, &from_line)], [obj(&s, &billing); 2], "moved with the class and the one nested in it");
    round_trip(&mut s, "uml.classifier.set-owner", json!({ "classifier": line, "owner": sales }));
    assert_eq!(owner(&s, &from_line), obj(&s, &sales), "nested out, to its new package");
}

/// A dependency between two packages shown on a UML structure diagram is drawn there as any dependency
/// is: dashed, with an open arrow at the supplier (AR-696).
#[test]
fn a_dependency_between_two_package_nodes_draws_dashed_with_an_open_arrow() {
    use archforge_diagram::figure::EndMark as M;
    let mut s = session();
    let (pkg, d, _, _) = classes(&mut s, &["Order"], 0);
    let billing = run(&mut s, "uml.package.add", json!({ "name": "billing" }));
    let ledger = run(&mut s, "uml.package.add", json!({ "name": "ledger", "parent": pkg }));
    let place = |s: &mut S, p: &str, x: i32| run(s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 }));
    let nodes = [place(&mut s, &billing, 0), place(&mut s, &ledger, 400)];
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": ledger, "supplier": billing }));
    round_trip(&mut s, "diagram.connect", json!({ "diagram": d, "element": dep, "source": nodes[1], "target": nodes[0] }));
    assert_eq!(s.doc().list(obj(&s, &d), archforge_diagram::diagram::EDGE).unwrap().len(), 1, "the line is on the diagram");
    let line = archforge_diagram::Notation::line(&archforge_uml::UmlNotation, s.doc(), obj(&s, &dep)).unwrap();
    assert!(line.dashed, "dashed");
    assert_eq!(marks(&s, &dep), [M::None, M::OpenArrow], "an open arrow at the supplier");
}

/// A dependency between two branches, Sales › Orders › Order and Operations › Archive, drawn on a
/// diagram of a third package that shows both, is held by its client's own package, Orders, or by
/// Archive as a package client, never by the diagram's package or the supplier's; drawn again on a
/// diagram of the supplier's branch it is the same one, its line added there and its owner as it
/// was; no end changes its owner by being shown elsewhere.
#[test]
fn a_dependency_across_branches_is_held_by_its_client_s_package_whichever_diagram_draws_it() {
    let mut s = session();
    let [sales, operations, overview] = ["Sales", "Operations", "Overview"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let archive = run(&mut s, "uml.package.add", json!({ "name": "Archive", "parent": operations }));
    let order = run(&mut s, "uml.class.add", json!({ "package": orders, "name": "Order" }));
    let shown = |s: &mut S, of: &str| {
        let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": "view" }));
        let [o, a] = [(&order, 0), (&archive, 400)].map(|(e, x)| run(s, "diagram.place", json!({ "diagram": d, "element": e, "x": x, "y": 0 })));
        (d, o, a)
    };
    let (d, o, a) = shown(&mut s, &overview);
    let add = |s: &mut S, p: Json| s.execute("uml.dependency.add", &p).unwrap().value;
    let to_archive = add(&mut s, json!({ "client": order, "supplier": archive, "diagram": d, "source": o, "target": a }));
    let from_archive = add(&mut s, json!({ "client": archive, "supplier": order, "diagram": d, "source": a, "target": o }));
    let [to_archive, from_archive] = [&to_archive, &from_archive].map(|v| v["id"].as_str().unwrap().to_string());
    assert_eq!([owner(&s, &to_archive), owner(&s, &from_archive)], [obj(&s, &orders), obj(&s, &archive)], "each held by its client's side");
    let (other, o2, a2) = shown(&mut s, &operations);
    let again = add(&mut s, json!({ "client": order, "supplier": archive, "diagram": other, "source": o2, "target": a2 }));
    assert_eq!((again["id"].as_str(), &again["outcome"]), (Some(to_archive.as_str()), &json!("appearanceAdded")));
    assert_eq!(s.view().selection, [obj(&s, &to_archive)], "the same one selected");
    assert_eq!(owner(&s, &to_archive), obj(&s, &orders), "its owner as it was");
    assert_eq!([owner(&s, &order), owner(&s, &archive)], [obj(&s, &orders), obj(&s, &operations)], "the ends where they were");
}

/// A cycle of dependencies through packages and classifiers is allowed, closed by adding one or by
/// moving an end, each one undo step: Sales on Order and Order on Billing, then Order on Sales
/// added, closing a cycle of two, and Billing's dependency on Invoice moved to depend on Sales,
/// closing one of three.
#[test]
fn a_cycle_of_dependencies_through_packages_and_classifiers_is_closed_by_adding_one_or_by_a_move() {
    let mut s = session();
    let [sales, billing] = ["Sales", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let invoice = run(&mut s, "uml.class.add", json!({ "package": billing, "name": "Invoice" }));
    for (client, supplier) in [(&sales, &order), (&order, &billing), (&order, &sales)] {
        round_trip(&mut s, "uml.dependency.add", json!({ "client": client, "supplier": supplier }));
    }
    let moved = run(&mut s, "uml.dependency.add", json!({ "client": billing, "supplier": invoice }));
    let p = json!({ "relationship": moved, "end": "target", "class": sales, "expected_revision": token(&s) });
    round_trip(&mut s, "uml.relationship.reconnect", p);
    assert_eq!(archforge_uml::figures::ends(s.doc(), obj(&s, &moved)), Some((obj(&s, &billing), obj(&s, &sales))), "Billing on Sales");
    let on = |s: &mut S, id: &str| relationships(s, id).into_iter().filter(|r| r["kind"] == "dependency").count();
    assert_eq!((on(&mut s, &order), on(&mut s, &invoice)), (3, 0), "both cycles stand");
}

/// `uml.relationship.list` given a package, from the package side: Sales › Orders lists each
/// dependency it is the client or the supplier of, to and from a package and a classifier of
/// another branch, Operations › Archive, with its name and its two ends as drawn, beside its import
/// and its merge; a dependency Orders holds between two of its classes, and one of a package
/// nested in it, are not its own. The other end lists the same dependency alike (AR-722). The two
/// from Orders into what it merges come with the merge rule C7's finding (401-20).
#[test]
fn a_package_lists_its_dependencies_either_way_with_their_ends_beside_its_import_and_merge() {
    let mut s = session();
    let [sales, operations] = ["Sales", "Operations"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [orders, archive] =
        [("Orders", &sales), ("Archive", &operations)].map(|(n, p)| run(&mut s, "uml.package.add", json!({ "name": n, "parent": p })));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": orders }));
    let [order, line] = ["Order", "Line"].map(|n| run(&mut s, "uml.class.add", json!({ "package": orders, "name": n })));
    let invoice = run(&mut s, "uml.class.add", json!({ "package": archive, "name": "Invoice" }));
    let ends = [(&orders, &archive, "stores"), (&orders, &invoice, "bills"), (&archive, &orders, ""), (&invoice, &orders, "")];
    let deps = ends.map(|(c, sup, name)| run(&mut s, "uml.dependency.add", json!({ "client": c, "supplier": sup, "name": name })));
    for (client, supplier) in [(&order, &line), (&inner, &archive)] {
        run(&mut s, "uml.dependency.add", json!({ "client": client, "supplier": supplier }));
    }
    let p = json!({ "importing_package": orders, "imported_package": archive, "visibility": "public", "expected_revision": token(&s) });
    let import = run(&mut s, "uml.package-import.add", p);
    let p = json!({ "receiving_package": orders, "merged_package": operations, "expected_revision": token(&s) });
    let merge = run(&mut s, "uml.package-merge.add", p);
    let list = |s: &mut S, p: Json| s.execute("uml.relationship.list", &p).unwrap().value["relationships"].as_array().unwrap().clone();
    let listed = list(&mut s, json!({ "package": orders }));
    let by = |listed: &[Json], id: &str| listed.iter().find(|r| r["id"] == id).cloned();
    let mut ids: Vec<&str> = listed.iter().map(|r| r["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let mut want: Vec<&str> = deps.iter().chain([&import, &merge]).map(String::as_str).collect();
    want.sort_unstable();
    assert_eq!(ids, want, "its four dependencies, its import and its merge, nothing it only holds");
    // Orders refers to what it merges by its two dependencies on Archive and Invoice, which breaks
    // the merge rule C7 (401-20): their findings name it; the two of Archive's and Invoice's none.
    for (id, ((client, supplier, name), rules)) in deps.iter().zip(ends.into_iter().zip([1, 1, 0, 0])) {
        let mut item = by(&listed, id).unwrap();
        let findings = item.as_object_mut().unwrap().remove("findings").unwrap();
        let said = json!({ "id": id, "kind": "dependency", "name": name, "client": client, "supplier": supplier, "description": "" });
        assert_eq!(item, said, "{id}: its ends as drawn");
        let found: Vec<&Json> = findings.as_array().unwrap().iter().map(|f| &f["rule"]).collect();
        assert_eq!(found, vec![&json!("merge.general.C7"); rules], "{id}: {findings}");
        assert!(findings.as_array().unwrap().iter().all(|f| f["inspected"] == token(&s)), "{id}: read at the revision listed");
    }
    let kinds = [&import, &merge].map(|id| by(&listed, id).map(|r| (r["kind"].clone(), r["importing"].clone(), r["receiving"].clone())));
    assert_eq!(kinds, [Some((json!("package_import"), json!(orders), Json::Null)), Some((json!("package_merge"), Json::Null, json!(orders)))]);
    let far = [list(&mut s, json!({ "package": archive })), list(&mut s, json!({ "class": invoice }))];
    for (id, side) in deps.iter().zip([&far[0], &far[1], &far[0], &far[1]]) {
        assert_eq!(by(side, id), by(&listed, id), "the other end lists {id} alike");
    }
}

#[test]
fn a_reconnected_relationship_moves_its_line_on_a_diagram_that_shows_the_new_class_and_leaves_one_that_does_not() {
    let mut s = session();
    let (_, d, c, nodes) = classes(&mut s, &["Order", "Line", "Product", "Hidden"], 3);
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": a, "source": nodes[0], "target": nodes[1] }));
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": a, "end": "target", "class": c[2] }));
    let target = s.doc().get(obj(&s, &edge), archforge_diagram::edge::TARGET).unwrap().as_ref().unwrap();
    assert_eq!(target, obj(&s, &nodes[2]), "the line follows to Product's node");
    assert!(relationships(&mut s, &c[1]).is_empty(), "Line is no longer related");
    // To a class the diagram does not show: the line leaves this diagram, the association stays.
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": a, "end": "source", "class": c[3] }));
    assert!(s.doc().by_uuid(Uuid::parse(&edge).unwrap()).is_none_or(|e| !s.doc().is_alive(e)), "the line left the diagram");
    assert_eq!(relationships(&mut s, &c[3]).len(), 1);
    // A generalization's specific end moves to another class; one that would cycle is refused.
    let g = run(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": g, "end": "source", "class": c[2] }));
    let moved = relationships(&mut s, &c[2]).into_iter().find(|r| r["kind"] == "generalization").unwrap();
    assert_eq!(moved["specific"].as_str(), Some(c[2].as_str()));
    run(&mut s, "uml.generalization.add", json!({ "specific": c[0], "general": c[1] }));
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": g, "end": "target", "class": c[2] }), "class");
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": g, "end": "source", "class": c[1] }), "class");
    // A dependency's supplier moves; onto its own client it is refused.
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": c[0], "supplier": c[1] }));
    let reconnect = |s: &S, end: &str, class: &str| json!({ "relationship": dep, "end": end, "class": class, "expected_revision": token(s) });
    let p = reconnect(&s, "target", &c[2]);
    round_trip(&mut s, "uml.relationship.reconnect", p);
    let p = reconnect(&s, "target", &c[0]);
    refused(&mut s, "uml.relationship.reconnect", p, "class");
    let p = reconnect(&s, "middle", &c[1]);
    refused(&mut s, "uml.relationship.reconnect", p, "end");
}

#[test]
fn removing_a_class_takes_its_relationships_and_their_lines_and_a_relationship_goes_alone() {
    let mut s = session();
    let (pkg, d, c, nodes) = classes(&mut s, &["Order", "Line", "Payment", "Card"], 4);
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1], "kind": "composition" }));
    let g = run(&mut s, "uml.generalization.add", json!({ "specific": c[3], "general": c[2] }));
    let to_order = run(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": c[2], "supplier": c[0] }));
    for (el, from, to) in [(&a, 0, 1), (&g, 3, 2), (&to_order, 1, 0), (&dep, 2, 0)] {
        run(&mut s, "diagram.connect", json!({ "diagram": d, "element": el, "source": nodes[from], "target": nodes[to] }));
    }
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap().len();
    assert_eq!(edges(&s), 4);
    // A relationship removed alone takes its line; the classes stay.
    round_trip(&mut s, "element.remove", json!({ "ids": [g] }));
    assert_eq!(edges(&s), 3);
    // Order goes with the association, the generalization to it and the dependency on it.
    round_trip(&mut s, "element.remove", json!({ "ids": [c[0]] }));
    assert_eq!(edges(&s), 0);
    for r in [&a, &to_order, &dep] {
        assert!(s.doc().by_uuid(Uuid::parse(r).unwrap()).is_none_or(|o| !s.doc().is_alive(o)), "{r} went");
    }
    assert!(relationships(&mut s, &c[1]).is_empty() && relationships(&mut s, &c[2]).is_empty());
    s.undo().unwrap();
    assert_eq!(edges(&s), 3, "undo brings them back with their lines");
    // An association's end alone is refused: it goes with its association.
    let end = s.execute("uml.relationship.list", &json!({ "class": c[0] })).unwrap().value["relationships"][0]["ends"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    refused(&mut s, "element.remove", json!({ "ids": [end] }), "ids");
    let _ = pkg;
}

#[test]
fn the_sweep_finds_no_command_that_breaks_the_store_with_classes_related() {
    let mut s = session();
    let (pkg, d, c, _) = classes(&mut s, &["Order", "Line"], 2);
    let a = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let calls = sweep_with(&mut s, &[pkg.as_str(), d.as_str(), c[0].as_str(), c[1].as_str(), a.as_str(), "not-an-id"], |st| {
        format!("{:?}", archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap())
    })
    .unwrap();
    assert!(calls > 100, "{calls}");
    let _ = Value::Null;
}

/// A package with classes Order and Invoice and interfaces Payable and Refundable, all four on a
/// UML structure diagram: the package, the diagram, the classifiers' ids and their nodes, in that order.
fn realizing(s: &mut S) -> (String, String, Vec<String>, Vec<String>) {
    let (pkg, d, mut ids, mut nodes) = classes(s, &["Order", "Invoice"], 2);
    for (i, name) in ["Payable", "Refundable"].into_iter().enumerate() {
        let interface = run(s, "uml.interface.add", json!({ "package": pkg, "name": name }));
        nodes.push(run(s, "diagram.place", json!({ "diagram": d, "element": interface, "x": 300 * i, "y": 400 })));
        ids.push(interface);
    }
    (pkg, d, ids, nodes)
}

/// Whether the element with the id `id` is gone from the model.
fn gone(s: &S, id: &str) -> bool {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).is_none_or(|o| !s.doc().is_alive(o))
}

/// A class realizes an interface in one undo step, owned by the class, and is drawn dashed in the
/// muted ink to a hollow triangle at the interface; several classes realize one interface; a
/// realization from anything but a class, to anything but an interface, or a second one from the
/// same class to the same interface is refused and changes nothing.
#[test]
fn a_class_realizes_an_interface_in_one_step_drawn_dashed_to_a_hollow_triangle_and_wrong_ends_are_refused() {
    use archforge_diagram::figure::EndMark as M;
    let mut s = session();
    let (_, _, c, _) = realizing(&mut s);
    let (order, invoice, payable, refundable) = (&c[0], &c[1], &c[2], &c[3]);
    round_trip(&mut s, "uml.realization.add", json!({ "class": order, "interface": payable }));
    let r = relationships(&mut s, order).into_iter().find(|r| r["kind"] == "realization").unwrap();
    assert_eq!((r["implementing"].as_str(), r["contract"].as_str()), (Some(order.as_str()), Some(payable.as_str())));
    let id = r["id"].as_str().unwrap().to_string();
    // Owned by its class, as UML has it, which makes the class its client and the interface its supplier.
    let st = s.doc();
    let (o, p, real) = (obj(&s, order), obj(&s, payable), obj(&s, &id));
    assert_eq!(st.container(real).unwrap().map(|(owner, _)| owner), Some(o));
    assert_eq!(archforge_uml::figures::ends(st, real), Some((o, p)));
    assert_eq!(st.list(real, archforge_uml::dependency::CLIENT).unwrap(), vec![Value::Ref(o)]);
    assert_eq!(st.list(real, archforge_uml::dependency::SUPPLIER).unwrap(), vec![Value::Ref(p)]);
    // Dashed in the muted ink, a hollow triangle at the interface: neither a generalization nor a dependency.
    let line = archforge_uml::figures::line(st, real).unwrap();
    assert_eq!(marks(&s, &id), [M::None, M::Triangle]);
    assert!(line.dashed && !line.styled, "{line:?}");
    assert_eq!(relationships(&mut s, payable).len(), 1, "the interface lists it too");
    // Several classes may realize one interface, and a class several interfaces.
    let second = run(&mut s, "uml.realization.add", json!({ "class": invoice, "interface": payable }));
    assert_eq!(s.view().selection, vec![obj(&s, &second)], "the new realization is selected");
    round_trip(&mut s, "uml.realization.add", json!({ "class": order, "interface": refundable }));
    assert_eq!(relationships(&mut s, payable).len(), 2);
    // What would make the model wrong is refused, saying why, and changes nothing.
    for (p, key, why) in [
        (json!({ "class": payable, "interface": refundable }), "class", "only a class implements an interface"),
        (json!({ "class": order, "interface": invoice }), "interface", "a class realizes only an interface"),
        (json!({ "class": order, "interface": payable }), "interface", "the class realizes that interface already"),
        (json!({ "class": order, "interface": order }), "interface", "only an interface"),
        (json!({ "class": "not-an-id", "interface": payable }), "class", "not an id"),
    ] {
        let before = snapshot(&s);
        let e = s.execute("uml.realization.add", &p).expect_err(&format!("{p} is refused")).to_string();
        assert!(e.contains(key) && e.contains(why), "{p}: {e}");
        assert_eq!(snapshot(&s), before, "{p} changed nothing");
    }
    // A realization has no name to rename.
    refused(&mut s, "uml.relationship.rename", json!({ "relationship": id, "name": "pays" }), "relationship");
}

/// A realization's ends reconnect with the rules kept, its line following, and it goes with
/// `element.remove` alone or with the class or interface at either end, each one undo step.
#[test]
fn a_realization_reconnects_with_its_rules_kept_and_goes_alone_or_with_either_end() {
    let mut s = session();
    let (_, d, c, nodes) = realizing(&mut s);
    let (order, invoice, payable, refundable) = (&c[0], &c[1], &c[2], &c[3]);
    let r = run(&mut s, "uml.realization.add", json!({ "class": order, "interface": payable }));
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": r, "source": nodes[0], "target": nodes[2] }));
    let end_of = |s: &S, prop| s.doc().get(obj(s, &edge), prop).unwrap().as_ref().unwrap();
    // The interface end moves to another interface, the line with it.
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "target", "class": refundable }));
    assert_eq!(end_of(&s, archforge_diagram::edge::TARGET), obj(&s, &nodes[3]));
    assert!(relationships(&mut s, payable).is_empty(), "Payable is no longer realized");
    assert_eq!(s.doc().list(obj(&s, &r), archforge_uml::dependency::SUPPLIER).unwrap(), vec![Value::Ref(obj(&s, refundable))]);
    // The class end moves to another class, which then owns it.
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "source", "class": invoice }));
    assert_eq!(end_of(&s, archforge_diagram::edge::SOURCE), obj(&s, &nodes[1]));
    assert_eq!(s.doc().container(obj(&s, &r)).unwrap().map(|(o, _)| o), Some(obj(&s, invoice)));
    assert_eq!(s.doc().list(obj(&s, &r), archforge_uml::dependency::CLIENT).unwrap(), vec![Value::Ref(obj(&s, invoice))]);
    assert!(relationships(&mut s, order).is_empty());
    // Its rules hold: a class's end only on a class, the interface's only on an interface, once.
    run(&mut s, "uml.realization.add", json!({ "class": order, "interface": refundable }));
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "source", "class": payable }), "only a class implements");
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "target", "class": order }), "only an interface");
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "source", "class": order }), "already");
    // Dropped back where it was, it stays as it is.
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "target", "class": refundable }));
    // Removed alone it takes its line; the classifiers stay.
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap().len();
    assert_eq!(edges(&s), 1);
    round_trip(&mut s, "element.remove", json!({ "ids": [r] }));
    assert!(gone(&s, &r) && edges(&s) == 0);
    s.undo().unwrap();
    // The interface removed takes every realization of it along; the class removed takes its own.
    let other = relationships(&mut s, order)[0]["id"].as_str().unwrap().to_string();
    round_trip(&mut s, "element.remove", json!({ "ids": [refundable] }));
    assert!(gone(&s, &r) && gone(&s, &other) && edges(&s) == 0);
    s.undo().unwrap();
    round_trip(&mut s, "element.remove", json!({ "ids": [invoice] }));
    assert!(gone(&s, &r) && !gone(&s, &other), "only Invoice's realization went");
    assert_eq!(edges(&s), 0);
}

/// A realization whose end that stays is wrong already, owned by something else than a class (a
/// project edited by hand), is refused when its other end moves, naming the realization's own end,
/// its reason typed as that end's (AR-442).
#[test]
fn a_realization_whose_staying_end_is_not_a_class_says_so_when_its_other_end_moves() {
    use archforge_engine::End;
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let actor = st.create(archforge_uml::ACTOR).unwrap();
    let [payable, refundable] = [st.create(archforge_uml::INTERFACE).unwrap(), st.create(archforge_uml::INTERFACE).unwrap()];
    let r = st.create(archforge_uml::INTERFACE_REALIZATION).unwrap();
    st.set(r, archforge_uml::interface_realization::CONTRACT, Value::Ref(payable)).unwrap();
    st.push(actor, archforge_uml::behaviored_classifier::INTERFACE_REALIZATION, Value::Ref(r)).unwrap();
    let id = |o| st.uuid(o).unwrap().to_string();
    let (r, refundable, actor) = (id(r), id(refundable), id(actor));
    let mut s = Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE));
    let before = snapshot(&s);
    let p = json!({ "relationship": r, "end": "target", "class": refundable });
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.reconnect", &p) else { panic!("{p} is refused") };
    let want = format!("relationship: the realization's existing implementing end {actor} is of kind Actor; it must be a Class");
    assert_eq!(error.to_string(), want);
    assert_eq!(error.reason, Some(Reason::WrongEnd { relationship: "realization", end: End::Source, kind: "element" }));
    assert_eq!(snapshot(&s), before, "nothing changed");
}

/// Realizations, with their lines, come back from their rows identical, as a saved project opens.
#[test]
fn realizations_come_back_from_their_rows_identical() {
    let mut s = session();
    let (_, d, c, nodes) = realizing(&mut s);
    let r = run(&mut s, "uml.realization.add", json!({ "class": c[0], "interface": c[2] }));
    run(&mut s, "uml.realization.add", json!({ "class": c[1], "interface": c[2] }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": r, "source": nodes[0], "target": nodes[2] }));
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    let at = |id: &str| back.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    assert_eq!(archforge_uml::figures::ends(&back, at(&r)), Some((at(&c[0]), at(&c[2]))));
    assert_eq!(archforge_uml::relations::relationships_of(&back, at(&c[2])).len(), 2);
    assert_eq!(archforge_uml::figures::line(&back, at(&r)).map(|l| l.dashed), Some(true));
}

/// The command sweep, with a realization, its class and its interface among the ids, breaks nothing.
#[test]
fn the_sweep_over_realizations_breaks_nothing() {
    let mut s = session();
    let (pkg, d, c, nodes) = realizing(&mut s);
    let r = run(&mut s, "uml.realization.add", json!({ "class": c[0], "interface": c[2] }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": r, "source": nodes[0], "target": nodes[2] }));
    let ids = [pkg.as_str(), d.as_str(), c[0].as_str(), c[1].as_str(), c[2].as_str(), c[3].as_str(), r.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, |st| format!("{:?}", archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap())).unwrap();
    assert!(calls > 100, "{calls}");
}

/// Whether the classifier `id` is final, as `uml.class.get` says it.
fn is_final(s: &mut S, id: &str) -> bool {
    s.execute("uml.class.get", &json!({ "class": id })).unwrap().value["final"].as_bool().unwrap()
}

/// A classifier of every kind is made final and cleared again, each one undo step, its card saying
/// `{final}` after its name while it is; it comes back from its rows final, as a saved project
/// opens; clearing changes nothing else; a built-in type is never made final (AR-137).
#[test]
fn a_classifier_of_every_kind_is_made_final_and_cleared_in_one_step_and_comes_back_final() {
    let mut s = session();
    let (pkg, d, c, _) = classes(&mut s, &["Pricing", "Order"], 0);
    let mut all = vec![c[0].clone()];
    for (cmd, name) in
        [("uml.interface.add", "Priced"), ("uml.enumeration.add", "Tier"), ("uml.data-type.add", "Money"), ("uml.primitive-type.add", "Sku")]
    {
        all.push(run(&mut s, cmd, json!({ "package": pkg, "name": name })));
    }
    all.push(run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Quote" })));
    run(&mut s, "uml.class.set", json!({ "class": c[0], "abstract": true }));
    for id in &all {
        let node = run(&mut s, "diagram.place", json!({ "diagram": d, "element": id, "x": 0, "y": 0 }));
        let card = |s: &S| archforge_uml::figures::card(s.doc(), obj(s, id), obj(s, &d)).unwrap();
        assert_eq!(card(&s).braces, None, "{id} is not final yet");
        let before = snapshot(&s);
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "final": true }));
        assert!(is_final(&mut s, id), "{id}");
        assert_eq!(card(&s).braces.as_deref(), Some("{final}"), "{id}: its card says so after its name");
        // A field left out keeps the value.
        run(&mut s, "uml.classifier.set", json!({ "classifier": id }));
        assert!(is_final(&mut s, id));
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "final": false }));
        assert!(!is_final(&mut s, id));
        assert_eq!(snapshot(&s), before, "{id}: cleared, every other value and every id is as it was");
        run(&mut s, "uml.classifier.set", json!({ "classifier": id, "final": true }));
        let _ = node;
    }
    // Final is its own setting: abstract and the rest stay.
    assert_eq!(s.execute("uml.class.get", &json!({ "class": c[0] })).unwrap().value["abstract"], true);
    // Saved and opened again, each is still final.
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved);
    for id in &all {
        assert!(archforge_uml::relations::is_final(&back, back.by_uuid(Uuid::parse(id).unwrap()).unwrap()), "{id} reopened final");
    }
    // A built-in type is never made final; anything else than a classifier is no classifier.
    run(&mut s, "uml.attribute.add", json!({ "class": c[1], "name": "count", "type": "Integer" }));
    let integer = s.execute("uml.class.get", &json!({ "class": c[1] })).unwrap().value["attributes"][0]["type"]["id"].as_str().unwrap().to_string();
    refused(&mut s, "uml.classifier.set", json!({ "classifier": integer, "final": true }), "built-in type Integer");
    refused(&mut s, "uml.classifier.set", json!({ "classifier": pkg, "final": true }), "classifier");
}

/// Nothing specializes a final classifier: a new generalization to it is refused, and so is moving
/// a generalization's general end onto it; it is made final only while nothing specializes it, the
/// refusal naming what does; cleared, it may be specialized again. Every refusal changes nothing.
#[test]
fn nothing_specializes_a_final_classifier_and_one_with_subclasses_is_not_made_final() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Payment", "CardPayment", "WalletPayment", "PricingService", "DiscountService", "Service"], 0);
    let card = run(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    run(&mut s, "uml.generalization.add", json!({ "specific": c[2], "general": c[0] }));
    // Payment has subclasses: refused, naming them, nothing written.
    let before = snapshot(&s);
    let e = s.execute("uml.classifier.set", &json!({ "classifier": c[0], "final": true })).unwrap_err().to_string();
    assert!(e.contains("final") && e.contains("CardPayment") && e.contains("WalletPayment"), "{e}");
    assert_eq!(snapshot(&s), before);
    assert!(!is_final(&mut s, &c[0]));
    // PricingService made final: a new generalization to it is refused, from any classifier.
    run(&mut s, "uml.classifier.set", json!({ "classifier": c[3], "final": true }));
    refused(&mut s, "uml.generalization.add", json!({ "specific": c[4], "general": c[3] }), "is final");
    let why = archforge_uml::relations::generalization_problem(s.doc(), obj(&s, &c[4]), obj(&s, &c[3]), None);
    assert_eq!(why, Some(archforge_uml::relations::GeneralizationProblem::Final));
    // A final classifier itself specializes freely.
    round_trip(&mut s, "uml.generalization.add", json!({ "specific": c[3], "general": c[5] }));
    // Moving a generalization's general end onto it is refused; its specific end moves elsewhere.
    refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": card, "end": "target", "class": c[3] }), "is final");
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": card, "end": "source", "class": c[4] }));
    // Cleared, it takes the generalization; its id and name stay.
    round_trip(&mut s, "uml.classifier.set", json!({ "classifier": c[3], "final": false }));
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": card, "end": "target", "class": c[3] }));
    let moved = relationships(&mut s, &c[3]).into_iter().find(|r| r["id"] == card.as_str()).unwrap();
    assert_eq!(moved["general"].as_str(), Some(c[3].as_str()));
    assert_eq!(s.execute("uml.class.get", &json!({ "class": c[3] })).unwrap().value["name"], "PricingService");
    // Its subclasses listed in the order they were made, each with its generalization.
    let below = archforge_uml::relations::specializations(s.doc(), obj(&s, &c[0]));
    assert_eq!(below.iter().map(|(_, sub)| archforge_core::name_of(s.doc(), *sub)).collect::<Vec<_>>(), ["WalletPayment"]);
}

/// Whether the classifier `id` is leaf, as `uml.class.get` says it.
fn is_leaf(s: &mut S, id: &str) -> bool {
    s.execute("uml.class.get", &json!({ "class": id })).unwrap().value["leaf"].as_bool().unwrap()
}

/// A classifier of every kind is made leaf and cleared again (AR-138), each one undo step, apart
/// from final: its card says `{leaf}` after its name, `{final, leaf}` with both; a field left out
/// keeps its value; it comes back from its rows leaf; a built-in type is never made leaf.
#[test]
fn a_classifier_of_every_kind_is_made_leaf_apart_from_final_and_comes_back_leaf() {
    let mut s = session();
    let (pkg, d, c, _) = classes(&mut s, &["Pricing", "Order"], 0);
    let mut all = vec![c[0].clone()];
    for (cmd, name) in
        [("uml.interface.add", "Priced"), ("uml.enumeration.add", "Tier"), ("uml.data-type.add", "Money"), ("uml.primitive-type.add", "Sku")]
    {
        all.push(run(&mut s, cmd, json!({ "package": pkg, "name": name })));
    }
    for id in &all {
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": id, "x": 0, "y": 0 }));
        let card = |s: &S| archforge_uml::figures::card(s.doc(), obj(s, id), obj(s, &d)).unwrap();
        let before = snapshot(&s);
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "leaf": true }));
        assert!(is_leaf(&mut s, id), "{id}");
        assert!(!is_final(&mut s, id), "{id}: leaf is not final");
        assert_eq!(card(&s).braces.as_deref(), Some("{leaf}"), "{id}");
        // Final beside it: one pair of braces, final first; each left out keeps its value.
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "final": true }));
        assert!(is_leaf(&mut s, id));
        assert_eq!(card(&s).braces.as_deref(), Some("{final, leaf}"), "{id}");
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "leaf": false }));
        assert_eq!(card(&s).braces.as_deref(), Some("{final}"), "{id}");
        // Both in one call, one step; cleared, the model is as it was.
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "final": false, "leaf": true }));
        assert_eq!(card(&s).braces.as_deref(), Some("{leaf}"), "{id}");
        round_trip(&mut s, "uml.classifier.set", json!({ "classifier": id, "leaf": false }));
        assert_eq!(snapshot(&s), before, "{id}: cleared, every value and id as it was");
        run(&mut s, "uml.classifier.set", json!({ "classifier": id, "leaf": true }));
    }
    // A leaf classifier is specialized freely: leaf stops redefinition, not specialization.
    round_trip(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    // Saved and opened again, each is still leaf.
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    for id in &all {
        assert!(archforge_uml::relations::is_leaf(&back, back.by_uuid(Uuid::parse(id).unwrap()).unwrap()), "{id} reopened leaf");
    }
    // A built-in type is never made leaf.
    run(&mut s, "uml.attribute.add", json!({ "class": c[1], "name": "count", "type": "Integer" }));
    let integer = s.execute("uml.class.get", &json!({ "class": c[1] })).unwrap().value["attributes"][0]["type"]["id"].as_str().unwrap().to_string();
    refused(&mut s, "uml.classifier.set", json!({ "classifier": integer, "leaf": true }), "built-in type Integer");
    let integer_leaf = json!({ "classifier": integer, "leaf": true });
    assert_eq!(reason(&mut s, "uml.classifier.set", integer_leaf), Some(Reason::BuiltInNotLeaf { name: "Integer".into() }));
}

/// The visibility `uml.class.get` gives the classifier `id`.
fn visibility(s: &mut S, id: &str) -> Json {
    s.execute("uml.class.get", &json!({ "class": id })).unwrap().value["visibility"].clone()
}

/// The ids of the members the package `ns` admits, its own and those its imports bring, as the
/// import resolver gives them.
fn admitted(s: &S, ns: &str) -> Vec<String> {
    let members = archforge_uml::imports::members(s.doc(), obj(s, ns), &mut archforge_uml::limits::Budget::new()).unwrap();
    members.admitted.iter().map(|m| m.identity.to_string()).collect()
}

/// The rows, the revision and the undo step of `s`, which a refusal leaves as they were.
fn kept(s: &S) -> (String, archforge_engine::Revision, Option<String>) {
    (snapshot(s), s.token(), s.undo_label().map(str::to_string))
}

/// A classifier of every kind is made private and public again on the revision its caller read
/// (AR-607), each one undo step, `uml.class.get` and the call's answer giving its visibility, and
/// the import resolver of a package that imports its package sees each change; a field left out
/// keeps it, and a visibility it holds already leaves no step; it comes back from its rows private.
#[test]
fn a_classifier_of_every_kind_is_made_private_and_public_and_the_resolver_sees_it() {
    let mut s = session();
    let (pkg, _, c, _) = classes(&mut s, &["Pricing", "Order"], 0);
    let mut all = vec![c[0].clone()];
    for (cmd, name) in
        [("uml.interface.add", "Priced"), ("uml.enumeration.add", "Tier"), ("uml.data-type.add", "Money"), ("uml.primitive-type.add", "Sku")]
    {
        all.push(run(&mut s, cmd, json!({ "package": pkg, "name": name })));
    }
    all.push(run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Quote" })));
    let shop = run(&mut s, "uml.package.add", json!({ "name": "shop" }));
    let import = json!({ "importing_package": shop, "imported_package": pkg, "visibility": "public", "expected_revision": token(&s) });
    run(&mut s, "uml.package-import.add", import);
    for id in &all {
        assert_eq!(visibility(&mut s, id), "public", "{id}: public until set");
        assert!(admitted(&s, &shop).contains(id), "{id}: imported while public");
        let before = snapshot(&s);
        let p = json!({ "classifier": id, "visibility": "private", "expected_revision": token(&s) });
        round_trip(&mut s, "uml.classifier.set", p);
        assert_eq!(visibility(&mut s, id), "private", "{id}");
        assert!(!admitted(&s, &shop).contains(id), "{id}: the resolver no longer offers it");
        // A field left out keeps it; the same visibility again changes nothing and adds no step.
        run(&mut s, "uml.classifier.set", json!({ "classifier": id, "leaf": false }));
        let same = kept(&s);
        let answer = s.execute("uml.classifier.set", &json!({ "classifier": id, "visibility": "private", "expected_revision": token(&s) })).unwrap();
        assert_eq!((answer.value["visibility"].clone(), kept(&s)), (json!("private"), same), "{id}");
        let p = json!({ "classifier": id, "visibility": "public", "expected_revision": token(&s) });
        round_trip(&mut s, "uml.classifier.set", p);
        assert!(admitted(&s, &shop).contains(id), "{id}: offered again");
        assert_eq!(snapshot(&s), before, "{id}: public again, every value and id as it was");
        let p = json!({ "classifier": id, "visibility": "private", "expected_revision": token(&s) });
        run(&mut s, "uml.classifier.set", p);
    }
    // Saved and opened again, each is still private.
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved);
    for id in &all {
        let o = back.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        assert_eq!(archforge_uml::commands::packaged_visibility(&back, o), Some(archforge_uml::VisibilityKind::Private), "{id} reopened private");
    }
}

/// A visibility other than public or private, one without the revision read or on another, a
/// built-in type made private and UML's own metaclass are refused, the model, the revision and the
/// history as they were; without a visibility, a revision given is still checked (AR-607).
#[test]
fn a_classifier_visibility_that_is_no_choice_stale_built_in_or_uml_own_is_refused() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order"], 0);
    let order = &c[0];
    let before = kept(&s);
    let protected = json!({ "classifier": order, "visibility": "protected", "expected_revision": token(&s) });
    let refused_choice = s.execute("uml.classifier.set", &protected);
    assert!(
        matches!(&refused_choice, Err(EngineError::NotAChoice { key, choices }) if key == "visibility" && *choices == ["public", "private"]),
        "{refused_choice:?}"
    );
    assert_eq!(kept(&s), before, "no choice: nothing changed, no undo step");
    let at = s.token();
    let later = archforge_engine::Revision { revision: at.revision + 1, ..at };
    let stale = json!({ "history": later.history, "revision": later.revision });
    for (p, expected) in [
        (json!({ "classifier": order, "visibility": "private" }), None),
        (json!({ "classifier": order, "visibility": "private", "expected_revision": null }), None),
        (json!({ "classifier": order, "visibility": "private", "expected_revision": stale }), Some(later)),
        (json!({ "classifier": order, "final": true, "expected_revision": stale }), Some(later)),
    ] {
        assert_eq!(reason(&mut s, "uml.classifier.set", p.clone()), Some(Reason::StaleRevision { expected, current: at }), "{p}");
        assert_eq!(kept(&s), before, "{p}: nothing changed, no undo step");
    }
    // A built-in type keeps its visibility; given the one it has, nothing changes.
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let integer = s.execute("uml.class.get", &json!({ "class": order })).unwrap().value["attributes"][0]["type"]["id"].as_str().unwrap().to_string();
    let before = kept(&s);
    let p = json!({ "classifier": integer, "visibility": "private", "expected_revision": token(&s) });
    refused(&mut s, "uml.classifier.set", p, "built-in type Integer");
    assert_eq!(kept(&s), before, "built-in: no undo step");
    let p = json!({ "classifier": integer, "visibility": "public", "expected_revision": token(&s) });
    run(&mut s, "uml.classifier.set", p);
    assert_eq!(kept(&s), before, "built-in, public as it is: nothing changed");
    // UML's own metaclass, made on a stereotype's first use, is never changed.
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let metaclass = s.doc().uuid(archforge_uml::profiles::metaclass(s.doc(), "Class").unwrap()).unwrap().to_string();
    let before = kept(&s);
    let p = json!({ "classifier": metaclass, "visibility": "private", "expected_revision": token(&s) });
    let own = reason(&mut s, "uml.classifier.set", p);
    assert_eq!(own, Some(Reason::UmlOwn { metaclass: Some("Class".into()) }));
    assert_eq!(kept(&s), before, "UML's own: nothing changed, no undo step");
}

/// An operation is made leaf and cleared again (AR-138), one undo step each, its row ending in
/// `{leaf}`; added leaf in one step; `uml.class.get` says it. An operation or a classifier something
/// redefines already, as a model read from elsewhere may hold, is not made leaf: the refusal names
/// what redefines it and nothing changes; one that is not redefined is.
#[test]
fn an_operation_is_made_leaf_and_one_redefined_is_refused_naming_what_redefines_it() {
    let mut s = session();
    let (_, d, c, _) = classes(&mut s, &["Payment", "CardPayment"], 2);
    run(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    let authorise = run(&mut s, "uml.operation.add", json!({ "class": c[0], "name": "authorise", "returns": "Boolean" }));
    let card_authorise = run(&mut s, "uml.operation.add", json!({ "class": c[1], "name": "authorise", "returns": "Boolean" }));
    let total = {
        let before = snapshot(&s);
        let id = run(&mut s, "uml.operation.add", json!({ "class": c[0], "name": "total", "returns": "Real", "leaf": true }));
        s.undo().unwrap();
        assert_eq!(snapshot(&s), before, "added leaf in one step");
        s.redo().unwrap();
        id
    };
    let text = |s: &S, id: &str| archforge_uml::figures::operation_text(s.doc(), obj(s, id));
    assert_eq!(text(&s, &total), "+ total() : Real {leaf}");
    let ops = s.execute("uml.class.get", &json!({ "class": c[0] })).unwrap().value["operations"].clone();
    assert_eq!((ops[0]["leaf"].as_bool(), ops[1]["leaf"].as_bool()), (Some(false), Some(true)));
    // The card's row says it on every diagram that shows the class.
    let card = archforge_uml::figures::card(s.doc(), obj(&s, &c[0]), obj(&s, &d)).unwrap();
    assert!(card.compartments.iter().flatten().any(|r| r.text == "+ total() : Real {leaf}"));
    // Set and cleared, one step each, its other values kept as sent.
    let set = |leaf: bool| json!({ "operation": authorise, "name": "authorise", "returns": "Boolean", "abstract": true, "leaf": leaf });
    round_trip(&mut s, "uml.operation.set", set(true));
    assert_eq!(text(&s, &authorise), "+ authorise() : Boolean {leaf}");
    round_trip(&mut s, "uml.operation.set", set(false));
    assert_eq!(text(&s, &authorise), "+ authorise() : Boolean");
    // A model where CardPayment's authorise redefines Payment's, and CardPayment redefines Pricing,
    // as one read from elsewhere may hold: neither may be made leaf.
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (base, over) = (at(&back, &authorise), at(&back, &card_authorise));
    back.push(over, archforge_uml::operation::REDEFINED_OPERATION, Value::Ref(base)).unwrap();
    let (payment, card_payment) = (at(&back, &c[0]), at(&back, &c[1]));
    back.push(card_payment, archforge_uml::classifier::REDEFINED_CLASSIFIER, Value::Ref(payment)).unwrap();
    let mut s = Session::with_view(registry().unwrap(), back, 1, Options::default(), ProjectView::new(ALONE));
    assert_eq!(archforge_uml::relations::redefiners(s.doc(), obj(&s, &authorise)), [obj(&s, &card_authorise)]);
    assert_eq!(archforge_uml::relations::redefiner_name(s.doc(), obj(&s, &card_authorise)), "CardPayment::authorise()");
    let before = snapshot(&s);
    let e = s.execute("uml.operation.set", &set(true)).unwrap_err().to_string();
    assert!(e.contains("leaf") && e.contains("CardPayment::authorise()") && e.contains(&card_authorise), "{e}");
    let e = s.execute("uml.classifier.set", &json!({ "classifier": c[0], "leaf": true })).unwrap_err().to_string();
    assert!(e.contains("leaf") && e.contains("CardPayment"), "{e}");
    // Each typed with the names of what redefines it, as the interface lists them.
    let by = |names: &[&str]| Some(Reason::Redefined(names.iter().map(|n| n.to_string()).collect()));
    assert_eq!(reason(&mut s, "uml.operation.set", set(true)), by(&["CardPayment::authorise()"]));
    assert_eq!(reason(&mut s, "uml.classifier.set", json!({ "classifier": c[0], "leaf": true })), by(&["CardPayment"]));
    assert_eq!(snapshot(&s), before, "nothing changed");
    // The one nothing redefines is made leaf.
    round_trip(&mut s, "uml.operation.set", json!({ "operation": card_authorise, "name": "authorise", "returns": "Boolean", "leaf": true }));
    round_trip(&mut s, "uml.classifier.set", json!({ "classifier": c[1], "leaf": true }));
}

/// Every relationship rule a generalization, a realization, an association, an association class
/// or an n-ary association breaks carries its reason typed beside the unchanged English, for an
/// interface to say in its own words; a role another end has names that end's role (AR-436).
#[test]
fn every_relationship_rule_broken_carries_its_reason_typed() {
    use archforge_engine::End;
    let mut s = session();
    let (pkg, _, c, _) = classes(&mut s, &["Order", "Invoice", "Line"], 0);
    let add = |s: &mut S, cmd: &str, name: &str| run(s, cmd, json!({ "package": pkg, "name": name }));
    let priced = add(&mut s, "uml.interface.add", "Priced");
    let tier = add(&mut s, "uml.enumeration.add", "Tier");
    let money = add(&mut s, "uml.data-type.add", "Money");
    let sku = add(&mut s, "uml.primitive-type.add", "Sku");
    let quote = run(&mut s, "uml.association-class.add", json!({ "from": c[0], "to": c[1], "name": "Quote" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": c[1], "general": c[0] }));
    run(&mut s, "uml.realization.add", json!({ "class": c[0], "interface": priced }));
    run(&mut s, "uml.attribute.add", json!({ "class": c[2], "name": "count", "type": "Integer" }));
    let integer = s.execute("uml.class.get", &json!({ "class": c[2] })).unwrap().value["attributes"][0]["type"]["id"].as_str().unwrap().to_string();
    let final_one = add(&mut s, "uml.class.add", "Sealed");
    run(&mut s, "uml.classifier.set", json!({ "classifier": final_one, "final": true }));
    let binary = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    run(&mut s, "uml.association.set-end", json!({ "association": binary, "end": 0, "role": "buyer" }));
    run(&mut s, "uml.attribute.add", json!({ "class": quote, "name": "price" }));
    let nary = run(&mut s, "uml.association.add-nary", json!({ "classes": [c[0], c[1], c[2]] }));
    let generalize = |specific: &str, general: &str| ("uml.generalization.add", json!({ "specific": specific, "general": general }));
    let realize = |class: &str, interface: &str| ("uml.realization.add", json!({ "class": class, "interface": interface }));
    let cases = [
        (generalize(&priced, &c[0]), Reason::SpecializesOnlyItsKind { kind: "interface" }, "an interface specializes only an interface"),
        (generalize(&c[2], &tier), Reason::OnlyItsKindSpecializes { kind: "enumeration" }, "only an enumeration specializes an enumeration"),
        (generalize(&c[2], &money), Reason::OnlyItsKindSpecializes { kind: "data type" }, "only a data type specializes a data type"),
        (generalize(&c[2], &priced), Reason::CannotSpecialize { kind: "class", general: "interface" }, "a class cannot specialize an interface"),
        (generalize(&integer, &sku), Reason::SpecializesNothing { kind: "built-in type" }, "which specializes nothing"),
        (generalize(&c[2], &quote), Reason::NothingSpecializes { kind: "association class" }, "which nothing specializes"),
        (generalize(&c[2], &c[2]), Reason::Itself { relationship: "generalization", kind: "class" }, "a class cannot specialize itself"),
        (generalize(&c[2], &final_one), Reason::Final { name: "Sealed".into() }, "nothing may specialize it"),
        (generalize(&c[1], &c[0]), Reason::Again { relationship: "generalization" }, "specializes that class already"),
        (generalize(&c[0], &c[1]), Reason::Cycle { relationship: "generalization" }, "which would make a cycle"),
        (realize(&priced, &priced), Reason::WrongEnd { relationship: "realization", end: End::Source, kind: "interface" }, "only a class implements"),
        (
            realize(&c[0], &c[1]),
            Reason::WrongEnd { relationship: "realization", end: End::Target, kind: "class" },
            "a class realizes only an interface",
        ),
        (realize(&c[0], &priced), Reason::Again { relationship: "realization" }, "the class realizes that interface already"),
        (
            ("uml.association.add", json!({ "from": c[0], "to": tier })),
            Reason::WrongEnd { relationship: "association", end: End::Target, kind: "enumeration" },
            "joins no association",
        ),
        (
            ("uml.association-class.add", json!({ "from": priced, "to": c[0] })),
            Reason::WrongEnd { relationship: "association class", end: End::Source, kind: "interface" },
            "an association class joins only classes",
        ),
        (
            ("uml.relationship.reconnect", json!({ "relationship": quote, "end": "target", "class": quote })),
            Reason::Itself { relationship: "association class", kind: "association class" },
            "is the association class itself",
        ),
        (
            ("uml.association.add-nary", json!({ "classes": [c[0], c[1], sku] })),
            Reason::WrongEnd { relationship: "association", end: End::Any, kind: "primitive type" },
            "joins no association",
        ),
        (
            ("uml.association.set-end", json!({ "association": binary, "end": 1, "role": "BUYER" })),
            Reason::NameTaken { kind: "association end", name: "buyer".into() },
            "the other end's role is buyer already",
        ),
        (
            ("uml.association.set-end", json!({ "association": quote, "end": 0, "role": "PRICE" })),
            Reason::NameTaken { kind: "attribute", name: "price".into() },
            "named price",
        ),
        (
            ("uml.association.add-end", json!({ "association": nary, "class": c[0], "role": "ORDER" })),
            Reason::NameTaken { kind: "association end", name: "order".into() },
            "has the role",
        ),
    ];
    for ((cmd, p), reason, english) in cases {
        let before = snapshot(&s);
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, Some(reason), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
        assert_eq!(snapshot(&s), before, "{cmd} {p} changed nothing");
    }
}

/// Every aggregation rule a binary association's end breaks, and every count of ends an n-ary
/// association breaks, carries its reason typed beside the unchanged English, for an interface to
/// say in its own words (AR-442).
#[test]
fn every_aggregation_and_end_count_rule_broken_carries_its_reason_typed() {
    let mut s = session();
    let (_, _, c, _) = classes(&mut s, &["Order", "Line", "Invoice"], 0);
    let binary = run(&mut s, "uml.association.add", json!({ "from": c[0], "to": c[1] }));
    let end = |e: u8, p: Json| {
        let mut p = p;
        p["association"] = json!(binary);
        p["end"] = json!(e);
        ("uml.association.set-end", p)
    };
    let nary = run(&mut s, "uml.association.add-nary", json!({ "classes": [c[0], c[1], c[2]] }));
    let full = run(&mut s, "uml.association.add-nary", json!({ "classes": vec![&c[2]; 32] }));
    let few = Reason::TooFew { kind: "association end", min: 3 };
    let most = Reason::TooMany { kind: "association end", max: 32 };
    let check = |s: &mut S, (cmd, p): (&str, Json), reason: Reason, english: &str| {
        let before = snapshot(s);
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, Some(reason), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
        assert_eq!(snapshot(s), before, "{cmd} {p} changed nothing");
    };
    run(&mut s, "uml.association.set-end", json!({ "association": binary, "end": 0, "multiplicity": "*" }));
    check(&mut s, end(1, json!({ "aggregation": "composite" })), Reason::WholeAllowsMany, "whole end allows one at most");
    run(&mut s, "uml.association.set-end", json!({ "association": binary, "end": 0, "multiplicity": "1" }));
    run(&mut s, "uml.association.set-end", json!({ "association": binary, "end": 1, "aggregation": "composite" }));
    check(&mut s, end(0, json!({ "aggregation": "shared" })), Reason::OtherEndAggregates, "the other end aggregates already");
    check(&mut s, end(0, json!({ "multiplicity": "*" })), Reason::WholeAllowsOne, "this end is a composition's whole");
    check(&mut s, end(0, json!({ "navigable": true })), Reason::WholeNavigable, "is not navigable");
    let nary_end = ("uml.association.set-end", json!({ "association": nary, "end": 0, "aggregation": "shared" }));
    check(&mut s, nary_end, Reason::NaryAggregates, "ends are not aggregations");
    check(&mut s, ("uml.association.add-nary", json!({ "classes": [c[0], c[1]] })), few.clone(), "joins 3 to 32 ends; 2 given");
    check(&mut s, ("uml.association.add-nary", json!({ "classes": vec![&c[2]; 33] })), most.clone(), "joins 3 to 32 ends; 33 given");
    check(&mut s, ("uml.association.add-end", json!({ "association": full, "class": c[0] })), most, "the most an association takes");
    check(&mut s, ("uml.association.remove-end", json!({ "association": nary, "end": 0 })), few, "only two would remain");
}
