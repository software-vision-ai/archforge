//! Values on objects (AR-952): the features an object of a classifier may have a slot for, its own
//! and those it inherits at any depth, without any that another of them redefines (UML 2.5.1,
//! `Classifier::allSlottableFeatures`); and the commands that set, clear and list them, each value
//! read by its feature's type, null told apart from no value, a slot changed in place, one undo
//! step each, and every refusal typed, changing nothing; and the rows an object's card lists its
//! slots in, with the types its diagram shows (AR-953).
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_diagram::figure::{Card, Lead};
use archforge_engine::{Accepted, CommandError, EngineError, Instance, Options, Reason, Session, SlotNames, SlotRule, ValueMisfit, Values};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::slots::slottable_features;
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, EXPRESSION, LITERAL_INTEGER, LITERAL_NULL, OPAQUE_EXPRESSION, SLOT, STRUCTURE_DIAGRAM, association, class, classifier, expression,
    figures, generalization, instance_specification, instance_value, named_element, objects, opaque_expression, property, registry, slot, slot_types,
    typed_element,
};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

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
    copied(s.doc(), start)
}

/// The model of `st` as saving it as rows and opening them again gives it.
fn copied(st: &Store, start: u64) -> Store {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(st, &tables, &junctions).unwrap();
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
    let given = slottable_features(st, &classifiers);
    given.into_iter().map(said).collect()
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

/// `cmd` refused, changing neither the model nor its history.
fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let (before, undo) = (picture(s.doc()), s.undo_label().map(str::to_string));
    match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => {
            assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
            assert_eq!(s.undo_label().map(str::to_string), undo, "{cmd} {p} left the history as it was");
            error
        }
        Err(other) => panic!("{cmd} {p}: not a refusal: {other}"),
        Ok(_) => panic!("{cmd} {p} was carried out; it should be refused"),
    }
}

/// Every live object with its class, container and stored values.
fn picture(st: &Store) -> Vec<String> {
    let u = st.universe();
    let values = |o: Obj, p| format!("{:?}", st.list(o, p).ok().or_else(|| st.get(o, p).ok().map(|v| vec![v])));
    st.alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let stored: Vec<String> = u.info(class).unwrap().stored.iter().map(|p| values(o, *p)).collect();
            format!("{o:?} {class:?} {:?} {stored:?}", st.container(o).unwrap())
        })
        .collect()
}

/// `cmd` changes the model as one undo step: undone it leaves the model as it was, redone as it
/// made it.
fn one_step(s: &mut S, cmd: &str, p: Json) {
    let before = picture(s.doc());
    run(s, cmd, p.clone());
    let after = picture(s.doc());
    assert_ne!(after, before, "{cmd} {p} changed something");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd} {p}");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd} {p}");
}

/// A model of the package P: the enumeration Status (Active, Retired), the primitive type Sku, the
/// class Person (name : String, age : Integer, height : Real, member : Boolean, limit :
/// UnlimitedNatural, status : Status, sku : Sku, note untyped, friend : Person [0..1], tags : String
/// [0..3], marks : Integer [2..4] nonunique), Employee specializing it (salary : Integer, private),
/// and don, an object of Employee.
struct Family {
    s: S,
    p: String,
    person: String,
    employee: String,
    don: String,
}

fn family() -> Family {
    let (mut s, p) = session();
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": p, "name": "Status" }));
    for l in ["Active", "Retired"] {
        run(&mut s, "uml.literal.add", json!({ "enumeration": status, "name": l }));
    }
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": p, "name": "Sku" }));
    let person = class_named(&mut s, &p, "Person");
    for (name, ty) in [
        ("name", "String"),
        ("age", "Integer"),
        ("height", "Real"),
        ("member", "Boolean"),
        ("limit", "UnlimitedNatural"),
        ("status", &status),
        ("sku", &sku),
        ("note", ""),
    ] {
        attribute(&mut s, &person, name, json!({ "type": ty }));
    }
    attribute(&mut s, &person, "friend", json!({ "type": person, "multiplicity": "0..1" }));
    attribute(&mut s, &person, "tags", json!({ "type": "String", "multiplicity": "0..3" }));
    attribute(&mut s, &person, "marks", json!({ "multiplicity": "2..4", "unique": false }));
    let employee = class_named(&mut s, &p, "Employee");
    specialize(&mut s, &employee, &person);
    attribute(&mut s, &employee, "salary", json!({ "visibility": "private" }));
    let don = run(&mut s, "uml.object.add", json!({ "package": p, "name": "don", "classifiers": [employee] }));
    Family { s, p, person, employee, don }
}

impl Family {
    /// Sets don's `feature` to `values`.
    fn set(&mut self, feature: &str, values: Json) {
        one_step(&mut self.s, "uml.slot.set", json!({ "object": self.don, "feature": feature, "values": values }));
    }

    /// The refusal of don's `feature` set to `values`.
    fn refused(&mut self, feature: &str, values: Json) -> CommandError {
        refusal(&mut self.s, "uml.slot.set", json!({ "object": self.don, "feature": feature, "values": values }))
    }

    /// What `uml.slot.list` gives for don.
    fn listed(&mut self) -> Vec<Json> {
        listed(&mut self.s, &self.don)
    }

    /// The row `uml.slot.list` gives for don's feature named `feature`.
    fn row(&mut self, feature: &str) -> Json {
        self.listed().into_iter().find(|r| r["name"] == feature).unwrap_or_else(|| panic!("no row {feature}"))
    }

    /// The id of don's feature named `feature`.
    fn id(&mut self, feature: &str) -> String {
        self.row(feature)["id"].as_str().unwrap().to_string()
    }

    /// The model copied, as saving and opening it again copies it, for a test to change it as a file may
    /// have it, and to go on with.
    fn edited(mut self, edit: impl FnOnce(&mut Store)) -> Family {
        let mut st = reopened(&self.s, 1 << 40);
        edit(&mut st);
        self.s = session_over(st);
        self
    }
}

/// What `uml.slot.list` gives for `object`.
fn listed(s: &mut S, object: &str) -> Vec<Json> {
    let out = s.execute("uml.slot.list", &json!({ "object": object })).unwrap();
    out.value["features"].as_array().unwrap().clone()
}

/// The slots of the object `o`, each with its feature's name and its values: each a specification
/// with what it holds.
fn slots(st: &Store, o: Obj) -> Vec<(Obj, String, Vec<(Obj, Option<Given>)>)> {
    objects::slots(st, o)
        .into_iter()
        .map(|s| {
            let feature = st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref().unwrap();
            let held = st.list(s, slot::VALUE).unwrap().iter().filter_map(Value::as_ref).map(|v| (v, values::stored(st, v))).collect();
            (s, name(st, feature), held)
        })
        .collect()
}

/// The one slot the object `o` has, with its values.
fn only_slot(st: &Store, o: &str) -> (Obj, Vec<(Obj, Option<Given>)>) {
    let mut all = slots(st, obj(st, o));
    assert_eq!(all.len(), 1, "{all:?}");
    let (s, _, held) = all.remove(0);
    (s, held)
}

/// A slot of `object` for `feature` holding the specifications `held`, as a file may give one.
fn file_slot(st: &mut Store, object: Obj, feature: Obj, held: &[Obj]) -> Obj {
    let s = st.create(SLOT).unwrap();
    st.set(s, slot::DEFINING_FEATURE, Value::Ref(feature)).unwrap();
    for v in held {
        st.push(s, slot::VALUE, Value::Ref(*v)).unwrap();
    }
    st.push(object, instance_specification::SLOT, Value::Ref(s)).unwrap();
    s
}

/// The value specification of `class`, whose text `prop` holds `text`, as a file may give one.
fn file_value(st: &mut Store, class: ClassId, prop: archforge_mof::PropId, texts: &[&str]) -> Obj {
    let v = st.create(class).unwrap();
    for t in texts {
        match st.push(v, prop, Value::str(t)) {
            Ok(_) => {}
            Err(_) => st.set(v, prop, Value::str(t)).unwrap(),
        }
    }
    v
}

/// A slot's refusal, typed.
fn slot_refused(feature: &str, why: SlotRule) -> Option<Reason> {
    Some(Reason::SlotRefused { object: "don".into(), feature: feature.into(), why })
}

/// A slot's values' refusal, typed.
fn misfit(feature: &str, misfit: ValueMisfit) -> Option<Reason> {
    Some(Reason::Values(Box::new(Values { property: feature.into(), misfit })))
}

/// A value is set by its feature's name or id, read by the feature's type and kept typed by it, an
/// inherited one and a private one like the class's own, each in one undo step; a feature of the
/// model's own primitive type or of no type keeps its text. The list gives every value back as it
/// was typed.
#[test]
fn a_value_is_set_by_its_feature_and_read_by_the_feature_s_type() {
    let mut f = family();
    for (feature, typed, text) in [
        ("name", "Don \\\"D\\\" Q", "Don \\\"D\\\" Q"),
        ("age", " 30 ", "30"),
        ("height", "1.8e0", "1.8"),
        ("member", "True", "true"),
        ("limit", "*", "*"),
        ("status", "retired", "Retired"),
        ("sku", "AB-12", "AB-12"),
        ("note", "see below", "see below"),
        ("salary", "100", "100"),
    ] {
        f.set(feature, json!([typed]));
        assert_eq!(f.row(feature)["values"], json!([text]), "{feature}");
    }
    let st = f.s.doc();
    let one = |o: Obj, prop| st.get(o, prop).unwrap().as_ref();
    let kept: Vec<Given> = slots(st, obj(st, &f.don))
        .into_iter()
        .map(|(s, feature, held)| {
            let [(v, given)] = held.as_slice() else { panic!("{feature}: {held:?}") };
            let property = one(s, slot::DEFINING_FEATURE).unwrap();
            assert_eq!(one(*v, typed_element::TYPE), one(property, typed_element::TYPE), "{feature} is typed as its feature is");
            given.clone().unwrap()
        })
        .collect();
    let retired = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ENUMERATION_LITERAL) && name(st, *o) == "Retired").unwrap();
    assert_eq!(
        kept,
        [
            Given::String("Don \"D\" Q".into()),
            Given::Integer(30),
            Given::Real(1.8),
            Given::Boolean(true),
            Given::Unlimited(None),
            Given::Literal(retired),
            Given::Opaque("AB-12".into()),
            Given::Opaque("see below".into()),
            Given::Integer(100),
        ]
    );
    let age = f.id("age");
    f.set(&age, json!(["31"]));
    assert_eq!(f.row("age")["values"], json!(["31"]), "by its id");
    f.set("AGE", json!(["32"]));
    assert_eq!(f.row("age")["values"], json!(["32"]), "by its name, whatever the case");
}

/// An explicit null, no value and the String "null" are three things: null is a value of its own,
/// listed as null in the values; a cleared feature has no values at all; and null typed is that text.
#[test]
fn null_no_value_and_the_text_null_are_told_apart() {
    let mut f = family();
    assert_eq!(f.row("name")["values"], Json::Null, "not set");
    f.set("name", json!([null]));
    assert_eq!((f.row("name")["values"].clone(), f.row("name")["slots"].clone()), (json!([null]), json!(1)));
    let (s, held) = only_slot(f.s.doc(), &f.don);
    assert_eq!((held.len(), held[0].1.clone()), (1, Some(Given::Null)));
    assert_eq!(objects::slot_text(f.s.doc(), s), "name = null");
    f.set("name", json!(["null"]));
    assert_eq!(f.row("name")["values"], json!(["null"]));
    let (s, held) = only_slot(f.s.doc(), &f.don);
    assert_eq!((held[0].1.clone(), objects::slot_text(f.s.doc(), s).as_str()), (Some(Given::String("null".into())), "name = \"null\""));
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "name" }));
    assert_eq!((f.row("name")["values"].clone(), f.row("name")["slots"].clone()), (Json::Null, json!(0)));
    assert!(slots(f.s.doc(), obj(f.s.doc(), &f.don)).is_empty());
}

/// Several values keep the order given, fewer than the lower bound are accepted, as an object may be
/// described in part, and a value twice where the feature is not unique.
#[test]
fn values_keep_their_order_and_may_be_fewer_than_the_lower_bound() {
    let mut f = family();
    f.set("tags", json!(["tall", "old", "kind"]));
    assert_eq!(f.row("tags")["values"], json!(["tall", "old", "kind"]));
    f.set("marks", json!(["5"]));
    assert_eq!(f.row("marks")["values"], json!(["5"]), "one of two to four");
    f.set("marks", json!(["5", "3", "5"]));
    assert_eq!(f.row("marks")["values"], json!(["5", "3", "5"]));
}

