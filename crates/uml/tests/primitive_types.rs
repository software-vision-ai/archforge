#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::{ALONE, PRIMITIVE_TYPE, STRUCTURE_DIAGRAM, registry};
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

fn card(s: &S, element: &str, d: &str) -> archforge_diagram::figure::Card {
    let st = s.doc();
    archforge_diagram::Notation::card(&archforge_uml::UmlNotation, st, obj(st, element), obj(st, d)).unwrap()
}

fn rows_of(card: &archforge_diagram::figure::Card) -> Vec<Vec<String>> {
    card.compartments.iter().map(|c| c.iter().map(|r| r.text.clone()).collect()).collect()
}

fn primitives_named(st: &Store, name: &str) -> Vec<Obj> {
    st.alive().filter(|o| st.class_of(*o).ok() == Some(PRIMITIVE_TYPE) && archforge_core::name_of(st, *o) == name).collect()
}

fn built_in(s: &S, name: &str) -> String {
    let st = s.doc();
    let t = st
        .alive()
        .find(|o| archforge_uml::members::is_built_in(st, *o) && archforge_core::name_of(st, *o) == name)
        .unwrap_or_else(|| panic!("{name} is made in Types when first used"));
    st.uuid(t).unwrap().to_string()
}

fn type_of(s: &mut S, class: &str, attribute: &str) -> Json {
    let got = s.execute("uml.class.get", &json!({ "class": class })).unwrap().value;
    got["attributes"].as_array().unwrap().iter().find(|a| a["name"] == attribute).map(|a| a["type"].clone()).unwrap_or(Json::Null)
}

