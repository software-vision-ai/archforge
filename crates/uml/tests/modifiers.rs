#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid};
use archforge_uml::{ALONE, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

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

fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

fn snapshot(s: &S) -> String {
    format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap())
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn round_trip(s: &mut S, cmd: &str, p: Json) -> String {
    let before = snapshot(s);
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    let after = snapshot(s);
    s.undo().unwrap();
    assert_eq!(snapshot(s), before, "undo of {cmd} {p}");
    s.redo().unwrap();
    assert_eq!(snapshot(s), after, "redo of {cmd} {p}");
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn refused(s: &mut S, cmd: &str, p: Json, key: &str, words: &[&str]) -> String {
    let before = snapshot(s);
    let e = s.execute(cmd, &p).expect_err(&format!("{cmd} {p} is refused")).to_string();
    assert!(e.contains(&format!("{key}:")) || e.starts_with(key) || e.contains(key), "{cmd} {p}: {e} is not about {key}");
    for w in words {
        assert!(e.contains(w), "{cmd} {p}: {e} lacks {w:?}");
    }
    assert_eq!(snapshot(s), before, "{cmd} {p} changed nothing");
    e
}

fn typed(s: &mut S, cmd: &str, p: &Json) -> (Option<String>, Option<archforge_engine::Reason>) {
    let Err(archforge_engine::EngineError::Failed { error, .. }) = s.execute(cmd, p) else { panic!("{cmd} {p} is refused") };
    (error.key, error.reason)
}

fn obj(s: &S, id: &str) -> Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn row(s: &S, id: &str) -> String {
    archforge_uml::figures::attribute_text(s.doc(), obj(s, id))
}

fn read(s: &mut S, class: &str, id: &str) -> Json {
    let out = s.execute("uml.class.get", &json!({ "class": class })).unwrap();
    out.value["attributes"].as_array().unwrap().iter().find(|a| a["id"] == id).cloned().unwrap()
}

fn shop(s: &mut S) -> (String, String, String, String, String) {
    let pkg = run(s, "uml.package.add", json!({ "name": "Shop" }));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Shop" }));
    let item = run(s, "uml.class.add", json!({ "package": pkg, "name": "Item" }));
    let order = run(s, "uml.class.add", json!({ "package": pkg, "name": "Order" }));
    run(s, "uml.generalization.add", json!({ "specific": order, "general": item }));
    let status = run(s, "uml.enumeration.add", json!({ "package": pkg, "name": "Status" }));
    for l in ["Placed", "Paid"] {
        run(s, "uml.literal.add", json!({ "enumeration": status, "name": l }));
    }
    (pkg, d, item, order, status)
}

#[test]
fn each_modifier_is_set_and_cleared_on_an_attribute_one_undo_step_each() {
    let mut s = session();
    let (_, _, _, order, _) = shop(&mut s);
    let base = json!({ "name": "lines", "type": "Integer", "multiplicity": "1..*", "visibility": "private", "static": true });
    let lines = run(
        &mut s,
        "uml.attribute.add",
        json!({ "class": order, "name": "lines", "type": "Integer", "multiplicity": "1..*", "visibility": "private", "static": true }),
    );
    assert_eq!(row(&s, &lines), "- lines : Integer [1..*]");
    let with = |extra: Json| {
        let mut p = base.clone();
        p["attribute"] = json!(lines);
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    for (extra, shown) in [
        (json!({ "default": "3" }), "- lines : Integer [1..*] = 3"),
        (json!({ "derived": true }), "- / lines : Integer [1..*]"),
        (json!({ "read_only": true }), "- lines : Integer [1..*] {readOnly}"),
        (json!({ "ordered": true }), "- lines : Integer [1..*] {ordered}"),
        (json!({ "unique": false }), "- lines : Integer [1..*] {nonunique}"),
        (
            json!({ "derived": true, "default": "0", "read_only": true, "ordered": true, "unique": false }),
            "- / lines : Integer [1..*] = 0 {readOnly, ordered, nonunique}",
        ),
    ] {
        round_trip(&mut s, "uml.attribute.set", with(extra.clone()));
        assert_eq!(row(&s, &lines), shown, "{extra}");
        let got = read(&mut s, &order, &lines);
        assert_eq!(
            (got["type"]["name"].as_str(), got["multiplicity"].as_str(), got["visibility"].as_str(), got["static"].as_bool()),
            (Some("Integer"), Some("1..*"), Some("private"), Some(true)),
            "kept: {got}"
        );
        let clear = json!({ "default": "", "derived": false, "read_only": false, "ordered": false, "unique": true });
        round_trip(&mut s, "uml.attribute.set", with(clear));
        assert_eq!(row(&s, &lines), "- lines : Integer [1..*]", "cleared after {extra}");
        let got = read(&mut s, &order, &lines);
        assert_eq!(
            (got["default"].clone(), got["derived"].clone(), got["read_only"].clone(), got["ordered"].clone(), got["unique"].clone()),
            (Json::Null, json!(false), json!(false), json!(false), json!(true))
        );
    }
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": lines, "default": "4", "ordered": true }));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": lines, "derived": true }));
    assert_eq!(row(&s, &lines), "- / lines : Integer [1..*] = 4 {ordered}");
    let total =
        round_trip(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total", "type": "Real", "default": "0.5", "derived": true }));
    assert_eq!(row(&s, &total), "+ / total : Real = 0.5");
}

fn card_row(s: &S, owner: &str, diagram: &str, id: &str) -> archforge_diagram::figure::Row {
    let st = s.doc();
    let card = archforge_uml::figures::card(st, obj(s, owner), obj(s, diagram)).unwrap();
    let member = obj(s, id);
    let rows: Vec<_> = card.compartments.into_iter().flatten().collect();
    let attributes = archforge_uml::members::attributes(st, obj(s, owner));
    let operations = archforge_uml::members::operations(st, obj(s, owner));
    let at = attributes.iter().chain(operations.iter()).position(|m| *m == member).unwrap();
    rows[at].clone()
}

#[test]
fn a_static_member_is_underlined_on_its_card() {
    use archforge_diagram::figure::Row;
    let mut s = session();
    let (pkg, d, item, order, status) = shop(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Other" }));
    let marks = |r: Row| (r.slanted, r.underlined);
    let count = round_trip(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer", "static": true }));
    let id = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer" }));
    let make = round_trip(&mut s, "uml.operation.add", json!({ "class": order, "name": "make", "static": true }));
    let rule = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "rule", "static": true, "abstract": true }));
    let pay = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "abstract": true }));
    for diagram in [&d, &other] {
        assert_eq!(marks(card_row(&s, &order, diagram, &count)), (false, true), "static attribute");
        assert_eq!(marks(card_row(&s, &order, diagram, &id)), (false, false), "plain attribute");
        assert_eq!(marks(card_row(&s, &order, diagram, &make)), (false, true), "static operation");
        assert_eq!(marks(card_row(&s, &order, diagram, &rule)), (true, true), "static abstract operation");
        assert_eq!(marks(card_row(&s, &order, diagram, &pay)), (true, false), "abstract operation");
    }
    assert_eq!(card_row(&s, &order, &d, &count).text, "+ count : Integer");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": count, "default": "3", "read_only": true }));
    let row = card_row(&s, &order, &d, &count);
    assert_eq!((row.text.as_str(), row.underlined), ("+ count : Integer = 3 {readOnly}", true));
    s.execute("uml.attribute.set", &json!({ "attribute": count, "static": false })).unwrap();
    assert!(!card_row(&s, &order, &d, &count).underlined, "cleared");
    s.undo().unwrap();
    assert!(card_row(&s, &order, &d, &count).underlined, "undone");
    s.redo().unwrap();
    assert!(!card_row(&s, &order, &d, &count).underlined, "redone");
    s.execute("uml.operation.set", &json!({ "operation": rule, "name": "rule", "static": false, "abstract": true })).unwrap();
    assert_eq!(marks(card_row(&s, &order, &d, &rule)), (true, false), "abstract kept, static cleared");
    s.undo().unwrap();
    assert_eq!(marks(card_row(&s, &order, &d, &rule)), (true, true), "undone");
    let payable = run(&mut s, "uml.interface.add", json!({ "package": pkg, "name": "Payable" }));
    let money = run(&mut s, "uml.data-type.add", json!({ "package": pkg, "name": "Money" }));
    let ac = run(&mut s, "uml.association-class.add", json!({ "from": order, "to": item, "name": "Review" }));
    for owner in [&payable, &money, &ac] {
        let a = run(&mut s, "uml.attribute.add", json!({ "class": owner, "name": "zero", "type": "Integer", "static": true }));
        let op = run(&mut s, "uml.operation.add", json!({ "class": owner, "name": "of", "static": true }));
        assert!(card_row(&s, owner, &d, &a).underlined, "{owner}: static attribute");
        assert!(card_row(&s, owner, &d, &op).underlined, "{owner}: static operation");
    }
    let status_card = archforge_uml::figures::card(s.doc(), obj(&s, &status), obj(&s, &d)).unwrap();
    assert!(status_card.compartments.iter().flatten().all(|r| !r.underlined));
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    let reopened = |owner: &str| {
        let o = back.by_uuid(Uuid::parse(owner).unwrap()).unwrap();
        let card = archforge_uml::figures::card(&back, o, back.by_uuid(Uuid::parse(&d).unwrap()).unwrap()).unwrap();
        card.compartments.into_iter().flatten().map(|r| (r.text, r.slanted, r.underlined)).collect::<Vec<_>>()
    };
    let now = |owner: &str| {
        let card = archforge_uml::figures::card(s.doc(), obj(&s, owner), obj(&s, &d)).unwrap();
        card.compartments.into_iter().flatten().map(|r| (r.text, r.slanted, r.underlined)).collect::<Vec<_>>()
    };
    for owner in [order.as_str(), payable.as_str(), money.as_str(), ac.as_str()] {
        assert_eq!(reopened(owner), now(owner), "{owner} reopened");
    }
    assert!(reopened(&order).iter().any(|(_, slanted, underlined)| *slanted && *underlined), "the static abstract operation reopened");
}

