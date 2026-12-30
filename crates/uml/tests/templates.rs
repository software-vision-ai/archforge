#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::templates;
use archforge_uml::{ALONE, STRUCTURE_DIAGRAM, registry};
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

fn alive(s: &S, id: &str) -> bool {
    let st = s.doc();
    st.by_uuid(Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o))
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

struct Shop {
    shop: String,
    repository: String,
    order: String,
    entity: String,
    money: String,
    status: String,
    d: String,
}

fn shop(s: &mut S) -> Shop {
    let shop = run(s, "uml.package.add", json!({ "name": "shop" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": shop, "name": name }));
    let repository = class(s, "Repository");
    let order = class(s, "Order");
    let entity = class(s, "Entity");
    run(s, "uml.generalization.add", json!({ "specific": order, "general": entity }));
    let money = run(s, "uml.data-type.add", json!({ "package": shop, "name": "Money" }));
    let status = run(s, "uml.enumeration.add", json!({ "package": shop, "name": "Status" }));
    let d = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "name": "Repositories", "element": shop }));
    for (i, c) in [&repository, &order].into_iter().enumerate() {
        run(s, "diagram.place", json!({ "diagram": d, "element": c, "x": (i as f64) * 400.0, "y": 0.0 }));
    }
    Shop { shop, repository, order, entity, money, status, d }
}

fn listed(s: &mut S, c: &str) -> Vec<Json> {
    s.execute("uml.template-parameter.list", &json!({ "classifier": c })).unwrap().value["parameters"].as_array().unwrap().clone()
}

fn names(s: &mut S, c: &str) -> Vec<String> {
    listed(s, c).iter().map(|p| p["name"].as_str().unwrap().to_string()).collect()
}

fn rows_of(s: &S, c: &str, d: &str) -> Vec<String> {
    let st = s.doc();
    archforge_uml::figures::card(st, obj(st, c), obj(st, d)).unwrap().template
}

#[test]
fn parameters_are_added_edited_moved_and_removed_each_one_undo_step() {
    let mut s = session();
    let shop = shop(&mut s);
    assert!(rows_of(&s, &shop.repository, &shop.d).is_empty(), "no box before it is a template");
    let t = one_step(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let st = s.doc();
    assert!(templates::is_template(st, obj(st, &shop.repository)));
    assert_eq!(rows_of(&s, &shop.repository, &shop.d), ["T : Class"]);
    let key = one_step(
        &mut s,
        "uml.template-parameter.add",
        json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type", "default": "Integer" }),
    );
    assert_eq!(rows_of(&s, &shop.repository, &shop.d), ["T : Class", "Key : DataType = Integer"]);
    let first = one_step(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "E", "kind": "enumeration", "at": 0 }));
    assert_eq!(names(&mut s, &shop.repository), ["E", "T", "Key"]);
    one_step(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "name": "Id" }));
    assert_eq!(rows_of(&s, &shop.repository, &shop.d)[2], "Id : DataType = Integer", "the kind and default kept");
    one_step(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": "" }));
    assert_eq!(rows_of(&s, &shop.repository, &shop.d)[2], "Id : DataType");
    one_step(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "constraint": shop.entity, "default": shop.order }));
    assert_eq!(rows_of(&s, &shop.repository, &shop.d)[1], "T : Class > Entity = Order");
    one_step(&mut s, "uml.template-parameter.move", json!({ "parameter": first, "at": 2 }));
    assert_eq!(names(&mut s, &shop.repository), ["T", "Id", "E"]);
    one_step(&mut s, "uml.template-parameter.move", json!({ "parameter": first, "at": 0 }));
    one_step(&mut s, "uml.template-parameter.move", json!({ "parameter": first, "at": -1 }));
    assert_eq!(names(&mut s, &shop.repository), ["T", "Id", "E"], "-1 is the last place");
    let st = s.doc();
    let sig = templates::signature(st, obj(st, &shop.repository)).unwrap();
    assert_eq!(
        st.list(sig, archforge_uml::template_signature::PARAMETER).unwrap(),
        st.list(sig, archforge_uml::template_signature::OWNED_PARAMETER).unwrap()
    );
    for (id, left) in [(&first, 2), (&key, 1)] {
        let before = picture(s.doc());
        s.execute("element.remove", &json!({ "ids": [id] })).unwrap();
        assert_eq!(names(&mut s, &shop.repository).len(), left);
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "one step");
        s.redo().unwrap();
    }
    let element = listed(&mut s, &shop.repository)[0]["element"].as_str().unwrap().to_string();
    s.execute("element.remove", &json!({ "ids": [t] })).unwrap();
    let st = s.doc();
    assert!(templates::signature(st, obj(st, &shop.repository)).is_none(), "the signature goes with the last parameter");
    assert!(!alive(&s, &element), "the parameter's classifier with it");
    assert!(rows_of(&s, &shop.repository, &shop.d).is_empty());
    assert_eq!(s.execute("uml.class.get", &json!({ "class": shop.repository })).unwrap().value["template_parameters"], json!([]));
}

#[test]
fn identity_and_references_are_kept_across_rename_reorder_and_kind() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let key = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    let element =
        |s: &mut S, p: &str| listed(s, &shop.repository).iter().find(|x| x["id"] == json!(p)).unwrap()["element"].as_str().unwrap().to_string();
    let t_el = element(&mut s, &t);
    let key_el = element(&mut s, &key);
    let items = run(&mut s, "uml.attribute.add", json!({ "class": shop.repository, "name": "items", "type": t_el, "multiplicity": "*" }));
    run(
        &mut s,
        "uml.operation.add",
        json!({ "class": shop.repository, "name": "find", "parameters": [{ "name": "key", "type": key_el }], "returns": t_el }),
    );
    let card = |s: &S| {
        let st = s.doc();
        archforge_uml::figures::card(st, obj(st, &shop.repository), obj(st, &shop.d))
            .unwrap()
            .compartments
            .iter()
            .flatten()
            .map(|r| r.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(card(&s), ["+ items : T [*]", "+ find(key : Key) : T"]);
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "name": "Item" }));
    run(&mut s, "uml.template-parameter.move", json!({ "parameter": key, "at": 0 }));
    assert_eq!(element(&mut s, &t), t_el, "a rename keeps the classifier");
    assert_eq!(card(&s), ["+ items : Item [*]", "+ find(key : Key) : Item"]);
    assert_eq!(names(&mut s, &shop.repository), ["Key", "Item"]);
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key_el, "name": "Id" }));
    assert_eq!(names(&mut s, &shop.repository), ["Id", "Item"]);
    one_step(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "kind": "interface" }));
    let new_el = element(&mut s, &t);
    assert_ne!(new_el, t_el);
    assert!(!alive(&s, &t_el), "the old classifier goes");
    let st = s.doc();
    assert_eq!(st.class_of(obj(st, &new_el)).unwrap(), archforge_uml::INTERFACE);
    assert_eq!(st.get(obj(st, &items), archforge_uml::typed_element::TYPE).unwrap(), Value::Ref(obj(st, &new_el)));
    assert_eq!(card(&s), ["+ items : Item [*]", "+ find(key : Id) : Item"]);
    assert_eq!(rows_of(&s, &shop.repository, &shop.d), ["Id : DataType", "Item : Interface"]);
}