/// Set again, a feature keeps its slot, and the slot each value that stays: one whose kind fits is
/// written in place, one of another kind replaced at its place, more are added at the end and fewer
/// take the rest away. The values it has already are no change.
#[test]
fn a_slot_and_its_values_are_edited_in_place() {
    let mut f = family();
    f.set("marks", json!(["1", "2", "3"]));
    let (s, first) = only_slot(f.s.doc(), &f.don);
    let ids: Vec<Obj> = first.iter().map(|(v, _)| *v).collect();
    let undo = f.s.undo_label().map(str::to_string);
    let (steps, before) = (undo, picture(f.s.doc()));
    run(&mut f.s, "uml.slot.set", json!({ "object": f.don, "feature": "marks", "values": ["1", "2", "3"] }));
    assert_eq!((f.s.undo_label().map(str::to_string), picture(f.s.doc())), (steps, before), "the values it has");
    f.s.undo().unwrap();
    assert!(slots(f.s.doc(), obj(f.s.doc(), &f.don)).is_empty(), "no undo step of its own");
    f.s.redo().unwrap();

    let now = |f: &Family| {
        let (at, held) = only_slot(f.s.doc(), &f.don);
        assert_eq!(at, s, "the same slot");
        held.into_iter().map(|(v, _)| v).collect::<Vec<_>>()
    };
    f.set("marks", json!(["1", "7", "3"]));
    assert_eq!((now(&f), f.row("marks")["values"].clone()), (ids.clone(), json!(["1", "7", "3"])), "written in place");
    f.set("marks", json!(["1", "7", "3", "4"]));
    assert_eq!((now(&f)[..3].to_vec(), f.row("marks")["values"].clone()), (ids.clone(), json!(["1", "7", "3", "4"])), "one more");
    f.set("marks", json!(["9"]));
    assert_eq!((now(&f), f.row("marks")["values"].clone()), (vec![ids[0]], json!(["9"])), "the rest taken away");
    f.set("marks", json!([null]));
    assert_ne!(now(&f), [ids[0]], "null is of another kind");
    assert_eq!(f.s.doc().class_of(now(&f)[0]).unwrap(), LITERAL_NULL);
    f.set("marks", json!(["2", "2"]));
    assert_eq!((now(&f).len(), f.row("marks")["values"].clone()), (2, json!(["2", "2"])));
}

/// A value of another kind than its feature reads, as a file may hold one, is replaced at its
/// place, the values beside it kept as they are, and one its feature would not type is left alone
/// while its value stays.
#[test]
fn a_value_of_another_kind_is_replaced_at_its_place() {
    let mut f = family();
    let marks = f.id("marks");
    let don = f.don.clone();
    let mut held = Vec::new();
    let mut f = f.edited(|st| {
        for given in [Given::Integer(1), Given::String("2".into()), Given::Integer(3)] {
            held.push(values::make(st, &given, None).unwrap());
        }
        let (o, p) = (obj(st, &don), obj(st, &marks));
        file_slot(st, o, p, &held);
    });
    f.set("marks", json!(["1", "2", "3"]));
    let (_, now) = only_slot(f.s.doc(), &f.don);
    let st = f.s.doc();
    assert_eq!((now[0].0, now[2].0), (held[0], held[2]));
    assert_ne!(now[1].0, held[1]);
    assert!(!st.is_alive(held[1]));
    assert_eq!(now.iter().map(|(v, _)| st.class_of(*v).unwrap()).collect::<Vec<_>>(), [LITERAL_INTEGER; 3]);
    let typed = |v: Obj| st.get(v, typed_element::TYPE).unwrap().as_ref().is_some();
    assert_eq!((typed(now[0].0), typed(now[1].0)), (false, true), "the one written is typed by its feature");
}

/// Values that don't fit their feature are refused under `values`, each with its reason typed: one
/// its type does not read, more than its upper bound, one twice where each is there once, null
/// beside another, an empty one, none at all, which clearing is, and one that is no text.
#[test]
fn values_that_do_not_fit_are_refused() {
    let mut f = family();
    f.set("tags", json!(["tall"]));
    for (feature, given, reason, words) in [
        (
            "age",
            json!(["old"]),
            misfit("age", ValueMisfit::Unread { value: "old".into(), accepted: Accepted::Integer }),
            "\"old\" is no value of age: an Integer is a whole number, such as 42 or -7",
        ),
        (
            "tags",
            json!(["a", "b", "c", "d"]),
            misfit("tags", ValueMisfit::Count { given: 4, lower: 0, upper: Some(3) }),
            "the multiplicity of tags, [0..3], does not allow 4 values",
        ),
        ("tags", json!(["a", "a"]), misfit("tags", ValueMisfit::Twice { value: "a".into() }), "tags is unique and holds \"a\" twice"),
        ("tags", json!(["a", null]), misfit("tags", ValueMisfit::NullAmongValues), "null stands alone: tags is null, or holds values, never both"),
        ("tags", json!([null, null]), misfit("tags", ValueMisfit::NullAmongValues), "null stands alone: tags is null, or holds values, never both"),
        (
            "name",
            json!([" "]),
            misfit("name", ValueMisfit::Missing),
            "no value of name is given; give one, or null alone, or take its slot away with uml.slot.clear",
        ),
        (
            "name",
            json!([]),
            misfit("name", ValueMisfit::Missing),
            "no value of name is given; give one, or null alone, or take its slot away with uml.slot.clear",
        ),
        (
            "age",
            json!([30]),
            Some(Reason::ValuesExpected),
            "a list of values, each as text, a data value as {\"fields\": {…}} or one held as {\"id\": …}, or null alone",
        ),
        ("marks", json!(vec!["1"; 257]), misfit("marks", ValueMisfit::TooMany { max: 256 }), "marks holds at most 256 values"),
    ] {
        let e = f.refused(feature, given.clone());
        assert_eq!((e.key.as_deref(), e.reason, e.message.as_str()), (Some("values"), reason, words), "{feature} {given}");
    }
    assert_eq!(f.row("tags")["values"], json!(["tall"]), "kept");
}

/// A feature no classifier of the object has is refused, naming the object and the feature, as UML
/// has it (`Slot::definingFeature`): another class's, a subclass's, one that another replaces by
/// redefining it, an association's end, or none at all.
#[test]
fn a_feature_its_classifiers_do_not_have_is_refused() {
    let mut f = family();
    let other = class_named(&mut f.s, &f.p, "Other");
    let theirs = attribute(&mut f.s, &other, "colour", json!({}));
    let manager = class_named(&mut f.s, &f.p, "Manager");
    specialize(&mut f.s, &manager, &f.employee);
    attribute(&mut f.s, &manager, "reports", json!({}));
    let places = run(&mut f.s, "uml.association.add", json!({ "from": f.person, "to": other, "name": "places" }));
    run(&mut f.s, "uml.association.set-end", json!({ "association": places, "end": 1, "role": "others" }));
    let end = archforge_uml::figures::member_ends(f.s.doc(), obj(f.s.doc(), &places)).unwrap()[1];
    let end = f.s.doc().uuid(end).unwrap().to_string();
    for (asked, named) in [(theirs.as_str(), "colour"), ("colour", "colour"), ("reports", "reports"), ("others", "others"), (&end, "others")] {
        let e = f.refused(asked, json!(["1"]));
        assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), slot_refused(named, SlotRule::NotItsFeature)), "{asked}");
        assert_eq!(e.message, format!("no classifier of the object don has {named}; uml.slot.list gives those it may have"));
    }
    let e = f.refused("", json!(["1"]));
    assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), Some(Reason::IdEmpty { kind: "property" })));
    let age = f.id("age");
    let older = attribute(&mut f.s, &f.employee.clone(), "age", json!({ "redefines": [age] }));
    let e = f.refused(&age, json!(["1"]));
    assert_eq!(e.reason, slot_refused("age", SlotRule::NotItsFeature), "Employee's replaces Person's");
    f.set("age", json!(["1"]));
    assert_eq!(f.id("age"), older, "the name is the one don has");
    let bare = run(&mut f.s, "uml.object.add", json!({ "package": f.p, "name": "bare" }));
    let e = refusal(&mut f.s, "uml.slot.set", json!({ "object": bare, "feature": "age", "values": ["1"] }));
    assert_eq!(e.reason, Some(Reason::SlotRefused { object: "bare".into(), feature: "age".into(), why: SlotRule::NotItsFeature }));
    let anonymous = run(&mut f.s, "uml.object.add", json!({ "package": f.p, "classifiers": [other] }));
    let e = refusal(&mut f.s, "uml.slot.set", json!({ "object": anonymous, "feature": "age", "values": ["1"] }));
    assert_eq!(e.message, "no classifier of the object : Other has age; uml.slot.list gives those it may have", "named by its header");
}

/// A name two of its features share names neither; each is set by its id.
#[test]
fn a_name_two_features_share_is_refused_and_each_is_set_by_its_id() {
    let mut f = family();
    let buyer = class_named(&mut f.s, &f.p, "Buyer");
    let theirs = attribute(&mut f.s, &buyer, "age", json!({}));
    run(&mut f.s, "uml.object.set", json!({ "object": f.don, "classifiers": [f.employee, buyer] }));
    let e = f.refused("age", json!(["1"]));
    assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), slot_refused("age", SlotRule::SharedName)));
    assert_eq!(
        e.message,
        "the object don may have 2 features named age: age of Person and age of Buyer; give the id of one, as uml.slot.list gives them"
    );
    f.set(&theirs, json!(["1"]));
    let rows: Vec<Json> = f.listed().into_iter().filter(|r| r["name"] == "age").collect();
    assert_eq!(rows.iter().map(|r| r["values"].clone()).collect::<Vec<_>>(), [Json::Null, json!(["1"])]);
    let e = refusal(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    assert_eq!(e.reason, slot_refused("age", SlotRule::SharedName));
}

/// A name a feature of the object's classifiers shares with one a slot is left over for names the
/// classifiers' own (AR-946): don's value of Person's name stays once Employee's name redefines it,
/// listed last as not slottable, and `name` sets and clears Employee's; the leftover is cleared by its
/// id. Two features of its classifiers that share a name are still refused, as SharedName.
#[test]
fn a_name_a_left_over_slot_shares_names_the_feature_the_classifiers_have() {
    let mut f = family();
    let inherited = f.id("name");
    f.set("name", json!(["Don"]));
    let own = attribute(&mut f.s, &f.employee.clone(), "name", json!({ "type": "String", "redefines": [inherited] }));
    let rows = |f: &mut Family| -> Vec<(Json, Json, Json)> {
        f.listed().into_iter().filter(|r| r["name"] == "name").map(|r| (r["id"].clone(), r["slottable"].clone(), r["values"].clone())).collect()
    };
    assert_eq!(rows(&mut f), [(json!(own), json!(true), Json::Null), (json!(inherited), json!(false), json!(["Don"]))], "the leftover listed last");
    f.set("name", json!(["Donald"]));
    assert_eq!(rows(&mut f), [(json!(own), json!(true), json!(["Donald"])), (json!(inherited), json!(false), json!(["Don"]))], "Employee's set");
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "NAME" }));
    assert_eq!(rows(&mut f), [(json!(own), json!(true), Json::Null), (json!(inherited), json!(false), json!(["Don"]))], "Employee's cleared");
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": inherited }));
    assert_eq!(rows(&mut f), [(json!(own), json!(true), Json::Null)], "the leftover cleared by its id");
}

/// An object with two slots for one feature, as a file or a merge may give it, is refused a value, as
/// UML has one slot at most (`InstanceSpecification`'s structural_feature). Clearing takes both, and it
/// may be set again.
#[test]
fn a_feature_with_two_slots_is_cleared_before_it_is_set() {
    let mut f = family();
    let (age, don) = (f.id("age"), f.don.clone());
    let mut f = f.edited(|st| {
        let (o, p) = (obj(st, &don), obj(st, &age));
        for n in [1, 2] {
            let v = values::make(st, &Given::Integer(n), None).unwrap();
            file_slot(st, o, p, &[v]);
        }
    });
    let row = f.row("age");
    assert_eq!((row["values"].clone(), row["slots"].clone()), (json!(["1", "2"]), json!(2)), "both listed");
    let e = f.refused("age", json!(["3"]));
    assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), slot_refused("age", SlotRule::HasSeveral)));
    assert_eq!(e.message, "the object don has 2 slots for age, where an object has one; take them away with uml.slot.clear first");
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    assert_eq!(f.row("age")["slots"], json!(0));
    f.set("age", json!(["3"]));
    assert_eq!(f.row("age")["values"], json!(["3"]));
}

/// A slot of a feature its classifiers no longer have is left over: listed last and marked, never
/// set, and cleared by its id or its name. Clearing a feature without a slot is refused. Removing the
/// generalization the feature came through is refused while the slot holds a value (AR-940), so a
/// file leaves it over here.
#[test]
fn a_slot_its_classifiers_no_longer_have_a_feature_for_is_marked_and_cleared() {
    let mut f = family();
    for (feature, value) in [("age", "30"), ("name", "Don")] {
        f.set(feature, json!([value]));
    }
    let up = f.s.doc().alive().find(|o| f.s.doc().class_of(*o).ok() == Some(archforge_uml::GENERALIZATION)).unwrap();
    let up = f.s.doc().uuid(up).unwrap().to_string();
    let e = refusal(&mut f.s, "element.remove", json!({ "ids": [up] }));
    assert!(matches!(e.reason, Some(Reason::ObjectsSet { count: 1, .. })), "{}", e.message);
    let mut st = reopened(&f.s, 1 << 40);
    st.destroy(obj(&st, &up)).unwrap();
    f.s = session_over(st);
    let said = |r: &Json| (r["name"].as_str().unwrap().to_string(), r["slottable"].as_bool().unwrap(), r["values"].clone());
    let rows: Vec<_> = f.listed().iter().map(said).collect();
    let left = |name: &str, value: &str| (name.to_string(), false, json!([value]));
    assert_eq!(rows, [("salary".to_string(), true, Json::Null), left("age", "30"), left("name", "Don")]);
    assert_eq!(f.row("age")["classifier"]["name"], "Person");
    let e = f.refused("age", json!(["31"]));
    assert_eq!(e.reason, slot_refused("age", SlotRule::NotItsFeature));
    let age = f.id("age");
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": age }));
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "name" }));
    assert_eq!(f.listed().len(), 1);
    for asked in ["salary", "age", age.as_str()] {
        let e = refusal(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": asked }));
        let named = if asked == "salary" { "salary" } else { "age" };
        assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), slot_refused(named, SlotRule::HasNone)), "{asked}");
        assert_eq!(e.message, format!("the object don has no slot for {named}, so there is nothing to clear"));
    }
}