#[test]
fn ordered_and_nonunique_are_said_only_for_a_multi_valued_property() {
    let mut s = session();
    let (_, _, _, order, _) = shop(&mut s);
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "code", "type": "String", "ordered": true, "unique": false }));
    assert_eq!(row(&s, &a), "+ code : String", "kept, unsaid");
    let got = read(&mut s, &order, &a);
    assert_eq!((got["ordered"].as_bool(), got["unique"].as_bool()), (Some(true), Some(false)));
    run(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": a, "name": "code", "type": "String", "multiplicity": "0..1", "ordered": true, "unique": false, "read_only": true }),
    );
    assert_eq!(row(&s, &a), "+ code : String [0..1] {readOnly}");
    run(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": a, "name": "code", "type": "String", "multiplicity": "*", "ordered": true, "unique": false, "read_only": false }),
    );
    assert_eq!(row(&s, &a), "+ code : String [*] {ordered, nonunique}");
}

#[test]
fn a_rename_without_modifier_fields_keeps_them() {
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": "Real", "multiplicity": "*" }));
    let total = run(
        &mut s,
        "uml.attribute.add",
        json!({ "class": order, "name": "total", "type": "Real", "multiplicity": "0..*", "visibility": "private", "static": true, "default": "0", "derived": true, "subsets": [parts] }),
    );
    assert_eq!(row(&s, &total), "- / total : Real [*] = 0 {subsets parts}");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": total, "name": "sum", "type": "Real" }));
    assert_eq!(row(&s, &total), "- / sum : Real [*] = 0 {subsets parts}", "renamed, everything else kept");
    let got = read(&mut s, &order, &total);
    assert_eq!(got["static"], json!(true));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": total, "default": "", "subsets": [], "derived": false }));
    assert_eq!(row(&s, &total), "- sum : Real [*]");
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": product }));
    run(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "role": "items", "multiplicity": "*", "static": true, "default": "none", "ordered": true }),
    );
    round_trip(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "goods" }));
    let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, &a)).unwrap()[1];
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "* = none {ordered}");
    assert_eq!(archforge_uml::modifiers::suffix(s.doc(), end), " = none {ordered}", "the end editor's text, as the line writes it");
    assert_eq!(archforge_core::name_of(s.doc(), end), "goods");
    assert!(s.doc().get(end, archforge_uml::feature::IS_STATIC).unwrap().as_bool().unwrap(), "static kept");
    run(&mut s, "uml.attribute.set", json!({ "attribute": total, "subsets": [parts] }));
    let back = read(&mut s, &order, &total)["subsets"].clone();
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": total, "name": "sum2", "subsets": back }));
    assert_eq!(row(&s, &total), "- sum2 : Real [*] {subsets parts}");
}

