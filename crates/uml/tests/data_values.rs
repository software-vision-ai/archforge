#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{Accepted, CommandError, EngineError, Instance, Options, Reason, Session, ValueMisfit, Values};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::findings::shared;
use archforge_uml::object_findings::SLOT_TYPE;
use archforge_uml::{
    ALONE, INSTANCE_SPECIFICATION, INSTANCE_VALUE, SLOT, STRUCTURE_DIAGRAM, data_values, figures, instance_value, objects, registry,
};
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

fn session_over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn reopened(s: &S, start: u64) -> Store {
    through_rows(s.doc(), start)
}

fn through_rows(st: &Store, start: u64) -> Store {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(st, &tables, &junctions).unwrap();
    let mut again = store(start);
    rows::restore(&mut again, &saved, &tables, &junctions).unwrap();
    again
}

fn answer(s: &mut S, cmd: &str, p: Json) -> Json {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value;
    named_once(s.doc());
    out
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    answer(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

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

fn one_step(s: &mut S, cmd: &str, p: Json) -> Json {
    let before = picture(s.doc());
    let out = answer(s, cmd, p.clone());
    let after = picture(s.doc());
    assert_ne!(after, before, "{cmd} {p} changed something");
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd} {p}");
    named_once(s.doc());
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd} {p}");
    named_once(s.doc());
    out
}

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

fn all_of(st: &Store, class: archforge_mof::ClassId) -> Vec<Obj> {
    st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).collect()
}

fn data_values_in(st: &Store) -> Vec<(Obj, usize)> {
    for v in all_of(st, INSTANCE_VALUE) {
        let named = st.get(v, instance_value::INSTANCE).unwrap().as_ref();
        assert!(named.is_some_and(|n| st.is_alive(n)), "an InstanceValue names a live instance");
    }
    let naming = |n: Obj| st.referring(n).filter(|(_, p)| *p == instance_value::INSTANCE).count();
    all_of(st, INSTANCE_SPECIFICATION).into_iter().filter(|o| data_values::is_data_value(st, *o)).map(|n| (n, naming(n))).collect()
}

fn named_once(st: &Store) -> usize {
    let found = data_values_in(st);
    assert!(found.iter().all(|(_, naming)| *naming == 1), "each data value is named once: {found:?}");
    found.len()
}

struct Shop {
    s: S,
    shop: String,
    address: String,
    street: String,
    zip: String,
    ann: String,
    bob: String,
}