#[test]
fn a_primitive_type_is_added_renamed_moved_and_removed_each_one_step_its_name_free_among_the_classifiers() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "billing" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let payable = run(&mut s, "uml.interface.add", json!({ "package": sales, "name": "Payable" }));
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": sales, "name": "OrderStatus" }));
    let money = run(&mut s, "uml.data-type.add", json!({ "package": sales, "name": "Money" }));
    let before = picture(s.doc());
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": sales, "name": "Sku" }));
    let st = s.doc();
    assert_eq!(st.class_of(obj(st, &sku)).unwrap(), PRIMITIVE_TYPE, "a PrimitiveType, not a data type");
    assert_eq!(s.view().selection, vec![obj(st, &sku)], "the new primitive type is selected");
    assert!(!archforge_uml::members::is_built_in(st, obj(st, &sku)), "the model's own, no built-in type");
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "one undo step");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after);
    let st = s.doc();
    assert_eq!(
        archforge_uml::commands::classifiers(st, obj(st, &sales)),
        vec![obj(st, &order), obj(st, &payable), obj(st, &status), obj(st, &money), obj(st, &sku)],
        "a classifier of its package, in its order"
    );
    assert_eq!(archforge_uml::commands::primitive_types(st, obj(st, &sales)), vec![obj(st, &sku)]);
    assert_eq!(archforge_uml::commands::data_types(st, obj(st, &sales)), vec![obj(st, &money)]);
    let listed = s.execute("uml.primitive-type.list", &json!({ "package": sales })).unwrap().value;
    assert_eq!(listed["primitive_types"], json!([{ "id": sku, "name": "Sku", "built_in": false }]));
    let packages = s.execute("uml.package.list", &json!({})).unwrap().value;
    let counted = packages["packages"].as_array().unwrap().iter().find(|p| p["id"] == sales.as_str()).unwrap().clone();
    assert_eq!((counted["data_types"].as_u64(), counted["primitive_types"].as_u64()), (Some(1), Some(1)));
    one_step(&mut s, "uml.primitive-type.rename", json!({ "primitive_type": sku, "name": "ProductCode" }));
    assert_eq!(archforge_core::name_of(s.doc(), obj(s.doc(), &sku)), "ProductCode");
    for (cmd, p, key, why) in [
        ("uml.primitive-type.add", json!({ "package": sales, "name": "order" }), "name", "there is a class named Order already"),
        ("uml.primitive-type.add", json!({ "package": sales, "name": "PAYABLE" }), "name", "there is an interface named Payable already"),
        ("uml.primitive-type.add", json!({ "package": sales, "name": "orderstatus" }), "name", "there is an enumeration named OrderStatus already"),
        ("uml.primitive-type.add", json!({ "package": sales, "name": "MONEY" }), "name", "there is a data type named Money already"),
        ("uml.class.add", json!({ "package": sales, "name": "productcode" }), "name", "there is a primitive type named ProductCode already"),
        ("uml.data-type.add", json!({ "package": sales, "name": "PRODUCTCODE" }), "name", "there is a primitive type named ProductCode already"),
        ("uml.interface.rename", json!({ "interface": payable, "name": "ProductCode" }), "name", "primitive type named ProductCode"),
        ("uml.primitive-type.rename", json!({ "primitive_type": sku, "name": "Order" }), "name", "class named Order"),
        ("uml.primitive-type.add", json!({ "package": sales, "name": "" }), "name", "name"),
        ("uml.primitive-type.add", json!({ "package": order, "name": "X" }), "package", "not a package"),
        ("uml.primitive-type.rename", json!({ "primitive_type": money, "name": "X" }), "primitive_type", "not a primitive type"),
        ("uml.data-type.rename", json!({ "data_type": sku, "name": "X" }), "data_type", "not a data type"),
        ("uml.class.rename", json!({ "class": sku, "name": "X" }), "class", "not a class"),
        ("uml.primitive-type.move", json!({ "primitive_type": sku, "package": order }), "package", "not a package"),
    ] {
        let e = refused(&mut s, cmd, p.clone());
        assert!(e.contains(&format!("key: Some(\"{key}\")")) && e.contains(why), "{cmd} {p}: {e}");
    }
    let clash = run(&mut s, "uml.class.add", json!({ "package": billing, "name": "productCode" }));
    assert!(
        refused(&mut s, "uml.primitive-type.move", json!({ "primitive_type": sku, "package": billing })).contains("class named productCode"),
        "it names the class there"
    );
    run(&mut s, "uml.class.rename", json!({ "class": clash, "name": "Invoice" }));
    one_step(&mut s, "uml.primitive-type.move", json!({ "primitive_type": sku, "package": billing }));
    let st = s.doc();
    assert_eq!(archforge_uml::commands::package_of(st, obj(st, &sku)), Some(obj(st, &billing)));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": billing }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": sku, "x": 0, "y": 0 }));
    let before = picture(s.doc());
    s.execute("element.remove", &json!({ "ids": [sku] })).unwrap();
    let st = s.doc();
    assert!(st.by_uuid(Uuid::parse(&sku).unwrap()).is_none_or(|o| !st.is_alive(o)));
    assert!(st.alive().all(|o| st.class_of(o).ok() != Some(archforge_diagram::NODE)), "its card went with it");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
}