#[test]
fn a_default_reads_by_its_type_and_one_that_does_not_is_refused_naming_value_and_form() {
    let mut s = session();
    let (_, _, item, order, status) = shop(&mut s);
    let add = |s: &mut S, name: &str, ty: &str, default: &str| {
        let a = round_trip(s, "uml.attribute.add", json!({ "class": order, "name": name, "type": ty, "default": default }));
        row(s, &a)
    };
    assert_eq!(add(&mut s, "count", "Integer", " -7 "), "+ count : Integer = -7");
    assert_eq!(add(&mut s, "rate", "Real", "2.5e1"), "+ rate : Real = 25");
    assert_eq!(add(&mut s, "paid", "Boolean", "TRUE"), "+ paid : Boolean = true");
    assert_eq!(add(&mut s, "upto", "UnlimitedNatural", "*"), "+ upto : UnlimitedNatural = *");
    assert_eq!(add(&mut s, "few", "UnlimitedNatural", "3"), "+ few : UnlimitedNatural = 3");
    assert_eq!(add(&mut s, "note", "String", "to do"), "+ note : String = \"to do\"");
    assert_eq!(add(&mut s, "status", &status, "placed"), "+ status : Status = Placed");
    assert_eq!(add(&mut s, "owner", &item, "Item.first()"), "+ owner : Item = Item.first()");
    assert_eq!(add(&mut s, "any", "", "anything"), "+ any = anything");
    let placed = s.doc().list(obj(&s, &status), archforge_uml::enumeration::OWNED_LITERAL).unwrap()[0].as_ref().unwrap();
    let placed = s.doc().uuid(placed).unwrap().to_string();
    run(&mut s, "uml.literal.rename", json!({ "literal": placed, "name": "Open" }));
    let attrs = s.execute("uml.class.get", &json!({ "class": order })).unwrap().value["attributes"].clone();
    let st = attrs.as_array().unwrap().iter().find(|a| a["name"] == "status").unwrap().clone();
    assert_eq!(st["default"], "Open");
    let v = archforge_uml::property::DEFAULT_VALUE;
    let a = obj(&s, st["id"].as_str().unwrap());
    let value = s.doc().get(a, v).unwrap().as_ref().unwrap();
    assert_eq!(s.doc().class_of(value).unwrap(), archforge_uml::INSTANCE_VALUE);
    for (ty, typed, form) in [
        ("Integer", "1.5", "a whole number"),
        ("Integer", "99999999999999999999", "larger than the largest Integer, 9223372036854775807"),
        ("Real", "inf", "a number"),
        ("Real", "1e999", "a number"),
        ("Boolean", "yes", "true or false"),
        ("UnlimitedNatural", "-1", "0 or more, or *"),
        ("UnlimitedNatural", "many", "0 or more, or *"),
        (status.as_str(), "Shipped", "one of its literals: Open, Paid"),
    ] {
        refused(&mut s, "uml.attribute.add", json!({ "class": order, "name": "x", "type": ty, "default": typed }), "default", &[typed, form]);
    }
    let long = "x".repeat(archforge_uml::values::MAX_TEXT + 1);
    refused(&mut s, "uml.attribute.add", json!({ "class": order, "name": "x", "type": "String", "default": long }), "default", &["at most 1000"]);
}

#[test]
fn a_type_change_the_default_does_not_fit_is_refused_naming_the_default() {
    let mut s = session();
    let (_, _, _, order, status) = shop(&mut s);
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "size", "type": "Integer", "default": "3" }));
    refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": a, "name": "size", "type": "Boolean", "default": "3" }),
        "type",
        &["\"3\"", "Boolean", "true or false", "before changing the type"],
    );
    refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": a, "name": "size", "type": status, "default": "3" }),
        "type",
        &["\"3\"", "Status", "Placed, Paid"],
    );
    refused(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": "Boolean" }), "type", &["\"3\"", "Boolean"]);
    assert_eq!(row(&s, &a), "+ size : Integer = 3", "kept");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "name": "size", "type": "Real", "default": "3" }));
    let value = s.doc().get(obj(&s, &a), archforge_uml::property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(s.doc().class_of(value).unwrap(), archforge_uml::LITERAL_REAL);
    refused(&mut s, "uml.attribute.set", json!({ "attribute": a, "name": "size", "type": "Real", "default": "big" }), "default", &["\"big\""]);
}

#[test]
fn a_default_is_typed_as_its_property_and_follows_a_type_change() {
    let mut s = session();
    let (pkg, _, item, order, status) = shop(&mut s);
    let typed = |s: &S, p: &str| {
        let st = s.doc();
        let ty = |o: Obj| st.get(o, archforge_uml::typed_element::TYPE).unwrap().as_ref();
        let d = st.get(obj(s, p), archforge_uml::property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
        (d, ty(d), ty(obj(s, p)))
    };
    let add = |s: &mut S, ty: &str, default: &str| {
        round_trip(s, "uml.attribute.add", json!({ "class": order, "name": format!("a{}", default.len()), "type": ty, "default": default }))
    };
    for (ty, default) in [("Integer", "1"), ("String", "to do"), (status.as_str(), "Paid"), (item.as_str(), "Item.first()"), ("", "anything")] {
        let a = add(&mut s, ty, default);
        let (_, made, own) = typed(&s, &a);
        assert_eq!(made, own, "{ty} {default}");
        assert_eq!(made.is_some(), !ty.is_empty(), "{ty} {default}");
    }
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "owner", "default": "Item.first()" }));
    let (kept, ..) = typed(&s, &a);
    for ty in [item.as_str(), order.as_str()] {
        round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": ty }));
        assert_eq!(typed(&s, &a), (kept, Some(obj(&s, ty)), Some(obj(&s, ty))), "the same default, retyped");
    }
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": "Integer", "default": "3" }));
    let (_, made, own) = typed(&s, &a);
    assert_eq!(made, own, "a new default under the new type");
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let cart = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Cart" }));
    let assoc = run(&mut s, "uml.association.add", json!({ "from": order, "to": product }));
    round_trip(&mut s, "uml.association.set-end", json!({ "association": assoc, "end": 1, "default": "none" }));
    let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, &assoc)).unwrap()[1];
    let end = s.doc().uuid(end).unwrap().to_string();
    let (kept, ..) = typed(&s, &end);
    assert_eq!(typed(&s, &end), (kept, Some(obj(&s, &product)), Some(obj(&s, &product))));
    round_trip(&mut s, "uml.relationship.reconnect", json!({ "relationship": assoc, "end": "target", "class": cart }));
    assert_eq!(typed(&s, &end), (kept, Some(obj(&s, &cart)), Some(obj(&s, &cart))), "the same default, retyped");
    let nary = run(&mut s, "uml.association.add-nary", json!({ "classes": [order, item, product] }));
    round_trip(&mut s, "uml.association.set-end", json!({ "association": nary, "end": 2, "default": "none" }));
    let third = archforge_uml::nary::ends(s.doc(), obj(&s, &nary))[2];
    let third = s.doc().uuid(third).unwrap().to_string();
    let (kept, ..) = typed(&s, &third);
    round_trip(&mut s, "uml.association.reconnect-end", json!({ "association": nary, "end": 2, "class": cart }));
    assert_eq!(typed(&s, &third), (kept, Some(obj(&s, &cart)), Some(obj(&s, &cart))), "the same default, retyped");
}