fn shop() -> Shop {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Model")).unwrap();
    let mut s = session_over(st);
    let shop = run(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    let geo = run(&mut s, "uml.data-type.add", json!({ "package": shop, "name": "Geo" }));
    let address = run(&mut s, "uml.data-type.add", json!({ "package": shop, "name": "Address" }));
    let sku = run(&mut s, "uml.primitive-type.add", json!({ "package": shop, "name": "Sku" }));
    let customer = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Customer" }));
    let mut attribute = |class: &str, name: &str, ty: &str, multiplicity: &str| {
        run(&mut s, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": multiplicity }))
    };
    attribute(&geo, "lat", "Real", "1");
    let street = attribute(&address, "street", "String", "1");
    attribute(&address, "city", "String", "1");
    let zip = attribute(&address, "zip", "Integer", "0..1");
    attribute(&address, "geo", &geo, "0..1");
    attribute(&address, "resident", &customer, "0..1");
    attribute(&customer, "address", &address, "0..1");
    attribute(&customer, "homes", &address, "*");
    attribute(&customer, "sku", &sku, "0..1");
    let mut object = |name: &str| run(&mut s, "uml.object.add", json!({ "package": shop, "name": name, "classifiers": [customer] }));
    let (ann, bob) = (object("ann"), object("bob"));
    Shop { s, shop, address, street, zip, ann, bob }
}

impl Shop {
    fn set(&mut self, object: &str, feature: &str, values: Json) -> Json {
        one_step(&mut self.s, "uml.slot.set", json!({ "object": object, "feature": feature, "values": values }))
    }

    fn refused(&mut self, object: &str, feature: &str, values: Json) -> CommandError {
        refusal(&mut self.s, "uml.slot.set", json!({ "object": object, "feature": feature, "values": values }))
    }

    fn listed(&mut self, object: &str, feature: &str) -> Json {
        let out = answer(&mut self.s, "uml.slot.list", json!({ "object": object }));
        out["features"].as_array().unwrap().iter().find(|r| r["name"] == feature).cloned().unwrap_or_else(|| panic!("no row {feature}"))
    }

    fn ann_address(&mut self) -> String {
        let ann = self.ann.clone();
        self.listed(&ann, "address")["values"][0]["id"].as_str().unwrap().to_string()
    }

    fn rows(&mut self, object: &str) -> Vec<String> {
        let d = run(&mut self.s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": self.shop, "name": "D" }));
        run(&mut self.s, "diagram.place", json!({ "diagram": d, "element": object }));
        let st = self.s.doc();
        let card = figures::card(st, obj(st, object), obj(st, &d)).unwrap();
        card.compartments.into_iter().flatten().map(|r| r.text).collect()
    }
}

#[test]
fn a_data_value_is_set_field_by_field_and_read_back() {
    let mut f = shop();
    let ann = f.ann.clone();
    let out = f.set(&ann, "address", json!([{ "fields": { "city": "Springfield", "street": "1 Main St" } }]));
    let st = f.s.doc();
    let [n] = data_values_in(st).into_iter().map(|(n, _)| n).collect::<Vec<_>>()[..] else { panic!("one data value") };
    assert_eq!(named_once(st), 1);
    let model = archforge_uml::commands::model(st).unwrap();
    assert_eq!(st.container(n).unwrap().map(|(c, _)| c), Some(model), "the Model holds it");
    assert!(!objects::is_object(st, n));
    assert_eq!(objects::objects(st, obj(st, &f.shop)), [obj(st, &f.ann), obj(st, &f.bob)]);
    let fields: Vec<String> = objects::slots(st, n).into_iter().map(|s| objects::slot_text(st, s)).collect();
    assert_eq!(fields, ["street = \"1 Main St\"", "city = \"Springfield\""], "in the attribute order");
    let id = st.uuid(n).unwrap().to_string();
    assert_eq!(out["values"], json!([{ "id": id, "fields": { "street": ["1 Main St"], "city": ["Springfield"] } }]));
    assert_eq!(f.listed(&ann, "address")["values"], out["values"]);
    assert!(f.rows(&ann).contains(&"address = (street = \"1 Main St\", city = \"Springfield\")".to_string()), "{:?}", f.rows(&ann));
}

#[test]
fn edits_keep_every_id() {
    let mut f = shop();
    let ann = f.ann.clone();
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "city": "Springfield", "zip": "12345" } }]));
    let n = f.ann_address();
    let kept = |st: &Store| -> Vec<Obj> {
        let n = obj(st, &n);
        let slots = objects::slots(st, n);
        let values = slots.iter().flat_map(|s| st.list(*s, archforge_uml::slot::VALUE).unwrap()).filter_map(|v| v.as_ref()).collect::<Vec<_>>();
        [vec![n], slots, values].concat()
    };
    let before = kept(f.s.doc());
    f.set(&ann, "address", json!([{ "fields": { "street": "2 Elm St", "city": "Springfield", "zip": "12345" } }]));
    assert_eq!(kept(f.s.doc()), before, "the same elements hold the new street");
    assert!(f.rows(&ann).contains(&"address = (street = \"2 Elm St\", city = \"Springfield\", zip = 12345)".to_string()));

    f.set(&n, "street", json!(["3 Oak St"]));
    assert_eq!(kept(f.s.doc()), before, "a field set on the data value itself keeps the ids");
    assert_eq!(f.listed(&ann, "address")["values"][0]["fields"]["street"], json!(["3 Oak St"]));

    f.set(&ann, "address", json!([{ "fields": { "street": "3 Oak St", "city": "Springfield" } }]));
    let st = f.s.doc();
    let fields: Vec<String> = objects::slots(st, obj(st, &n)).into_iter().map(|s| objects::slot_text(st, s)).collect();
    assert_eq!(fields, ["street = \"3 Oak St\"", "city = \"Springfield\""], "zip, left out, has no slot");
    assert_eq!(all_of(st, SLOT).len(), 3, "ann's address and the two fields");

    let homes = f.set(&ann, "homes", json!([{ "fields": { "street": "North" } }, { "fields": { "street": "South" } }]));
    let second = homes["values"][1].clone();
    let after = f.set(&ann, "homes", json!([second]));
    assert_eq!(after["values"], json!([second]), "South keeps its id at the first place");
    assert!(f.s.doc().by_uuid(Uuid::parse(homes["values"][0]["id"].as_str().unwrap()).unwrap()).is_none(), "North is gone");
    assert_eq!(named_once(f.s.doc()), 2, "ann's address and South");
}