/// The list gives every feature don may have, its own first, with its id, the classifier that owns
/// it, its type, its multiplicity, whether don's classifier inherits it, and its values.
#[test]
fn the_list_gives_every_feature_with_its_owner_type_and_values() {
    let mut f = family();
    f.set("tags", json!(["b", "a"]));
    let rows = f.listed();
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["salary", "name", "age", "height", "member", "limit", "status", "sku", "note", "friend", "tags", "marks"]);
    let integer = rows[0]["type"]["id"].clone();
    let expected = json!({
        "id": rows[0]["id"], "name": "salary", "classifier": { "id": f.employee, "name": "Employee" }, "type": { "id": integer, "name": "Integer" },
        "multiplicity": "1", "inherited": false, "slottable": true, "slots": 0, "values": null,
    });
    assert_eq!(rows[0], expected);
    let tags = &rows[10];
    assert_eq!((tags["classifier"]["id"].as_str(), tags["inherited"].as_bool()), (Some(f.person.as_str()), Some(true)));
    assert_eq!((tags["multiplicity"].as_str(), tags["slots"].as_u64(), tags["values"].clone()), (Some("0..3"), Some(1), json!(["b", "a"])));
    assert_eq!(rows[8]["type"], Json::Null, "an untyped one");
    assert_eq!(rows[9]["type"]["name"], "Person");
}