#[test]
fn a_primitive_type_draws_its_name_alone_and_takes_no_member() {
    let mut s = session();
    let pkg = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Sku" }));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": pkg }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": sku, "x": 0, "y": 0 }));
    let st = s.doc();
    let node = st.alive().find(|n| st.class_of(*n).ok() == Some(archforge_diagram::NODE)).unwrap();
    let b = archforge_diagram::grid::bounds_of(st, node);
    assert_eq!((b.width, b.height), archforge_uml::PRIMITIVE_TYPE_SIZE);
    let drawn = card(&s, &sku, &d);
    assert_eq!(drawn.eyebrow, archforge_diagram::figure::Text::said("«primitive»"));
    assert_eq!((&*drawn.title.text(), rows_of(&drawn)), ("Sku", Vec::<Vec<String>>::new()), "no compartment at all");
    assert!(!drawn.slanted && !drawn.elsewhere && drawn.hidden == 0);
    for (cmd, p, members) in [
        ("uml.attribute.add", json!({ "class": sku, "name": "code", "type": "String" }), "attributes"),
        ("uml.operation.add", json!({ "class": sku, "name": "parse" }), "operations"),
    ] {
        let e = refused(&mut s, cmd, p);
        assert!(e.contains("key: Some(\"class\")") && e.contains(&sku), "{cmd}: {e}");
        assert!(
            e.contains(&format!(
                "is a primitive type and keeps no {members}, a primitive type having no members; a class, an interface, a data type or an association class does"
            )),
            "{cmd}: {e}"
        );
    }
    run(&mut s, "uml.enumeration.add", json!({ "package": pkg, "name": "OrderStatus" }));
    let e = refused(&mut s, "uml.literal.add", json!({ "enumeration": sku, "name": "A" }));
    assert!(e.contains(&sku) && e.contains("not an enumeration"), "{e}");
    let got = s.execute("uml.class.get", &json!({ "class": sku })).unwrap().value;
    assert_eq!(
        (got["kind"].as_str(), got["name"].as_str(), got["built_in"].as_bool(), got["attributes"].clone(), got["operations"].clone()),
        (Some("primitive_type"), Some("Sku"), Some(false), json!([]), json!([]))
    );
    let other = run(&mut s, "uml.package.add", json!({ "name": "billing" }));
    let d2 = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": other }));
    run(&mut s, "diagram.place", json!({ "diagram": d2, "element": sku, "x": 0, "y": 0 }));
    let outsider = card(&s, &sku, &d2);
    assert_eq!(outsider.eyebrow, archforge_diagram::figure::Text::Said("«primitive» · {package}", vec![("package", "sales".into())]));
    assert!(outsider.elsewhere);
}

#[test]
fn a_primitive_type_types_members_listed_once_kept_through_a_rename_and_a_move_and_lost_undoably_with_its_removal() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let shared = run(&mut s, "uml.package.add", json!({ "name": "shared" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": sales, "name": "Sku" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "number", "type": "Integer" }));
    let types = s.execute("uml.type.list", &json!({})).unwrap().value;
    let held = types["types"].as_array().unwrap();
    assert_eq!(held.iter().filter(|t| t["id"] == sku.as_str()).count(), 1, "listed once: {types}");
    assert_eq!(held.iter().filter(|t| t["name"] == "Integer").count(), 1, "the built-in type once: {types}");
    one_step(&mut s, "uml.attribute.add", json!({ "class": order, "name": "item", "type": sku }));
    one_step(&mut s, "uml.operation.add", json!({ "class": order, "name": "find", "parameters": [{ "name": "code", "type": sku }], "returns": sku }));
    let typed = |s: &mut S| {
        let got = s.execute("uml.class.get", &json!({ "class": order })).unwrap().value;
        (got["attributes"][1]["type"].clone(), got["operations"][0]["parameters"][0]["type"].clone(), got["operations"][0]["returns"].clone())
    };
    let want = |name: &str| json!({ "id": sku, "name": name });
    assert_eq!(typed(&mut s), (want("Sku"), want("Sku"), want("Sku")));
    run(&mut s, "uml.primitive-type.rename", json!({ "primitive_type": sku, "name": "ProductCode" }));
    run(&mut s, "uml.primitive-type.move", json!({ "primitive_type": sku, "package": shared }));
    assert_eq!(typed(&mut s), (want("ProductCode"), want("ProductCode"), want("ProductCode")));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": sales }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": order, "x": 0, "y": 0 }));
    assert_eq!(
        rows_of(&card(&s, &order, &d)),
        [vec!["+ number : Integer", "+ item : ProductCode"], vec!["+ find(code : ProductCode) : ProductCode"]]
    );
    s.execute("element.remove", &json!({ "ids": [sku] })).unwrap();
    assert_eq!(typed(&mut s), (Json::Null, Json::Null, Json::Null), "untyped once it is gone");
    assert_eq!(rows_of(&card(&s, &order, &d)), [vec!["+ number : Integer", "+ item"], vec!["+ find(code)"]]);
    s.undo().unwrap();
    assert_eq!(typed(&mut s), (want("ProductCode"), want("ProductCode"), want("ProductCode")), "undo types them again");
}