#[test]
fn a_data_value_given_by_its_id_keeps_it_at_any_place() {
    let mut f = shop();
    let ann = f.ann.clone();
    let fields_of = |f: &Shop, n: &Json| objects::slots(f.s.doc(), obj(f.s.doc(), n["id"].as_str().unwrap()));
    let given = f.set(&ann, "homes", json!([{ "fields": { "street": "B" } }]));
    let b = given["values"][0].clone();
    let b_fields = fields_of(&f, &b);
    let after = f.set(&ann, "homes", json!([{ "fields": { "street": "New" } }, b]));
    assert_eq!(after["values"][1], b, "B keeps its id at the later place");
    assert_eq!(fields_of(&f, &after["values"][1]), b_fields, "and its street's slot");
    assert_ne!(after["values"][0]["id"], b["id"]);
    assert_eq!(after["values"][0]["fields"], json!({ "street": ["New"] }));
    assert_eq!(named_once(f.s.doc()), 2);

    let two = f.set(&ann, "homes", json!([{ "fields": { "street": "A" } }, { "fields": { "street": "B" } }]));
    let (a, b) = (two["values"][0].clone(), two["values"][1].clone());
    let after = f.set(&ann, "homes", json!([b, { "fields": { "street": "New" } }, a]));
    assert_eq!((after["values"][0].clone(), after["values"][2].clone()), (b, a.clone()), "each keeps its id, whatever the order");
    assert!(![&a["id"], &two["values"][1]["id"]].contains(&&after["values"][1]["id"]), "the new one is new");
    assert_eq!(named_once(f.s.doc()), 3);
}

#[test]
fn a_data_value_given_by_its_id_alone_is_kept_as_it_is() {
    let mut f = shop();
    let ann = f.ann.clone();
    let a = f.set(&ann, "homes", json!([{ "fields": { "street": "A", "zip": "12345" } }]))["values"][0].clone();
    let after = f.set(&ann, "homes", json!([{ "id": a["id"] }, { "fields": { "street": "B" } }]));
    assert_eq!(after["values"][0], a, "A is kept whole");
    assert_eq!(after["values"][1]["fields"], json!({ "street": ["B"] }));
    let address = f.set(&ann, "address", json!([{ "fields": { "street": "C" } }]))["values"][0]["id"].clone();
    for id in [address.as_str().unwrap().to_string(), f.bob.clone()] {
        let e = f.refused(&ann, "homes", json!([{ "id": id }]));
        assert!(e.message.contains("is the id of no value homes holds"), "{}", e.message);
        let Some(Reason::Values(values)) = e.reason else { panic!("typed: {e:?}") };
        assert_eq!(values.misfit, ValueMisfit::NotHeld { value: id.clone() });
    }
}

#[test]
fn a_data_value_holds_data_values() {
    let mut f = shop();
    let ann = f.ann.clone();
    let out = f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "city": "Springfield", "geo": { "fields": { "lat": "51.5" } } } }]));
    assert_eq!(out["values"][0]["fields"]["geo"][0]["fields"], json!({ "lat": ["51.5"] }));
    assert!(f.rows(&ann).contains(&"address = (street = \"1 Main St\", city = \"Springfield\", geo = (lat = 51.5))".to_string()));
    assert_eq!(named_once(f.s.doc()), 2);
    let read = out["values"][0].clone();
    let e = f.refused(&ann, "homes", json!([read, read]));
    assert_eq!(e.message, "homes is unique and holds \"(city, geo, street)\" twice");
    let mut other = read.clone();
    other["fields"]["street"] = json!(["2 Elm St"]);
    let homes = f.set(&ann, "homes", json!([read, other]));
    assert_eq!(named_once(f.s.doc()), 6, "each home is a copy, its geo too, never the address itself");
    assert_ne!(homes["values"][0]["id"], read["id"]);
    assert_ne!(homes["values"][0]["fields"]["geo"][0]["id"], read["fields"]["geo"][0]["id"]);
}