#[test]
fn the_kinds_not_supported_yet_are_refused_never_converted() {
    let mut s = session();
    let shop = shop(&mut s);
    for kind in ["value", "operation"] {
        let e = refused(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "N", "kind": kind }));
        assert!(e.contains("not supported yet") && e.contains("never turned into another kind"), "{e}");
    }
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let e = refused(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "kind": "value" }));
    assert!(e.contains("Value template parameters are not supported yet"), "{e}");
    assert_eq!(templates::Kind::ALL.iter().filter(|k| !k.supported()).map(|k| k.key()).collect::<Vec<_>>(), ["value", "operation"]);
    let e = refused(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "N", "kind": "number" }));
    assert!(e.contains("kind"), "{e}");
}

#[test]
fn a_default_must_be_a_classifier_of_the_kind_and_the_other_wrong_edits_are_refused() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let key = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    let undo = s.undo_label().map(str::to_string);
    for (cmd, p, said) in [
        ("uml.template-parameter.set", json!({ "parameter": key, "default": shop.order }), "a default of a data type parameter is a data type"),
        ("uml.template-parameter.set", json!({ "parameter": t, "default": shop.money }), "a default of a class parameter is a class"),
        ("uml.template-parameter.set", json!({ "parameter": t, "default": "Integer" }), "a default of a class parameter"),
        ("uml.template-parameter.set", json!({ "parameter": t, "default": "Decimal" }), "neither a type's id"),
        ("uml.template-parameter.set", json!({ "parameter": t, "default": shop.shop }), "not a type"),
        (
            "uml.template-parameter.set",
            json!({ "parameter": t, "constraint": shop.entity, "default": shop.repository }),
            "neither is Entity nor specializes it",
        ),
        ("uml.template-parameter.set", json!({ "parameter": key, "constraint": shop.entity }), "constrain it to a data type"),
        ("uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "t" }), "has a template parameter named T already"),
        ("uml.template-parameter.set", json!({ "parameter": key, "name": "T" }), "has a template parameter named T already"),
        ("uml.template-parameter.set", json!({ "parameter": key, "name": "t" }), r#"Some(NameTaken { kind: "template parameter", name: "T" })"#),
        ("uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "" }), "empty"),
        ("uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "X", "at": 5 }), "past the end"),
        ("uml.template-parameter.move", json!({ "parameter": t, "at": 2 }), "past the last"),
        ("uml.template-parameter.add", json!({ "classifier": shop.status, "name": "X" }), "is no template"),
        ("uml.template-parameter.set", json!({ "parameter": shop.order, "name": "X" }), "no template parameter"),
    ] {
        let e = refused(&mut s, cmd, p);
        assert!(e.contains(said), "{said}: {e}");
    }
    assert_eq!(s.undo_label().map(str::to_string), undo, "no undo step");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": "Integer" }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": shop.status }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "constraint": shop.entity, "default": shop.order }));
    let p = &listed(&mut s, &shop.repository)[0];
    assert_eq!((p["constraint"]["name"].as_str(), p["default"]["name"].as_str()), (Some("Entity"), Some("Order")));
    s.execute("element.remove", &json!({ "ids": [shop.status] })).unwrap();
    assert_eq!(listed(&mut s, &shop.repository)[1]["default"], Json::Null);
    for i in 2..templates::MAX_PARAMETERS {
        run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": format!("P{i}") }));
    }
    let e = refused(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "One more" }));
    assert!(e.contains("at most 32"), "{e}");
}

#[test]
fn a_parameter_s_classifier_stays_its_template_s_own() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let el = listed(&mut s, &shop.repository)[0]["element"].as_str().unwrap().to_string();
    for (cmd, p, said) in [
        ("uml.attribute.add", json!({ "class": shop.order, "name": "x", "type": el }), "types only that template's own"),
        ("uml.attribute.add", json!({ "class": el, "name": "x" }), "is the template parameter T of Repository"),
        ("uml.class.rename", json!({ "class": el, "name": "U" }), "is the template parameter T"),
        ("uml.class.move", json!({ "class": el, "package": shop.shop }), "is the template parameter T"),
        ("element.remove", json!({ "ids": [el] }), "is the template parameter T"),
        ("diagram.place", json!({ "diagram": shop.d, "element": el, "x": 0.0, "y": 600.0 }), ""),
        ("skill.add", json!({ "subject": el, "name": "Rule", "body": "x" }), "a template parameter carries no skill"),
        ("uml.template-parameter.set", json!({ "parameter": t, "default": el }), "types only that template's own"),
    ] {
        let e = refused(&mut s, cmd, p);
        assert!(e.contains(said), "{cmd} {said}: {e}");
    }
    let types = s.execute("uml.type.list", &json!({})).unwrap().value;
    assert!(types["types"].as_array().unwrap().iter().all(|t| t["id"] != json!(el)), "the type list leaves it out");
}

fn bound(s: &S, shop: &Shop) -> (S, String) {
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1 << 30);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    let mut s = session_over(st);
    let bound_class = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "OrderRepository" }));
    let id = run(
        &mut s,
        "uml.template-binding.add",
        json!({ "bound": bound_class, "template": shop.repository, "arguments": { "T": shop.order, "Key": "Integer" } }),
    );
    (s, id)
}

fn bind(s: &S, shop: &Shop, substitute: bool) -> (S, String) {
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1 << 30);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    let pkg = obj(&st, &shop.shop);
    let repo = obj(&st, &shop.repository);
    let bound_class = st.create(archforge_uml::CLASS).unwrap();
    st.set(bound_class, archforge_uml::named_element::NAME, Value::str("OrderRepository")).unwrap();
    st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(bound_class)).unwrap();
    let sig = templates::signature(&st, repo).unwrap();
    let b = st.create(archforge_uml::TEMPLATE_BINDING).unwrap();
    st.set(b, archforge_uml::template_binding::SIGNATURE, Value::Ref(sig)).unwrap();
    st.push(bound_class, archforge_uml::templateable_element::TEMPLATE_BINDING, Value::Ref(b)).unwrap();
    let integer = st.alive().find(|o| archforge_core::name_of(&st, *o) == "Integer");
    let actuals = if substitute { vec![obj(&st, &shop.order), integer.unwrap()] } else { Vec::new() };
    for (p, actual) in templates::parameters(&st, repo).into_iter().zip(actuals) {
        let sub = st.create(archforge_uml::TEMPLATE_PARAMETER_SUBSTITUTION).unwrap();
        st.set(sub, archforge_uml::template_parameter_substitution::FORMAL, Value::Ref(p)).unwrap();
        st.set(sub, archforge_uml::template_parameter_substitution::ACTUAL, Value::Ref(actual)).unwrap();
        st.push(b, archforge_uml::template_binding::PARAMETER_SUBSTITUTION, Value::Ref(sub)).unwrap();
    }
    assert!(st.first_problem().is_none(), "{:?}", st.first_problem());
    let id = st.uuid(b).unwrap().to_string();
    (session_over(st), id)
}