#[test]
fn the_built_in_types_are_made_once_in_types_never_swapped_for_the_model_s_own_and_never_renamed_or_moved() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let own = run(&mut s, "uml.primitive-type.add", json!({ "package": sales, "name": "Integer" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let integer = built_in(&s, "Integer");
    assert_ne!(integer, own, "the built-in name made the built-in type, not the model's own");
    assert_eq!(type_of(&mut s, &order, "count"), json!({ "id": integer, "name": "Integer" }));
    let st = s.doc();
    let types = archforge_uml::commands::package_of(st, obj(st, &integer)).unwrap();
    assert_eq!(archforge_core::name_of(st, types), "Types");
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": "integer" }));
    run(&mut s, "uml.operation.add", json!({ "class": order, "name": "size", "returns": "INTEGER" }));
    assert_eq!(type_of(&mut s, &order, "lines"), json!({ "id": integer, "name": "Integer" }));
    assert_eq!(primitives_named(s.doc(), "Integer").len(), 2, "the built-in one and the model's own, no more");
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "code", "type": own }));
    assert_eq!(type_of(&mut s, &order, "code"), json!({ "id": own, "name": "Integer" }));
    let listed = s.execute("uml.type.list", &json!({})).unwrap().value;
    let named: Vec<&Json> = listed["types"].as_array().unwrap().iter().filter(|t| t["name"] == "Integer").collect();
    assert_eq!(named.len(), 2, "{listed}");
    let types_id = s.doc().uuid(types).unwrap().to_string();
    let listed = s.execute("uml.primitive-type.list", &json!({ "package": types_id })).unwrap().value;
    assert_eq!(listed["primitive_types"], json!([{ "id": integer, "name": "Integer", "built_in": true }]));
    let kept = "kept for it in the package Types; name it otherwise or put it in another package";
    for (cmd, p, key, value) in [
        ("uml.primitive-type.add", json!({ "package": types_id, "name": "integer" }), "name", "integer"),
        ("uml.primitive-type.add", json!({ "package": types_id, "name": "Real" }), "name", "Real"),
        ("uml.class.add", json!({ "package": types_id, "name": "STRING" }), "name", "STRING"),
        ("uml.primitive-type.move", json!({ "primitive_type": own, "package": types_id }), "package", "Integer"),
    ] {
        let e = refused(&mut s, cmd, p.clone());
        assert!(e.contains(&format!("key: Some(\"{key}\")")) && e.contains(value) && e.contains(kept), "{cmd} {p}: {e}");
    }
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": types_id, "name": "Sku" }));
    let e = refused(&mut s, "uml.primitive-type.rename", json!({ "primitive_type": sku, "name": "Boolean" }));
    assert!(e.contains("Boolean") && e.contains(kept), "{e}");
    for (cmd, p, changed) in [
        ("uml.primitive-type.rename", json!({ "primitive_type": integer, "name": "Int" }), "renamed"),
        ("uml.primitive-type.move", json!({ "primitive_type": integer, "package": sales }), "moved"),
    ] {
        let e = refused(&mut s, cmd, p);
        assert!(e.contains("key: Some(\"primitive_type\")") && e.contains(&integer), "{cmd}: {e}");
        assert!(e.contains(&format!("is the built-in type Integer, which is never {changed}")), "{cmd}: {e}");
    }
    let e = refused(&mut s, "uml.generalization.add", json!({ "specific": integer, "general": own }));
    assert!(
        e.contains("key: Some(\"specific\")") && e.contains(&integer) && e.contains("is the built-in type Integer, which specializes nothing"),
        "{e}"
    );
    let e = refused(&mut s, "uml.attribute.add", json!({ "class": integer, "name": "bits" }));
    assert!(e.contains(&integer) && e.contains("a primitive type having no members"), "{e}");
    run(&mut s, "uml.primitive-type.rename", json!({ "primitive_type": own, "name": "String" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "label", "type": "String" }));
    let string = built_in(&s, "String");
    assert_ne!(string, own);
    assert_eq!(type_of(&mut s, &order, "label"), json!({ "id": string, "name": "String" }));
    assert_eq!(type_of(&mut s, &order, "code"), json!({ "id": own, "name": "String" }), "the model's own keeps typing what it typed");
    assert_eq!(primitives_named(s.doc(), "Integer").len(), 1, "the built-in Integer once");
}