#[test]
fn refusals_name_the_holder_path() {
    let mut f = shop();
    let ann = f.ann.clone();
    let e = f.refused(&ann, "address", json!([{ "fields": { "street": "1 Main St", "zip": "abc" } }]));
    assert_eq!(e.message, "\"abc\" is no value of address.zip: an Integer is a whole number, such as 42 or -7");
    let Some(Reason::Values(values)) = e.reason else { panic!("typed: {e:?}") };
    let unread = ValueMisfit::Unread { value: "abc".into(), accepted: Accepted::Integer };
    assert_eq!(*values, Values { property: "address.zip".into(), misfit: unread });

    let e = f.refused(&ann, "address", json!([{ "fields": { "geo": { "fields": { "lat": "north" } } } }]));
    assert!(e.message.contains("address.geo.lat"), "{}", e.message);

    let e = f.refused(&ann, "address", json!([{ "fields": { "town": "Springfield" } }]));
    assert_eq!(e.message, "\"town\" names no one field of Address, the type of address; its fields are street, city, zip, geo, resident");
    let Some(Reason::Values(values)) = e.reason else { panic!("typed: {e:?}") };
    let fields = ["street", "city", "zip", "geo", "resident"].map(String::from).to_vec();
    assert_eq!(values.misfit, ValueMisfit::NoField { field: "town".into(), data_type: "Address".into(), fields });

    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St" } }]));
    let n = f.ann_address();
    let e = f.refused(&n, "zip", json!(["abc"]));
    assert_eq!(e.message, "\"abc\" is no value of ann.address.zip: an Integer is a whole number, such as 42 or -7");
    let e = f.refused(&ann, "sku", json!([{ "fields": {} }]));
    assert!(e.message.contains("is no value of sku"), "a primitive type of the model's own takes text alone: {}", e.message);
}

#[test]
fn a_value_of_another_kind_in_a_data_values_place_takes_it_along() {
    let mut f = shop();
    let ann = f.ann.clone();
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "geo": { "fields": { "lat": "51.5" } } } }]));
    assert_eq!(named_once(f.s.doc()), 2);
    let attribute = f.listed(&ann, "address")["id"].clone();
    let customer = answer(&mut f.s, "uml.class.list", json!({ "package": f.shop }))["classes"][0]["id"].clone();
    one_step(&mut f.s, "uml.attribute.set", json!({ "attribute": attribute, "type": customer }));
    let bob = f.bob.clone();
    let out = f.set(&ann, "address", json!([bob]));
    assert_eq!(out["values"][0]["id"], json!(bob));
    assert_eq!(named_once(f.s.doc()), 0, "the address and its geo are gone");
}

#[test]
fn nothing_is_left_behind_when_a_slot_or_a_value_goes() {
    let mut f = shop();
    let ann = f.ann.clone();
    let geo = json!({ "fields": { "lat": "1" } });
    let home = |street: &str| json!({ "fields": { "street": street, "geo": geo } });
    f.set(&ann, "homes", json!([home("a"), home("b"), home("c")]));
    assert_eq!(named_once(f.s.doc()), 6);
    f.set(&ann, "homes", json!([home("d")]));
    assert_eq!(named_once(f.s.doc()), 2, "the values past those given went with theirs");
    f.set(&ann, "homes", json!(["(street = x)"]));
    assert_eq!(named_once(f.s.doc()), 0, "an expression written over a data value takes it away");
    f.set(&ann, "homes", json!([home("e")]));
    f.set(&ann, "homes", json!([null]));
    assert_eq!(named_once(f.s.doc()), 0, "null alone");

    f.set(&ann, "address", json!([home("f")]));
    let n = f.ann_address();
    f.set(&n, "geo", json!([null]));
    assert_eq!(named_once(f.s.doc()), 1, "the field's data value went");
    f.set(&n, "geo", json!([geo]));
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": n, "feature": "geo" }));
    assert_eq!(named_once(f.s.doc()), 1);
    one_step(&mut f.s, "uml.slot.clear", json!({ "object": ann, "feature": "address" }));
    assert_eq!(named_once(f.s.doc()), 0, "the slot cleared");

    f.set(&ann, "address", json!([home("g")]));
    f.set(&ann, "homes", json!([home("h")]));
    one_step(&mut f.s, "element.remove", json!({ "ids": [ann] }));
    assert_eq!(named_once(f.s.doc()), 0, "the holder removed");
    let st = f.s.doc();
    assert!(all_of(st, INSTANCE_VALUE).is_empty());
    assert_eq!(all_of(st, INSTANCE_SPECIFICATION), [obj(st, &f.bob)], "bob alone is left");
}