#[test]
fn a_parameter_a_binding_uses_is_kept_and_kept_fitting() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let key = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    run(&mut s, "uml.attribute.add", json!({ "class": shop.order, "name": "id", "type": "Integer" }));
    let (mut s, binding) = bound(&s, &shop);
    let e = refused(&mut s, "element.remove", json!({ "ids": [key] }));
    assert!(e.contains("OrderRepository binds Key to Integer; change or remove that binding first, then remove Key"), "{e}");
    let e = refused(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "kind": "enumeration" }));
    assert!(e.contains("OrderRepository binds Key to Integer") && e.contains("it is not an enumeration"), "{e}");
    let e = refused(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "constraint": shop.repository }));
    assert!(e.contains("OrderRepository binds T to Order") && e.contains("constrained to Repository"), "{e}");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "constraint": shop.entity }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "kind": "primitive-type" }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "name": "Id", "default": "" }));
    run(&mut s, "uml.template-parameter.move", json!({ "parameter": key, "at": 0 }));
    let p = &listed(&mut s, &shop.repository)[0];
    assert_eq!(p["name"], json!("Id"));
    assert_eq!(p["bound_by"][0]["binding"], json!(binding));
    assert_eq!(p["bound_by"][0]["actual"]["name"], json!("Integer"));
    let before = picture(s.doc());
    s.execute("element.remove", &json!({ "ids": [shop.repository] })).unwrap();
    assert!(!alive(&s, &binding));
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
}

#[test]
fn a_binding_without_substitutions_keeps_the_last_parameter() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let key = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    let (mut s, binding) = bind(&s, &shop, false);
    let st = s.doc();
    assert!(templates::users(st, obj(st, &t)).is_empty() && templates::users(st, obj(st, &key)).is_empty(), "no substitution");
    let undo = s.undo_label().map(str::to_string);
    let e = refused(&mut s, "element.remove", json!({ "ids": [t, key] }));
    assert!(e.contains("OrderRepository binds Repository") && e.contains("its last template parameter"), "{e}");
    run(&mut s, "element.remove", json!({ "ids": [key] }));
    assert_eq!(names(&mut s, &shop.repository), ["T"]);
    let undo_after = s.undo_label().map(str::to_string);
    assert_ne!(undo_after, undo);
    let e = refused(&mut s, "element.remove", json!({ "ids": [t] }));
    assert!(e.contains("OrderRepository binds Repository, and T is its last template parameter"), "{e}");
    assert_eq!(s.undo_label().map(str::to_string), undo_after, "no undo step");
    assert!(alive(&s, &binding) && names(&mut s, &shop.repository) == ["T"]);
    let st = s.doc();
    assert!(templates::last_parameter_problem(st, obj(st, &t)).is_some(), "the shell asks the same rule");
    run(&mut s, "element.remove", json!({ "ids": [shop.repository, t] }));
    assert!(!alive(&s, &binding) && !alive(&s, &shop.repository));
}

#[test]
fn a_parameter_removed_with_the_nested_package_around_its_template_goes() {
    let mut s = session();
    let shop = shop(&mut s);
    let inner = run(&mut s, "uml.package.add", json!({ "parent": shop.shop, "name": "inner" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": inner, "name": name }));
    let (stock, outer) = (class(&mut s, "Stock"), class(&mut s, "Outer"));
    let nested = run(&mut s, "uml.nested.add", json!({ "owner": outer, "kind": "class", "name": "Slot" }));
    let parameter = |s: &mut S, of: &str, name: &str| run(s, "uml.template-parameter.add", json!({ "classifier": of, "name": name }));
    let (t, u, v) = (parameter(&mut s, &stock, "T"), parameter(&mut s, &stock, "U"), parameter(&mut s, &nested, "V"));
    one_step(&mut s, "element.remove", json!({ "ids": [inner, t] }));
    assert!(!alive(&s, &inner) && !alive(&s, &t), "both named went");
    assert_eq!(names(&mut s, &stock), ["U"], "the template moved up with the parameter not named");
    s.undo().unwrap();
    one_step(&mut s, "element.remove", json!({ "ids": [inner, outer, v] }));
    assert!(!alive(&s, &nested) && !alive(&s, &v) && alive(&s, &stock));
    s.undo().unwrap();
    let bound = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "OrderStock" }));
    let arguments = json!({ "T": shop.order, "U": shop.order });
    run(&mut s, "uml.template-binding.add", json!({ "bound": bound, "template": stock, "arguments": arguments }));
    let e = refused(&mut s, "element.remove", json!({ "ids": [inner, u] }));
    assert!(e.contains("OrderStock binds U to Order"), "{e}");
}