/// A value no text can give back, as a file may hold it, is listed with its kind and what it says.
/// Every edit elsewhere leaves it as it is: the object renamed, another of its slots set or cleared, its
/// feature renamed. Set, its feature takes the values given in its place.
#[test]
fn a_read_only_value_is_listed_with_its_kind_and_kept_until_its_slot_is_set() {
    let mut f = family();
    let (note, tags, don) = (f.id("note"), f.id("tags"), f.don.clone());
    let mut kept = Vec::new();
    let mut f = f.edited(|st| {
        let ocl = file_value(st, OPAQUE_EXPRESSION, opaque_expression::BODY, &["a > 0"]);
        st.push(ocl, opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
        let sum = file_value(st, EXPRESSION, expression::SYMBOL, &["sum"]);
        let plain = values::make(st, &Given::String("tall".into()), None).unwrap();
        let (o, n, t) = (obj(st, &don), obj(st, &note), obj(st, &tags));
        file_slot(st, o, n, &[ocl]);
        file_slot(st, o, t, &[plain, sum]);
        kept = vec![ocl, sum];
    });
    let listed = |f: &mut Family| (f.row("note")["values"].clone(), f.row("tags")["values"].clone());
    let told = (json!([{ "kind": "OpaqueExpression", "text": "{OCL} a > 0" }]), json!(["tall", { "kind": "Expression", "text": "sum" }]));
    assert_eq!(listed(&mut f), told);
    let whole = |f: &Family| -> Vec<String> {
        let ids: Vec<String> = kept.iter().map(|o| format!("{o:?} ")).collect();
        picture(f.s.doc()).into_iter().filter(|line| ids.iter().any(|id| line.starts_with(id))).collect()
    };
    let before = whole(&f);
    assert_eq!(before.len(), 2);
    run(&mut f.s, "uml.object.rename", json!({ "object": f.don, "name": "Don" }));
    run(&mut f.s, "uml.object.rename", json!({ "object": f.don, "name": "don" }));
    f.set("age", json!(["3"]));
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    run(&mut f.s, "uml.attribute.set", json!({ "attribute": note, "name": "remark" }));
    run(&mut f.s, "uml.attribute.set", json!({ "attribute": note, "name": "note" }));
    assert_eq!((whole(&f), listed(&mut f)), (before, told));
    f.set("note", json!(["a > 0"]));
    let st = f.s.doc();
    assert_eq!(values::read_only(st, kept[0]), None, "the same value, now the one body typed");
    assert_eq!(f.row("note")["values"], json!(["a > 0"]));
    f.set("tags", json!(["tall", "old"]));
    assert_eq!(f.row("tags")["values"], json!(["tall", "old"]));
    assert!(!f.s.doc().is_alive(kept[1]));
}

/// A kennel in the package P: the class Person (boss : Person) and Employee specializing it; the
/// interface Carer, Healer specializing it, the class Vet realizing Healer and Nurse specializing
/// Vet; the association class Visit from Person to Dog; the class Dog (owner : Person, walkers :
/// Person [*], carer : Carer, visit : Visit); and the objects don and jim of Person, ann of
/// Employee, one of Person without a name, and rex of Dog.
struct Kennel {
    s: S,
    p: String,
    person: String,
    dog: String,
    don: String,
    jim: String,
    ann: String,
    nameless: String,
    rex: String,
}

fn kennel() -> Kennel {
    let (mut s, p) = session();
    let [person, employee, vet, nurse, dog] = ["Person", "Employee", "Vet", "Nurse", "Dog"].map(|n| class_named(&mut s, &p, n));
    let [carer, healer] = ["Carer", "Healer"].map(|n| run(&mut s, "uml.interface.add", json!({ "package": p, "name": n })));
    for (specific, general) in [(&employee, &person), (&nurse, &vet), (&healer, &carer)] {
        specialize(&mut s, specific, general);
    }
    run(&mut s, "uml.realization.add", json!({ "class": vet, "interface": healer }));
    let visit = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": dog, "name": "Visit" }));
    attribute(&mut s, &person, "boss", json!({ "type": person }));
    for (name, ty, multiplicity) in [("owner", &person, "1"), ("walkers", &person, "*"), ("carer", &carer, "1"), ("visit", &visit, "1")] {
        attribute(&mut s, &dog, name, json!({ "type": ty, "multiplicity": multiplicity }));
    }
    let mut o = |name: &str, c: &str| run(&mut s, "uml.object.add", json!({ "package": p, "name": name, "classifiers": [c] }));
    let (don, jim, ann, nameless, rex) = (o("don", &person), o("jim", &person), o("ann", &employee), o("", &person), o("rex", &dog));
    Kennel { s, p, person, dog, don, jim, ann, nameless, rex }
}

impl Kennel {
    /// A new object named `name` of the class named `class`.
    fn object(&mut self, name: &str, class: &str) -> String {
        let c = self.named(class);
        run(&mut self.s, "uml.object.add", json!({ "package": self.p, "name": name, "classifiers": [c] }))
    }

    /// The id of the element named `wanted`.
    fn named(&self, wanted: &str) -> String {
        let st = self.s.doc();
        let o = st.alive().find(|o| st.get(*o, named_element::NAME).is_ok_and(|n| n.as_str() == Some(wanted))).unwrap();
        st.uuid(o).unwrap().to_string()
    }

    /// Sets rex's `feature` to `values`, in one undo step, and gives what `uml.slot.list` gives
    /// back for it.
    fn set(&mut self, feature: &str, values: Json) -> Json {
        one_step(&mut self.s, "uml.slot.set", json!({ "object": self.rex, "feature": feature, "values": values }));
        self.values(feature)
    }

    /// The values `uml.slot.list` gives for rex's `feature`.
    fn values(&mut self, feature: &str) -> Json {
        by_object(listed(&mut self.s, &self.rex).into_iter().find(|r| r["name"] == feature).unwrap()["values"].clone())
    }

    /// The refusal of rex's `feature` set to `values`.
    fn refused(&mut self, feature: &str, values: Json) -> CommandError {
        refusal(&mut self.s, "uml.slot.set", json!({ "object": self.rex, "feature": feature, "values": values }))
    }

    /// The texts of the slots `object` has, as its card and its rows in Models say them.
    fn texts(&self, object: &str) -> Vec<String> {
        let st = self.s.doc();
        objects::slots(st, obj(st, object)).into_iter().map(|s| objects::slot_text(st, s)).collect()
    }
}

/// `values` as a command gives them, each that names an object by that object alone, without the id of
/// the value itself, which every one has.
fn by_object(mut values: Json) -> Json {
    for object in values.as_array_mut().into_iter().flatten().filter_map(Json::as_object_mut).filter(|o| o.contains_key("name")) {
        let own = object.remove("value").unwrap();
        assert!(own.as_str().is_some_and(|own| Uuid::parse(own).is_some() && object["id"] != own), "{own}: an id, not the object's");
    }
    values
}

/// An object as a value of it is listed, its own id left out ([`by_object`]).
fn item(id: &str, name: &str) -> Json {
    json!({ "id": id, "name": name })
}

/// A value of an attribute typed by a class is an object of it, given by its id, by its name or by
/// its name in another case, one of a class specializing it too. It is kept as an InstanceValue
/// that refers to the object, typed by the attribute's type, and read back as the object's id and
/// name, by the command that set it as by the list. Saved and opened again, it names the same object.
#[test]
fn a_value_of_a_class_is_an_object_given_by_its_id_or_its_name() {
    let mut k = kennel();
    let (jim, ann) = (k.jim.clone(), k.ann.clone());
    for (given, id, name) in [(jim.as_str(), &jim, "jim"), ("ann", &ann, "ann"), (" JIM ", &jim, "jim"), (ann.as_str(), &ann, "ann")] {
        assert_eq!(k.set("owner", json!([given])), json!([item(id, name)]), "{given}");
        let st = k.s.doc();
        let (_, held) = only_slot(st, &k.rex);
        assert_eq!(held.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(), [Some(Given::Instance(obj(st, id)))], "{given}");
        assert_eq!(st.get(held[0].0, typed_element::TYPE).unwrap().as_ref(), Some(obj(st, &k.person)), "typed by the attribute's type");
        assert_eq!(k.texts(&k.rex), [format!("owner = {name}")]);
    }
    let out = k.s.execute("uml.slot.set", &json!({ "object": k.rex, "feature": "owner", "values": ["jim"] })).unwrap();
    assert_eq!(by_object(out.value["values"].clone()), json!([item(&jim, "jim")]), "as the list gives it");
    k.s = session_over(reopened(&k.s, 1 << 40));
    assert_eq!((k.s.doc().first_problem(), k.values("owner")), (None, json!([item(&jim, "jim")])));
}

/// An interface has no direct instances, so a value of one is an object of a class that realizes
/// it, or an interface specializing it, itself or through a class it specializes. A value of an
/// association class is an object of it.
#[test]
fn a_value_of_an_interface_is_an_object_of_a_class_realizing_it() {
    let mut k = kennel();
    let (eve, gil, monday) = (k.object("eve", "Vet"), k.object("gil", "Nurse"), k.object("monday", "Visit"));
    assert_eq!(k.set("carer", json!(["eve"])), json!([item(&eve, "eve")]));
    assert_eq!(k.set("carer", json!([gil])), json!([item(&gil, "gil")]), "through the class it specializes");
    assert_eq!(k.set("visit", json!(["monday"])), json!([item(&monday, "monday")]));
    let e = k.refused("carer", json!(["jim"]));
    assert_eq!(e.reason, misfit("carer", ValueMisfit::NoInstance { object: "jim".into(), ty: "Carer".into() }), "{}", e.message);
}

/// The objects a feature may take are the instances of its type, in the order Models lists them, by
/// package: never an object of another class, a link, or a literal. One whose values are no objects
/// takes none.
#[test]
fn the_objects_a_feature_takes_are_the_instances_of_its_type_in_models_order() {
    let mut k = kennel();
    let first = run(&mut k.s, "uml.package.add", json!({ "name": "Annex", "parent": k.p }));
    let zoe = run(&mut k.s, "uml.object.add", json!({ "package": first, "name": "zoe", "classifiers": [k.person] }));
    let bob = k.object("bob", "Person");
    let knows = run(&mut k.s, "uml.association.add", json!({ "from": k.person, "to": k.person, "name": "knows" }));
    run(&mut k.s, "uml.link.add", json!({ "association": knows, "ends": [k.don, k.jim] }));
    attribute(&mut k.s, &k.dog.clone(), "age", json!({}));
    let st = k.s.doc();
    let takes = |feature: &str| -> Vec<String> {
        let feature = slottable_features(st, &[obj(st, &k.dog)]).into_iter().find(|f| name(st, *f) == feature).unwrap();
        archforge_uml::slots::candidates(st, feature).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect()
    };
    assert_eq!(takes("owner"), [&k.don, &k.jim, &k.ann, &k.nameless, &bob, &zoe].map(String::clone));
    assert!(takes("age").is_empty(), "an Integer's values are no objects");
}

/// What names no object the feature takes is refused under `values`, typed as why, and changes
/// nothing: a name and an id nothing has, a name several have, the id of a class or a link, and an
/// object of another class, by its id or by its name.
#[test]
fn what_names_no_object_the_feature_takes_is_refused() {
    let mut k = kennel();
    let knows = run(&mut k.s, "uml.association.add", json!({ "from": k.person, "to": k.person, "name": "knows" }));
    let link = run(&mut k.s, "uml.link.add", json!({ "association": knows, "ends": [k.don, k.jim] }));
    let annex = run(&mut k.s, "uml.package.add", json!({ "name": "Annex" }));
    let other = run(&mut k.s, "uml.object.add", json!({ "package": annex, "name": "Jim", "classifiers": [k.person] }));
    k.set("owner", json!(["don"]));
    let nobody = Uuid::v7(1, [7; 10]).to_string();
    let unknown = |value: &str| ValueMisfit::NoObject { value: value.into() };
    let no_instance = |object: &str| ValueMisfit::NoInstance { object: object.into(), ty: "Person".into() };
    for (given, why) in [
        ("bill", unknown("bill")),
        ("null", unknown("null")),
        (&nobody, unknown(&nobody)),
        (": Person", unknown(": Person")),
        ("JIM", ValueMisfit::SeveralObjects { name: "jim".into(), count: 2 }),
        (&k.person.clone(), ValueMisfit::NotAnObject { name: "Person".into(), kind: "class" }),
        (&link, ValueMisfit::NotAnObject { name: link.clone(), kind: "link" }),
        ("rex", no_instance("rex")),
        (&k.rex.clone(), no_instance("rex")),
        (" ", ValueMisfit::Missing),
    ] {
        let e = k.refused("owner", json!([given]));
        assert_eq!((e.key.as_deref(), &e.reason), (Some("values"), &misfit("owner", why)), "{given}: {}", e.message);
    }
    let e = k.refused("owner", json!(["don", "ann"]));
    assert_eq!(e.reason, misfit("owner", ValueMisfit::Count { given: 2, lower: 1, upper: Some(1) }), "held to the multiplicity as any value");
    assert_eq!(k.set("owner", json!(["jim"])), json!([item(&k.jim.clone(), "jim")]), "the one named exactly so");
    assert_eq!(k.set("owner", json!(["Jim"])), json!([item(&other, "Jim")]));
}

/// An object without a name is given by its id, and read by its header: in the list, on its card
/// and in Models. Two objects of one name are two values, and one object is one value, whether it
/// is given by its id or by its name, so a unique feature refuses it twice, by its name.
#[test]
fn objects_are_told_apart_by_what_they_are_never_by_their_names() {
    let mut k = kennel();
    let nameless = k.nameless.clone();
    assert_eq!(k.set("owner", json!([nameless])), json!([item(&nameless, ": Person")]));
    assert_eq!(k.texts(&k.rex), ["owner = : Person"]);
    let annex = run(&mut k.s, "uml.package.add", json!({ "name": "Annex" }));
    let other = run(&mut k.s, "uml.object.add", json!({ "package": annex, "name": "jim", "classifiers": [k.person] }));
    let jim = k.jim.clone();
    assert_eq!(k.set("walkers", json!([jim, other])), json!([item(&jim, "jim"), item(&other, "jim")]));
    for (twice, said) in [(json!([k.ann, "ann"]), "ann"), (json!(["don", k.don]), "don"), (json!([nameless, nameless]), ": Person")] {
        let e = k.refused("walkers", twice.clone());
        assert_eq!(e.reason, misfit("walkers", ValueMisfit::Twice { value: said.into() }), "{twice}: {}", e.message);
    }
}

/// Several objects keep the order given. With one of them swapped, the slot and every value keep
/// their ids and only that one refers to another object.
#[test]
fn objects_keep_their_order_and_one_swapped_keeps_the_values_ids() {
    let mut k = kennel();
    let (don, jim, ann, nameless) = (k.don.clone(), k.jim.clone(), k.ann.clone(), k.nameless.clone());
    assert_eq!(k.set("walkers", json!(["jim", "don", "ann"])), json!([item(&jim, "jim"), item(&don, "don"), item(&ann, "ann")]));
    let (slot, held) = only_slot(k.s.doc(), &k.rex);
    k.set("walkers", json!(["jim", nameless, "ann"]));
    let st = k.s.doc();
    let (after, now) = only_slot(st, &k.rex);
    assert_eq!((after, now.iter().map(|(v, _)| *v).collect::<Vec<_>>()), (slot, held.iter().map(|(v, _)| *v).collect()));
    let named: Vec<Option<Given>> = now.into_iter().map(|(_, v)| v).collect();
    assert_eq!(named, [&jim, &nameless, &ann].map(|o| Some(Given::Instance(obj(st, o)))));
    assert_eq!(k.texts(&k.rex), ["walkers = jim, : Person, ann"]);
}

/// A value says its object's name of the day: renamed, made anonymous or given another class, the
/// object is the same value. An object may name itself, and null is a value of a class as of any type.
#[test]
fn a_value_follows_the_object_it_names() {
    let mut k = kennel();
    let (jim, don) = (k.jim.clone(), k.don.clone());
    k.set("owner", json!(["jim"]));
    let held = only_slot(k.s.doc(), &k.rex);
    for (name, said) in [("James", "James"), ("", ": Person")] {
        run(&mut k.s, "uml.object.rename", json!({ "object": jim, "name": name }));
        assert_eq!((k.texts(&k.rex), k.values("owner")), (vec![format!("owner = {said}")], json!([item(&jim, said)])));
        assert_eq!(only_slot(k.s.doc(), &k.rex), held, "nothing of the slot changed");
    }
    one_step(&mut k.s, "uml.slot.set", json!({ "object": don, "feature": "boss", "values": ["don"] }));
    assert_eq!(k.texts(&don), ["boss = don"]);
    assert_eq!(k.set("owner", json!([null])), json!([null]));
    assert_eq!(k.texts(&k.rex), ["owner = null"]);
}

/// Removes `ids` in one undo step, and checks that the model opens after it.
fn remove(s: &mut S, ids: &[&String]) {
    one_step(s, "element.remove", json!({ "ids": ids }));
    assert_eq!(reopened(s, 1 << 41).first_problem(), None);
}

/// The slots that lose a value as `root` is removed, each by its name with how many it loses.
fn losing(st: &Store, root: &str) -> Vec<(String, usize)> {
    let mut without = copied(st, 1 << 43);
    let root = obj(&without, root);
    archforge_uml::commands::remove_elements(&mut without, &[root]).unwrap();
    let gone = st.alive().filter(|o| without.by_uuid(st.uuid(*o).unwrap()).is_none()).collect();
    let mut losing: Vec<_> = objects::slots_losing_values(st, &gone)
        .into_iter()
        .map(|(s, n)| (objects::slot_names(st, &[s].into(), &Default::default()).remove(&s).unwrap(), n))
        .collect();
    losing.sort();
    losing
}

/// Moves the package `id` out of its parent to the Model's top level, as a file may hold one.
fn to_the_top(st: &mut Store, id: &str) {
    let (p, model) = (obj(st, id), archforge_uml::commands::model(st).unwrap());
    let (parent, prop) = st.container(p).unwrap().unwrap();
    st.remove_value(parent, prop, &Value::Ref(p)).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
}

/// An object removed takes every value naming it along, in one undo step. A slot that keeps
/// others keeps its id, their ids and their order; one left without a value goes, with the choice
/// to show its type on a diagram, as a feature without a value has no slot.
#[test]
fn an_object_removed_takes_the_values_naming_it_along() {
    let mut k = kennel();
    let (jim, don, ann) = (k.jim.clone(), k.don.clone(), k.ann.clone());
    k.set("walkers", json!(["don", "jim", "ann"]));
    k.set("owner", json!(["jim"]));
    let d = run(&mut k.s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": k.p, "name": "D" }));
    run(&mut k.s, "diagram.place", json!({ "diagram": d, "element": k.rex, "x": 0, "y": 0 }));
    for feature in ["owner", "walkers"] {
        run(&mut k.s, "uml.slot.show-type", json!({ "diagram": d, "object": k.rex, "feature": feature, "show": true }));
    }
    let shown = |st: &Store| slot_types::by_diagram(st).into_values().map(|slots| slots.len()).sum::<usize>();
    let kept = slots(k.s.doc(), obj(k.s.doc(), &k.rex)).remove(0);
    assert_eq!(shown(k.s.doc()), 2);
    assert_eq!(losing(k.s.doc(), &jim), [("rex.owner".to_string(), 1), ("rex.walkers".to_string(), 1)]);
    remove(&mut k.s, &[&jim]);
    assert_eq!((k.values("walkers"), k.values("owner")), (json!([item(&don, "don"), item(&ann, "ann")]), Json::Null));
    let (slot, _, held) = kept;
    let (now, left) = only_slot(k.s.doc(), &k.rex);
    assert_eq!((now, left), (slot, vec![held[0].clone(), held[2].clone()]), "the slot and the values left are the same");
    assert_eq!(shown(k.s.doc()), 1);
}

/// Whatever holds a value naming an object, the value goes with the object and never keeps it: in
/// the slot of an object, a link, a literal, a stereotype application or an instance no package
/// holds, and as an attribute's default, as a file may give each. A slot is named by what holds it.
#[test]
fn a_value_naming_an_object_goes_with_it_whatever_holds_it() {
    let mut k = kennel();
    let person = k.person.clone();
    let knows = run(&mut k.s, "uml.association.add", json!({ "from": person, "to": person, "name": "knows" }));
    let link = run(&mut k.s, "uml.link.add", json!({ "association": knows, "ends": [k.don, k.ann] }));
    let status = run(&mut k.s, "uml.enumeration.add", json!({ "package": k.p, "name": "Status" }));
    let active = run(&mut k.s, "uml.literal.add", json!({ "enumeration": status, "name": "Active" }));
    let profile = run(&mut k.s, "uml.profile.add", json!({ "name": "Audit" }));
    let entity = run(&mut k.s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    run(&mut k.s, "uml.profile.apply", json!({ "package": k.p, "profile": profile }));
    let application = run(&mut k.s, "uml.stereotype.apply", json!({ "element": person, "stereotype": entity }));
    let heir = attribute(&mut k.s, &k.dog.clone(), "heir", json!({ "type": person }));
    let owner = listed(&mut k.s, &k.rex).into_iter().find(|r| r["name"] == "owner").unwrap()["id"].as_str().unwrap().to_string();
    let mut st = reopened(&k.s, 1 << 40);
    let (jim, owner, heir) = (obj(&st, &k.jim), obj(&st, &owner), obj(&st, &heir));
    let loose = st.create(archforge_uml::INSTANCE_SPECIFICATION).unwrap();
    st.set(loose, named_element::NAME, Value::str("loose")).unwrap();
    let holders = [&k.rex, &link, &active, &application].map(|id| obj(&st, id));
    for holder in holders.into_iter().chain([loose]) {
        let v = values::make(&mut st, &Given::Instance(jim), None).unwrap();
        file_slot(&mut st, holder, owner, &[v]);
    }
    let default = values::make(&mut st, &Given::Instance(jim), None).unwrap();
    st.set(heir, property::DEFAULT_VALUE, Value::Ref(default)).unwrap();
    k.s = session_over(st);
    let names = ["Active.owner", "don —knows— ann.owner", "loose.owner", "rex.owner", "«Entity» Person.owner"];
    assert_eq!(losing(k.s.doc(), &k.jim), names.map(|n| (n.to_string(), 1)));
    // Were all the package holds and Person's application to go, with every value naming one of them, the
    // slot of `loose` alone would be one of what stays.
    let st = k.s.doc();
    let holder = |o: Obj| st.container(o).unwrap().map(|(h, _)| h);
    let going = [obj(st, &k.p), holders[3]];
    let mut gone: BTreeSet<Obj> = st.alive().filter(|o| std::iter::successors(Some(*o), |o| holder(*o)).any(|o| going.contains(&o))).collect();
    let naming: Vec<Obj> = gone.iter().flat_map(|o| st.referring(*o)).filter(|(_, p)| *p == instance_value::INSTANCE).map(|(v, _)| v).collect();
    gone.extend(naming);
    let losing: Vec<_> = objects::slots_losing_values(st, &gone).into_iter().map(|(s, n)| (holder(s), n)).collect();
    assert_eq!(losing, [(Some(loose), 1)], "the others go with the package, the application with Person");
    remove(&mut k.s, &[&k.jim]);
    let st = k.s.doc();
    assert!(!st.is_alive(jim) && !st.is_alive(default));
    for holder in holders.into_iter().chain([loose]) {
        let left = st.list(holder, instance_specification::SLOT).unwrap();
        assert!(left.iter().all(|s| st.get(s.as_ref().unwrap(), slot::DEFINING_FEATURE).unwrap().as_ref() != Some(owner)), "{holder:?}");
    }
}

/// An object a slot names keeps being an instance of the slot's type: given classifiers that
/// leave it none, it is refused, typed with the slot, the object and the type, and keeps its own;
/// given one that specializes the type, realizes an interface or leaves another slot's type alone,
/// it changes. Once the value is cleared it takes any.
#[test]
fn an_object_a_slot_names_stays_an_instance_of_the_slots_type() {
    let mut k = kennel();
    let [employee, vet, nurse, dog] = ["Employee", "Vet", "Nurse", "Dog"].map(|n| k.named(n));
    let (jim, nameless) = (k.jim.clone(), k.nameless.clone());
    let eve = k.object("eve", "Vet");
    let names =
        |slot: &str, object: &str, ty: &str| Some(Reason::SlotNames(Box::new(SlotNames { slot: slot.into(), object: object.into(), ty: ty.into() })));
    k.set("carer", json!(["eve"]));
    for (object, said, to) in [(&jim, "jim", json!([dog])), (&nameless, ": Person", json!([]))] {
        k.set("owner", json!([object]));
        let e = refusal(&mut k.s, "uml.object.set", json!({ "object": object, "classifiers": to }));
        assert_eq!((e.key.as_deref(), e.reason), (Some("classifiers"), names("rex.owner", said, "Person")), "{}", e.message);
        one_step(&mut k.s, "uml.object.set", json!({ "object": object, "classifiers": [dog, employee] }));
    }
    one_step(&mut k.s, "uml.object.set", json!({ "object": jim, "classifiers": [dog] }));
    let e = refusal(&mut k.s, "uml.object.set", json!({ "object": eve, "classifiers": [dog] }));
    assert_eq!(e.reason, names("rex.carer", "eve", "Carer"), "{}", e.message);
    one_step(&mut k.s, "uml.object.set", json!({ "object": eve, "classifiers": [nurse] }));
    one_step(&mut k.s, "uml.object.set", json!({ "object": eve, "classifiers": [vet] }));
    run(&mut k.s, "uml.slot.clear", json!({ "object": k.rex, "feature": "carer" }));
    one_step(&mut k.s, "uml.object.set", json!({ "object": eve, "classifiers": [dog] }));
}

/// A value that names no instance of the slot's type already, as only a file gives one, keeps no
/// object from other classifiers: the change takes nothing from it.
#[test]
fn a_value_that_names_no_instance_already_blocks_no_reclassifying() {
    let mut k = kennel();
    let eve = k.object("eve", "Dog");
    let boss = listed(&mut k.s, &k.don).remove(0)["id"].as_str().unwrap().to_string();
    let mut st = reopened(&k.s, 1 << 40);
    let (don, boss, named) = (obj(&st, &k.don), obj(&st, &boss), Given::Instance(obj(&st, &eve)));
    let v = values::make(&mut st, &named, None).unwrap();
    file_slot(&mut st, don, boss, &[v]);
    k.s = session_over(st);
    one_step(&mut k.s, "uml.object.set", json!({ "object": eve, "classifiers": [] }));
}

/// What goes with the object anyway is no value it loses: its own naming it, one in an object
/// removed with it, whichever is named first, and those of a link at it, which goes whole.
#[test]
fn what_goes_with_an_object_loses_no_value() {
    let mut k = kennel();
    let (don, jim, rex, person) = (k.don.clone(), k.jim.clone(), k.rex.clone(), k.person.clone());
    one_step(&mut k.s, "uml.slot.set", json!({ "object": don, "feature": "boss", "values": ["don"] }));
    let knows = run(&mut k.s, "uml.association.add", json!({ "from": person, "to": person, "name": "knows" }));
    let link = run(&mut k.s, "uml.link.add", json!({ "association": knows, "ends": [don, jim] }));
    assert_eq!(losing(k.s.doc(), &don), [], "its own value and the link's");
    remove(&mut k.s, &[&don]);
    assert!(k.s.doc().by_uuid(Uuid::parse(&link).unwrap()).is_none());
    k.set("owner", json!(["jim"]));
    for ids in [[&jim, &rex], [&rex, &jim]] {
        remove(&mut k.s, &ids);
        let gone = ids.map(|id| k.s.doc().by_uuid(Uuid::parse(id).unwrap()).is_none());
        assert_eq!(gone, [true, true]);
        k.s.undo().unwrap();
    }
}

/// A package with no parent takes the objects it holds along, so the values naming them from
/// outside go too; a nested one hands its objects up, so a value naming one stays.
#[test]
fn a_package_removed_takes_the_values_naming_the_objects_it_takes() {
    let mut k = kennel();
    let nested = run(&mut k.s, "uml.package.add", json!({ "name": "Nested", "parent": k.p }));
    let [zoe, yan] = ["zoe", "yan"].map(|n| run(&mut k.s, "uml.object.add", json!({ "package": nested, "name": n, "classifiers": [k.person] })));
    k.set("walkers", json!(["zoe", "jim", "yan"]));
    k.set("owner", json!(["zoe"]));
    assert_eq!(losing(k.s.doc(), &nested), []);
    remove(&mut k.s, &[&nested]);
    let jim = k.jim.clone();
    assert_eq!(k.values("walkers"), json!([item(&zoe, "zoe"), item(&jim, "jim"), item(&yan, "yan")]));
    k.s.undo().unwrap();
    let mut st = reopened(&k.s, 1 << 40);
    to_the_top(&mut st, &nested);
    k.s = session_over(st);
    assert_eq!(losing(k.s.doc(), &nested), [("rex.owner".to_string(), 1), ("rex.walkers".to_string(), 2)]);
    remove(&mut k.s, &[&nested]);
    assert_eq!((k.values("walkers"), k.values("owner")), (json!([item(&jim, "jim")]), Json::Null));
}

/// What a file or an older build kept for a feature of a class, the text of an expression or an
/// InstanceValue naming a literal, is listed with its kind, as nothing typed gives it back, and is
/// replaced by the object it is set to. An InstanceValue naming an object for a feature of another
/// type is listed so too.
#[test]
fn a_value_that_names_no_object_is_only_read_and_replaced() {
    let mut k = kennel();
    let status = run(&mut k.s, "uml.enumeration.add", json!({ "package": k.p, "name": "Status" }));
    let active = run(&mut k.s, "uml.literal.add", json!({ "enumeration": status, "name": "Active" }));
    let note = attribute(&mut k.s, &k.dog.clone(), "note", json!({ "type": "" }));
    let rows = listed(&mut k.s, &k.rex);
    let id = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
    let mut st = reopened(&k.s, 1 << 40);
    let (rex, jim, active) = (obj(&st, &k.rex), obj(&st, &k.jim), obj(&st, &active));
    for (feature, given) in [
        (id("owner"), vec![Given::Opaque("jim".into())]),
        (id("walkers"), vec![Given::Instance(jim), Given::Literal(active)]),
        (note, vec![Given::Instance(jim)]),
    ] {
        let held: Vec<Obj> = given.iter().map(|g| values::make(&mut st, g, None).unwrap()).collect();
        let feature = obj(&st, &feature);
        file_slot(&mut st, rex, feature, &held);
    }
    k.s = session_over(st);
    let jim = item(&k.jim, "jim");
    assert_eq!(k.values("owner"), json!([{ "kind": "OpaqueExpression", "text": "jim" }]));
    assert_eq!(k.values("walkers"), json!([jim, { "kind": "InstanceValue", "text": "Active" }]));
    assert_eq!(k.values("note"), json!([{ "kind": "InstanceValue", "text": "jim" }]));
    assert_eq!(k.set("owner", json!(["jim"])), json!([jim]));
}

/// Only a slot's values of the model's own class are objects. A default of a class stays text, and
/// so do a slot's values of a template parameter, whose type is not chosen yet, and of a UML
/// metaclass, as a file may type one.
#[test]
fn a_default_and_values_of_no_class_of_the_model_stay_text() {
    let mut k = kennel();
    let dog = k.dog.clone();
    let owner = attribute(&mut k.s, &dog, "heir", json!({ "type": k.person, "default": "jim" }));
    let st = k.s.doc();
    let default = st.get(obj(st, &owner), property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(values::stored(st, default), Some(Given::Opaque("jim".into())));

    let parameter = run(&mut k.s, "uml.template-parameter.add", json!({ "classifier": dog, "name": "T", "kind": "class" }));
    let st = k.s.doc();
    let element = archforge_uml::templates::element_of(st, obj(st, &parameter)).unwrap();
    let element = st.uuid(element).unwrap().to_string();
    attribute(&mut k.s, &dog, "item", json!({ "type": element }));
    let kind = attribute(&mut k.s, &dog, "kind", json!({ "type": "" }));
    let profile = run(&mut k.s, "uml.profile.add", json!({ "name": "Audit" }));
    run(&mut k.s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let mut st = reopened(&k.s, 1 << 40);
    let metaclass = archforge_uml::profiles::metaclass(&st, "Class").unwrap();
    let kind = obj(&st, &kind);
    st.set(kind, typed_element::TYPE, Value::Ref(metaclass)).unwrap();
    k.s = session_over(st);
    for feature in ["item", "kind"] {
        assert_eq!(k.set(feature, json!(["jim"])), json!(["jim"]), "{feature}");
    }
}

/// Slots are an object's: a link's, a stereotype application's and a literal's are refused, and so is
/// any other element, each typed as what it is.
#[test]
fn only_an_object_has_its_slots_set_cleared_and_listed() {
    let mut f = family();
    let knows = run(&mut f.s, "uml.association.add", json!({ "from": f.person, "to": f.person, "name": "knows" }));
    let link = run(&mut f.s, "uml.link.add", json!({ "association": knows, "ends": [f.don, f.don] }));
    let profile = run(&mut f.s, "uml.profile.add", json!({ "name": "Audit" }));
    let entity = run(&mut f.s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    run(&mut f.s, "uml.profile.apply", json!({ "package": f.p, "profile": profile }));
    let application = run(&mut f.s, "uml.stereotype.apply", json!({ "element": f.person, "stereotype": entity }));
    let st = f.s.doc();
    let literal = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ENUMERATION_LITERAL)).unwrap();
    let literal = st.uuid(literal).unwrap().to_string();
    let no_object = |name: &str, kind| Some(Reason::NotAnObject { name: name.into(), kind });
    for (o, reason) in [
        (link.clone(), no_object(&link, "link")),
        (application, Some(Reason::IsApplication)),
        (literal, no_object("Active", "literal")),
        (f.person.clone(), no_object("Person", "class")),
    ] {
        for (cmd, extra) in [
            ("uml.slot.set", json!({ "feature": "age", "values": ["1"] })),
            ("uml.slot.clear", json!({ "feature": "age" })),
            ("uml.slot.list", json!({})),
        ] {
            let mut p = extra;
            p["object"] = json!(o);
            let e = refusal(&mut f.s, cmd, p);
            assert_eq!((e.key.as_deref(), &e.reason), (Some("object"), &reason), "{cmd}: {}", e.message);
        }
    }
    let e = refusal(&mut f.s, "uml.slot.list", json!({ "object": "nobody" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("object"), Some(Reason::NoElement { id: "nobody".into() })));
}

/// A value stands in the way of what would lose it until it is cleared: its attribute removed, or its
/// object given classifiers without it, one that only replaces it by redefining it among them.
#[test]
fn a_cleared_slot_no_longer_stands_in_the_way() {
    let mut f = family();
    let age = f.id("age");
    f.set("age", json!(["30"]));
    let teacher = class_named(&mut f.s, &f.p, "Teacher");
    specialize(&mut f.s, &teacher, &f.person);
    attribute(&mut f.s, &teacher, "age", json!({ "redefines": [age] }));
    let set = Reason::ObjectsSet { name: "age".into(), objects: Box::new(["don".into()]), count: 1, kind: Instance::Object };
    for (cmd, p, said) in [
        ("element.remove", json!({ "ids": [age] }), "age is set on the object don; clear it first"),
        (
            "uml.object.set",
            json!({ "object": f.don, "classifiers": [teacher] }),
            "age is set on the object don, and no classifier given has age; clear it first",
        ),
    ] {
        let e = refusal(&mut f.s, cmd, p);
        assert_eq!((e.reason.as_ref(), e.message.as_str()), (Some(&set), said), "{cmd}");
    }
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": age }));
    run(&mut f.s, "uml.object.set", json!({ "object": f.don, "classifiers": [teacher] }));
    run(&mut f.s, "uml.object.set", json!({ "object": f.don, "classifiers": [f.employee] }));
    run(&mut f.s, "element.remove", json!({ "ids": [teacher, age] }));
}

/// What a model says of its slots comes back from its rows the same: values of every kind, null,
/// and each slot and value with its id.
#[test]
fn slots_come_back_from_their_rows_identical() {
    let mut f = family();
    for (feature, given) in [
        ("name", json!(["Don \\\"D\\\""])),
        ("age", json!([null])),
        ("height", json!(["1.8"])),
        ("member", json!(["true"])),
        ("limit", json!(["*"])),
        ("status", json!(["Active"])),
        ("note", json!(["see below"])),
        ("marks", json!(["5", "3", "5"])),
    ] {
        f.set(feature, given);
    }
    let ids = |st: &Store| -> Vec<(String, Vec<String>)> {
        let id = |o: Obj| st.uuid(o).unwrap().to_string();
        slots(st, obj(st, &f.don)).into_iter().map(|(s, _, held)| (id(s), held.into_iter().map(|(v, _)| id(v)).collect())).collect()
    };
    let (before, listed_before) = (ids(f.s.doc()), listed(&mut f.s, &f.don));
    let st = reopened(&f.s, 1 << 40);
    assert_eq!(ids(&st), before);
    assert_eq!(listed(&mut session_over(st), &f.don), listed_before);
}

/// The slot commands wait for an object to work on.
#[test]
fn a_model_without_an_object_has_no_slot_to_work_on() {
    let (mut s, _) = session();
    for (cmd, p) in [
        ("uml.slot.set", json!({ "object": "x", "feature": "age", "values": ["1"] })),
        ("uml.slot.clear", json!({ "object": "x", "feature": "age" })),
        ("uml.slot.list", json!({ "object": "x" })),
        ("uml.slot.show-type", json!({ "diagram": "x", "object": "x", "feature": "age", "show": true })),
    ] {
        let Err(EngineError::Disabled { .. }) = s.execute(cmd, &p) else { panic!("{cmd} is not available") };
    }
}

// The rows of an object's card (AR-953).

impl Family {
    /// A structure diagram of P named `name`.
    fn diagram(&mut self, name: &str) -> String {
        run(&mut self.s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": self.p, "name": name }))
    }

    /// A structure diagram of P named `name` that shows don.
    fn placed(&mut self, name: &str) -> String {
        let d = self.diagram(name);
        run(&mut self.s, "diagram.place", json!({ "diagram": d, "element": self.don }));
        d
    }

    /// don's card on the diagram `d`.
    fn card(&self, d: &str) -> Card {
        figures::card(self.s.doc(), obj(self.s.doc(), &self.don), obj(self.s.doc(), d)).unwrap()
    }

    /// The rows of don's card on the diagram `d`.
    fn rows(&self, d: &str) -> Vec<String> {
        self.card(d).compartments.into_iter().flatten().map(|r| r.text).collect()
    }

    /// Has the diagram `d` show the type of don's `feature`, or not.
    fn show_type(&mut self, d: &str, feature: &str, show: bool) {
        one_step(&mut self.s, "uml.slot.show-type", json!({ "diagram": d, "object": self.don, "feature": feature, "show": show }));
    }

    /// The refusal of the diagram `d` showing the type of don's `feature`, or not.
    fn type_refused(&mut self, d: &str, feature: &str, show: bool) -> CommandError {
        refusal(&mut self.s, "uml.slot.show-type", json!({ "diagram": d, "object": self.don, "feature": feature, "show": show }))
    }

    /// The size of don's node on the diagram `d`.
    fn size(&self, d: &str) -> (f64, f64) {
        let st = self.s.doc();
        let on = |n: &Obj| archforge_diagram::diagram_of(st, *n) == Some(obj(st, d));
        let n = archforge_diagram::views_of(st, obj(st, &self.don)).2.into_iter().find(on).unwrap();
        let b = archforge_diagram::grid::bounds_of(st, n);
        (b.width, b.height)
    }
}

/// The Model's tags of the slots' types, however many a diagram has taken together as one: the start of their names, their
/// value, and the slots they list by their features' names. Each is named after the one slot it lists.
fn types_by_diagram(st: &Store) -> Vec<(String, String, Vec<String>)> {
    let text = |t: Obj, p| st.get(t, p).unwrap().as_str().unwrap_or_default().to_string();
    let feature = |s: Obj| name(st, st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref().unwrap());
    let mut out: Vec<(String, String, Vec<String>)> = Vec::new();
    for t in st.alive().filter(|t| slot_types::is_tag(st, *t)) {
        let (whole, value) = (text(t, archforge_core::tag::NAME), text(t, archforge_core::tag::VALUE));
        let (start, about) = whole.rsplit_once('.').unwrap();
        let listed: Vec<Obj> = st.list(t, archforge_core::tag::ELEMENT).unwrap().iter().filter_map(Value::as_ref).collect();
        assert!(listed.len() <= 1 && listed.iter().all(|s| st.uuid(*s).unwrap().to_string() == about), "{whole}: {listed:?}");
        let at = out.iter().position(|(name, ..)| name == start).unwrap_or_else(|| {
            out.push((start.to_string(), value, Vec::new()));
            out.len() - 1
        });
        out[at].2.extend(listed.into_iter().map(feature));
    }
    out
}

/// What the tags of the diagram `d` are, listing the slots of `features`.
fn types_of(d: &str, features: &[&str]) -> (String, String, Vec<String>) {
    (format!("archforge.slot-types.{d}"), "archforge.slot-types".into(), features.iter().map(|f| f.to_string()).collect())
}

/// An object's card lists its slots in their order in one compartment, each `feature = value`, with
/// `^` before one it inherits, several values joined, and nothing after `=` where there is none.
/// Each starts at the card's inset. Without a slot the card has no compartment.
#[test]
fn an_objects_card_lists_its_slots() {
    let mut f = family();
    let d = f.placed("D");
    assert!(f.card(&d).compartments.is_empty(), "no slot, no compartment");
    f.set("salary", json!(["100"]));
    f.set("name", json!(["Don"]));
    f.set("marks", json!(["3", "5"]));
    f.set("note", json!([null]));
    let card = f.card(&d);
    let [rows] = card.compartments.as_slice() else { panic!("{:?}", card.compartments) };
    let texts: Vec<&str> = rows.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["salary = 100", "^name = \"Don\"", "^marks = 3, 5", "^note = null"]);
    assert!(rows.iter().all(|r| r.lead == Lead::Flush && !r.linked && !r.slanted && !r.underlined), "{rows:?}");
    assert_eq!((card.hidden, card.more), (0, ("+ {n} more slot", "+ {n} more slots")));
    let don = obj(f.s.doc(), &f.don);
    let elsewhere: Vec<String> = objects::slots(f.s.doc(), don).into_iter().map(|s| objects::slot_text(f.s.doc(), s)).collect();
    assert_eq!(elsewhere, ["salary = 100", "name = \"Don\"", "marks = 3, 5", "note = null"], "Models, search and comparisons say no ^");
    // A file may hold a slot without a value.
    let id = f.don.clone();
    let f = f.edited(|st| {
        let (don, age) = (obj(st, &id), st.by_name(named_element::NAME, "age")[0]);
        file_slot(st, don, age, &[]);
    });
    assert_eq!(f.rows(&d).last().map(String::as_str), Some("^age ="));
}

/// A slot left over for a feature its object may no longer have is not inherited: its row has no `^`,
/// as `uml.slot.list` gives it neither as inherited nor as slottable.
#[test]
fn a_slot_left_over_is_not_inherited() {
    let mut f = family();
    let other = class_named(&mut f.s, &f.p, "Other");
    let size = attribute(&mut f.s, &other, "size", json!({}));
    let (d, id) = (f.placed("D"), f.don.clone());
    let mut f = f.edited(|st| {
        let held = file_value(st, OPAQUE_EXPRESSION, opaque_expression::BODY, &["9"]);
        let (don, size) = (obj(st, &id), obj(st, &size));
        file_slot(st, don, size, &[held]);
    });
    assert_eq!(f.rows(&d), ["size = 9"]);
    assert_eq!((f.row("size")["inherited"].clone(), f.row("size")["slottable"].clone()), (json!(false), json!(false)));
}

/// An association class's object has the ends the class joins as its own, whoever owns them.
#[test]
fn an_association_class_s_ends_are_its_objects_own() {
    let mut f = family();
    let job = run(&mut f.s, "uml.association-class.add", json!({ "from": f.person, "to": f.employee, "name": "Job" }));
    run(&mut f.s, "uml.association.set-end", json!({ "association": job, "end": 1, "role": "worker" }));
    let first = run(&mut f.s, "uml.object.add", json!({ "package": f.p, "name": "first", "classifiers": [job] }));
    let rows = listed(&mut f.s, &first);
    let worker = rows.iter().find(|r| r["name"] == "worker").unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(worker["inherited"], json!(false));
    run(&mut f.s, "uml.slot.set", json!({ "object": first, "feature": worker["id"], "values": ["don"] }));
    let d = f.diagram("D");
    let st = f.s.doc();
    let card = figures::card(st, obj(st, &first), obj(st, &d)).unwrap();
    assert_eq!(card.compartments[0][0].text, "worker = don");
}

/// A value is cut as a whole, not string by string: whatever the length asked for, what is written is
/// the start of what the value says, an expression's operands, an opaque expression's bodies and a
/// string's parts alike.
#[test]
fn a_value_cut_short_is_the_start_of_the_whole() {
    let mut st = store(0);
    let opaque = file_value(&mut st, OPAQUE_EXPRESSION, opaque_expression::BODY, &["a > 0", "a.positive()", "ä"]);
    for language in ["OCL", "Java", ""] {
        st.push(opaque, opaque_expression::LANGUAGE, Value::str(language)).unwrap();
    }
    let string = |st: &mut Store, text: &str| file_value(st, archforge_uml::LITERAL_STRING, archforge_uml::literal_string::VALUE, &[text]);
    let parts = st.create(archforge_uml::STRING_EXPRESSION).unwrap();
    for part in ["one", "two"] {
        let part = string(&mut st, part);
        st.push(parts, expression::OPERAND, Value::Ref(part)).unwrap();
    }
    let sum = file_value(&mut st, EXPRESSION, expression::SYMBOL, &["plus"]);
    let quoted = string(&mut st, "a\"b");
    let interval = st.create(archforge_uml::INTERVAL).unwrap();
    for operand in [opaque, quoted, parts, interval] {
        st.push(sum, expression::OPERAND, Value::Ref(operand)).unwrap();
    }
    let whole = values::show(&st, sum);
    assert_eq!(whole, "plus({OCL} a > 0; {Java} a.positive(); ä, \"a\\\"b\", onetwo, Interval)");
    for chars in 0..=whole.chars().count() + 1 {
        assert_eq!(values::show_within(&st, sum, chars), whole.chars().take(chars).collect::<String>(), "{chars}");
    }
}

/// A string expression's parts that say nothing take no room, so a value cut short reads so many of
/// them and no more.
#[test]
fn a_value_cut_short_gives_up_on_endless_empty_parts() {
    let mut st = store(0);
    let parts = st.create(archforge_uml::STRING_EXPRESSION).unwrap();
    for text in std::iter::repeat_n("", 1500).chain(["late"]) {
        let part = file_value(&mut st, archforge_uml::LITERAL_STRING, archforge_uml::literal_string::VALUE, &[text]);
        st.push(parts, expression::OPERAND, Value::Ref(part)).unwrap();
    }
    assert_eq!(values::show(&st, parts), "late");
    assert_eq!(values::show_within(&st, parts, 1000), "late");
    assert_eq!(values::show_within(&st, parts, 100), "…");
}

/// A comma within one of several values is told from the one between two, where no quotes do; an
/// attribute of one value has it as it was typed.
#[test]
fn a_comma_within_a_value_is_told_from_one_between_two() {
    let mut f = family();
    let d = f.placed("D");
    let employee = f.employee.clone();
    attribute(&mut f.s, &employee, "items", json!({ "type": "", "multiplicity": "0..*", "unique": false }));
    let mut seen = Vec::new();
    for (given, row) in [
        (json!(["a", "b"]), "items = a, b"),
        (json!(["a, b"]), r"items = a\, b"),
        (json!([r"a\", "b"]), r"items = a\\, b"),
        (json!([r"a\, b"]), r"items = a\\\, b"),
        (json!(["a,b", "f(1)"]), "items = a,b, f(1)"),
        // A quote it starts with is told from the one a String starts with.
        (json!(["\"a", "b\""]), r#"items = \"a, b""#),
        (json!([r#"\"a"#, "b\""]), r#"items = \\"a, b""#),
        (json!(["\"a, b\""]), r#"items = \"a\, b""#),
        (json!(["\""]), r#"items = \""#),
    ] {
        f.set("items", given);
        let rows = f.rows(&d);
        assert!(rows.iter().any(|r| r == row), "{row}: {rows:?}");
        assert!(!seen.contains(&row), "{row} once");
        seen.push(row);
    }
    // A String's quotes say it, also after a \ of its own.
    for (given, row) in [
        (json!([r"C:\temp\", "backup"]), r#"tags = "C:\temp\\", "backup""#),
        (json!([r#"C:\temp", "backup"#]), r#"tags = "C:\temp\", \"backup""#),
        (json!([r#"a\\"b"#]), r#"tags = "a\\\"b""#),
    ] {
        f.set("tags", given);
        let rows = f.rows(&d);
        assert!(rows.iter().any(|r| r.ends_with(row)), "{row}: {rows:?}");
    }
    attribute(&mut f.s, &employee, "item", json!({ "type": "" }));
    f.set("item", json!(["a, b"]));
    f.set("tags", json!(["a, b"]));
    // So is the text null from an explicit null.
    for (given, row) in [
        (json!([null]), "item = null"),
        (json!(["null"]), r"item = \null"),
        (json!([r"\null"]), r"item = \\null"),
        (json!(["\"a\""]), r#"item = \"a""#),
    ] {
        f.set("item", given);
        assert!(f.rows(&d).iter().any(|r| r == row), "{row}: {:?}", f.rows(&d));
    }
    f.set("item", json!(["a, b"]));
    let rows = f.rows(&d);
    assert!(["item = a, b", "tags = \"a, b\""].iter().all(|row| rows.iter().any(|r| r.ends_with(row))), "{rows:?}");
}

/// A row is cut at its end, after its feature and its type, however long its values are and however
/// many, and it reads no more of them than it shows.
#[test]
fn a_rows_long_value_is_cut_at_its_end() {
    let mut f = family();
    let d = f.placed("D");
    f.set("name", json!(["x".repeat(900)]));
    f.set("note", json!(["y".repeat(900)]));
    f.show_type(&d, "name", true);
    let rows = f.rows(&d);
    for (row, start) in rows.iter().zip(["^name : String = \"xxx", "^note = yyy"]) {
        assert!(row.starts_with(start) && row.ends_with('…'), "{row}");
        assert_eq!(row.chars().count(), 200);
    }
    let many: Vec<String> = (0..250).map(|n| n.to_string()).collect();
    let person = f.person.clone();
    attribute(&mut f.s, &person, "numbers", json!({ "multiplicity": "0..*" }));
    f.set("numbers", json!(many));
    let row = f.rows(&d).pop().unwrap();
    assert!(row.starts_with("^numbers = 0, 1, 2, 3") && row.ends_with('…'), "{row}");
    assert_eq!(row.chars().count(), 200);
}

/// The slots come before the values of the object's stereotypes, where the diagram shows those.
#[test]
fn the_slots_come_before_the_stereotypes_values() {
    let mut f = family();
    let d = f.placed("D");
    let profile = run(&mut f.s, "uml.profile.add", json!({ "name": "Audit" }));
    let checked = run(&mut f.s, "uml.stereotype.add", json!({ "profile": profile, "name": "Checked", "extends": ["Class"] }));
    run(&mut f.s, "uml.attribute.add", json!({ "class": checked, "name": "by", "type": "String" }));
    run(&mut f.s, "uml.profile.apply", json!({ "package": f.p, "profile": profile }));
    run(&mut f.s, "uml.stereotype.apply", json!({ "element": f.person, "stereotype": checked }));
    run(&mut f.s, "uml.stereotype.set-value", json!({ "element": f.person, "stereotype": checked, "property": "by", "values": ["Ann"] }));
    run(&mut f.s, "uml.stereotype.show-values", json!({ "diagram": d, "show": true }));
    f.set("age", json!(["30"]));
    // No command applies a stereotype to an object, as a file may.
    let (person, don) = (f.person.clone(), f.don.clone());
    let f = f.edited(|st| {
        let (person, don) = (obj(st, &person), obj(st, &don));
        let (link, _) = st.referrers(person).into_iter().find(|(_, prop)| *prop == archforge_core::link::TARGET).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(don)).unwrap();
    });
    let card = f.card(&d);
    let texts: Vec<Vec<&str>> = card.compartments.iter().map(|c| c.iter().map(|r| r.text.as_str()).collect()).collect();
    assert_eq!(texts, [vec!["^age = 30"], vec!["«Checked»", "by = \"Ann\""]]);
    assert_eq!(card.more, ("+ {n} more line", "+ {n} more lines"), "what a short card leaves out is not slots alone");
}

/// A card lists so many slots and counts the rest. The diagram keeps what it is set to show of one
/// past them, and the list gives it back.
#[test]
fn a_type_is_set_past_the_slots_a_card_lists() {
    let mut f = family();
    let d = f.placed("D");
    for name in ["last", "past"] {
        run(&mut f.s, "uml.attribute.add", json!({ "class": f.person, "name": name, "type": "Integer" }));
    }
    let (don, age) = (f.don.clone(), f.id("age"));
    let mut f = f.edited(|st| {
        let (don, age) = (obj(st, &don), obj(st, &age));
        for _ in 1..figures::MAX_CARD_ROWS {
            let s = st.create(archforge_uml::SLOT).unwrap();
            st.set(s, slot::DEFINING_FEATURE, Value::Ref(age)).unwrap();
            st.push(don, instance_specification::SLOT, Value::Ref(s)).unwrap();
        }
    });
    for name in ["last", "past"] {
        f.set(name, json!(["1"]));
        f.show_type(&d, name, true);
    }
    let out = f.s.execute("uml.slot.list", &json!({ "object": f.don, "diagram": d })).unwrap().value;
    let shown = |name: &str| out["features"].as_array().unwrap().iter().find(|r| r["name"] == name).unwrap()["type_shown"].clone();
    assert_eq!((f.rows(&d).last().unwrap().as_str(), f.card(&d).hidden), ("^last : Integer = 1", 1));
    assert_eq!((shown("last"), shown("past")), (json!(true), json!(true)));
}

/// Setting a slot grows each of its object's cards that is too short for its rows, in the command's
/// own step, and clearing one never makes it shorter. A width and a height a person chose stay while
/// the rows fit.
#[test]
fn a_card_grows_with_its_slots_and_never_shrinks() {
    let mut f = family();
    let (small, tall) = (f.placed("Small"), f.placed("Tall"));
    let width = f.size(&small).0;
    let st = f.s.doc();
    let on_tall =
        archforge_diagram::views_of(st, obj(st, &f.don)).2.into_iter().find(|n| archforge_diagram::diagram_of(st, *n) == Some(obj(st, &tall)));
    let node = st.uuid(on_tall.unwrap()).unwrap().to_string();
    run(&mut f.s, "diagram.resize", json!({ "node": node, "width": 320, "height": 300 }));
    for feature in ["name", "age", "salary"] {
        f.set(feature, json!(["7"]));
    }
    let needed = f64::from(f.card(&small).height());
    assert_eq!(f.size(&small), (width, needed), "as tall as three rows need, as wide as it was");
    assert_eq!(f.size(&tall), (320.0, 300.0), "a card its rows fit in stays as it was made");
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    assert!(f64::from(f.card(&small).height()) < needed);
    assert_eq!(f.size(&small), (width, needed), "it keeps its height");
    let again = f.placed("Again");
    assert_eq!(f.size(&again).1, f64::from(f.card(&again).height()), "a new card is made as tall as its rows need");
}

/// Each diagram chooses for each slot whether its row has the type, so a typed row stands beside an
/// untyped one and another diagram shows neither. The choice is kept in one marked tag of the Model
/// per diagram, under an id fixed by the diagram, and is no change of the slot. Turned off, the tag
/// stays. Asked for what it is already, nothing changes.
#[test]
fn a_diagram_shows_the_type_of_the_slots_it_is_asked_for() {
    let mut f = family();
    let (d, other) = (f.placed("D"), f.placed("Other"));
    f.set("name", json!(["Don"]));
    f.set("age", json!(["30"]));
    f.set("note", json!(["x"]));
    assert!(types_by_diagram(f.s.doc()).is_empty(), "nothing is kept until asked");
    let slot_before = picture(f.s.doc()).len();
    f.show_type(&d, "age", true);
    assert_eq!(f.rows(&d), ["^name = \"Don\"", "^age : Integer = 30", "^note = x"]);
    assert_eq!(f.rows(&other), ["^name = \"Don\"", "^age = 30", "^note = x"]);
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &["age"])]);
    assert_eq!(picture(f.s.doc()).len(), slot_before + 1, "the tag alone is made");
    let undo = f.s.undo_label().map(str::to_string);
    let before = picture(f.s.doc());
    run(&mut f.s, "uml.slot.show-type", json!({ "diagram": d, "object": f.don, "feature": "age", "show": true }));
    assert_eq!((picture(f.s.doc()), f.s.undo_label().map(str::to_string)), (before, undo), "shown already");
    f.show_type(&d, "note", true);
    assert_eq!(f.rows(&d)[2], "^note = x", "an attribute without a type has none to show");
    let shown = |f: &mut Family, d: &str| {
        let out = f.s.execute("uml.slot.list", &json!({ "object": f.don, "diagram": d })).unwrap().value;
        let rows = out["features"].as_array().unwrap().clone();
        rows.into_iter().filter(|r| r["type_shown"] == true).map(|r| r["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(shown(&mut f, &d), ["age"], "the list says what the card shows");
    f.show_type(&other, "name", true);
    f.show_type(&d, "age", false);
    f.show_type(&d, "note", false);
    assert_eq!(f.rows(&d), ["^name = \"Don\"", "^age = 30", "^note = x"]);
    assert_eq!(f.rows(&other)[0], "^name : String = \"Don\"");
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &[]), types_of(&other, &["name"])], "tags stay once made");
    assert_eq!((shown(&mut f, &d), shown(&mut f, &other)), (vec![], vec!["name".to_string()]));
    assert!(f.row("name").get("type_shown").is_none(), "without a diagram the list does not say");
}

/// A diagram that does not show the object, one of another kind, a feature the object has no slot
/// for and no diagram at all are refused, each typed; the list refuses the first in the same way.
#[test]
fn a_type_is_shown_only_where_the_object_has_a_row_for_it() {
    let mut f = family();
    f.set("age", json!(["30"]));
    let (d, empty, person) = (f.placed("D"), f.diagram("Empty"), f.person.clone());
    let e = f.type_refused(&empty, "age", true);
    let absent = Some(Reason::NotOnDiagram { name: "don".into(), diagram: "Empty".into() });
    assert_eq!((e.key.as_deref(), &e.reason), (Some("diagram"), &absent));
    assert_eq!(e.message, "the diagram Empty does not show the object don; place it there with diagram.place first");
    let e = refusal(&mut f.s, "uml.slot.list", json!({ "object": f.don, "diagram": empty }));
    assert_eq!((e.key.as_deref(), &e.reason), (Some("diagram"), &absent));
    let e = f.type_refused(&person, "age", true);
    assert_eq!(e.reason, Some(Reason::NotA { kind: "UML structure diagram", name: "Person".into() }));
    let e = f.type_refused("", "age", true);
    assert_eq!(e.reason, Some(Reason::IdEmpty { kind: "UML structure diagram" }));
    for show in [true, false] {
        let e = f.type_refused(&d, "name", show);
        assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), slot_refused("name", SlotRule::HasNoneToShow)));
    }
}

/// A slot cleared leaves the tag, as does one whose object or whose attribute is removed, so none lists
/// what is gone, and undo brings each back. A diagram removed and brought back shows the types it did.
#[test]
fn what_is_removed_leaves_no_type_listed() {
    let mut f = family();
    f.diagram("First");
    let d = f.placed("D");
    let age = f.id("age");
    let shown = |f: &mut Family| {
        f.set("age", json!(["30"]));
        f.set("name", json!(["Don"]));
        f.show_type(&d, "age", true);
        f.show_type(&d, "name", true);
        assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &["age", "name"])]);
    };
    shown(&mut f);
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &["name"])]);
    f.set("age", json!(["31"]));
    assert_eq!(f.rows(&d), ["^name : String = \"Don\"", "^age = 31"], "set anew, it starts without its type");
    f.show_type(&d, "age", true);
    f.s.execute("uml.slot.clear", &json!({ "object": f.don, "feature": "age" })).unwrap();
    one_step(&mut f.s, "element.remove", json!({ "ids": [age] }));
    one_step(&mut f.s, "diagram.remove", json!({ "diagram": d }));
    f.s.undo().unwrap();
    assert_eq!(f.rows(&d), ["^name : String = \"Don\""]);
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &["name"])]);
    one_step(&mut f.s, "element.remove", json!({ "ids": [f.don] }));
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &[])]);
    f.s.undo().unwrap();
    assert_eq!(f.rows(&d), ["^name : String = \"Don\""]);
    // Taken off the diagram and placed there again, the object shows the types it did.
    let st = f.s.doc();
    let node = st.uuid(archforge_diagram::views_of(st, obj(st, &f.don)).2[0]).unwrap().to_string();
    run(&mut f.s, "diagram.unplace", json!({ "nodes": [node] }));
    run(&mut f.s, "diagram.place", json!({ "diagram": d, "element": f.don }));
    assert_eq!(f.rows(&d), ["^name : String = \"Don\""]);
}

/// A tag named after its value and the diagram, which this release gives no meaning, keeps its elements
/// as the diagram is removed.
#[test]
fn another_tag_named_after_a_diagram_outlives_it() {
    let mut f = family();
    f.diagram("First");
    let d = f.placed("D");
    let name = format!("archforge.review.{d}");
    let mut f = f.edited(|st| {
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let don = st.alive().find(|o| archforge_core::name_of(st, *o) == "don").unwrap();
        let t = st.create(archforge_core::TAG).unwrap();
        st.set(t, archforge_core::tag::NAME, Value::str(&name)).unwrap();
        st.set(t, archforge_core::tag::VALUE, Value::str("archforge.review")).unwrap();
        st.push(t, archforge_core::tag::ELEMENT, Value::Ref(don)).unwrap();
        st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
    });
    run(&mut f.s, "diagram.remove", json!({ "diagram": d }));
    let st = f.s.doc();
    let t = st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
    assert_eq!(st.list(t, archforge_core::tag::ELEMENT).unwrap(), [Value::Ref(obj(st, &f.don))]);
}

/// The types each diagram shows come back from the rows, and a project whose tag names a diagram
/// that is gone opens.
#[test]
fn the_types_shown_come_back_from_their_rows() {
    let mut f = family();
    let (other, d) = (f.placed("Other"), f.placed("D"));
    f.set("age", json!(["30"]));
    f.set("name", json!(["Don"]));
    f.show_type(&d, "age", true);
    let before = (f.rows(&d), f.rows(&other), types_by_diagram(f.s.doc()));
    let mut f = f.edited(|_| {});
    assert_eq!((f.rows(&d), f.rows(&other), types_by_diagram(f.s.doc())), before);
    run(&mut f.s, "diagram.remove", json!({ "diagram": d }));
    let f = f.edited(|_| {});
    assert_eq!(types_by_diagram(f.s.doc()), [types_of(&d, &["age"])]);
}

/// A tag a file gives that lists another slot than its name says shows no type, as hiding that slot's
/// type would not find it.
#[test]
fn a_tag_that_lists_another_slot_shows_no_type() {
    let mut f = family();
    let d = f.placed("D");
    f.set("age", json!(["30"]));
    f.set("name", json!(["Don"]));
    f.show_type(&d, "age", true);
    let f = f.edited(|st| {
        let t = st.alive().find(|t| slot_types::is_tag(st, *t)).unwrap();
        let don = st.alive().find(|o| archforge_core::name_of(st, *o) == "don").unwrap();
        let [age, named] = objects::slots(st, don)[..] else { panic!("two slots") };
        st.remove_value(t, archforge_core::tag::ELEMENT, &Value::Ref(age)).unwrap();
        st.push(t, archforge_core::tag::ELEMENT, Value::Ref(named)).unwrap();
    });
    assert_eq!(f.rows(&d), ["^age = 30", "^name = \"Don\""]);
    assert!(slot_types::by_diagram(f.s.doc()).values().all(Vec::is_empty));
}

/// Two attributes of one name are told apart on the card by their classes, and an attribute alone of
/// its name is written without.
#[test]
fn a_card_tells_two_attributes_of_one_name_apart() {
    let mut f = family();
    let d = f.placed("D");
    let package = f.s.doc().container(obj(f.s.doc(), &f.don)).unwrap().unwrap().0;
    let package = f.s.doc().uuid(package).unwrap().to_string();
    let wine = class_named(&mut f.s, &package, "Wine");
    let aged = attribute(&mut f.s, &wine, "age", json!({}));
    let mut classifiers: Vec<String> =
        objects::classifiers_of(f.s.doc(), obj(f.s.doc(), &f.don)).into_iter().map(|c| f.s.doc().uuid(c).unwrap().to_string()).collect();
    classifiers.push(wine.clone());
    run(&mut f.s, "uml.object.set", json!({ "object": f.don, "classifiers": classifiers }));
    let age = f.id("age");
    f.set("salary", json!(["100"]));
    f.set(&age, json!(["30"]));
    assert_eq!(f.rows(&d), ["salary = 100", "^age = 30"]);
    f.set(&aged, json!(["7"]));
    let rows = f.rows(&d);
    assert_eq!(rows, ["salary = 100", "^Person::age = 30", "Wine::age = 7"]);
    // Classes of long names are cut in the middle, so the attribute and its value stay in the row.
    let long = "n".repeat(100);
    for (class, end) in [(&f.person.clone(), "One"), (&wine, "Two")] {
        run(&mut f.s, "uml.class.rename", json!({ "class": class, "name": format!("{long}{end}") }));
    }
    let (start, rest) = ("n".repeat(20), "n".repeat(17));
    assert_eq!(f.rows(&d)[1..], [format!("^{start}…{rest}One::age = 30"), format!("{start}…{rest}Two::age = 7")]);
    // Where the middle alone differs, each has its attribute's id.
    for (class, middle) in [(&f.person.clone(), "One"), (&wine, "Two")] {
        run(&mut f.s, "uml.class.rename", json!({ "class": class, "name": format!("{start}{start}{middle}{start}{start}") }));
    }
    let said = format!("{start}…{start}::age");
    assert_eq!(f.rows(&d)[1..], [format!("^{said} {age} = 30"), format!("{said} {aged} = 7")]);
    // So have two names that differ in a middle that is cut.
    let f = f.edited(|st| {
        for (id, middle) in [(&age, "One"), (&aged, "Two")] {
            let feature = st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
            st.set(feature, named_element::NAME, Value::str(&format!("{0}{middle}{0}", "n".repeat(60)))).unwrap();
        }
    });
    let rows = f.rows(&d);
    assert!(rows[1].ends_with(&format!(" {age} = 30")) && rows[2].ends_with(&format!(" {aged} = 7")), "{rows:?}");
}

/// Features without a name, as a file may give them, are told apart too: by their classes, or by their ids
/// where those are the same.
#[test]
fn features_without_a_name_are_told_apart() {
    let mut f = family();
    let d = f.placed("D");
    let ids = ["salary", "age", "height"].map(|feature| f.id(feature));
    ["salary", "age", "height"].into_iter().for_each(|feature| f.set(feature, json!(["3"])));
    let f = f.edited(|st| {
        for id in &ids {
            let feature = obj(st, id);
            st.set(feature, named_element::NAME, Value::Null).unwrap();
        }
    });
    let rows = f.rows(&d);
    assert_eq!(rows[0], "Employee:: = 3");
    assert!(rows[1].ends_with(&format!(" {} = 3", ids[1])) && rows[2].ends_with(&format!(" {} = 3", ids[2])), "{rows:?}");
}

/// A feature whose name reads as another's with its mark, its type or its value, as a file may name one,
/// has its id on the card, and so has the other.
#[test]
fn a_name_that_reads_as_another_row_is_told_apart() {
    for (named, typed, values) in [("age : Integer", true, ["3", "3"]), ("^age", false, ["3", "3"]), ("note = 1", false, ["1 = 2", "2"])] {
        let mut f = family();
        let d = f.placed("D");
        let first = if named.starts_with("note") { "note" } else { "age" };
        let ids = [f.id(first), f.id("salary")];
        f.set(first, json!([values[0]]));
        f.set("salary", json!([values[1]]));
        if typed {
            f.show_type(&d, first, true);
        }
        let mut f = f.edited(|st| {
            let salary = obj(st, &ids[1]);
            st.set(salary, named_element::NAME, Value::str(named)).unwrap();
            if !named.starts_with('^') {
                let (person, employee) = (st.container(obj(st, &ids[0])).unwrap().unwrap().0, st.container(salary).unwrap().unwrap().0);
                st.remove_value(employee, class::OWNED_ATTRIBUTE, &Value::Ref(salary)).unwrap();
                st.push(person, class::OWNED_ATTRIBUTE, Value::Ref(salary)).unwrap();
            }
        });
        let rows = f.rows(&d);
        assert!(rows.len() == 2 && rows.iter().zip(&ids).all(|(row, id)| row.contains(id.as_str())), "{named}: {rows:?}");
        f.set("name", json!(["Don"]));
        assert_eq!(f.rows(&d)[2], "^name = \"Don\"", "the others are as they were");
    }
}

/// No two rows of a card read alike, whichever of their names and classes are cut: here two classes
/// each have the same two long names.
#[test]
fn no_two_rows_of_a_card_read_alike() {
    let mut f = family();
    let d = f.placed("D");
    let long = |middle: &str| format!("{0}{middle}{0}", "n".repeat(40));
    let (person, employee) = (f.person.clone(), f.employee.clone());
    let mut ids = Vec::new();
    for class in [&person, &employee] {
        for middle in ["One", "Two"] {
            let id = attribute(&mut f.s, class, &long(middle), json!({}));
            run(&mut f.s, "uml.slot.set", json!({ "object": f.don, "feature": id, "values": ["1"] }));
            ids.push(id);
        }
    }
    let rows = f.rows(&d);
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().zip(&ids).all(|(row, id)| row.ends_with(&format!(" {id} = 1"))), "{rows:?}");
}

/// A name and a type of any length, as a file may have them, leave the value its place in the row.
#[test]
fn a_long_name_and_type_leave_the_value_in_the_row() {
    let mut f = family();
    let d = f.placed("D");
    f.set("age", json!(["30"]));
    f.show_type(&d, "age", true);
    let age = f.id("age");
    let f = f.edited(|st| {
        let feature = st.by_uuid(Uuid::parse(&age).unwrap()).unwrap();
        let ty = st.create(archforge_uml::DATA_TYPE).unwrap();
        let (class, _) = st.container(feature).unwrap().unwrap();
        let (package, held) = st.container(class).unwrap().unwrap();
        st.push(package, held, Value::Ref(ty)).unwrap();
        st.set(ty, named_element::NAME, Value::str(&"t".repeat(300))).unwrap();
        st.set(feature, named_element::NAME, Value::str(&"n".repeat(300))).unwrap();
        st.set(feature, typed_element::TYPE, Value::Ref(ty)).unwrap();
    });
    let [row] = &f.rows(&d)[..] else { panic!("one row") };
    assert!(row.starts_with("^nnn") && row.contains("n…n") && row.contains("n : t") && row.ends_with("t = 30"), "{row}");
    // So does one that is written longer than it is.
    let f = f.edited(|st| {
        let feature = st.by_uuid(Uuid::parse(&age).unwrap()).unwrap();
        st.set(feature, named_element::NAME, Value::str(&"↵".repeat(120))).unwrap();
    });
    let [row] = &f.rows(&d)[..] else { panic!("one row") };
    assert!(row.starts_with(r"^\↵\↵") && row.ends_with("t = 30"), "{row}");
}

/// A value of several lines is written on the one line of its row, each break as `↵`, and an agent
/// reads the value as it is.
#[test]
fn a_value_of_several_lines_is_one_row() {
    let mut f = family();
    let d = f.placed("D");
    f.set("name", json!(["Don\nQuixote"]));
    assert_eq!(f.rows(&d), ["^name = \"Don↵Quixote\""]);
    assert_eq!(f.row("name")["values"], json!(["Don\nQuixote"]));
    f.set("name", json!(["a\rb"]));
    assert_eq!(f.rows(&d), ["^name = \"a↵b\""]);
    for (text, row) in [("a↵b", r"a\↵b"), ("a\\\nb", r"a\\↵b"), ("a\\↵b", r"a\\\↵b"), (r"C:\temp\new", r"C:\temp\new")] {
        f.set("name", json!([text]));
        assert_eq!(f.rows(&d), [format!("^name = \"{row}\"")], "{text:?}");
    }
    f.set("name", json!(["a\r\n".repeat(100)]));
    let [row] = &f.rows(&d)[..] else { panic!("one row") };
    assert!(row.starts_with("^name = \"a↵a↵") && row.ends_with('…'), "cut, and said to be: {row}");
}

/// `^` says that an attribute comes from a classifier the object's own specializes. A value left over
/// for one redefined since keeps it, and the list says that it has no slot any more.
#[test]
fn a_value_of_an_attribute_redefined_since_is_still_marked_as_a_generals() {
    let mut f = family();
    let d = f.placed("D");
    f.set("age", json!(["30"]));
    let age = f.id("age");
    let employee = f.employee.clone();
    attribute(&mut f.s, &employee, "years", json!({ "redefines": [age] }));
    assert_eq!(f.rows(&d), ["^age = 30"]);
    assert_eq!((f.row("age")["inherited"].clone(), f.row("age")["slottable"].clone()), (json!(true), json!(false)));
    assert_eq!(f.row("years")["inherited"], json!(false));
}

/// A tag a file gives under another id than Archforge makes shows its type, and the type is hidden and
/// shown again like any other.
#[test]
fn a_tag_under_another_id_is_hidden_and_shown_again() {
    let mut f = family();
    let d = f.placed("D");
    f.set("age", json!(["30"]));
    let mut f = f.edited(|st| {
        let don = st.alive().find(|o| archforge_core::name_of(st, *o) == "don").unwrap();
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let age = objects::slots(st, don)[0];
        let named = format!("{}.{d}.{}", slot_types::TAG_MARK, st.uuid(age).unwrap());
        let t = st.create(archforge_core::TAG).unwrap();
        st.set(t, archforge_core::tag::NAME, Value::str(&named)).unwrap();
        st.set(t, archforge_core::tag::VALUE, Value::str(slot_types::TAG_MARK)).unwrap();
        st.push(t, archforge_core::tag::ELEMENT, Value::Ref(age)).unwrap();
        st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
    });
    assert_eq!(f.rows(&d), ["^age : Integer = 30"]);
    for (on, row) in [(false, "^age = 30"), (true, "^age : Integer = 30"), (false, "^age = 30")] {
        f.show_type(&d, "age", on);
        assert_eq!(f.rows(&d), [row]);
        let st = f.s.doc();
        let tags = st.alive().filter(|t| slot_types::is_tag(st, *t)).count();
        assert_eq!(tags, 1, "the one the file has, as a project with two tags of one name does not open");
    }
}

/// `diagram.get` gives the rows of an object's card as the card writes them, none for an object
/// without a slot, and null for any other card, as it lists no other's, and for a note.
#[test]
fn diagram_get_lists_the_rows_of_an_objects_card() {
    let mut f = family();
    let d = f.placed("D");
    run(&mut f.s, "diagram.place", json!({ "diagram": d, "element": f.person }));
    run(&mut f.s, "diagram.note", json!({ "diagram": d, "text": "why" }));
    let rows = |f: &mut Family| -> Vec<Json> {
        let got = f.s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
        got["nodes"].as_array().unwrap().iter().map(|n| n["rows"].clone()).collect()
    };
    assert_eq!(rows(&mut f), [json!([]), Json::Null, Json::Null]);
    f.set("salary", json!(["100"]));
    f.set("age", json!(["30"]));
    f.show_type(&d, "age", true);
    assert_eq!(rows(&mut f)[0], json!(["salary = 100", "^age : Integer = 30"]));
    // Made too short for the last row, the card still lists it and says that not all fit.
    let box_of = |f: &mut Family| f.s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"][0].clone();
    let whole = box_of(&mut f);
    assert_eq!(whole["rows_fit"], json!(true));
    let (width, height) = (whole["width"].as_f64().unwrap(), whole["height"].as_f64().unwrap());
    run(&mut f.s, "diagram.resize", json!({ "node": whole["id"], "width": width, "height": height - 20.0 }));
    let short = box_of(&mut f);
    assert_eq!((&short["rows"], &short["rows_fit"]), (&whole["rows"], &json!(false)));
}