#[test]
fn a_primitive_type_specializes_only_primitive_types_joins_no_association_and_realizes_nothing() {
    let mut s = session();
    let pkg = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Sku" }));
    let code = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Code" }));
    let money = run(&mut s, "uml.data-type.add", json!({ "package": pkg, "name": "Money" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Order" }));
    let invoice = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Invoice" }));
    let payable = run(&mut s, "uml.interface.add", json!({ "package": pkg, "name": "Payable" }));
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": pkg, "name": "OrderStatus" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "label", "type": "String" }));
    let string = built_in(&s, "String");
    let g = one_step(&mut s, "uml.generalization.add", json!({ "specific": sku, "general": code }));
    one_step(&mut s, "uml.generalization.add", json!({ "specific": code, "general": string }));
    one_step(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": sku }));
    one_step(&mut s, "uml.dependency.add", json!({ "client": sku, "supplier": payable }));
    let no_association = "is a primitive type and joins no association; an association joins classes and interfaces";
    for (cmd, p, key, id, why) in [
        (
            "uml.generalization.add",
            json!({ "specific": sku, "general": order }),
            "general",
            &order,
            "is a class; a primitive type specializes only a primitive type",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": sku, "general": payable }),
            "general",
            &payable,
            "is an interface; a primitive type specializes only a primitive type",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": order, "general": sku }),
            "specific",
            &order,
            "is a class; only a primitive type specializes a primitive type",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": sku, "general": money }),
            "specific",
            &sku,
            "is a primitive type; only a data type specializes a data type",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": money, "general": sku }),
            "general",
            &sku,
            "is a primitive type; a data type specializes only a data type",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": sku, "general": status }),
            "specific",
            &sku,
            "is a primitive type; only an enumeration specializes an enumeration",
        ),
        (
            "uml.generalization.add",
            json!({ "specific": sku, "general": sku }),
            "general",
            &sku,
            "a primitive type cannot specialize itself; it specializes another primitive type",
        ),
        ("uml.generalization.add", json!({ "specific": sku, "general": code }), "general", &code, "specializes that primitive type already"),
        ("uml.generalization.add", json!({ "specific": code, "general": sku }), "general", &sku, "cycle"),
        ("uml.association.add", json!({ "from": order, "to": sku }), "to", &sku, no_association),
        ("uml.association.add", json!({ "from": sku, "to": order, "kind": "composition" }), "from", &sku, no_association),
        ("uml.association.add", json!({ "from": order, "to": string }), "to", &string, no_association),
        (
            "uml.realization.add",
            json!({ "class": sku, "interface": payable }),
            "class",
            &sku,
            "is a primitive type; only a class implements an interface",
        ),
        (
            "uml.realization.add",
            json!({ "class": order, "interface": sku }),
            "interface",
            &sku,
            "is a primitive type; a class realizes only an interface",
        ),
    ] {
        let e = refused(&mut s, cmd, p.clone());
        assert!(e.contains(why) && e.contains(id.as_str()), "{cmd} {p}: {e}");
        assert!(e.contains(&format!("key: Some(\"{key}\")")), "{cmd} {p} refused under {key}: {e}");
    }
    let a = run(&mut s, "uml.association.add", json!({ "from": order, "to": invoice }));
    let e = refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": a, "end": "target", "class": sku }));
    assert!(e.contains(no_association) && e.contains(&sku), "{e}");
    let e = refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": g, "end": "target", "class": order }));
    assert!(e.contains("a primitive type specializes only a primitive type"), "{e}");
    let e = refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": g, "end": "source", "class": string }));
    assert!(e.contains("is the built-in type String, which specializes nothing"), "{e}");
    let r = run(&mut s, "uml.realization.add", json!({ "class": order, "interface": payable }));
    let e = refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": r, "end": "source", "class": sku }));
    assert!(e.contains("only a class implements an interface") && e.contains(&sku), "{e}");
    let before = picture(s.doc());
    let gone = obj(s.doc(), &sku);
    s.execute("element.remove", &json!({ "ids": [sku] })).unwrap();
    let st = s.doc();
    let touching = st
        .alive()
        .filter(|o| st.class_of(*o).is_ok_and(|c| [archforge_uml::GENERALIZATION, archforge_uml::DEPENDENCY].contains(&c)))
        .filter(|o| archforge_uml::figures::ends(st, *o).is_none_or(|(a, b)| a == gone || b == gone))
        .count();
    assert_eq!(touching, 0, "the relationships that touched it went with it");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
}

#[test]
fn primitive_types_with_relationships_come_back_from_their_rows_identical() {
    let mut s = session();
    let pkg = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Sku" }));
    let code = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Code" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Order" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "item", "type": sku }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": sku, "general": code }));
    let integer = built_in(&s, "Integer");
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": pkg }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": sku, "x": 0, "y": 0 }));
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 30);
    rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    assert_eq!(back.class_of(obj(&back, &sku)).unwrap(), PRIMITIVE_TYPE, "still a PrimitiveType");
    assert!(!archforge_uml::members::is_built_in(&back, obj(&back, &sku)) && archforge_uml::members::is_built_in(&back, obj(&back, &integer)));
    let names = |os: Vec<Obj>| os.into_iter().map(|o| archforge_core::name_of(&back, o)).collect::<Vec<_>>();
    assert_eq!(names(archforge_uml::commands::primitive_types(&back, obj(&back, &pkg))), ["Sku", "Code"]);
    let mut back = session_over(back);
    let drawn = card(&back, &sku, &d);
    assert_eq!((drawn.eyebrow, &*drawn.title.text(), drawn.compartments.len()), (archforge_diagram::figure::Text::said("«primitive»"), "Sku", 0));
    assert_eq!(type_of(&mut back, &order, "item"), json!({ "id": sku, "name": "Sku" }));
    run(&mut back, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": "Integer" }));
    assert_eq!(primitives_named(back.doc(), "Integer").len(), 1);
    let got = back.registry().infos(&back.facts()).into_iter().any(|i| i.id == "uml.primitive-type.add");
    assert!(got, "the commands are offered over the project read back");
}