#[test]
fn removing_the_field_or_the_data_type_is_refused_while_a_data_value_sets_it() {
    let mut f = shop();
    let (ann, bob) = (f.ann.clone(), f.bob.clone());
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "zip": "1", "resident": bob } }]));
    let n = f.ann_address();
    let e = refusal(&mut f.s, "element.remove", json!({ "ids": [f.street] }));
    assert_eq!(e.message, "address.street is set on the object ann; clear it first");
    let Some(Reason::ObjectsSet { name, objects, count, kind }) = e.reason else { panic!("typed: {e:?}") };
    assert_eq!((&*name, &*objects, count, kind), ("address.street", &["ann".to_string()][..], 1, Instance::Object));
    let e = refusal(&mut f.s, "element.remove", json!({ "ids": [f.address] }));
    assert_eq!(e.message, "address is set on the object ann; clear it first");

    one_step(&mut f.s, "uml.slot.clear", json!({ "object": n, "feature": "zip" }));
    one_step(&mut f.s, "element.remove", json!({ "ids": [f.zip] }));
    assert_eq!(named_once(f.s.doc()), 1);

    one_step(&mut f.s, "element.remove", json!({ "ids": [bob] }));
    let st = f.s.doc();
    let fields: Vec<String> = objects::slots(st, obj(st, &n)).into_iter().map(|s| objects::slot_text(st, s)).collect();
    assert_eq!(fields, ["street = \"1 Main St\""], "the value naming bob went, and the slot it left empty");

    one_step(&mut f.s, "element.remove", json!({ "ids": [f.address, ann] }));
    assert_eq!(named_once(f.s.doc()), 0, "the data type goes with the holder of its data value, which goes along");
    let st = f.s.doc();
    assert!(all_of(st, SLOT).is_empty() && all_of(st, INSTANCE_VALUE).is_empty() && all_of(st, INSTANCE_SPECIFICATION).is_empty());
}

#[test]
fn a_generalization_a_data_value_inherits_a_field_it_sets_through_stays() {
    let mut f = shop();
    let ann = f.ann.clone();
    let place = run(&mut f.s, "uml.data-type.add", json!({ "package": f.shop, "name": "Place" }));
    run(&mut f.s, "uml.attribute.add", json!({ "class": place, "name": "country", "type": "String", "multiplicity": "0..1" }));
    let g = run(&mut f.s, "uml.generalization.add", json!({ "specific": f.address, "general": place }));
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "country": "Narnia" } }]));
    let n = f.ann_address();

    let e = refusal(&mut f.s, "element.remove", json!({ "ids": [g] }));
    assert_eq!(e.message, "address.country is set on the object ann, which would no longer inherit it; clear it first");
    let Some(Reason::ObjectsSet { name, objects, count, kind }) = e.reason else { panic!("typed: {e:?}") };
    assert_eq!((&*name, &*objects, count, kind), ("address.country", &["ann".to_string()][..], 1, Instance::Object));

    one_step(&mut f.s, "uml.slot.clear", json!({ "object": n, "feature": "country" }));
    one_step(&mut f.s, "element.remove", json!({ "ids": [g] }));
    let st = f.s.doc();
    let fields: Vec<String> = objects::slots(st, obj(st, &n)).into_iter().map(|s| objects::slot_text(st, s)).collect();
    assert_eq!(fields, ["street = \"1 Main St\""]);
}

#[test]
fn findings_check_a_data_value_s_slots_by_its_holder_path() {
    let mut f = shop();
    let ann = f.ann.clone();
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "city": "Springfield" } }]));
    run(&mut f.s, "uml.attribute.set", json!({ "attribute": f.street, "type": "Integer" }));
    let (st, at) = (f.s.doc(), f.s.token());
    let found: Vec<_> = shared(st, at).iter().filter(|x| x.rule == SLOT_TYPE).cloned().collect();
    let [finding] = &found[..] else { panic!("one: {found:?}") };
    let parts = |i: usize| finding.paths[i].paths()[0].parts().iter().map(|p| p.to_string()).collect::<Vec<_>>();
    assert_eq!(parts(0), ["Model", "Shop", "ann", "address"]);
    assert_eq!(parts(1), ["Model", "Shop", "ann", "address", "street"]);
    let listed = answer(&mut f.s, "uml.object.findings", json!({ "package": f.shop }));
    assert_eq!(listed["findings"].as_array().map(Vec::len), Some(1), "{listed}");
}

