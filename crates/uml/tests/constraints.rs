#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_diagram::figure::Tone;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::constraints::{self, Form};
use archforge_uml::{ALONE, CONSTRAINT, STRUCTURE_DIAGRAM, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids(start))
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    let tables = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    (tables, junctions)
}

fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
    session_over(st)
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn refused(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let e = s.execute(cmd, &p).expect_err(&format!("{cmd} {p} was not refused"));
    assert_eq!(picture(s.doc()), before, "{cmd} changed nothing");
    format!("{e:?}")
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn picture(st: &Store) -> Vec<String> {
    let u = st.universe();
    st.alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let values: Vec<String> = u
                .info(class)
                .unwrap()
                .stored
                .iter()
                .map(|p| format!("{:?}", st.list(o, *p).ok().or_else(|| st.get(o, *p).ok().map(|v| vec![v]))))
                .collect();
            format!("{o:?} {class:?} {:?} {values:?}", st.container(o).unwrap())
        })
        .collect()
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let id = run(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd}");
    id
}

fn shop(s: &mut S) -> [String; 7] {
    let sales = run(s, "uml.package.add", json!({ "name": "sales" }));
    let order = run(s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let payment = run(s, "uml.class.add", json!({ "package": sales, "name": "Payment" }));
    let total = run(s, "uml.attribute.add", json!({ "class": order, "name": "total", "type": "Integer" }));
    let d = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "name": "Sales", "element": sales }));
    let on = run(s, "diagram.place", json!({ "diagram": d, "element": order, "x": 0, "y": 0 }));
    let pn = run(s, "diagram.place", json!({ "diagram": d, "element": payment, "x": 400, "y": 0 }));
    [sales, order, payment, total, d, on, pn]
}

fn listed(s: &mut S, context: &str) -> Vec<Json> {
    s.execute("uml.constraint.list", &json!({ "context": context })).unwrap().value["constraints"].as_array().unwrap().clone()
}

#[test]
fn a_constraint_is_added_set_moved_and_removed_each_one_step_its_text_kept_as_typed() {
    let mut s = session();
    let [_, order, payment, total, ..] = shop(&mut s);
    let typed = "  payment.amount = total()\n  when status = Paid ";
    let paid = one_step(
        &mut s,
        "uml.constraint.add",
        json!({ "context": order, "name": "paidInFull", "expression": typed, "language": "OCL", "constrained": [order, payment] }),
    );
    let st = s.doc();
    let c = obj(st, &paid);
    assert_eq!(st.class_of(c).unwrap(), CONSTRAINT);
    assert_eq!(constraints::expression(st, c), typed, "exactly as typed");
    assert_eq!(constraints::language(st, c), "OCL");
    assert_eq!(constraints::context_of(st, c), Some(obj(st, &order)));
    assert_eq!(constraints::constrained(st, c), vec![obj(st, &order), obj(st, &payment)], "in their order");
    let non_empty =
        one_step(&mut s, "uml.constraint.add", json!({ "context": order, "name": "nonEmpty", "expression": "lines->notEmpty()", "constrained": [] }));
    let st = s.doc();
    assert_eq!(constraints::constrained(st, obj(st, &non_empty)), vec![obj(st, &order)]);
    assert_eq!(constraints::language(st, obj(st, &non_empty)), "", "plain text");
    let all = listed(&mut s, &order);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0]["name"], "paidInFull");
    assert_eq!(all[0]["expression"], typed);
    assert_eq!(all[0]["evaluated"], false, "a constraint is never evaluated");
    assert_eq!(all[0]["constrained"], json!([{ "id": order, "name": "Order" }, { "id": payment, "name": "Payment" }]));
    one_step(&mut s, "uml.constraint.set", json!({ "constraint": non_empty, "language": "Englisch, informell", "constrained": [total] }));
    let st = s.doc();
    let ne = obj(st, &non_empty);
    assert_eq!(constraints::expression(st, ne), "lines->notEmpty()", "kept");
    assert_eq!(constraints::language(st, ne), "Englisch, informell", "any label, as typed");
    assert_eq!(constraints::constrained(st, ne), vec![obj(st, &total)], "an attribute may be constrained");
    one_step(&mut s, "uml.constraint.set", json!({ "constraint": non_empty, "expression": "ÿ ≠ ∅", "name": "" }));
    assert_eq!(constraints::expression(s.doc(), ne), "ÿ ≠ ∅");
    assert_eq!(archforge_core::name_of(s.doc(), ne), "");
    one_step(&mut s, "uml.constraint.move", json!({ "constraint": non_empty, "at": 0 }));
    let st = s.doc();
    assert_eq!(constraints::constraints_of(st, obj(st, &order)), vec![ne, c]);
    one_step(&mut s, "uml.constraint.move", json!({ "constraint": non_empty }));
    let st = s.doc();
    assert_eq!(constraints::constraints_of(st, obj(st, &order)), vec![c, ne], "the default goes to the last place");
    one_step(&mut s, "uml.constraint.move", json!({ "constraint": non_empty, "at": 0 }));
    let before = s.doc().alive().count();
    one_step(&mut s, "element.remove", json!({ "ids": [paid] }));
    assert_eq!(s.doc().alive().count(), before - 2, "the constraint and its expression");
    assert_eq!(listed(&mut s, &order).len(), 1);
}