#[test]
fn the_sweep_over_primitive_types_breaks_nothing() {
    let mut s = session();
    let pkg = run(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Sku" }));
    let class = run(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Order" }));
    let attribute = run(&mut s, "uml.attribute.add", json!({ "class": class, "name": "count", "type": "Integer" }));
    let integer = built_in(&s, "Integer");
    let listed: Vec<String> = s.registry().infos(&s.facts()).into_iter().map(|i| i.id.to_string()).collect();
    for cmd in ["uml.primitive-type.add", "uml.primitive-type.rename", "uml.primitive-type.move", "uml.primitive-type.list"] {
        assert!(listed.iter().any(|c| c == cmd), "{cmd} is swept");
    }
    let ids = [pkg.as_str(), sku.as_str(), integer.as_str(), attribute.as_str(), class.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, picture).unwrap();
    assert!(calls > 100, "{calls}");
}

fn package(s: &mut S, name: &str, parent: &str) -> String {
    run(s, "uml.package.add", json!({ "name": name, "parent": parent }))
}

fn types_id(s: &S) -> Option<String> {
    let st = s.doc();
    archforge_uml::members::types_package(st).map(|t| st.uuid(t).unwrap().to_string())
}

#[test]
fn the_package_types_stays_one_through_renames_and_moves() {
    let mut s = session();
    let lib = package(&mut s, "Lib", "");
    let own = run(&mut s, "uml.primitive-type.add", json!({ "package": lib, "name": "Integer" }));
    let order_pkg = package(&mut s, "Sales", "");
    let order = run(&mut s, "uml.class.add", json!({ "package": order_pkg, "name": "Order" }));
    let e = refused(&mut s, "uml.package.rename", json!({ "package": lib, "name": "Types" }));
    assert!(e.contains(&lib) && e.contains(&own) && e.contains("a built-in type's name") && e.contains("key: Some(\"name\")"), "{e}");
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let types = types_id(&s).expect("made directly under the root package");
    let integer = built_in(&s, "Integer");
    run(&mut s, "uml.primitive-type.rename", json!({ "primitive_type": own, "name": "Count" }));
    let e = refused(&mut s, "uml.package.rename", json!({ "package": lib, "name": "Types" }));
    assert!(e.contains(&types) && e.contains(&lib) && e.contains("is the package Types already"), "{e}");
    let e = refused(&mut s, "uml.package.rename", json!({ "package": types, "name": "Builtins" }));
    assert!(e.contains(&types) && e.contains("keeps its name and stays directly under the root package while it holds them"), "{e}");
    let e = refused(&mut s, "uml.package.move", json!({ "package": types, "to": lib }));
    assert!(e.contains(&types) && e.contains("key: Some(\"to\")"), "{e}");
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": "Integer" }));
    assert_eq!(built_in(&s, "Integer"), integer);
    assert_eq!(primitives_named(s.doc(), "Integer").len(), 1);
    let nested = package(&mut s, "Types", &lib);
    let nested_integer = run(&mut s, "uml.primitive-type.add", json!({ "package": nested, "name": "Integer" }));
    assert!(!archforge_uml::members::is_built_in(s.doc(), obj(s.doc(), &nested_integer)));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "size", "type": "Integer" }));
    assert_eq!(type_of(&mut s, &order, "size"), json!({ "id": integer, "name": "Integer" }));
    let e = refused(&mut s, "uml.package.move", json!({ "package": nested, "to": "" }));
    assert!(e.contains(&types) && e.contains(&nested) && e.contains("is the package Types already"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [lib] }));
    assert!(e.contains(&types) && e.contains("is the package Types already"), "{e}");
}

