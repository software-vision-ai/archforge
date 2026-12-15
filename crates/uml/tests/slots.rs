//! Values on objects (AR-952): the features an object of a classifier may have a slot for, its own
//! and those it inherits at any depth, without any that another of them redefines (UML 2.5.1,
//! `Classifier::allSlottableFeatures`).
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::slots::slottable_features;
use archforge_uml::{ALONE, association, class, classifier, generalization, named_element, property, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// Ids counted up from `start`, so two stores never share one.
fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// A store over the core, the diagrams and UML.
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

/// A session over `st`.
fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A session over a store with the project's Model and the package P, whose id it gives.
fn session() -> (S, String) {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let mut s = session_over(st);
    let p = run(&mut s, "uml.package.add", json!({ "name": "P" }));
    (s, p)
}

/// `s`'s model as saving it as rows and opening them again gives it.
fn reopened(s: &S, start: u64) -> Store {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(start);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    st
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The element with the id `id`.
fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// A new class of the package `p`.
fn class_named(s: &mut S, p: &str, name: &str) -> String {
    run(s, "uml.class.add", json!({ "package": p, "name": name }))
}

/// Makes `specific` a specialization of `general`.
fn specialize(s: &mut S, specific: &str, general: &str) {
    run(s, "uml.generalization.add", json!({ "specific": specific, "general": general }));
}

/// A new attribute `name` of `class`, an Integer, with the fields of `extra` besides.
fn attribute(s: &mut S, class: &str, name: &str, extra: Json) -> String {
    let mut p = json!({ "class": class, "name": name, "type": "Integer" });
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    run(s, "uml.attribute.add", p)
}

/// The name of `o`.
fn name(st: &Store, o: Obj) -> String {
    st.get(o, named_element::NAME).unwrap().as_str().unwrap_or_default().to_string()
}

/// What an object of the classifiers `classifiers` may have slots for, each as `Owner.name`, in order.
fn slottable(st: &Store, classifiers: &[&str]) -> Vec<String> {
    let classifiers: Vec<Obj> = classifiers.iter().map(|c| obj(st, c)).collect();
    let said = |f: Obj| format!("{}.{}", name(st, st.container(f).unwrap().unwrap().0), name(st, f));
    slottable_features(st, &classifiers).into_iter().map(said).collect()
}

/// An object has slots for its class's own attributes, a private one too, in their order.
#[test]
fn a_class_s_own_attributes_are_slottable() {
    let (mut s, p) = session();
    let d = class_named(&mut s, &p, "D");
    attribute(&mut s, &d, "d1", json!({}));
    attribute(&mut s, &d, "d2", json!({ "visibility": "private" }));
    run(&mut s, "uml.operation.add", json!({ "class": d, "name": "op" }));
    assert_eq!(slottable(s.doc(), &[&d]), ["D.d1", "D.d2"]);
    assert!(slottable(s.doc(), &[]).is_empty(), "an object of no classifier has none");
}

/// It has slots for what its class inherits through every level, the private ones too, the nearest
/// level's first.
#[test]
fn attributes_inherited_at_any_depth_are_slottable_whatever_their_visibility() {
    let (mut s, p) = session();
    let g = class_named(&mut s, &p, "G");
    for (name, visibility) in [("gPub", "public"), ("gPriv", "private"), ("gProt", "protected")] {
        attribute(&mut s, &g, name, json!({ "visibility": visibility }));
    }
    let m = class_named(&mut s, &p, "M");
    attribute(&mut s, &m, "mPub", json!({}));
    attribute(&mut s, &m, "mPriv", json!({ "visibility": "private" }));
    let k = class_named(&mut s, &p, "K");
    attribute(&mut s, &k, "k", json!({}));
    specialize(&mut s, &m, &g);
    specialize(&mut s, &k, &m);
    assert_eq!(slottable(s.doc(), &[&k]), ["K.k", "M.mPub", "M.mPriv", "G.gPub", "G.gPriv", "G.gProt"]);
}

/// The nearest general's attributes come first, whichever of several generals they are reached
/// through: each of the two generals before the one general of the first.
#[test]
fn the_nearest_generals_come_first() {
    let (mut s, p) = session();
    let [far, near, other, k] = ["Far", "Near", "Other", "K"].map(|n| class_named(&mut s, &p, n));
    for (c, a) in [(&far, "f"), (&near, "n"), (&other, "o"), (&k, "k")] {
        attribute(&mut s, c, a, json!({}));
    }
    specialize(&mut s, &k, &near);
    specialize(&mut s, &near, &far);
    specialize(&mut s, &k, &other);
    assert_eq!(slottable(s.doc(), &[&k]), ["K.k", "Near.n", "Other.o", "Far.f"]);
}

/// A redefined attribute is replaced by the one that redefines it, so an object has no slot for it:
/// redefined in the class itself, in a general between the two, public or private, or through
/// another that redefines it in turn.
#[test]
fn a_redefined_attribute_is_not_slottable_wherever_the_redefinition_sits() {
    let (mut s, p) = session();
    let [g, child] = ["G", "Child"].map(|n| class_named(&mut s, &p, n));
    let x = attribute(&mut s, &g, "x", json!({}));
    specialize(&mut s, &child, &g);
    let own = attribute(&mut s, &child, "x", json!({ "redefines": [x] }));
    assert_eq!(slottable(s.doc(), &[&child]), ["Child.x"], "in the class itself");
    assert_eq!(slottable(s.doc(), &[&g]), ["G.x"], "an object of the general keeps its own");

    for visibility in ["public", "private"] {
        let [top, middle, leaf] = ["Top", "Middle", "Leaf"].map(|n| class_named(&mut s, &p, &format!("{n}{visibility}")));
        let y = attribute(&mut s, &top, "y", json!({}));
        specialize(&mut s, &middle, &top);
        attribute(&mut s, &middle, "y", json!({ "redefines": [y], "visibility": visibility }));
        specialize(&mut s, &leaf, &middle);
        assert_eq!(slottable(s.doc(), &[&leaf]), [format!("Middle{visibility}.y")], "in a general between, {visibility}");
    }

    let grandchild = class_named(&mut s, &p, "Grandchild");
    specialize(&mut s, &grandchild, &child);
    attribute(&mut s, &grandchild, "x", json!({ "redefines": [own] }));
    assert_eq!(slottable(s.doc(), &[&grandchild]), ["Grandchild.x"], "through another");
}

/// A feature reached two ways is slottable once. Redefined on one side of the diamond, it is not
/// slottable at its foot, though the other side leaves it as it is.
#[test]
fn a_diamond_gives_a_feature_once_and_a_redefinition_on_one_side_replaces_it() {
    let (mut s, p) = session();
    let [top, left, right, bottom] = ["Top", "Left", "Right", "Bottom"].map(|n| class_named(&mut s, &p, n));
    let t = attribute(&mut s, &top, "t", json!({}));
    for side in [&left, &right] {
        specialize(&mut s, side, &top);
        specialize(&mut s, &bottom, side);
    }
    attribute(&mut s, &left, "l", json!({}));
    attribute(&mut s, &right, "r", json!({}));
    assert_eq!(slottable(s.doc(), &[&bottom]), ["Left.l", "Right.r", "Top.t"]);
    attribute(&mut s, &left, "t", json!({ "redefines": [t] }));
    assert_eq!(slottable(s.doc(), &[&bottom]), ["Left.l", "Left.t", "Right.r"]);
    assert_eq!(slottable(s.doc(), &[&right]), ["Right.r", "Top.t"], "redefined on neither way up from Right");
}

/// An object of several classifiers has what each gives it, once: a redefinition in one of them
/// counts within that one alone, so the other still gives it the feature redefined.
#[test]
fn several_classifiers_give_what_each_gives() {
    let (mut s, p) = session();
    let [person, employee, buyer] = ["Person", "Employee", "Buyer"].map(|n| class_named(&mut s, &p, n));
    let code = attribute(&mut s, &person, "code", json!({}));
    attribute(&mut s, &person, "age", json!({}));
    specialize(&mut s, &employee, &person);
    specialize(&mut s, &buyer, &person);
    attribute(&mut s, &employee, "code", json!({ "redefines": [code] }));
    attribute(&mut s, &buyer, "points", json!({}));
    assert_eq!(slottable(s.doc(), &[&employee]), ["Employee.code", "Person.age"]);
    assert_eq!(slottable(s.doc(), &[&employee, &buyer]), ["Employee.code", "Person.age", "Buyer.points", "Person.code"]);
}

/// An association's ends are slots of its links, not of the objects it joins, until a class owns
/// one as its attribute, as a file may give it: then it is a slot of that class's objects, and of those
/// of a class specializing it.
#[test]
fn an_end_is_slottable_for_the_class_that_owns_it_alone() {
    let (mut s, p) = session();
    let [customer, order, vip] = ["Customer", "Order", "Vip"].map(|n| class_named(&mut s, &p, n));
    attribute(&mut s, &customer, "cname", json!({ "type": "String" }));
    specialize(&mut s, &vip, &customer);
    let places = run(&mut s, "uml.association.add", json!({ "from": customer, "to": order, "name": "places" }));
    run(&mut s, "uml.association.set-end", json!({ "association": places, "end": 1, "role": "orders", "multiplicity": "*" }));
    assert_eq!(slottable(s.doc(), &[&customer]), ["Customer.cname"]);
    assert_eq!(slottable(s.doc(), &[&vip]), ["Customer.cname"]);
    assert!(slottable(s.doc(), &[&order]).is_empty());

    let mut st = reopened(&s, 1 << 40);
    let a = obj(&st, &places);
    let end = archforge_uml::figures::member_ends(&st, a).unwrap()[1];
    st.remove_value(a, association::OWNED_END, &Value::Ref(end)).unwrap();
    st.push(obj(&st, &customer), class::OWNED_ATTRIBUTE, Value::Ref(end)).unwrap();
    if !st.list(a, association::MEMBER_END).unwrap().contains(&Value::Ref(end)) {
        st.insert(a, association::MEMBER_END, 1, Value::Ref(end)).unwrap();
    }
    assert_eq!(slottable(&st, &[&customer]), ["Customer.cname", "Customer.orders"]);
    assert_eq!(slottable(&st, &[&vip]), ["Customer.cname", "Customer.orders"]);
}

/// An object of an association class has slots for its attributes, then for what it joins. One of a
/// class specializing it has slots for those ends too, but for a private one.
#[test]
fn an_association_class_gives_its_attributes_and_its_ends() {
    let (mut s, p) = session();
    let [order, product] = ["Order", "Product"].map(|n| class_named(&mut s, &p, n));
    let line = run(&mut s, "uml.association-class.add", json!({ "from": order, "to": product, "name": "Line" }));
    attribute(&mut s, &line, "qty", json!({ "visibility": "private" }));
    for (end, role) in [(0, "order"), (1, "product")] {
        run(&mut s, "uml.association.set-end", json!({ "association": line, "end": end, "role": role }));
    }
    assert_eq!(slottable(s.doc(), &[&line]), ["Line.qty", "Line.order", "Line.product"]);

    let special = run(&mut s, "uml.association-class.add", json!({ "from": order, "to": product, "name": "Special" }));
    let mut st = reopened(&s, 1 << 40);
    let own: Vec<Obj> = archforge_uml::nary::ends(&st, obj(&st, &special));
    for end in own {
        st.destroy(end).unwrap();
    }
    let up = st.create(archforge_uml::GENERALIZATION).unwrap();
    st.set(up, generalization::GENERAL, Value::Ref(obj(&st, &line))).unwrap();
    st.push(obj(&st, &special), classifier::GENERALIZATION, Value::Ref(up)).unwrap();
    let product_end = archforge_uml::nary::ends(&st, obj(&st, &line))[1];
    assert_eq!(slottable(&st, &[&special]), ["Line.qty", "Line.order", "Line.product"]);
    st.set(product_end, named_element::VISIBILITY, Value::Enum(1)).unwrap();
    assert_eq!(slottable(&st, &[&special]), ["Line.qty", "Line.order"], "the private end is not inherited, the private attribute is");
    assert_eq!(slottable(&st, &[&line]), ["Line.qty", "Line.order", "Line.product"], "its own, whatever the visibility");
}

/// A data type and an interface give their attributes, inherited ones too, as a class does. A class
/// that realizes an interface does not have the interface's attributes, so its objects have no slots
/// for them.
#[test]
fn a_data_type_and_an_interface_give_theirs_but_a_realized_interface_gives_none() {
    let (mut s, p) = session();
    let [base, address] = ["Base", "Address"].map(|n| run(&mut s, "uml.data-type.add", json!({ "package": p, "name": n })));
    attribute(&mut s, &base, "country", json!({ "visibility": "private" }));
    attribute(&mut s, &address, "street", json!({}));
    specialize(&mut s, &address, &base);
    assert_eq!(slottable(s.doc(), &[&address]), ["Address.street", "Base.country"]);

    let [priced, discounted] = ["Priced", "Discounted"].map(|n| run(&mut s, "uml.interface.add", json!({ "package": p, "name": n })));
    attribute(&mut s, &priced, "price", json!({}));
    attribute(&mut s, &discounted, "rate", json!({}));
    specialize(&mut s, &discounted, &priced);
    assert_eq!(slottable(s.doc(), &[&priced]), ["Priced.price"]);
    assert_eq!(slottable(s.doc(), &[&discounted]), ["Discounted.rate", "Priced.price"]);
    let article = class_named(&mut s, &p, "Article");
    run(&mut s, "uml.realization.add", json!({ "class": article, "interface": priced }));
    assert!(slottable(s.doc(), &[&article]).is_empty());
}

/// A circle of generalizations, or of redefinitions, as a file may hold one, is walked once.
#[test]
fn a_circle_a_file_holds_is_walked_once() {
    let (mut s, p) = session();
    let [a, b] = ["A", "B"].map(|n| class_named(&mut s, &p, n));
    let x = attribute(&mut s, &a, "x", json!({}));
    attribute(&mut s, &b, "y", json!({}));
    specialize(&mut s, &a, &b);
    let mut st = reopened(&s, 1 << 40);
    let back = st.create(archforge_uml::GENERALIZATION).unwrap();
    st.set(back, generalization::GENERAL, Value::Ref(obj(&st, &a))).unwrap();
    st.push(obj(&st, &b), classifier::GENERALIZATION, Value::Ref(back)).unwrap();
    assert_eq!(slottable(&st, &[&a]), ["A.x", "B.y"]);
    assert_eq!(slottable(&st, &[&b]), ["B.y", "A.x"]);
    let x = obj(&st, &x);
    st.push(x, property::REDEFINED_PROPERTY, Value::Ref(x)).unwrap();
    assert_eq!(slottable(&st, &[&a]), ["A.x", "B.y"], "a property replaces no other by redefining itself");
}