#[test]
fn an_empty_expression_and_an_element_outside_the_model_are_refused_changing_nothing() {
    let mut s = session();
    let [sales, order, _, total, d, on, _] = shop(&mut s);
    let c = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x" }));
    let foreign = Uuid::v7(1, [9; 10]).to_string();
    let undo = s.undo_label().map(str::to_string);
    for (cmd, p, key, why) in [
        ("uml.constraint.add", json!({ "context": order, "expression": "" }), "expression", "type an expression"),
        ("uml.constraint.add", json!({ "context": order, "expression": " \n\t" }), "expression", "states no rule"),
        ("uml.constraint.set", json!({ "constraint": c, "expression": "" }), "expression", "type an expression"),
        ("uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [foreign] }), "constrained", "no element"),
        ("uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [d] }), "constrained", "outside this model"),
        ("uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [on] }), "constrained", "outside this model"),
        ("uml.constraint.set", json!({ "constraint": c, "constrained": [order, "nope"] }), "constrained", "not an id"),
        ("uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [order, order] }), "constrained", "named twice"),
        ("uml.constraint.add", json!({ "context": total, "expression": "x" }), "context", "owns no constraint"),
        ("uml.constraint.add", json!({ "context": d, "expression": "x" }), "context", "owns no constraint"),
        ("uml.constraint.set", json!({ "constraint": order }), "constraint", "not a constraint"),
        ("uml.constraint.move", json!({ "constraint": c, "at": 3 }), "at", "past the last constraint"),
    ] {
        let e = refused(&mut s, cmd, p.clone());
        assert!(e.contains(key) && e.contains(why), "{cmd} {p}: {e}");
    }
    assert_eq!(s.undo_label().map(str::to_string), undo, "the history is untouched");
    let st = s.doc();
    let payment = st
        .alive()
        .find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == "Payment")
        .map(|o| st.uuid(o).unwrap().to_string())
        .unwrap();
    let line = run(&mut s, "uml.association-class.add", json!({ "from": order, "to": payment, "name": "Settlement" }));
    let on_line = one_step(&mut s, "uml.constraint.add", json!({ "context": line, "expression": "amount > 0", "constrained": [line, order] }));
    let st = s.doc();
    assert_eq!(constraints::context_of(st, obj(st, &on_line)), Some(obj(st, &line)));
    assert_eq!(listed(&mut s, &line).len(), 1);
    run(&mut s, "uml.constraint.add", json!({ "context": sales, "expression": "every class is named" }));
    let st = s.doc();
    let integer = archforge_uml::members::types_package(st).map(|t| archforge_uml::commands::primitive_types(st, t)).unwrap_or_default();
    let integer = st.uuid(integer[0]).unwrap().to_string();
    let e = refused(&mut s, "uml.constraint.add", json!({ "context": integer, "expression": "x" }));
    assert!(e.contains("owns no constraint"), "{e}");
}

#[test]
fn every_constraint_rule_refused_carries_its_reason_typed() {
    use archforge_engine::{EngineError, Reason};
    let mut s = session();
    let [sales, order, _, total, d, on, _] = shop(&mut s);
    let c = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x" }));
    let check = |s: &mut S, cmd: &str, p: Json, reason: Option<Reason>, english: &str| {
        let before = picture(s.doc());
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, reason, "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
        assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
    };
    let none = "type an expression; a constraint without one states no rule";
    check(&mut s, "uml.constraint.add", json!({ "context": order, "expression": " \n" }), Some(Reason::NoExpression), none);
    check(&mut s, "uml.constraint.set", json!({ "constraint": c, "expression": "" }), Some(Reason::NoExpression), none);
    let owns = "owns no constraint; a class, an interface";
    check(&mut s, "uml.constraint.add", json!({ "context": total, "expression": "x" }), Some(Reason::NotAContext), owns);
    let made = |constrained: Json| json!({ "context": order, "expression": "x", "constrained": constrained });
    let changed = |constrained: Json| json!({ "constraint": c, "constrained": constrained });
    let outside = "is outside this model; a constraint names a package";
    check(&mut s, "uml.constraint.add", made(json!([order, d])), Some(Reason::NotConstrainable), outside);
    check(&mut s, "uml.constraint.set", changed(json!([on])), Some(Reason::NotConstrainable), outside);
    let goals = ["Reserve", "Check"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": order, "name": name })));
    let include = run(&mut s, "uml.include.add", json!({ "including": goals[0], "included": goals[1] }));
    let other = run(&mut s, "uml.package.add", json!({ "name": "Shared" }));
    let at = s.token();
    let at = json!({ "history": at.history, "revision": at.revision });
    let import = json!({ "importing_package": sales, "imported_package": other, "visibility": "public", "expected_revision": at });
    let import = run(&mut s, "uml.package-import.add", import);
    for (line, what) in [(include, "an include"), (import, "an element")] {
        let e = refused(&mut s, "uml.constraint.add", made(json!([line])));
        assert!(e.contains(&format!("is {what}; a constraint names a package")) && !e.contains("a relationship"), "{e}");
        assert!(e.contains("an association, a generalization, a dependency, an interface realization or a template binding"), "{e}");
    }
    let twice = || Some(Reason::NamedTwice { kind: "constrained element", name: total.clone() });
    check(&mut s, "uml.constraint.add", made(json!([order, total, total])), twice(), "is named twice; name each element once");
    let most = Some(Reason::TooMany { kind: "constrained element", max: 256 });
    check(&mut s, "uml.constraint.set", changed(json!(vec![&total; 257])), most, "a constraint names at most 256 elements; 257 were given");
    check(&mut s, "uml.constraint.set", changed(json!(vec![&total; 256])), twice(), "is named twice");
    run(&mut s, "diagram.unplace", json!({ "nodes": [on] }));
    let braces = json!({ "diagram": d, "constraint": c, "as": "braces" });
    check(&mut s, "uml.constraint.show", braces, Some(Reason::BracesNoElement), "braces sit by an element they constrain");
}

#[test]
fn every_constraint_parameter_refused_carries_its_reason_typed() {
    use archforge_engine::{EngineError, Reason};
    let mut s = session();
    let [sales, order, _, _, d, ..] = shop(&mut s);
    let c = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x" }));
    let check = |s: &mut S, cmd: &str, p: Json, key: &str, reason: Reason, english: &str| {
        let before = picture(s.doc());
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
        assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
    };
    let (add, set, show) = ("uml.constraint.add", "uml.constraint.set", "uml.constraint.show");
    let empty = |kind| Reason::IdEmpty { kind };
    check(&mut s, add, json!({ "context": "", "expression": "x" }), "context", empty("element"), "\"\" is not an id");
    check(&mut s, set, json!({ "constraint": "", "name": "n" }), "constraint", empty("constraint"), "\"\" is not an id");
    check(&mut s, show, json!({ "diagram": "", "constraint": c }), "diagram", empty("UML structure diagram"), "\"\" is not an id");
    let changed = |constrained: Json| json!({ "constraint": c, "constrained": constrained });
    check(&mut s, set, changed(json!([order, ""])), "constrained", empty("element"), "\"\" is not an id");
    let none = |id: &str| Reason::NoElement { id: id.into() };
    check(&mut s, set, changed(json!([order, "nope"])), "constrained", none("nope"), "\"nope\" is not an id");
    let gone = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Gone" }));
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    check(&mut s, add, json!({ "context": gone, "expression": "x" }), "context", none(&gone), "there is no element");
    let ids = Reason::IdsExpected { kind: "constrained element" };
    check(&mut s, set, changed(json!([order, 7])), "constrained", ids, "every element is an id, as a string");
    let not_a = |kind, name: &str| Reason::NotA { kind, name: name.into() };
    check(&mut s, set, json!({ "constraint": order, "name": "n" }), "constraint", not_a("constraint", "Order"), "is not a constraint of this model");
    check(
        &mut s,
        show,
        json!({ "diagram": order, "constraint": c }),
        "diagram",
        not_a("UML structure diagram", "Order"),
        "is not a UML structure diagram",
    );
    let past = Reason::NoPlace { kind: "constraint", at: 3, last: 0 };
    check(&mut s, "uml.constraint.move", json!({ "constraint": c, "at": 3 }), "at", past, "3 is past the last constraint; a place from 0 to 0");
    for alone in [json!({ "diagram": d, "constraint": c, "x": 10 }), json!({ "diagram": d, "constraint": c, "y": 10 })] {
        check(&mut s, show, alone, "x", Reason::OneCoordinate, "give both x and y, or neither");
    }
    let far = |axis| Reason::CoordinateTooFar { axis };
    check(&mut s, show, json!({ "diagram": d, "constraint": c, "x": 2e6, "y": 0 }), "x", far("x"), "the x is farther than");
    check(&mut s, show, json!({ "diagram": d, "constraint": c, "x": 0, "y": -2e6 }), "y", far("y"), "the y is farther than");
    let (tables, junctions) = tables();
    let mut st = store(1 << 30);
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let (on, rule) = (obj(&st, &d), obj(&st, &c));
    let nan = constraints::show(&mut st, on, rule, Form::Note, Some((0.0, f64::NAN))).unwrap_err();
    assert_eq!((nan.reason, nan.key.as_deref()), (Some(Reason::CoordinateNotANumber { axis: "y" }), Some("y")), "{}", nan.message);
    let loose = st.create(CONSTRAINT).unwrap();
    st.push(obj(&st, &sales), archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(loose)).unwrap();
    let loose = st.uuid(loose).unwrap().to_string();
    let mut s = session_over(st);
    let unlisted = json!({ "constraint": loose, "at": 0 });
    check(&mut s, "uml.constraint.move", unlisted, "constraint", Reason::NoContext, "the constraint is not among its context's");
}

#[test]
fn deleting_a_constrained_element_drops_the_reference_and_an_orphan_constraint_in_one_step() {
    let mut s = session();
    let [_, order, payment, total, d, _, pn] = shop(&mut s);
    let paid =
        run(&mut s, "uml.constraint.add", json!({ "context": order, "name": "paidInFull", "expression": "a", "constrained": [order, payment] }));
    let positive =
        run(&mut s, "uml.constraint.add", json!({ "context": order, "name": "positive", "expression": "total > 0", "constrained": [total] }));
    run(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": paid, "as": "note" }));
    run(&mut s, "diagram.unplace", json!({ "nodes": [pn] }));
    assert_eq!(constraints::constrained(s.doc(), obj(s.doc(), &paid)).len(), 2);
    let st = s.doc();
    let (p, t) = (obj(st, &payment), obj(st, &total));
    let said = constraints::dropped_by(st, &[p, t]);
    assert_eq!(said.len(), 2);
    assert_eq!(said[0].constraint, obj(st, &paid));
    assert_eq!(said[0].remaining, vec![obj(st, &order)], "paidInFull now constrains Order only");
    assert!(said[1].remaining.is_empty(), "positive goes");
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [payment, total] }));
    let st = s.doc();
    assert_eq!(constraints::constrained(st, obj(st, &paid)), vec![obj(st, &order)], "the reference dropped, nothing dangling");
    assert!(st.by_uuid(Uuid::parse(&positive).unwrap()).is_none_or(|o| !st.is_alive(o)), "the orphan went with it");
    assert!(constraints::shown_on(st, obj(st, &d), obj(st, &paid)).is_some(), "the note stays");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "one undo step brings both back");
    let other = run(&mut s, "uml.constraint.add", json!({ "context": payment, "expression": "b", "constrained": [order] }));
    let st = s.doc();
    assert!(constraints::dropped_by(st, &[obj(st, &order)]).iter().all(|c| c.constraint == obj(st, &other) && c.remaining.is_empty()));
    run(&mut s, "element.remove", json!({ "ids": [order] }));
    let st = s.doc();
    assert!(st.alive().all(|o| st.class_of(o).ok() != Some(CONSTRAINT)), "every constraint named only Order, or was Order's own");
}

#[test]
fn a_removed_nested_package_takes_its_own_constraints_and_reports_none_as_changed() {
    let mut s = session();
    let [sales, order, payment, ..] = shop(&mut s);
    let inner = run(&mut s, "uml.package.add", json!({ "name": "inner", "parent": sales }));
    let held = run(&mut s, "uml.class.add", json!({ "package": inner, "name": "Refund" }));
    let own = run(&mut s, "uml.constraint.add", json!({ "context": inner, "expression": "refunds are rare", "constrained": [inner, order] }));
    let kept = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [order, inner] }));
    let lone = run(&mut s, "uml.constraint.add", json!({ "context": payment, "expression": "y", "constrained": [inner] }));
    let st = s.doc();
    let said = constraints::dropped_by(st, &[obj(st, &inner)]);
    let changed: Vec<Obj> = said.iter().map(|d| d.constraint).collect();
    assert!(!changed.contains(&obj(st, &own)), "the package's own constraint goes with it, not reported: {said:?}");
    assert_eq!(changed, vec![obj(st, &kept), obj(st, &lone)]);
    assert_eq!(said[0].remaining, vec![obj(st, &order)]);
    assert!(said[1].remaining.is_empty());
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [inner] }));
    let st = s.doc();
    let alive = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o));
    assert!(!alive(&own) && !alive(&lone), "its own constraint and the one naming it alone go");
    assert!(alive(&kept) && alive(&held), "the other stays, and what it held moved up");
    assert_eq!(constraints::constrained(st, obj(st, &kept)), vec![obj(st, &order)]);
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "one undo step");
}