#[test]
fn a_string_default_kept_across_a_type_change_keeps_its_quotes_as_they_are() {
    let mut s = session();
    let (_, _, item, order, _) = shop(&mut s);
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "label", "type": "String", "default": "Don \\\"x\\\"" }));
    let kept = |s: &S| archforge_uml::modifiers::default_text(s.doc(), obj(s, &a));
    assert_eq!(kept(&s), "Don \\\"x\\\"", "shown escaped");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": item }));
    assert_eq!(kept(&s), "Don \"x\"", "left out, an opaque expression of the String's own text");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": "String" }));
    assert_eq!(kept(&s), "Don \\\"x\\\"", "back to the same String");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "type": item, "default": "Don \\\"x\\\"" }));
    assert_eq!(kept(&s), "Don \\\"x\\\"", "typed with the new type, the text as typed");
    let b = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "tag", "type": "String", "default": "label" }));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": b, "type": item, "default": " label " }));
    assert_eq!(archforge_uml::modifiers::default_text(s.doc(), obj(&s, &b)), " label ");
    let most = format!("{}\\\"", "a".repeat(archforge_uml::values::MAX_TEXT - 1));
    let c = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "long", "type": "String", "default": most }));
    let shown = archforge_uml::modifiers::default_text(s.doc(), obj(&s, &c));
    assert_eq!((shown.chars().count(), &shown), (archforge_uml::values::MAX_TEXT + 1, &most));
    run(&mut s, "uml.attribute.set", json!({ "attribute": c, "default": shown }));
    assert_eq!(archforge_uml::modifiers::default_text(s.doc(), obj(&s, &c)), most, "sent back unchanged, accepted");
    refused(&mut s, "uml.attribute.set", json!({ "attribute": c, "default": format!("a{most}") }), "default", &["longer than 1000"]);
}

fn with_null_default(s: &S, p: &str) -> S {
    let (tables, junctions) = tables();
    let mut st = store(1 << 40);
    archforge_mof::rows::restore(&mut st, &archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let p = st.by_uuid(Uuid::parse(p).unwrap()).unwrap();
    archforge_uml::modifiers::set_default(&mut st, p, Some(&archforge_uml::values::Value::Null)).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

#[test]
fn a_null_default_a_file_holds_survives_the_edits_that_type_none() {
    let mut s = session();
    let (_, _, item, order, _) = shop(&mut s);
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "note", "type": "String" }));
    let mut s = with_null_default(&s, &a);
    let held = |s: &S, p: &str| {
        let v = s.doc().get(obj(s, p), archforge_uml::property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
        (v, s.doc().class_of(v).unwrap(), s.doc().get(v, archforge_uml::typed_element::TYPE).unwrap().as_ref())
    };
    let (null, class, _) = held(&s, &a);
    assert_eq!((class, row(&s, &a)), (archforge_uml::LITERAL_NULL, "+ note : String".to_string()));
    assert_eq!(read(&mut s, &order, &a)["default"], Json::Null);
    for p in
        [json!({ "name": "memo" }), json!({ "default": "", "name": "remark" }), json!({ "type": "Integer" }), json!({ "type": item, "default": "" })]
    {
        let mut p = p;
        p["attribute"] = json!(a);
        round_trip(&mut s, "uml.attribute.set", p.clone());
        assert_eq!((held(&s, &a).0, held(&s, &a).1), (null, archforge_uml::LITERAL_NULL), "{p}");
    }
    assert_eq!(held(&s, &a).2, Some(obj(&s, &item)), "typed as its property is");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": a, "default": "null" }));
    assert_eq!((held(&s, &a).1, row(&s, &a).as_str()), (archforge_uml::OPAQUE_EXPRESSION, "+ remark : Item = null"), "the text typed");

    let assoc = run(&mut s, "uml.association.add", json!({ "from": order, "to": item }));
    let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, &assoc)).unwrap()[1];
    let end = s.doc().uuid(end).unwrap().to_string();
    let mut s = with_null_default(&s, &end);
    let (null, ..) = held(&s, &end);
    for p in [json!({ "role": "items" }), json!({ "role": "lines", "default": "" })] {
        let mut p = p;
        p["association"] = json!(assoc);
        p["end"] = json!(1);
        round_trip(&mut s, "uml.association.set-end", p.clone());
        assert_eq!(held(&s, &end).0, null, "{p}");
    }
}

#[test]
fn a_default_refused_carries_its_reason_typed() {
    use archforge_engine::{DefaultKind, Reason, WholeLimit};
    let mut s = session();
    let (_, _, _, order, status) = shop(&mut s);
    let mut check = |p: Json, key: &str, reason: Reason, english: &str| {
        refused(&mut s, "uml.attribute.add", p.clone(), key, &[english]);
        assert_eq!(typed(&mut s, "uml.attribute.add", &p), (Some(key.to_string()), Some(reason)), "{p}");
    };
    let add = |ty: &str, default: &str| json!({ "class": order, "name": "x", "type": ty, "default": default });
    for (ty, value, kind, english) in [
        ("Integer", "1.5", DefaultKind::Integer, "the default value \"1.5\" does not read: an Integer's default is a whole number"),
        ("Real", "inf", DefaultKind::Real, "a Real's default is a number"),
        ("Boolean", "yes", DefaultKind::Boolean, "a Boolean's default is true or false"),
        ("UnlimitedNatural", "-1", DefaultKind::UnlimitedNatural, "an UnlimitedNatural's default is a whole number of 0 or more"),
        (status.as_str(), "Shipped", DefaultKind::Literal("Status".into()), "one of its literals: Placed, Paid"),
    ] {
        check(add(ty, value), "default", Reason::DefaultUnread { value: value.into(), kind }, english);
    }
    for (ty, value, limit, english) in [
        ("Integer", "9223372036854775808", WholeLimit::IntegerMax { max: i64::MAX }, "larger than the largest Integer, 9223372036854775807"),
        ("Integer", "-9223372036854775809", WholeLimit::IntegerMin { min: i64::MIN }, "smaller than the smallest Integer, -9223372036854775808"),
        (
            "UnlimitedNatural",
            "9223372036854775808",
            WholeLimit::UnlimitedNaturalMax { max: i64::MAX },
            "largest UnlimitedNatural, 9223372036854775807",
        ),
    ] {
        check(add(ty, value), "default", Reason::DefaultPastLimit { value: value.into(), limit }, english);
    }
    let long = "x".repeat(archforge_uml::values::MAX_TEXT + 1);
    check(add("String", &long), "default", Reason::DefaultTooLong { max: 1000 }, "longer than 1000 characters; a default is at most 1000");
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "size", "type": "Integer", "default": " 3" }));
    let unfit = Some(Reason::DefaultUnfit { value: "3".into(), ty: Some("Boolean".into()) });
    for p in [json!({ "attribute": a, "type": "Boolean", "default": " 3" }), json!({ "attribute": a, "type": "Boolean" })] {
        refused(&mut s, "uml.attribute.set", p.clone(), "type", &["the default value \"3\" does not fit Boolean: a Boolean's default"]);
        assert_eq!(typed(&mut s, "uml.attribute.set", &p), (Some("type".into()), unfit.clone()), "{p}");
    }
}