#[test]
fn save_and_reopen_keeps_it() {
    let mut f = shop();
    let ann = f.ann.clone();
    let out = f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "geo": { "fields": { "lat": "2" } } } }]));
    let rows = f.rows(&ann);
    let st = reopened(&f.s, 1 << 40);
    assert_eq!(named_once(&st), 2);
    let mut again = Shop { s: session_over(st), ..f };
    assert_eq!(again.listed(&ann, "address")["values"], out["values"], "ids and all");
    assert_eq!(again.rows(&ann), rows);
}

#[test]
fn a_circle_of_data_values_a_file_holds_is_read_so_deep_and_taken_whole() {
    let mut f = shop();
    let (ann, bob) = (f.ann.clone(), f.bob.clone());
    let next = run(&mut f.s, "uml.attribute.add", json!({ "class": f.address, "name": "next", "type": f.address, "multiplicity": "0..1" }));
    f.set(&ann, "address", json!([{ "fields": { "street": "1 Main St", "next": [{ "fields": { "street": "2 Elm St" } }] } }]));
    f.set(&bob, "address", json!([{ "fields": { "street": "3 Oak St", "next": [{ "fields": { "street": "4 Ash St" } }] } }]));
    let held = |f: &mut Shop, object: &str| f.listed(object, "address")["values"][0].clone();
    let (a, b) = (held(&mut f, &ann), held(&mut f, &bob));
    let id = |v: &Json| v["id"].as_str().unwrap().to_string();
    let (elm, oak, ash) = (id(&a["fields"]["next"][0]), id(&b), id(&b["fields"]["next"][0]));

    let mut st = reopened(&f.s, 1 << 40);
    let mut close = |from: &str, to: &str| {
        let (from, to, next) = (obj(&st, from), obj(&st, to), obj(&st, &next));
        let s = st.create(SLOT).unwrap();
        st.set(s, archforge_uml::slot::DEFINING_FEATURE, Value::Ref(next)).unwrap();
        st.push(from, archforge_uml::instance_specification::SLOT, Value::Ref(s)).unwrap();
        let v = st.create(INSTANCE_VALUE).unwrap();
        st.set(v, instance_value::INSTANCE, Value::Ref(to)).unwrap();
        st.push(s, archforge_uml::slot::VALUE, Value::Ref(v)).unwrap();
    };
    close(&elm, &elm);
    close(&ash, &oak);
    f.s = session_over(through_rows(&st, 1 << 41));

    let exec = |f: &mut Shop, cmd: &str, p: Json| f.s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value;
    let last = |v: &Json| {
        let (mut at, mut deep) = (v.clone(), 0);
        while at.get("fields").is_some() {
            at = at["fields"]["next"][0].clone();
            deep += 1;
        }
        (deep, at)
    };
    for (object, feature, circle) in [(&ann, "address", vec![&elm]), (&bob, "address", vec![&oak, &ash]), (&elm, "next", vec![&elm])] {
        let listed = exec(&mut f, "uml.slot.list", json!({ "object": object }));
        let row = listed["features"].as_array().unwrap().iter().find(|r| r["name"] == feature).cloned().unwrap();
        let (deep, past) = last(&row["values"][0]);
        assert!(deep > 2, "{object}: read deep");
        let past_id = past["id"].as_str().unwrap_or_default().to_string();
        assert!(past.as_object().is_some_and(|o| o.len() == 1) && circle.contains(&&past_id), "{object}: by its id alone, {past}");
    }

    let shop_id = f.shop.clone();
    let d = exec(&mut f, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": shop_id, "name": "D" }))["id"].as_str().unwrap().to_string();
    exec(&mut f, "diagram.place", json!({ "diagram": d, "element": ann }));
    let st = f.s.doc();
    let rows: Vec<String> = figures::card(st, obj(st, &ann), obj(st, &d)).unwrap().compartments.into_iter().flatten().map(|r| r.text).collect();
    assert!(rows.iter().any(|r| r.starts_with("address = (street = \"1 Main St\", next = (street = \"2 Elm St\", next = (")), "{rows:?}");
    let (st, at) = (f.s.doc(), f.s.token());
    shared(st, at);
    exec(&mut f, "uml.object.findings", json!({}));

    exec(&mut f, "uml.slot.clear", json!({ "object": ann, "feature": "address" }));
    exec(&mut f, "element.remove", json!({ "ids": [bob] }));
    assert_eq!(data_values_in(f.s.doc()), [], "each circle went whole with what held it");
}