#[test]
fn braces_on_one_diagram_and_a_note_on_another_share_the_content() {
    let mut s = session();
    let [sales, order, payment, _, d, on, pn] = shop(&mut s);
    let d2 = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "name": "Overview", "element": sales }));
    let on2 = run(&mut s, "diagram.place", json!({ "diagram": d2, "element": order, "x": 0, "y": 0 }));
    let pn2 = run(&mut s, "diagram.place", json!({ "diagram": d2, "element": payment, "x": 400, "y": 300 }));
    let c = run(&mut s, "uml.constraint.add", json!({ "context": order, "name": "nonEmpty", "expression": "lines->notEmpty()" }));
    let st = s.doc();
    assert_eq!(s.view().selection, vec![obj(st, &c)], "the new constraint is selected");
    assert_eq!(constraints::suggested_form(st, obj(st, &c)), Form::Braces, "short, one line, one element");
    let braces = one_step(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": c, "as": "braces" }));
    let note = one_step(&mut s, "uml.constraint.show", json!({ "diagram": d2, "constraint": c, "as": "note" }));
    let st = s.doc();
    let (b, n) = (obj(st, &braces), obj(st, &note));
    assert_eq!(st.container(b).unwrap().map(|(o, _)| o), Some(obj(st, &on)), "the braces sit in Order's node, moving with it");
    assert_eq!(st.get(b, archforge_diagram::node::KIND).unwrap().as_str(), Some(constraints::BRACES));
    let card = |s: &S, d: &str| archforge_diagram::Notation::card(&archforge_uml::UmlNotation, s.doc(), obj(s.doc(), &c), obj(s.doc(), d)).unwrap();
    let (on_d, on_d2) = (card(&s, &d), card(&s, &d2));
    assert_eq!((on_d.tone, on_d2.tone), (Tone::Braces, Tone::Constraint));
    assert_eq!(on_d.compartments[0][0].text, "{lines->notEmpty()}");
    assert_eq!(on_d2.title.text(), "nonEmpty");
    assert_eq!(on_d2.compartments[0][0].text, "{ lines->notEmpty() }");
    let links = |s: &S, d: &str| archforge_uml::constraints::note_links(s.doc(), obj(s.doc(), &c), obj(s.doc(), d));
    assert!(links(&s, &d).is_empty(), "braces have no links");
    assert_eq!(links(&s, &d2), vec![obj(s.doc(), &on2)]);
    run(&mut s, "uml.constraint.set", json!({ "constraint": c, "expression": "lines->size() > 0", "constrained": [order, payment] }));
    assert_eq!(card(&s, &d).compartments[0][0].text, "{lines->size() > 0}");
    assert_eq!(card(&s, &d2).compartments[0][0].text, "{ lines->size() > 0 }");
    assert_eq!(links(&s, &d2), vec![obj(s.doc(), &on2), obj(s.doc(), &pn2)], "linked to every element shown");
    let width = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &braces)).width;
    assert!(width > 100.0, "{width}");
    let again = one_step(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": c, "as": "note", "x": 700, "y": 40 }));
    let st = s.doc();
    assert!(!st.is_alive(b), "the braces gave way");
    assert_eq!(constraints::shown_on(st, obj(st, &d), obj(st, &c)), Some((obj(st, &again), Form::Note)));
    assert_eq!(constraints::shown_on(st, obj(st, &d2), obj(st, &c)), Some((n, Form::Note)));
    assert_eq!(links(&s, &d), vec![obj(s.doc(), &on), obj(s.doc(), &pn)]);
    run(&mut s, "diagram.unplace", json!({ "nodes": [on, pn] }));
    let e = refused(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": c, "as": "braces" }));
    assert!(e.contains("braces sit by an element"), "{e}");
}

#[test]
fn constraints_are_saved_and_read_back_identical() {
    let mut s = session();
    let [_, order, payment, total, d, ..] = shop(&mut s);
    let c = run(
        &mut s,
        "uml.constraint.add",
        json!({ "context": order, "name": "paidInFull", "expression": "a\n  b ", "language": "OCL", "constrained": [payment, order, total] }),
    );
    let short = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x > 0" }));
    run(&mut s, "uml.constraint.move", json!({ "constraint": short, "at": 0 }));
    run(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": c, "as": "note" }));
    run(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": short, "as": "braces" }));
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 30);
    rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    let mut back = session_over(back);
    assert_eq!(listed(&mut back, &order), listed(&mut s, &order), "the same constraints, in their order, shown the same way");
    let st = back.doc();
    let ids = |os: Vec<Obj>| os.into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(constraints::constrained(st, obj(st, &c))), [payment.clone(), order.clone(), total.clone()]);
    assert_eq!(constraints::expression(st, obj(st, &c)), "a\n  b ");
}

#[test]
fn the_sweep_over_constraints_breaks_nothing() {
    let mut s = session();
    let [_, order, payment, _, d, ..] = shop(&mut s);
    let c = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "x", "constrained": [order, payment] }));
    run(&mut s, "uml.constraint.show", json!({ "diagram": d, "constraint": c }));
    let listed: Vec<String> = s.registry().infos(&s.facts()).into_iter().map(|i| i.id.to_string()).collect();
    for cmd in ["uml.constraint.add", "uml.constraint.set", "uml.constraint.move", "uml.constraint.show", "uml.constraint.list"] {
        assert!(listed.iter().any(|l| l == cmd), "{cmd} is swept");
    }
    let ids = [order.as_str(), payment.as_str(), c.as_str(), d.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, picture).unwrap();
    assert!(calls > 100, "{calls}");
}