#[test]
fn a_parameter_named_beside_a_template_an_association_class_takes_along_goes() {
    let mut s = session();
    let shop = shop(&mut s);
    let inner = run(&mut s, "uml.package.add", json!({ "parent": shop.shop, "name": "inner" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": inner, "name": name }));
    let [x, y, base, part, bound] = ["X", "Y", "Base", "Part", "Bound"].map(|n| class(&mut s, n));
    let line = run(&mut s, "uml.association-class.add", json!({ "from": x, "to": y, "name": "Line" }));
    let slot = run(&mut s, "uml.nested.add", json!({ "owner": line, "kind": "class", "name": "Slot" }));
    let v = run(&mut s, "uml.template-parameter.add", json!({ "classifier": slot, "name": "V" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": x, "general": base }));
    run(&mut s, "uml.generalization.add", json!({ "specific": part, "general": x }));
    let z = run(&mut s, "uml.template-parameter.add", json!({ "classifier": slot, "name": "Z", "constraint": base, "default": part }));
    one_step(&mut s, "element.remove", json!({ "ids": [x, z] }));
    assert!(!alive(&s, &line) && !alive(&s, &slot) && !alive(&s, &z) && alive(&s, &part));
    s.undo().unwrap();
    let binding = run(&mut s, "uml.template-binding.add", json!({ "bound": bound, "template": slot, "arguments": { "V": shop.order } }));
    one_step(&mut s, "element.remove", json!({ "ids": [inner, x, v, z] }));
    assert!(!alive(&s, &slot) && !alive(&s, &v) && !alive(&s, &binding) && alive(&s, &bound));
}

#[test]
fn a_parameter_goes_with_the_binding_that_uses_it() {
    let (mut s, shop, t, key, order_repo) = templated();
    let bind = |s: &mut S, bound: &str| {
        let arguments = json!({ "T": shop.order, "Key": shop.money });
        run(s, "uml.template-binding.add", json!({ "bound": bound, "template": shop.repository, "arguments": arguments }))
    };
    let b = bind(&mut s, &order_repo);
    for with in [&b, &order_repo] {
        for ids in [json!([t, with]), json!([with, t]), json!([t, key, with]), json!([shop.order, t, with])] {
            one_step(&mut s, "element.remove", json!({ "ids": ids }));
            assert!(!alive(&s, &t) && !alive(&s, &b) && alive(&s, &shop.repository), "{ids}");
            s.undo().unwrap();
        }
    }
    let other = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Other" }));
    let second = bind(&mut s, &other);
    let e = refused(&mut s, "element.remove", json!({ "ids": [t, b] }));
    assert!(e.contains("Other binds T to Order; change or remove"), "only the one that stays is named: {e}");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "default": shop.order }));
    run(&mut s, "uml.template-binding.set", json!({ "binding": second, "arguments": { "T": "", "Key": "" } }));
    let e = refused(&mut s, "element.remove", json!({ "ids": [t, key, b] }));
    assert!(e.contains("Other binds Repository, and") && !e.contains("other binding"), "the signature is still named: {e}");
    one_step(&mut s, "element.remove", json!({ "ids": [t, key, b, second] }));
    assert!(names(&mut s, &shop.repository).is_empty() && alive(&s, &other));
}

#[test]
fn what_an_association_class_takes_along_refuses_no_removal() {
    let mut s = session();
    let shop = shop(&mut s);
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": shop.shop, "name": name }));
    let [x, y, base, part, bound] = ["X", "Y", "Base", "Part", "Bound"].map(|n| class(&mut s, n));
    let line = run(&mut s, "uml.association-class.add", json!({ "from": x, "to": y, "name": "Line" }));
    let slot = run(&mut s, "uml.nested.add", json!({ "owner": line, "kind": "class", "name": "Slot" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": x, "general": base }));
    run(&mut s, "uml.generalization.add", json!({ "specific": part, "general": x }));
    let parameter = |s: &mut S, of: &str, more: Json| {
        let mut p = json!({ "classifier": of, "name": "V" });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        run(s, "uml.template-parameter.add", p)
    };
    parameter(&mut s, &slot, json!({ "constraint": base, "default": part }));
    one_step(&mut s, "element.remove", json!({ "ids": [x] }));
    assert!(!alive(&s, &line) && !alive(&s, &slot) && alive(&s, &part));
    s.undo().unwrap();
    let v = parameter(&mut s, &shop.repository, json!({ "constraint": base }));
    let bind = |s: &mut S, bound: &str, argument: &str| {
        run(s, "uml.template-binding.add", json!({ "bound": bound, "template": shop.repository, "arguments": { "V": argument } }))
    };
    let holder = run(&mut s, "uml.nested.add", json!({ "owner": line, "kind": "class", "name": "Holder" }));
    let b = bind(&mut s, &holder, &part);
    one_step(&mut s, "element.remove", json!({ "ids": [x] }));
    assert!(!alive(&s, &holder) && !alive(&s, &b) && alive(&s, &v));
    s.undo().unwrap();
    run(&mut s, "element.remove", json!({ "ids": [holder] }));
    let b = bind(&mut s, &bound, &part);
    let e = refused(&mut s, "element.remove", json!({ "ids": [x] }));
    assert!(e.contains("Bound binds V to Part, and Part would no longer specialize Base"), "{e}");
    one_step(&mut s, "element.remove", json!({ "ids": [x, b] }));
    s.undo().unwrap();
    run(&mut s, "element.remove", json!({ "ids": [b] }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": v, "constraint": "" }));
    let b = bind(&mut s, &bound, &slot);
    let e = refused(&mut s, "element.remove", json!({ "ids": [x] }));
    assert!(e.contains("Bound binds Repository with V -> Slot, so Slot is its argument"), "{e}");
    for ids in [json!([x, b]), json!([b, x]), json!([x, v, b]), json!([x, bound])] {
        one_step(&mut s, "element.remove", json!({ "ids": ids }));
        assert!(!alive(&s, &slot) && !alive(&s, &b), "{ids}");
        s.undo().unwrap();
    }
}

#[test]
fn a_default_an_association_class_takes_along_is_kept_by_the_binding_that_relies_on_it() {
    for constrained in [true, false] {
        let mut s = session();
        let shop = shop(&mut s);
        let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": shop.shop, "name": name }));
        let [x, y, base, bound] = ["X", "Y", "Base", "Bound"].map(|n| class(&mut s, n));
        let line = run(&mut s, "uml.association-class.add", json!({ "from": x, "to": y, "name": "Line" }));
        let slot = run(&mut s, "uml.nested.add", json!({ "owner": line, "kind": "class", "name": "Slot" }));
        run(&mut s, "uml.generalization.add", json!({ "specific": slot, "general": base }));
        let constraint = if constrained { base.as_str() } else { "" };
        let v = json!({ "classifier": shop.repository, "name": "V", "constraint": constraint, "default": slot });
        run(&mut s, "uml.template-parameter.add", v);
        let b = run(&mut s, "uml.template-binding.add", json!({ "bound": bound, "template": shop.repository, "arguments": {} }));
        let e = refused(&mut s, "element.remove", json!({ "ids": [x] }));
        assert!(e.contains("Bound binds Repository") && e.contains("Slot"), "constrained {constrained}: {e}");
        one_step(&mut s, "element.remove", json!({ "ids": [x, bound] }));
        assert!(!alive(&s, &slot) && !alive(&s, &b) && alive(&s, &shop.repository), "constrained {constrained}");
    }
}

#[test]
fn the_signature_box_is_drawn_on_every_diagram_that_shows_the_template() {
    let mut s = session();
    let shop = shop(&mut s);
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type", "default": "Integer" }));
    let d2 = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "name": "Overview", "element": shop.shop }));
    run(&mut s, "diagram.place", json!({ "diagram": d2, "element": shop.repository, "x": 100.0, "y": 300.0 }));
    let st = s.doc();
    let nodes = archforge_diagram::views_of(st, obj(st, &shop.repository)).2;
    assert_eq!(nodes.len(), 2, "a card on each diagram");
    let view = ProjectView::new(ALONE);
    for n in nodes {
        let d = archforge_diagram::diagram_of(st, n).unwrap();
        let element = obj(st, &shop.repository);
        let card = view.of_element(st, element).unwrap().card(st, element, d).unwrap();
        assert_eq!(card.template, ["T : Class", "Key : DataType = Integer"]);
    }
}

#[test]
fn templates_are_saved_and_read_back_identical() {
    let mut s = session();
    let shop = shop(&mut s);
    run(
        &mut s,
        "uml.template-parameter.add",
        json!({ "classifier": shop.repository, "name": "T", "constraint": shop.entity, "default": shop.order }),
    );
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type", "default": "Integer" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "S", "kind": "enumeration", "at": 0 }));
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 30);
    rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
    assert!(back.first_problem().is_none(), "{:?}", back.first_problem());
    let mut back = session_over(back);
    assert_eq!(listed(&mut back, &shop.repository), listed(&mut s, &shop.repository), "the same parameters, in the same order");
    assert_eq!(rows_of(&back, &shop.repository, &shop.d), ["S : Enumeration", "T : Class > Entity = Order", "Key : DataType = Integer"]);
}

#[test]
fn the_sweep_over_templates_breaks_nothing() {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    let el = listed(&mut s, &shop.repository)[0]["element"].as_str().unwrap().to_string();
    let listed: Vec<String> = s.registry().infos(&s.facts()).into_iter().map(|i| i.id.to_string()).collect();
    for cmd in ["uml.template-parameter.add", "uml.template-parameter.set", "uml.template-parameter.move", "uml.template-parameter.list"] {
        assert!(listed.iter().any(|l| l == cmd), "{cmd} is swept");
    }
    let ids = [t.as_str(), el.as_str(), shop.repository.as_str(), shop.money.as_str(), shop.d.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, picture).unwrap();
    assert!(calls > 50, "{calls}");
}

#[test]
fn a_removal_that_breaks_a_parameter_s_constraint_is_refused() {
    let mut s = session();
    let shop = shop(&mut s);
    let record = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Record" }));
    let invoice = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Invoice" }));
    let up = run(&mut s, "uml.generalization.add", json!({ "specific": record, "general": shop.entity }));
    run(&mut s, "uml.generalization.add", json!({ "specific": invoice, "general": record }));
    let t = run(
        &mut s,
        "uml.template-parameter.add",
        json!({ "classifier": shop.repository, "name": "T", "constraint": shop.entity, "default": invoice }),
    );
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    let undo = s.undo_label().map(str::to_string);
    for ids in [json!([up]), json!([record])] {
        let e = refused(&mut s, "element.remove", json!({ "ids": ids }));
        assert!(e.contains("Invoice, the default of Repository's template parameter T, would no longer specialize Entity"), "{e}");
        assert_eq!(s.undo_label().map(str::to_string), undo, "no undo step");
    }
    let direct = run(&mut s, "uml.generalization.add", json!({ "specific": invoice, "general": shop.entity }));
    run(&mut s, "element.remove", json!({ "ids": [up] }));
    s.undo().unwrap();
    run(&mut s, "element.remove", json!({ "ids": [direct] }));
    run(&mut s, "element.remove", json!({ "ids": [shop.entity] }));
    let st = s.doc();
    assert!(templates::constraint_of(st, obj(st, &t)).is_none(), "the constraint went with Entity");
}

#[test]
fn a_removal_that_breaks_a_binding_s_argument_is_refused() {
    let mut s = session();
    let shop = shop(&mut s);
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T", "constraint": shop.entity }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type" }));
    run(&mut s, "uml.attribute.add", json!({ "class": shop.order, "name": "id", "type": "Integer" }));
    let (mut s, _) = bound(&s, &shop);
    let st = s.doc();
    let order = obj(st, &shop.order);
    let g = st.list(order, archforge_uml::classifier::GENERALIZATION).unwrap()[0].as_ref().unwrap();
    let g = st.uuid(g).unwrap().to_string();
    let undo = s.undo_label().map(str::to_string);
    let e = refused(&mut s, "element.remove", json!({ "ids": [g] }));
    assert!(e.contains("OrderRepository binds T to Order, and Order would no longer specialize Entity, T's constraint"), "{e}");
    assert_eq!(s.undo_label().map(str::to_string), undo, "no undo step");
}

fn templated() -> (S, Shop, String, String, String) {
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T", "constraint": shop.entity }));
    let key =
        run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "Key", "kind": "data-type", "default": "Integer" }));
    let order_repo = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "OrderRepository" }));
    run(&mut s, "diagram.place", json!({ "diagram": shop.d, "element": order_repo, "x": 0.0, "y": 400.0 }));
    (s, shop, t, key, order_repo)
}