#[test]
fn a_literal_that_goes_takes_its_defaults_along() {
    let mut s = session();
    let (_, _, _, order, status) = shop(&mut s);
    let a = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "status", "type": status, "default": "Paid" }));
    let paid = s.doc().list(obj(&s, &status), archforge_uml::enumeration::OWNED_LITERAL).unwrap()[1].as_ref().unwrap();
    let paid = s.doc().uuid(paid).unwrap().to_string();
    round_trip(&mut s, "element.remove", json!({ "ids": [paid] }));
    assert_eq!(row(&s, &a), "+ status : Status");
    run(&mut s, "uml.attribute.set", json!({ "attribute": a, "name": "status", "type": status, "default": "Placed" }));
    round_trip(&mut s, "element.remove", json!({ "ids": [status] }));
    assert_eq!(row(&s, &a), "+ status");
}

#[test]
fn subsets_and_redefines_on_attributes_take_only_valid_targets() {
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let other = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Other" }));
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
    let label = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "label", "type": "String", "multiplicity": "0..2" }));
    let one = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "one", "type": order }));
    let all = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "all", "type": item, "multiplicity": "*" }));
    let elsewhere = run(&mut s, "uml.attribute.add", json!({ "class": other, "name": "away", "type": item, "multiplicity": "*" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": order, "multiplicity": "0..*" }));
    let base = |extra: Json| {
        let mut p = json!({ "attribute": lines, "name": "lines", "type": order, "multiplicity": "0..*" });
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    let st = s.doc();
    let shape = archforge_uml::modifiers::Shape::of(st, obj(&s, &lines));
    let names = |v: Vec<Obj>| v.into_iter().map(|o| archforge_core::name_of(st, o)).collect::<Vec<_>>();
    assert_eq!(names(archforge_uml::modifiers::subsets_candidates(st, &shape)), ["all", "parts"]);
    assert_eq!(names(archforge_uml::modifiers::redefines_candidates(st, &shape)), ["parts"]);
    round_trip(&mut s, "uml.attribute.set", base(json!({ "subsets": [all, parts] })));
    assert_eq!(row(&s, &lines), "+ lines : Order [*] {subsets all, subsets parts}");
    round_trip(&mut s, "uml.attribute.set", base(json!({ "subsets": [], "redefines": [parts] })));
    assert_eq!(row(&s, &lines), "+ lines : Order [*] {redefines parts}");
    let got = read(&mut s, &order, &lines);
    assert_eq!(got["redefines"][0]["id"], json!(parts));
    round_trip(&mut s, "uml.attribute.set", base(json!({ "subsets": [], "redefines": [] })));
    assert_eq!(row(&s, &lines), "+ lines : Order [*]");
    for (key, target, why) in [
        ("subsets", &elsewhere, "is not a property of this property's classifier"),
        ("subsets", &label, "type this property's type does not conform to"),
        ("subsets", &one, "allows fewer values"),
        ("subsets", &lines, "is the property itself"),
        ("redefines", &all, "is not a property of a classifier this property's classifier specializes"),
        ("redefines", &one, "multiplicity"),
    ] {
        refused(&mut s, "uml.attribute.set", base(json!({ key: [target] })), key, &[target.as_str(), why]);
    }
    refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": lines, "name": "PARTS", "type": order, "multiplicity": "*", "subsets": [parts] }),
        "subsets",
        &[parts.as_str(), "this property's name"],
    );
    refused(&mut s, "uml.attribute.set", base(json!({ "subsets": [order] })), "subsets", &[order.as_str(), "is not a property"]);
    refused(&mut s, "uml.attribute.set", base(json!({ "subsets": ["nope"] })), "subsets", &["nope"]);
    refused(&mut s, "uml.attribute.set", base(json!({ "subsets": [all, all] })), "subsets", &["twice"]);
    refused(&mut s, "uml.attribute.set", base(json!({ "subsets": [7] })), "subsets", &["7"]);
    let many: Vec<String> = (0..33).map(|_| all.clone()).collect();
    refused(&mut s, "uml.attribute.set", base(json!({ "subsets": many })), "subsets", &["at most 32"]);
    run(&mut s, "uml.attribute.set", json!({ "attribute": lines, "name": "lines", "type": "String", "multiplicity": "0..1", "subsets": [label] }));
    for p in [json!({ "attribute": lines, "multiplicity": "*", "subsets": [label] }), json!({ "attribute": lines, "multiplicity": "*" })] {
        let e = refused(&mut s, "uml.attribute.set", p, "subsets", &[label.as_str(), "allows fewer values", "it may subset: "]);
        assert!(!e.contains("label (Item)"), "label is not among the accepted: {e}");
    }
    run(&mut s, "uml.attribute.set", json!({ "attribute": label, "multiplicity": "0" }));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": lines, "name": "rows" }));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": lines, "subsets": [label], "read_only": true }));
    run(&mut s, "uml.attribute.set", json!({ "attribute": lines, "subsets": [] }));
    refused(&mut s, "uml.attribute.set", json!({ "attribute": lines, "subsets": [label] }), "subsets", &[label.as_str(), "allows fewer values"]);
    let more = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "more", "type": item, "multiplicity": "*", "subsets": [all] }));
    refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": all, "subsets": [more] }),
        "subsets",
        &[more.as_str(), "subsets this property already"],
    );
    let most = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "most", "type": item, "multiplicity": "*", "subsets": [more] }));
    refused(&mut s, "uml.attribute.set", json!({ "attribute": all, "subsets": [most] }), "subsets", &[most.as_str(), "through others"]);
    refused(&mut s, "uml.attribute.set", json!({ "attribute": all, "subsets": [{ "id": parts, "kind": "x" }] }), "subsets", &["kind", "id and name"]);
}