#[test]
fn a_package_becomes_types_only_without_a_built_in_name_in_it() {
    let mut s = session();
    let spare = package(&mut s, "Spare", "");
    one_step(&mut s, "uml.package.rename", json!({ "package": spare, "name": "Types" }));
    assert_eq!(types_id(&s).as_deref(), Some(spare.as_str()));
    one_step(&mut s, "uml.package.rename", json!({ "package": spare, "name": "Spare" }));
    assert_eq!(types_id(&s), None);
    let outer = package(&mut s, "Outer", "");
    let nested = package(&mut s, "Types", &outer);
    let own = run(&mut s, "uml.class.add", json!({ "package": nested, "name": "string" }));
    let e = refused(&mut s, "uml.package.move", json!({ "package": nested, "to": "" }));
    assert!(e.contains(&nested) && e.contains(&own) && e.contains("a built-in type's name"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [outer] }));
    assert!(e.contains(&nested) && e.contains(&own), "{e}");
    assert_eq!(types_id(&s), None, "no package Types came of them");
    run(&mut s, "uml.class.rename", json!({ "class": own, "name": "Text" }));
    one_step(&mut s, "uml.package.move", json!({ "package": nested, "to": "" }));
    assert_eq!(types_id(&s).as_deref(), Some(nested.as_str()));
    let sales = package(&mut s, "Sales", "");
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "code", "type": "String" }));
    let string = built_in(&s, "String");
    let st = s.doc();
    assert_eq!(archforge_uml::commands::package_of(st, obj(st, &string)), Some(obj(st, &nested)));
    let e = refused(&mut s, "uml.package.rename", json!({ "package": nested, "name": "Library" }));
    assert!(e.contains(&nested) && e.contains("keeps its name"), "{e}");
}