fn bindings(s: &mut S, c: &str) -> Json {
    s.execute("uml.template-binding.list", &json!({ "classifier": c })).unwrap().value
}

fn label(s: &S, b: &str) -> String {
    let st = s.doc();
    archforge_uml::figures::slot_text(st, obj(st, b), "name")
}

#[test]
fn a_binding_is_made_with_its_substitutions_in_one_undo_step() {
    let (mut s, shop, t, key, order_repo) = templated();
    let b =
        one_step(&mut s, "uml.template-binding.add", json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order } }));
    let st = s.doc();
    let binding = obj(st, &b);
    assert_eq!(st.class_of(binding).unwrap(), archforge_uml::TEMPLATE_BINDING);
    assert_eq!(templates::bound_element(st, binding), Some(obj(st, &order_repo)), "owned by the bound class");
    assert_eq!(archforge_uml::bindings::template_of(st, binding), Some(obj(st, &shop.repository)));
    let subs = archforge_uml::bindings::substitutions(st, binding);
    assert_eq!(subs.len(), 1, "Key is left out: its default stands");
    assert_eq!(templates::actual_of(st, subs[0]), Some(obj(st, &shop.order)));
    assert_eq!(templates::users(st, obj(st, &t))[0].0, binding, "T knows its binding");
    assert!(templates::users(st, obj(st, &key)).is_empty());
    assert_eq!(label(&s, &b), "«bind» <T -> Order, Key -> Integer>");
    assert_eq!(archforge_uml::figures::ends(st, binding), Some((obj(st, &order_repo), obj(st, &shop.repository))));
    let line = archforge_uml::figures::line(st, binding).unwrap();
    assert!(line.dashed && line.styled);
    assert_eq!(line.ends[1].mark, archforge_diagram::figure::EndMark::OpenArrow);
    assert_eq!(archforge_uml::figures::text_slots(archforge_uml::TEMPLATE_BINDING), ["name"]);
    let read = bindings(&mut s, &order_repo);
    assert_eq!(read["binds"][0]["arguments"][0]["argument"]["name"], json!("Order"));
    assert_eq!(
        read["binds"][0]["arguments"][1],
        json!({ "parameter": { "id": key, "name": "Key" }, "argument": read["binds"][0]["arguments"][1]["argument"], "default": true })
    );
    assert_eq!(bindings(&mut s, &shop.repository)["bound_by"][0]["id"], json!(b));
    let rels = s.execute("uml.relationship.list", &json!({ "class": shop.repository })).unwrap().value;
    assert_eq!(rels["relationships"].as_array().unwrap().iter().filter(|r| r["kind"] == json!("template_binding")).count(), 1);
    let e = refused(&mut s, "uml.relationship.rename", json!({ "relationship": b, "name": "x" }));
    assert!(e.contains("no association or dependency"), "{e}");
    let st = s.doc();
    assert!(!st.universe().conforms(archforge_uml::TEMPLATE_BINDING, archforge_mof::TypeRef::Class(archforge_uml::DEPENDENCY)));
    let d2 = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "name": "Overview", "element": shop.shop }));
    for (c, x) in [(&order_repo, 0.0), (&shop.repository, 400.0)] {
        run(&mut s, "diagram.place", json!({ "diagram": d2, "element": c, "x": x, "y": 0.0 }));
    }
    let node = |s: &S, d: &str, c: &str| {
        let st = s.doc();
        archforge_diagram::views_of(st, obj(st, c))
            .2
            .into_iter()
            .find(|n| archforge_diagram::diagram_of(st, *n) == Some(obj(st, d)))
            .map(|n| st.uuid(n).unwrap().to_string())
            .unwrap()
    };
    for d in [&shop.d, &d2] {
        let (from, to) = (node(&s, d, &order_repo), node(&s, d, &shop.repository));
        let e = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": b, "source": from, "target": to }));
        run(&mut s, "diagram.label", json!({ "edge": e, "kind": "name", "at": "middle" }));
    }
    let st = s.doc();
    assert_eq!(archforge_diagram::views_of(st, binding).1.len(), 2, "a line on each diagram");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "name": "Item" }));
    run(&mut s, "uml.class.rename", json!({ "class": shop.order, "name": "Purchase" }));
    assert_eq!(label(&s, &b), "«bind» <Item -> Purchase, Key -> Integer>");
    assert_eq!(templates::users(s.doc(), obj(s.doc(), &t))[0].0, obj(s.doc(), &b));
}