#[test]
fn a_target_list_refused_carries_its_reason_typed() {
    use archforge_engine::{EngineError, Reason};
    let mut s = session();
    let (_, _, item, order, _) = shop(&mut s);
    let all = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "all", "type": item, "multiplicity": "*" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": item, "multiplicity": "*" }));
    for (key, kind) in [("subsets", "subsetted property"), ("redefines", "redefined property")] {
        let check = |s: &mut S, list: Json, reason: Reason, english: &str| {
            let p = json!({ "attribute": lines, key: list });
            let e = refused(s, "uml.attribute.set", p.clone(), key, &[english]);
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.attribute.set", &p) else { panic!("{p} is refused") };
            assert_eq!(error.reason, Some(reason), "{e}");
        };
        check(&mut s, json!(vec![&all; 33]), Reason::TooMany { kind, max: 32 }, "33 ids; a property names at most 32 here");
        let key_of = |k: &str| Reason::NotAnItemKey { key: k.into() };
        check(&mut s, json!([{ "id": all, "kind": "x" }]), key_of("kind"), "kind is not a key of a property here; an object holds id and name");
        check(&mut s, json!([{ "id": all, "k".repeat(50): 1 }]), key_of(&"k".repeat(40)), "is not a key of a property here");
        check(&mut s, json!([7]), Reason::IdsExpected { kind }, "7 is not a property's id; the list holds ids as text");
        check(&mut s, json!([{ "name": "all" }]), Reason::IdsExpected { kind }, "is not a property's id");
        check(&mut s, json!(["nope"]), Reason::NoElement { id: "nope".into() }, "there is no element nope; the list holds ids of attributes");
        check(&mut s, json!([""]), Reason::IdEmpty { kind }, "an item gives no id; the list holds ids of attributes");
        check(&mut s, json!([all, { "id": "", "name": "all" }]), Reason::IdEmpty { kind }, "an item gives no id");
        check(&mut s, json!([all, all]), Reason::NamedTwice { kind, name: all.clone() }, "is named twice; name each property once");
    }
    let e = refused(&mut s, "uml.attribute.set", json!({ "attribute": lines, "subsets": vec![&all; 32] }), "subsets", &["named twice"]);
    assert!(!e.contains("at most"), "{e}");
}

#[test]
fn every_target_rule_broken_carries_its_reason_typed() {
    use archforge_engine::{Reason, TargetRule as R};
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let attribute = |s: &mut S, class: &str, name: &str, ty: &str, many: &str| {
        run(s, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": many }))
    };
    let label = attribute(&mut s, &item, "label", "String", "*");
    let one = attribute(&mut s, &item, "one", &order, "1");
    let all = attribute(&mut s, &order, "all", &item, "*");
    let away = attribute(&mut s, &product, "away", &item, "*");
    let lines = attribute(&mut s, &order, "lines", &order, "*");
    let goods = attribute(&mut s, &order, "goods", &product, "*");
    let more = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "more", "type": item, "multiplicity": "*", "subsets": [all] }));
    let kept = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "kept", "type": item, "multiplicity": "*", "leaf": true }));
    let held = run(&mut s, "uml.association.add", json!({ "from": item, "to": product, "kind": "composition" }));
    run(&mut s, "uml.association.set-end", json!({ "association": held, "end": 0, "multiplicity": "1", "navigable": false }));
    let set_end = json!({ "association": held, "end": 1, "role": "products", "multiplicity": "*", "aggregation": "composite" });
    run(&mut s, "uml.association.set-end", set_end);
    let bare = run(&mut s, "uml.association.add", json!({ "from": item, "to": product }));
    let [products, unnamed] = [&held, &bare].map(|a| {
        let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, a)).unwrap()[1];
        s.doc().uuid(end).unwrap().to_string()
    });
    for (property, key, target, name, rule, english) in [
        (&lines, "subsets", &order, "Order", R::NotAProperty, "is not a property; an attribute or an association's end is"),
        (&lines, "redefines", &lines, "lines", R::Itself, "is the property itself; a property redefines another"),
        (&lines, "subsets", &unnamed, "", R::Unnamed, "has no name, so the braces could not name it"),
        (&lines, "subsets", &away, "away", R::OutOfReach, "it may subset: all (Order)"),
        (&lines, "redefines", &all, "all", R::OutOfReach, "is not a property of a classifier this property's classifier specializes"),
        (&lines, "subsets", &label, "label", R::Type, "has a type this property's type does not conform to"),
        (&lines, "subsets", &one, "one", R::Upper, "allows fewer values than this property"),
        (&lines, "redefines", &one, "one", R::Multiplicity, "has a multiplicity this property's lower and upper bounds"),
        (&all, "subsets", &more, "more", R::Cycle, "subsets this property already"),
        (&goods, "redefines", &products, "products", R::Composite, "is composite and this property is not"),
        (&lines, "redefines", &kept, "kept", R::Leaf, "is leaf (isLeaf), so nothing may redefine it"),
    ] {
        let p = json!({ "attribute": property, key: [target] });
        refused(&mut s, "uml.attribute.set", p.clone(), key, &[target.as_str(), english]);
        let reason = Reason::TargetBreaks { name: name.into(), rule, redefining: key == "redefines" };
        assert_eq!(typed(&mut s, "uml.attribute.set", &p), (Some(key.to_string()), Some(reason)), "{p}");
    }
    let p = json!({ "attribute": lines, "name": "LABEL", "subsets": [label] });
    refused(&mut s, "uml.attribute.set", p.clone(), "subsets", &["has this property's name"]);
    let same = Reason::TargetBreaks { name: "label".into(), rule: R::SameName, redefining: false };
    assert_eq!(typed(&mut s, "uml.attribute.set", &p).1, Some(same));
}

