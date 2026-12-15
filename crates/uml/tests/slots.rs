//! Values on objects (AR-952): the features an object of a classifier may have a slot for, its own
//! and those it inherits at any depth, without any that another of them redefines (UML 2.5.1,
//! `Classifier::allSlottableFeatures`); and the commands that set, clear and list them, each value
//! read by its feature's type, null told apart from no value, a slot changed in place, one undo
//! step each, and every refusal typed, changing nothing.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{Accepted, CommandError, EngineError, Instance, Options, Reason, Session, SlotRule, ValueMisfit, Values};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::slots::slottable_features;
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, EXPRESSION, LITERAL_INTEGER, LITERAL_NULL, OPAQUE_EXPRESSION, SLOT, association, class, classifier, expression, generalization,
    instance_specification, named_element, objects, opaque_expression, property, registry, slot, typed_element,
};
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
/// model's own primitive type, of a class or of no type keeps its text. The list gives every
/// value back as it was typed.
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
        ("friend", "jim", "jim"),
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
            Given::Opaque("jim".into()),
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
        ("age", json!([30]), Some(Reason::ValuesExpected), "a list of values, each as text, or null alone"),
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
    assert_eq!(e.message, "the object don may have 2 features named age, of Person and Buyer; give the id of one, as uml.slot.list gives them");
    f.set(&theirs, json!(["1"]));
    let rows: Vec<Json> = f.listed().into_iter().filter(|r| r["name"] == "age").collect();
    assert_eq!(rows.iter().map(|r| r["values"].clone()).collect::<Vec<_>>(), [Json::Null, json!(["1"])]);
    let e = refusal(&mut f.s, "uml.slot.clear", json!({ "object": f.don, "feature": "age" }));
    assert_eq!(e.reason, slot_refused("age", SlotRule::SharedName));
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
/// set, and cleared by its id or its name. Clearing a feature without a slot is refused.
#[test]
fn a_slot_its_classifiers_no_longer_have_a_feature_for_is_marked_and_cleared() {
    let mut f = family();
    for (feature, value) in [("age", "30"), ("name", "Don")] {
        f.set(feature, json!([value]));
    }
    let up = f.s.doc().alive().find(|o| f.s.doc().class_of(*o).ok() == Some(archforge_uml::GENERALIZATION)).unwrap();
    let up = f.s.doc().uuid(up).unwrap().to_string();
    run(&mut f.s, "element.remove", json!({ "ids": [up] }));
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

/// A value stands in the way of what would lose it until it is cleared: its attribute removed or
/// given another type, or its object given classifiers without it, one that only replaces it by
/// redefining it among them.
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
        ("uml.attribute.set", json!({ "attribute": age, "type": "Real" }), "age is set on the object don; clear it first"),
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
    ] {
        let Err(EngineError::Disabled { .. }) = s.execute(cmd, &p) else { panic!("{cmd} is not available") };
    }
}