#[test]
fn a_binding_missing_an_argument_or_with_one_that_does_not_fit_is_refused() {
    let (mut s, shop, t, _key, order_repo) = templated();
    let el = listed(&mut s, &shop.repository)[0]["element"].as_str().unwrap().to_string();
    let iface = run(&mut s, "uml.interface.add", json!({ "package": shop.shop, "name": "Store" }));
    let undo = s.undo_label().map(str::to_string);
    let add = |args: Json| json!({ "bound": order_repo, "template": shop.repository, "arguments": args });
    for (p, said) in [
        (add(json!({})), "Repository needs an argument for T (a class), which has no default"),
        (add(json!({ "T": shop.repository })), "Repository does not fit T: its argument is a class and must be Entity or specialize it"),
        (add(json!({ "T": shop.money })), "Money does not fit T"),
        (add(json!({ "T": shop.order, "Key": shop.order })), "Order does not fit Key: its argument is a data type"),
        (add(json!({ "T": shop.order, "Key": "Decimal" })), "neither a classifier's id nor one of the built-in types"),
        (add(json!({ "T": el })), "is the template parameter T of Repository"),
        (add(json!({ "T": shop.order, "U": shop.order })), "its parameters are T, Key"),
        (add(json!({ "T": shop.order, t.as_str(): shop.order })), "T is given twice"),
        (json!({ "bound": order_repo, "template": shop.order, "arguments": {} }), "has no template parameter, so it is no template"),
        (
            json!({ "bound": iface, "template": shop.repository, "arguments": { "T": shop.order } }),
            "a template is bound by a classifier of its own kind",
        ),
        (json!({ "bound": shop.repository, "template": shop.repository, "arguments": { "T": shop.order } }), "a template does not bind itself"),
        (json!({ "bound": shop.status, "template": shop.repository, "arguments": { "T": shop.order } }), "only a class, an interface or a data type"),
    ] {
        let e = refused(&mut s, "uml.template-binding.add", p);
        assert!(e.contains(said), "{said}: {e}");
    }
    assert_eq!(s.undo_label().map(str::to_string), undo, "no undo step");
    let gone = "00000000-0000-7000-8000-000000000000";
    for (key, typed) in [(gone, true), ("U", false)] {
        let p = add(json!({ "T": shop.order, key: shop.order }));
        let Err(archforge_engine::EngineError::Failed { error: e, .. }) = s.execute("uml.template-binding.add", &p) else {
            panic!("{key}: not refused")
        };
        assert_eq!(e.message, format!("Repository has no template parameter {key:?}; its parameters are T, Key"));
        let reason = typed.then(|| archforge_engine::Reason::NoElement { id: key.into() });
        assert_eq!(e.reason, reason, "{key}");
    }
    let b = run(&mut s, "uml.template-binding.add", add(json!({ "T": shop.order })));
    let e = refused(&mut s, "uml.template-binding.add", add(json!({ "T": shop.order })));
    assert!(e.contains("OrderRepository binds Repository already"), "{e}");
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": order_repo, "name": "E", "default": shop.order }));
    let e = refused(&mut s, "uml.template-binding.add", json!({ "bound": shop.repository, "template": order_repo }));
    assert!(e.contains("which would make a cycle"), "{e}");
    assert!(alive(&s, &b));
}

#[test]
fn an_argument_names_its_parameter_whatever_the_case() {
    let mut s = session();
    let shop = shop(&mut s);
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "\u{c9}" }));
    let bound = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "OrderRepository" }));
    let add = |arguments: Json| json!({ "bound": bound, "template": shop.repository, "arguments": arguments });
    let e = refused(&mut s, "uml.template-binding.add", add(json!({ "\u{c9}": shop.order, "\u{e9}": shop.entity })));
    assert!(e.contains("\u{c9} is given twice"), "{e}");
    let b = one_step(&mut s, "uml.template-binding.add", add(json!({ "\u{e9}": shop.order })));
    assert_eq!(label(&s, &b), "\u{ab}bind\u{bb} <\u{c9} -> Order>");
    one_step(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "\u{e9}": shop.entity } }));
    let read = bindings(&mut s, &bound);
    let argument = &read["binds"][0]["arguments"][0];
    assert_eq!((&argument["parameter"]["id"], &argument["argument"]["name"]), (&json!(parameter), &json!("Entity")));
    run(&mut s, "element.remove", json!({ "ids": [b] }));
    let other = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "K" }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": parameter, "name": other.to_uppercase() }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": parameter, "default": shop.entity }));
    run(&mut s, "uml.template-binding.add", add(json!({ &other: shop.order })));
    let read = bindings(&mut s, &bound);
    let given = |id: &str| {
        let all = read["binds"][0]["arguments"].as_array().unwrap();
        all.iter().find(|a| a["parameter"]["id"] == id).map(|a| a["argument"]["name"].clone())
    };
    assert_eq!(given(&other), Some(json!("Order")));
}

#[test]
fn a_parameter_left_out_uses_its_default() {
    let (mut s, shop, t, key, order_repo) = templated();
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order } }));
    assert_eq!(label(&s, &b), "«bind» <T -> Order, Key -> Integer>");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": shop.money }));
    assert_eq!(label(&s, &b), "«bind» <T -> Order, Key -> Money>", "the default as it is now");
    let e = refused(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": "" }));
    assert!(e.contains("OrderRepository binds Repository and gives Key no argument, so Key needs a default"), "{e}");
    let e = refused(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "V", "kind": "enumeration" }));
    assert!(e.contains("gives V no argument, so V needs a default"), "{e}");
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "V", "kind": "enumeration", "default": shop.status }));
    assert_eq!(label(&s, &b), "«bind» <T -> Order, Key -> Money, V -> Status>");
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": t, "default": "" }));
    run(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "Key": "Integer" } }));
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": key, "default": "" }));
    assert_eq!(label(&s, &b), "«bind» <T -> Order, Key -> Integer, V -> Status>");
}