#[test]
fn a_type_or_aggregation_change_that_breaks_a_kept_target_is_refused() {
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": order, "multiplicity": "*", "subsets": [parts] }));
    refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": lines, "type": "String" }),
        "subsets",
        &[parts.as_str(), "does not conform", "it may subset: "],
    );
    assert_eq!(row(&s, &lines), "+ lines : Order [*] {subsets parts}");
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let held = run(&mut s, "uml.association.add", json!({ "from": item, "to": product, "kind": "composition" }));
    run(&mut s, "uml.association.set-end", json!({ "association": held, "end": 0, "multiplicity": "1", "navigable": false }));
    run(&mut s, "uml.association.set-end", json!({ "association": held, "end": 1, "role": "products", "multiplicity": "1..*" }));
    let products = s.doc().uuid(archforge_uml::figures::member_ends(s.doc(), obj(&s, &held)).unwrap()[1]).unwrap().to_string();
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": product, "kind": "composition" }));
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 0, "multiplicity": "1", "navigable": false }));
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "goods", "multiplicity": "1..*", "redefines": [products] }));
    refused(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "aggregation": "none" }),
        "redefines",
        &[products.as_str(), "composite"],
    );
    refused(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "multiplicity": "*" }),
        "redefines",
        &[products.as_str(), "lie within"],
    );
}

#[test]
fn a_target_refusal_lists_at_most_twelve_choices_and_how_many_more() {
    let mut s = session();
    let (_, _, item, order, _) = shop(&mut s);
    for i in 0..15 {
        run(&mut s, "uml.attribute.add", json!({ "class": item, "name": format!("p{i:02}"), "type": item, "multiplicity": "*" }));
    }
    let short = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "few", "type": item, "multiplicity": "0..1" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": order, "multiplicity": "*" }));
    let e = refused(
        &mut s,
        "uml.attribute.set",
        json!({ "attribute": lines, "subsets": [short] }),
        "subsets",
        &["it may subset: p00 (Item), p01 (Item)", "p11 (Item) and 3 more"],
    );
    assert!(!e.contains("p12 (Item)"), "{e}");
}

#[test]
fn subsets_and_redefines_on_association_ends_take_the_other_end_s_properties() {
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let all = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "all", "type": product, "multiplicity": "*" }));
    let held = run(&mut s, "uml.association.add", json!({ "from": item, "to": product, "kind": "composition" }));
    run(&mut s, "uml.association.set-end", json!({ "association": held, "end": 0, "multiplicity": "1", "navigable": false }));
    run(
        &mut s,
        "uml.association.set-end",
        json!({ "association": held, "end": 1, "role": "products", "multiplicity": "*", "aggregation": "composite" }),
    );
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": product }));
    let set = |extra: Json| {
        let mut p = json!({ "association": a, "end": 1, "role": "items", "multiplicity": "0..*" });
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    let products = {
        let st = s.doc();
        let e = archforge_uml::figures::member_ends(st, obj(&s, &held)).unwrap()[1];
        st.uuid(e).unwrap().to_string()
    };
    let end = {
        let st = s.doc();
        archforge_uml::figures::member_ends(st, obj(&s, &a)).unwrap()[1]
    };
    let st = s.doc();
    let shape = archforge_uml::modifiers::Shape::of(st, end);
    assert_eq!(shape.context, [obj(&s, &order)], "its context is the class at the other end");
    round_trip(&mut s, "uml.association.set-end", set(json!({ "subsets": [all], "derived": true, "default": "none", "ordered": true })));
    let line = archforge_uml::figures::line(s.doc(), obj(&s, &a)).unwrap();
    assert_eq!((line.ends[1].role.as_deref(), line.ends[1].text.as_deref()), (Some("/items"), Some("* = none {ordered, subsets all}")));
    assert_eq!(archforge_uml::figures::slot_text(s.doc(), obj(&s, &a), "to_end"), "* = none {ordered, subsets all}");
    assert_eq!(archforge_uml::figures::slot_text(s.doc(), obj(&s, &a), "to_role"), "/items", "the role read alone, derived");
    refused(&mut s, "uml.association.set-end", set(json!({ "redefines": [products] })), "redefines", &[products.as_str(), "composite"]);
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 0, "multiplicity": "1", "navigable": false }));
    round_trip(
        &mut s,
        "uml.association.set-end",
        set(json!({
            "redefines": [products], "aggregation": "composite", "static": true, "read_only": true,
            "subsets": [], "default": "", "derived": false, "ordered": false,
        })),
    );
    let got = s.execute("uml.relationship.list", &json!({ "class": order })).unwrap().value;
    let e = got["relationships"].as_array().unwrap().iter().find(|r| r["id"] == a).unwrap()["ends"][1].clone();
    assert_eq!((e["redefines"][0]["name"].as_str(), e["static"].as_bool(), e["read_only"].as_bool()), (Some("products"), Some(true), Some(true)));
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "* {readOnly, redefines products}");
    let sku = run(&mut s, "uml.attribute.add", json!({ "class": product, "name": "sku", "type": "String" }));
    refused(&mut s, "uml.association.set-end", set(json!({ "subsets": [sku] })), "subsets", &[sku.as_str(), "not a property"]);
    round_trip(&mut s, "uml.association.set-end", set(json!({ "redefines": [], "read_only": false })));
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "*");
}