#[test]
fn a_built_in_type_and_the_package_types_holding_one_are_not_removed() {
    let mut s = session();
    let sales = package(&mut s, "Sales", "");
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let types = types_id(&s).unwrap();
    let integer = built_in(&s, "Integer");
    let e = refused(&mut s, "element.remove", json!({ "ids": [types] }));
    assert!(e.contains(&types) && e.contains("it stays while it holds them") && e.contains("key: Some(\"ids\")"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [integer] }));
    assert!(e.contains(&integer) && e.contains("is the built-in type Integer") && e.contains("make it again under a new id"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [order, integer] }));
    assert!(e.contains(&integer), "{e}");
    assert_eq!(type_of(&mut s, &order, "count"), json!({ "id": integer, "name": "Integer" }), "still typed by it");
    let mut s = session();
    let types = package(&mut s, "Types", "");
    assert_eq!(types_id(&s).as_deref(), Some(types.as_str()));
    one_step(&mut s, "element.remove", json!({ "ids": [types] }));
    let types = package(&mut s, "Types", "");
    run(&mut s, "uml.primitive-type.add", json!({ "package": types, "name": "Sku" }));
    one_step(&mut s, "element.remove", json!({ "ids": [types] }));
    assert_eq!(types_id(&s), None);
}

#[test]
fn a_built_in_type_is_not_made_beside_a_same_named_classifier_an_older_types_holds() {
    for (class, held) in [(archforge_uml::CLASS, "Integer"), (PRIMITIVE_TYPE, "integer")] {
        let mut st = store(0);
        let model = st.create(archforge_core::MODEL).unwrap();
        st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
        let named = |st: &mut Store, class, name: &str| {
            let o = st.create(class).unwrap();
            st.set(o, archforge_uml::named_element::NAME, Value::str(name)).unwrap();
            o
        };
        let sales = named(&mut st, archforge_uml::PACKAGE, "Sales");
        let types = named(&mut st, archforge_uml::PACKAGE, "Types");
        for p in [sales, types] {
            st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        }
        let order = named(&mut st, archforge_uml::CLASS, "Order");
        st.push(sales, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(order)).unwrap();
        let clash = named(&mut st, class, held);
        st.push(types, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(clash)).unwrap();
        let (order, clash) = (st.uuid(order).unwrap().to_string(), st.uuid(clash).unwrap().to_string());
        let mut s = session_over(st);
        let e = refused(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
        assert!(e.contains(&clash) && e.contains(&format!("named {held}")) && e.contains("rename it to use the built-in type"), "{e}");
        assert!(e.contains("key: Some(\"type\")"), "{e}");
        assert_eq!(primitives_named(s.doc(), "Integer").len(), usize::from(held == "Integer" && class == PRIMITIVE_TYPE), "no second one made");
        let rename = if class == PRIMITIVE_TYPE { "uml.primitive-type.rename" } else { "uml.class.rename" };
        let key = if class == PRIMITIVE_TYPE { "primitive_type" } else { "class" };
        run(&mut s, rename, json!({ key: clash, "name": "Count" }));
        run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
        built_in(&s, "Integer");
    }
}