#[test]
fn a_binding_is_edited_with_undo_and_redo() {
    let (mut s, shop, _t, _key, order_repo) = templated();
    let b = run(
        &mut s,
        "uml.template-binding.add",
        json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order, "Key": shop.money } }),
    );
    let invoice = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Invoice" }));
    run(&mut s, "uml.generalization.add", json!({ "specific": invoice, "general": shop.entity }));
    one_step(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "T": invoice } }));
    assert_eq!(label(&s, &b), "«bind» <T -> Invoice, Key -> Money>", "Key not named keeps its argument");
    one_step(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "Key": "" } }));
    assert_eq!(label(&s, &b), "«bind» <T -> Invoice, Key -> Integer>", "back to the default");
    let e = refused(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "T": "" } }));
    assert!(e.contains("T has no default"), "{e}");
    let e = refused(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "T": shop.repository } }));
    assert!(e.contains("does not fit T"), "{e}");
    let other = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "InvoiceRepository" }));
    run(&mut s, "diagram.place", json!({ "diagram": shop.d, "element": other, "x": 400.0, "y": 400.0 }));
    let node = |s: &S, c: &str| {
        let st = s.doc();
        st.uuid(archforge_diagram::views_of(st, obj(st, c)).2[0]).unwrap().to_string()
    };
    let (from, to) = (node(&s, &order_repo), node(&s, &shop.repository));
    run(&mut s, "diagram.connect", json!({ "diagram": shop.d, "element": b, "source": from, "target": to }));
    one_step(&mut s, "uml.template-binding.set", json!({ "binding": b, "bound": other }));
    let st = s.doc();
    assert_eq!(templates::bound_element(st, obj(st, &b)), Some(obj(st, &other)));
    assert!(archforge_uml::bindings::bindings_of(st, obj(st, &order_repo)).is_empty());
    let edge = archforge_diagram::views_of(st, obj(st, &b)).1[0];
    assert_eq!(st.get(edge, archforge_diagram::edge::SOURCE).unwrap().as_ref().map(|n| st.uuid(n).unwrap().to_string()), Some(node(&s, &other)));
    assert_eq!(label(&s, &b), "«bind» <T -> Invoice, Key -> Integer>");
    one_step(&mut s, "uml.relationship.reconnect", json!({ "relationship": b, "end": "source", "class": order_repo }));
    let pair = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Pair" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": pair, "name": "A" }));
    let e = refused(&mut s, "uml.relationship.reconnect", json!({ "relationship": b, "end": "target", "class": pair }));
    assert!(e.contains("Pair needs an argument for A") && e.contains("uml.template-binding.set"), "{e}");
    one_step(&mut s, "uml.template-binding.set", json!({ "binding": b, "template": pair, "arguments": { "A": shop.order } }));
    assert_eq!(label(&s, &b), "«bind» <A -> Order>", "the old template's arguments went");
    let st = s.doc();
    assert_eq!(archforge_uml::bindings::substitutions(st, obj(st, &b)).len(), 1);
    assert!(archforge_diagram::views_of(st, obj(st, &b)).1.is_empty(), "the diagram does not show Pair, so the line goes");
}

#[test]
fn removing_what_a_binding_names_is_refused_or_takes_the_binding_along() {
    let (mut s, shop, t, _key, order_repo) = templated();
    let b = run(
        &mut s,
        "uml.template-binding.add",
        json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order, "Key": shop.money } }),
    );
    let undo = s.undo_label().map(str::to_string);
    let e = refused(&mut s, "element.remove", json!({ "ids": [shop.order] }));
    assert!(e.contains("OrderRepository binds Repository with T -> Order, so Order is its argument; change or remove that binding"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [shop.money] }));
    assert!(e.contains("Key -> Money"), "{e}");
    let e = refused(&mut s, "element.remove", json!({ "ids": [t] }));
    assert!(e.contains("OrderRepository binds T to Order"), "{e}");
    assert_eq!(s.undo_label().map(str::to_string), undo, "no undo step");
    let before = picture(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [shop.order, order_repo] }));
    assert!(!alive(&s, &b) && !alive(&s, &shop.order));
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
    let subs: Vec<Obj> = archforge_uml::bindings::substitutions(s.doc(), obj(s.doc(), &b));
    one_step(&mut s, "element.remove", json!({ "ids": [b] }));
    assert!(subs.iter().all(|x| !s.doc().is_alive(*x)) && alive(&s, &order_repo));
    s.undo().unwrap();
    run(&mut s, "element.remove", json!({ "ids": [shop.repository] }));
    assert!(!alive(&s, &b) && alive(&s, &order_repo));
}

#[test]
fn removing_the_default_a_binding_relies_on_is_refused() {
    let (mut s, shop, t, _key, order_repo) = templated();
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": shop.shop, "name": name }));
    let (fallback, holder) = (class(&mut s, "Fallback"), class(&mut s, "Holder"));
    let inside = run(&mut s, "uml.nested.add", json!({ "owner": holder, "kind": "class", "name": "Inside" }));
    let v = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "V", "default": fallback }));
    one_step(&mut s, "element.remove", json!({ "ids": [fallback] }));
    s.undo().unwrap();
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order } }));
    let e = refused(&mut s, "element.remove", json!({ "ids": [fallback] }));
    assert!(e.contains("OrderRepository binds Repository with V -> Fallback, the default of V; give V another default"), "{e}");
    assert!(e.contains(&b), "the binding named: {e}");
    for with in [&order_repo, &b, &shop.repository, &v] {
        one_step(&mut s, "element.remove", json!({ "ids": [fallback, with] }));
        assert!(!alive(&s, &fallback) && !alive(&s, with));
        s.undo().unwrap();
    }
    run(&mut s, "uml.template-parameter.set", json!({ "parameter": v, "default": inside }));
    let e = refused(&mut s, "element.remove", json!({ "ids": [holder] }));
    assert!(e.contains("V -> Inside, the default of V"), "{e}");
    run(&mut s, "uml.template-binding.set", json!({ "binding": b, "arguments": { "V": shop.order } }));
    one_step(&mut s, "element.remove", json!({ "ids": [holder] }));
    assert_eq!(label(&s, &b), "\u{ab}bind\u{bb} <T -> Order, Key -> Integer, V -> Order>");
    assert!(!alive(&s, &inside) && alive(&s, &t));
}

#[test]
fn bindings_are_saved_and_read_back_identical() {
    let (mut s, shop, _t, _key, order_repo) = templated();
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order } }));
    let (tables, junctions) = tables();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = store(1 << 31);
    rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert_eq!(rows::snapshot(&back, &tables, &junctions).unwrap(), saved);
    assert!(back.first_problem().is_none(), "{:?}", back.first_problem());
    let mut back = session_over(back);
    assert_eq!(bindings(&mut back, &order_repo), bindings(&mut s, &order_repo));
    assert_eq!(label(&back, &b), "«bind» <T -> Order, Key -> Integer>");
}

#[test]
fn the_sweep_over_bindings_breaks_nothing() {
    let (mut s, shop, t, _key, order_repo) = templated();
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": order_repo, "template": shop.repository, "arguments": { "T": shop.order } }));
    let listed: Vec<String> = s.registry().infos(&s.facts()).into_iter().map(|i| i.id.to_string()).collect();
    for cmd in ["uml.template-binding.add", "uml.template-binding.set", "uml.template-binding.list"] {
        assert!(listed.iter().any(|l| l == cmd), "{cmd} is swept");
    }
    let ids = [b.as_str(), t.as_str(), order_repo.as_str(), shop.repository.as_str(), shop.order.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, picture).unwrap();
    assert!(calls > 20, "{calls}");
}