#[test]
fn a_leaf_property_is_never_redefined_and_one_redefined_is_not_made_leaf() {
    let mut s = session();
    let (_, _, item, order, _) = shop(&mut s);
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "total", "type": "Real" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": order, "multiplicity": "*" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": item }));
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "items", "multiplicity": "*" }));
    let before = snapshot(&s);
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": parts, "leaf": true, "read_only": true }));
    assert_eq!(row(&s, &parts), "+ parts : Item [*] {leaf, readOnly}");
    assert_eq!(read(&mut s, &item, &parts)["leaf"], json!(true));
    assert_eq!(read(&mut s, &item, &total)["leaf"], json!(false));
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": parts, "name": "parts", "read_only": false }));
    assert_eq!(row(&s, &parts), "+ parts : Item [*] {leaf}");
    refused(&mut s, "uml.attribute.set", json!({ "attribute": lines, "redefines": [parts] }), "redefines", &[parts.as_str(), "is leaf"]);
    refused(
        &mut s,
        "uml.attribute.add",
        json!({ "class": order, "name": "more", "type": order, "multiplicity": "*", "redefines": [parts] }),
        "redefines",
        &[parts.as_str(), "is leaf"],
    );
    {
        let st = s.doc();
        let shape = archforge_uml::modifiers::Shape::of(st, obj(&s, &lines));
        assert!(archforge_uml::modifiers::redefines_candidates(st, &shape).is_empty());
        assert_eq!(archforge_uml::modifiers::redefines_leaf(st, &shape), [obj(&s, &parts)]);
        assert_eq!(archforge_uml::modifiers::redefines_problem(st, &shape, obj(&s, &parts)), Some(archforge_uml::modifiers::TargetProblem::Leaf));
        assert!(archforge_uml::modifiers::subsets_candidates(st, &shape).contains(&obj(&s, &parts)));
    }
    refused(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "redefines": [parts] }),
        "redefines",
        &[parts.as_str(), "is leaf"],
    );
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": parts, "leaf": false }));
    assert_eq!(snapshot(&s), before, "cleared, the model is as it was");
    round_trip(&mut s, "uml.attribute.set", json!({ "attribute": lines, "redefines": [parts] }));
    let e =
        refused(&mut s, "uml.attribute.set", json!({ "attribute": parts, "leaf": true }), "leaf", &[lines.as_str(), "Order::lines", "redefined by"]);
    assert!(e.contains(&parts), "{e}");
    let Err(archforge_engine::EngineError::Failed { error, .. }) = s.execute("uml.attribute.set", &json!({ "attribute": parts, "leaf": true }))
    else {
        panic!("refused")
    };
    assert_eq!(error.reason, Some(archforge_engine::Reason::Redefined(["Order::lines".to_string()].into())));
    assert_eq!(archforge_uml::relations::redefiners(s.doc(), obj(&s, &parts)), [obj(&s, &lines)]);
    assert!(archforge_uml::relations::leaf_problem(s.doc(), obj(&s, &total)).is_none());
    round_trip(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "leaf": true }));
    let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, &a)).unwrap()[1];
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "* {leaf}");
    run(&mut s, "uml.attribute.set", json!({ "attribute": total, "leaf": true }));
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved);
    let total_back = back.by_uuid(Uuid::parse(&total).unwrap()).unwrap();
    assert!(archforge_uml::relations::is_leaf(&back, total_back), "reopened leaf");
    assert_eq!(archforge_uml::figures::attribute_text(&back, total_back), "+ total : Real {leaf}");
}

#[test]
fn modifiers_come_back_from_their_rows_identical() {
    let mut s = session();
    let (pkg, _, item, order, status) = shop(&mut s);
    let product = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Product" }));
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
    let mut made = Vec::new();
    for (name, ty, default) in [
        ("a", "Integer", "1"),
        ("b", "Real", "0.25"),
        ("c", "Boolean", "false"),
        ("d", "UnlimitedNatural", "*"),
        ("e", "String", "x y"),
        ("f", status.as_str(), "Paid"),
        ("g", product.as_str(), "new Product()"),
    ] {
        made.push(run(&mut s, "uml.attribute.add", json!({ "class": order, "name": name, "type": ty, "default": default, "multiplicity": "*", "derived": true, "read_only": true, "ordered": true, "unique": false })));
    }
    let lines = run(
        &mut s,
        "uml.attribute.add",
        json!({ "class": order, "name": "lines", "type": order, "multiplicity": "*", "subsets": [parts], "redefines": [parts] }),
    );
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": product }));
    run(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "role": "items", "multiplicity": "*", "default": "none", "static": true, "unique": false }),
    );
    let (tables, junctions) = tables();
    let saved = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 20);
    archforge_mof::rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(archforge_mof::rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    for id in made.iter().chain([&lines]) {
        let o = back.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        assert_eq!(archforge_uml::figures::attribute_text(&back, o), row(&s, id), "{id}");
    }
    let end = archforge_uml::figures::member_ends(&back, back.by_uuid(Uuid::parse(&a).unwrap()).unwrap()).unwrap()[1];
    assert_eq!(archforge_uml::figures::end_text(&back, end), "* = none {nonunique}");
}

#[test]
fn the_sweep_over_modifiers_breaks_nothing() {
    let mut s = session();
    let (pkg, d, item, order, status) = shop(&mut s);
    let parts = run(&mut s, "uml.attribute.add", json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
    let st = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "status", "type": status, "default": "Paid", "subsets": [] }));
    let lines = run(
        &mut s,
        "uml.attribute.add",
        json!({ "class": order, "name": "lines", "type": order, "multiplicity": "*", "subsets": [parts], "derived": true }),
    );
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": item }));
    run(
        &mut s,
        "uml.association.set-end",
        json!({ "association": a, "end": 1, "role": "items", "multiplicity": "*", "default": "none", "subsets": [parts] }),
    );
    let ids = [
        pkg.as_str(),
        d.as_str(),
        item.as_str(),
        order.as_str(),
        status.as_str(),
        parts.as_str(),
        st.as_str(),
        lines.as_str(),
        a.as_str(),
        "not-an-id",
    ];
    let calls = sweep_with(&mut s, &ids, |st| format!("{:?}", archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap())).unwrap();
    assert!(calls > 100, "{calls}");
}

#[test]
fn a_reconnection_drops_what_an_end_no_longer_subsets_and_a_role_edit_still_works() {
    let mut s = session();
    let (pkg, _, item, order, _) = shop(&mut s);
    let customer = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Customer" }));
    let lines = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": item, "multiplicity": "*" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": item }));
    run(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "items", "multiplicity": "*", "subsets": [lines] }));
    let end = archforge_uml::figures::member_ends(s.doc(), obj(&s, &a)).unwrap()[1];
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "* {subsets lines}");
    let before = snapshot(&s);
    let out = s.execute("uml.relationship.reconnect", &json!({ "relationship": a, "end": "source", "class": customer })).unwrap();
    let dropped = out.value["dropped"].as_array().cloned().unwrap_or_default();
    assert_eq!(dropped.len(), 1, "{dropped:?}");
    assert_eq!(
        (dropped[0]["list"].as_str(), dropped[0]["name"].as_str(), dropped[0]["id"].as_str()),
        (Some("subsets"), Some("lines"), Some(lines.as_str()))
    );
    assert_eq!(archforge_uml::figures::end_text(s.doc(), end), "*", "dropped in the same step");
    let after = snapshot(&s);
    s.undo().unwrap();
    assert_eq!(snapshot(&s), before, "one undo step brings the line and its subsets back");
    s.redo().unwrap();
    assert_eq!(snapshot(&s), after);
    round_trip(&mut s, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "goods" }));
    let out = s.execute("uml.relationship.reconnect", &json!({ "relationship": a, "end": "source", "class": order })).unwrap();
    assert_eq!(out.value["dropped"], json!([]));
}