#[test]
fn every_binding_rule_broken_carries_its_reason_typed() {
    use archforge_engine::{End, EngineError, Reason};
    let mut s = session();
    let shop = shop(&mut s);
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.order, "name": "U" }));
    let b = run(&mut s, "uml.template-binding.add", json!({ "bound": shop.order, "template": shop.repository, "arguments": { "T": shop.entity } }));
    let bind = |bound: &str, template: &str| json!({ "bound": bound, "template": template, "arguments": { "T": shop.entity } });
    let (add, set, reconnect) = ("uml.template-binding.add", "uml.template-binding.set", "uml.relationship.reconnect");
    let cases = [
        (
            add,
            bind(&shop.status, &shop.repository),
            Reason::WrongEnd { relationship: "binding", end: End::Source, kind: "enumeration" },
            "only a class",
        ),
        (add, bind(&shop.entity, &shop.money), Reason::WrongEnd { relationship: "binding", end: End::Target, kind: "data type" }, "no template"),
        (add, bind(&shop.money, &shop.repository), Reason::KindsDiffer { relationship: "binding" }, "of its own kind"),
        (add, bind(&shop.repository, &shop.repository), Reason::Itself { relationship: "binding", kind: "class" }, "does not bind itself"),
        (add, bind(&shop.order, &shop.repository), Reason::Again { relationship: "binding" }, "binds Repository already"),
        (add, bind(&shop.repository, &shop.order), Reason::Cycle { relationship: "binding" }, "would make a cycle"),
        (
            set,
            json!({ "binding": b, "bound": shop.status }),
            Reason::WrongEnd { relationship: "binding", end: End::Source, kind: "enumeration" },
            "only a class",
        ),
        (
            reconnect,
            json!({ "relationship": b, "end": "target", "class": shop.money }),
            Reason::WrongEnd { relationship: "binding", end: End::Target, kind: "data type" },
            "no template",
        ),
    ];
    for (cmd, p, reason, english) in cases {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, Some(reason), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    }
}

#[test]
fn every_template_rule_broken_carries_its_reason_typed() {
    use archforge_engine::{EngineError, Parameter, Reason};
    let mut s = session();
    let shop = shop(&mut s);
    let t = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    run(&mut s, "uml.template-binding.add", json!({ "bound": shop.order, "template": shop.repository, "arguments": { "T": shop.entity } }));
    let m = run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.money, "name": "M", "kind": "data-type", "default": shop.status }));
    let price = run(&mut s, "uml.data-type.add", json!({ "package": shop.shop, "name": "Price" }));
    run(&mut s, "uml.template-binding.add", json!({ "bound": price, "template": shop.money }));
    let big = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Big" }));
    for i in 0..templates::MAX_PARAMETERS {
        run(&mut s, "uml.template-parameter.add", json!({ "classifier": big, "name": format!("P{i}") }));
    }
    let at = |name: &str, kind, template: &str, bound: &str, argument: &str| {
        let [name, template, bound, argument] = [name, template, bound, argument].map(String::from);
        Box::new(Parameter { name, kind, constraint: None, template, bound, argument })
    };
    let on = |mut p: Json| {
        p["classifier"] = json!(shop.repository);
        p
    };
    let (add, set, remove) = ("uml.template-parameter.add", "uml.template-parameter.set", "element.remove");
    let cases = [
        (add, on(json!({ "name": "V", "kind": "value" })), Reason::KindNotSupported { kind: "value" }, "not supported yet"),
        (add, on(json!({ "name": "C", "constraint": shop.money })), Reason::Misfit(at("C", "class", "", "", "")), "constrain it to a class"),
        (add, on(json!({ "name": "D", "default": shop.status })), Reason::DefaultMisfit(at("D", "", "", "", "Status")), "a default of a class"),
        (
            add,
            on(json!({ "name": "E", "constraint": shop.entity, "default": shop.repository })),
            Reason::DefaultMisfit(at("E", "", "", "", "Repository")),
            "neither is Entity",
        ),
        (
            add,
            json!({ "classifier": big, "name": "Q" }),
            Reason::TooMany { kind: "template parameter", max: templates::MAX_PARAMETERS },
            "at most 32",
        ),
        (add, on(json!({ "name": "U" })), Reason::NeedsDefault(at("U", "", "Repository", "Order", "")), "needs a default"),
        (
            set,
            json!({ "parameter": t, "kind": "interface" }),
            Reason::WouldNotFit(at("T", "class", "Repository", "Order", "Entity")),
            "not an interface",
        ),
        (remove, json!({ "ids": [t] }), Reason::ParameterInUse(at("T", "class", "Repository", "Order", "Entity")), "then remove T"),
        (remove, json!({ "ids": [m] }), Reason::LastParameter(at("M", "data type", "Money", "Price", "")), "its last template parameter"),
    ];
    for (cmd, p, reason, english) in cases {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, Some(reason), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    }
}

#[test]
fn every_argument_rule_broken_carries_its_reason_typed() {
    use archforge_engine::{EngineError, Parameter, Reason};
    let mut s = session();
    let types = run(&mut s, "uml.package.add", json!({ "name": "Types" }));
    let integer = run(&mut s, "uml.class.add", json!({ "package": types, "name": "Integral" }));
    let (tables, junctions) = tables();
    let mut st = store(1 << 30);
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    st.set(obj(&st, &integer), archforge_uml::named_element::NAME, Value::str("Integer")).unwrap();
    let mut s = session_over(st);
    let shop = shop(&mut s);
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.repository, "name": "T" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shop.money, "name": "M", "kind": "data-type", "default": shop.status }));
    let price = run(&mut s, "uml.data-type.add", json!({ "package": shop.shop, "name": "Price" }));
    let priced = run(&mut s, "uml.template-binding.add", json!({ "bound": price, "template": shop.money }));
    let boxed = run(&mut s, "uml.class.add", json!({ "package": shop.shop, "name": "Box" }));
    for name in ["U", "V"] {
        run(&mut s, "uml.template-parameter.add", json!({ "classifier": boxed, "name": name }));
    }
    let held =
        run(&mut s, "uml.template-binding.add", json!({ "bound": shop.order, "template": shop.repository, "arguments": { "T": shop.entity } }));
    let bind = |arguments: Json| json!({ "bound": shop.entity, "template": shop.repository, "arguments": arguments });
    let many: serde_json::Map<String, Json> = (0..=templates::MAX_PARAMETERS).map(|i| (format!("P{i}"), json!(shop.order))).collect();
    let misfit = Parameter { name: "T".into(), kind: "class", template: "Repository".into(), argument: "Money".into(), ..Parameter::default() };
    let class = |name: &str, template: &str| Parameter { name: name.into(), kind: "class", template: template.into(), ..Parameter::default() };
    let needs = Reason::NeedsArgument(Box::new([class("T", "Repository")]));
    let box_needs = Reason::NeedsArgument(Box::new([class("U", "Box"), class("V", "Box")]));
    let too_many = format!("{} arguments", templates::MAX_PARAMETERS + 1);
    let add = "uml.template-binding.add";
    let cases = [
        (add, bind(json!({ "T": shop.money })), Reason::Misfit(Box::new(misfit)), "Money does not fit T"),
        (add, bind(json!({})), needs.clone(), "needs an argument for T"),
        (add, bind(json!({ "T": "" })), needs, "cannot go back to a default"),
        (add, bind(Json::Object(many)), Reason::TooMany { kind: "template parameter", max: templates::MAX_PARAMETERS }, too_many.as_str()),
        (
            "uml.template-binding.set",
            json!({ "binding": held, "template": boxed }),
            box_needs.clone(),
            "needs an argument for U (a class), V (a class)",
        ),
        (
            "uml.relationship.reconnect",
            json!({ "relationship": held, "end": "target", "class": boxed }),
            box_needs,
            "together with uml.template-binding.set",
        ),
        (
            "uml.template-binding.set",
            json!({ "binding": priced, "arguments": { "M": "Integer" } }),
            Reason::BuiltInTaken { kind: "class", name: "Integer".into() },
            "rename it",
        ),
    ];
    for (cmd, p, reason, english) in cases {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!(error.reason, Some(reason), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    }
}
