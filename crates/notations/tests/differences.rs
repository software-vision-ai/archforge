#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::BTreeSet;

use archforge_engine::EngineError;
use archforge_mof::rows::{self, Cell, Rows};
use archforge_mof::{ClassId, DataKind, PropId, Store, TypeRef, Uuid, Value};
use archforge_notations::differences::{
    Apart, Area, CardField, CardList, ChangeKind, ClassifyError, Converted, DiagramSide, DiagramSides, Difference, ElementCard, ElementSides,
    ListKind, Named, Placing, classified, diagram_sides, element_sides,
};
use archforge_notations::{NOTATIONS, Session};
use archforge_uml::defaults::{DefaultDiagram, resolve};
use serde_json::{Value as Json, json};

fn ids() -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = 0u64;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

fn run(s: &mut Session, command: &str, params: Json) -> String {
    let value = s.execute(command, &params).unwrap().value;
    value["id"].as_str().unwrap_or_default().to_string()
}

fn state(s: &Session) -> Rows {
    let (tables, junctions) = NOTATIONS.storage();
    rows::snapshot(s.doc(), &tables, &junctions).unwrap()
}

fn project() -> (Session, String, String, String) {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let shop = run(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let customer = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "customer" }));
    let id = run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "id", "type": "BIGINT", "primary_key": true }));
    (s, shop, customer, id)
}

fn differences(before: &Rows, after: &Rows) -> Vec<Difference> {
    classified(&archforge_notations::NOTATIONS, before, after, |_| {}).unwrap()
}

fn about<'a>(found: &'a [Difference], id: &str) -> &'a Difference {
    let of: Vec<&Difference> = found.iter().filter(|d| d.id.to_string() == id).collect();
    assert_eq!(of.len(), 1, "{id} in {found:?}");
    of[0]
}

fn told(d: &Difference) -> (ChangeKind, Option<&str>, Vec<&str>) {
    (d.kind, d.name.as_deref(), d.path.iter().map(String::as_str).collect())
}

#[test]
fn a_removed_item_keeps_its_name_and_the_path_of_removed_parents() {
    let (mut s, shop, customer, id) = project();
    let before = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [shop] }));
    let found = differences(&before, &state(&s));
    assert_eq!(told(about(&found, &shop)), (ChangeKind::Removed, Some("shop"), vec!["Commerce"]));
    assert_eq!(told(about(&found, &customer)), (ChangeKind::Removed, Some("customer"), vec!["Commerce", "shop"]));
    assert_eq!(told(about(&found, &id)), (ChangeKind::Removed, Some("id"), vec!["Commerce", "shop", "customer"]));
}

#[test]
fn an_owner_renamed_in_the_same_change_shows_on_each_side_as_it_was() {
    let (mut s, shop, customer, _) = project();
    let before = state(&s);
    run(&mut s, "er.schema.rename", json!({ "schema": shop, "name": "billing" }));
    run(&mut s, "element.remove", json!({ "ids": [customer] }));
    let invoice = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "invoice" }));
    let found = differences(&before, &state(&s));
    assert_eq!(told(about(&found, &customer)), (ChangeKind::Removed, Some("customer"), vec!["Commerce", "shop"]));
    assert_eq!(told(about(&found, &shop)), (ChangeKind::Changed, Some("billing"), vec!["Commerce"]));
    assert_eq!(told(about(&found, &invoice)), (ChangeKind::Added, Some("invoice"), vec!["Commerce", "billing"]));
}

#[test]
fn the_area_comes_from_the_table_and_never_from_a_name() {
    let (mut s, shop, customer, _) = project();
    let before = state(&s);
    let lookalike = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "diagram_node" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "customer" }));
    let node = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 0, "y": 0 }));
    let found = differences(&before, &state(&s));
    assert_eq!(about(&found, &lookalike).area, Area::Model);
    assert_eq!(about(&found, &diagram).area, Area::Diagram);
    assert_eq!(told(about(&found, &node)).1, Some("customer"), "a box is named by what it shows");
    assert_eq!(about(&found, &node).area, Area::Diagram);
}

#[test]
fn a_skill_is_an_area_of_its_own() {
    let (mut s, ..) = project();
    let before = state(&s);
    let skill = run(&mut s, "skill.add", json!({ "name": "Naming", "body": "Singular.", "triggers": ["naming"] }));
    let added = differences(&before, &state(&s));
    assert_eq!((about(&added, &skill).kind, about(&added, &skill).area), (ChangeKind::Added, Area::Skill));
    let before = state(&s);
    let set = json!({ "skill": skill, "name": "Naming", "description": "", "body": "Singular.", "triggers": ["naming", "export"], "dialect": "", "applies_to": "", "type_pattern": "" });
    run(&mut s, "skill.set", set);
    let found = differences(&before, &state(&s));
    assert_eq!(found.iter().map(|d| (d.class, d.kind, d.area)).collect::<Vec<_>>(), [(archforge_core::SKILL, ChangeKind::Changed, Area::Skill)]);
}

#[test]
fn an_owner_is_changed_only_by_what_its_list_really_did() {
    let (mut s, _, customer, _) = project();
    let before = state(&s);
    run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    let after = state(&s);
    let found = differences(&before, &after);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(told(&found[0]), (ChangeKind::Added, Some("email"), vec!["Commerce", "shop", "customer"]));
    let mut swapped = after.clone();
    let owner = Uuid::parse(&customer).unwrap();
    let list = swapped.junctions.iter_mut().find(|j| j.iter().filter(|r| r.0 == owner && matches!(r.2, Cell::Id(_))).count() == 2).unwrap();
    let positions: Vec<u32> = list.iter().filter(|r| r.0 == owner).map(|r| r.1).rev().collect();
    list.iter_mut().filter(|r| r.0 == owner).zip(positions).for_each(|(r, at)| r.1 = at);
    let reordered = differences(&after, &swapped);
    assert_eq!(told(about(&reordered, &customer)).0, ChangeKind::Changed);
    let (mut s, shop, ..) = project();
    let before = state(&s);
    let states = run(&mut s, "er.enum.add", json!({ "schema": shop, "name": "state", "literals": ["open", "paid"] }));
    assert_eq!(about(&differences(&before, &state(&s)), &states).kind, ChangeKind::Added);
}

#[test]
fn the_same_repair_on_both_sides_shows_no_false_layout_change() {
    let (mut s, shop, customer, _) = project();
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop }));
    let node = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 0, "y": 0, "width": 100, "height": 40 }));
    let before = state(&s);
    let stored = before.clone();
    run(&mut s, "diagram.resize", json!({ "node": node, "width": 100, "height": 200 }));
    let after = state(&s);
    let fit = |st: &mut Store| {
        let nodes: Vec<_> = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::NODE)).collect();
        for n in nodes {
            st.set(n, archforge_diagram::node::HEIGHT, Value::Real(200.0)).unwrap();
        }
    };
    let without = differences(&before, &after);
    assert_eq!((without.len(), about(&without, &node).kind, about(&without, &node).area), (1, ChangeKind::Changed, Area::Diagram));
    assert_eq!(classified(&archforge_notations::NOTATIONS, &before, &after, fit).unwrap(), []);
    assert_eq!(classified(&archforge_notations::NOTATIONS, &after, &before, fit).unwrap(), [], "the repair is on the after side too");
    assert_eq!(before, stored, "nothing was written to the rows given");
}

#[test]
fn a_side_that_cannot_be_read_is_named() {
    let good = state(&project().0);
    let refused: Result<Vec<Difference>, Box<dyn std::error::Error>> =
        (|| Ok(classified(&archforge_notations::NOTATIONS, &Rows::default(), &good, |_| {})?))();
    assert_eq!(refused.unwrap_err().to_string(), "the before side cannot be read: the rows do not match the project's tables");
    assert!(matches!(
        classified(&archforge_notations::NOTATIONS, &good, &Rows::default(), |_| {}),
        Err(ClassifyError::Unreadable { side: "after", .. })
    ));
}

fn sides(before: &Rows, after: &Rows, id: &str) -> ElementSides {
    element_sides(&archforge_notations::NOTATIONS, before, after, Uuid::parse(id).unwrap(), |_| {}).unwrap().unwrap()
}

fn field(seen: &ElementSides, prop: PropId) -> &CardField {
    seen.fields.iter().find(|f| f.prop == prop).unwrap()
}

fn card(class: ClassId, name: &str) -> Option<ElementCard> {
    Some(ElementCard { class, name: Some(name.to_string()), own: Some(name.to_string()), worded_by: None })
}

fn literal(prop: PropId, value: &Option<Value>) -> String {
    let all = NOTATIONS.universe().unwrap();
    let (Some(TypeRef::Data(data)), Some(Value::Enum(at))) = (all.prop(prop).map(|p| p.ty), value) else { panic!("{value:?} is no literal") };
    let DataKind::Enumeration(literals) = &all.data_type(data).unwrap().kind else { panic!("{data:?} is no enumeration") };
    literals[*at as usize].to_string()
}

fn uml_project() -> (Session, String, String, String) {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "shop" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total", "visibility": "private" }));
    (s, shop, order, total)
}

#[test]
fn an_er_element_marks_only_the_fields_that_differ() {
    use archforge_er::sequence::{CYCLE, INCREMENT, MAXIMUM, MINIMUM, START};
    let (mut s, shop, ..) = project();
    let orders = run(&mut s, "er.sequence.add", json!({ "schema": shop, "name": "orders", "start": 5, "increment": 7 }));
    let states = run(&mut s, "er.enum.add", json!({ "schema": shop, "name": "state", "literals": ["open", "paid"] }));
    let before = state(&s);
    run(&mut s, "er.sequence.set", json!({ "sequence": orders, "name": "orders", "start": 20, "increment": 7, "cycle": true, "minimum": "3" }));
    let seen = sides(&before, &state(&s), &orders);
    assert_eq!((seen.before.clone(), seen.after.clone()), (card(archforge_er::SEQUENCE, "orders"), card(archforge_er::SEQUENCE, "orders")));
    assert_eq!(
        seen.fields.iter().map(|f| f.prop).collect::<Vec<_>>(),
        [archforge_er::element::DESCRIPTION, START, INCREMENT, MINIMUM, MAXIMUM, CYCLE],
        "the metamodel's order, no name, no reference"
    );
    assert!(sides(&before, &before, &states).fields.iter().all(|f| f.prop != archforge_er::enum_type::LITERAL), "a list is left to the members");
    let told = |prop| (field(&seen, prop).before.clone(), field(&seen, prop).after.clone(), field(&seen, prop).changed);
    assert_eq!(told(START), (Some(Value::Int(5)), Some(Value::Int(20)), true));
    assert_eq!(told(INCREMENT), (Some(Value::Int(7)), Some(Value::Int(7)), false));
    assert_eq!(told(MINIMUM), (Some(Value::Null), Some(Value::str("3")), true));
    assert_eq!(told(MAXIMUM), (Some(Value::Null), Some(Value::Null), false));
    assert_eq!(told(CYCLE), (Some(Value::Bool(false)), Some(Value::Bool(true)), true));
}

#[test]
fn a_uml_element_is_read_from_its_own_metamodel() {
    use archforge_uml::{class, named_element};
    let (mut s, _, order, total) = uml_project();
    let before = state(&s);
    run(&mut s, "uml.attribute.set", json!({ "attribute": total, "visibility": "public" }));
    run(&mut s, "uml.class.set", json!({ "class": order, "abstract": true }));
    let after = state(&s);
    let attribute = sides(&before, &after, &total);
    let shown = field(&attribute, named_element::VISIBILITY);
    assert_eq!((literal(shown.prop, &shown.before), literal(shown.prop, &shown.after), shown.changed), ("private".into(), "public".into(), true));
    assert_eq!(attribute.fields.iter().filter(|f| f.changed).count(), 1, "{attribute:?}");
    let owner = sides(&before, &after, &order);
    assert_eq!(field(&owner, class::IS_ABSTRACT).after, Some(Value::Bool(true)));
    let all = NOTATIONS.universe().unwrap();
    for f in owner.fields.iter().chain(&attribute.fields) {
        let p = all.prop(f.prop).unwrap();
        assert!(matches!(p.ty, TypeRef::Data(_)) && !p.is_many() && !p.is_name && p.is_stored(), "{}", all.prop_name(f.prop));
    }
}

#[test]
fn an_added_or_removed_element_has_an_absent_side_and_no_marks() {
    let (mut s, _, customer, id) = project();
    let before = state(&s);
    let email = run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    run(&mut s, "element.remove", json!({ "ids": [id] }));
    let after = state(&s);
    let added = sides(&before, &after, &email);
    assert_eq!((added.before.clone(), added.after.clone()), (None, card(archforge_er::ATTRIBUTE, "email")));
    assert!(!added.fields.is_empty() && added.fields.iter().all(|f| f.before.is_none() && f.after.is_some() && !f.changed), "{added:?}");
    assert_eq!(field(&added, archforge_er::attribute::DEFAULT).after, Some(Value::Null), "an empty value is a value");
    let removed = sides(&before, &after, &id);
    assert_eq!((removed.before.clone(), removed.after.clone()), (card(archforge_er::ATTRIBUTE, "id"), None));
    assert!(!removed.fields.is_empty() && removed.fields.iter().all(|f| f.before.is_some() && f.after.is_none() && !f.changed), "{removed:?}");
    let (mut s, _, order, _) = uml_project();
    let before = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [order] }));
    let gone = sides(&before, &state(&s), &order);
    assert_eq!((gone.before, gone.after), (card(archforge_uml::CLASS, "Order"), None));
}

#[test]
fn a_renamed_moved_or_unchanged_element_stays_one_element() {
    let (mut s, _, customer, _) = project();
    let before = state(&s);
    run(&mut s, "er.entity.rename", json!({ "entity": customer, "name": "client" }));
    let renamed = sides(&before, &state(&s), &customer);
    assert_eq!(
        (renamed.id.to_string(), renamed.before.clone(), renamed.after.clone()),
        (customer.clone(), card(archforge_er::ENTITY, "customer"), card(archforge_er::ENTITY, "client"))
    );
    assert!(!renamed.fields.is_empty() && renamed.fields.iter().all(|f| !f.changed && f.before == f.after), "{renamed:?}");
    let unchanged = sides(&before, &before, &customer);
    assert_eq!(unchanged.before, unchanged.after);
    assert!(!unchanged.fields.is_empty() && unchanged.fields.iter().all(|f| !f.changed && f.before.is_some() && f.before == f.after));
    let (mut s, _, order, _) = uml_project();
    let warehouse = run(&mut s, "uml.package.add", json!({ "name": "warehouse" }));
    let before = state(&s);
    run(&mut s, "uml.class.move", json!({ "class": order, "package": warehouse }));
    let moved = sides(&before, &state(&s), &order);
    assert_eq!((moved.before, moved.after.clone()), (moved.after, card(archforge_uml::CLASS, "Order")));
    assert!(moved.fields.iter().all(|f| !f.changed));
}

fn lists(of: &[CardList]) -> Vec<(ListKind, Vec<(Named, Option<ChangeKind>)>)> {
    of.iter().map(|l| (l.kind, l.rows.iter().map(|r| (r.name.clone(), r.change)).collect())).collect()
}

fn said(text: &str) -> Named {
    Named::Said(text.to_string())
}

const ATTRIBUTES: ListKind = ListKind::Features(archforge_uml::PROPERTY);
const OPERATIONS: ListKind = ListKind::Features(archforge_uml::OPERATION);
const LITERALS: ListKind = ListKind::Features(archforge_uml::ENUMERATION_LITERAL);
const COLUMNS: ListKind = ListKind::Features(archforge_er::ATTRIBUTE);
const ENUM_LITERALS: ListKind = ListKind::Features(archforge_er::ENUM_TYPE);

#[test]
fn members_are_grouped_and_marked_on_their_own_side() {
    let (mut s, shop, order, total) = uml_project();
    let cut = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "cut" }));
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": shop, "name": "Status" }));
    run(&mut s, "uml.literal.add", json!({ "enumeration": status, "name": "open" }));
    let before = state(&s);
    run(&mut s, "uml.attribute.set", json!({ "attribute": total, "visibility": "public" }));
    run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay" }));
    run(&mut s, "element.remove", json!({ "ids": [cut] }));
    let seen = sides(&before, &state(&s), &order);
    let (was, is) = (lists(&seen.lists.before), lists(&seen.lists.after));
    assert_eq!(was.iter().map(|l| l.0).collect::<Vec<_>>(), [ATTRIBUTES, ListKind::Ownership], "{was:?}");
    assert_eq!(is.iter().map(|l| l.0).collect::<Vec<_>>(), [ATTRIBUTES, OPERATIONS, ListKind::Ownership], "{is:?}");
    assert_eq!(was[0].1[..2], [(said("- total"), Some(ChangeKind::Changed)), (said("+ cut"), Some(ChangeKind::Removed))], "{was:?}");
    assert_eq!(is[0].1[0], (said("+ total"), Some(ChangeKind::Changed)), "{is:?}");
    assert_eq!(is[1].1, [(said("+ pay()"), Some(ChangeKind::Added))], "added, on the after side only");
    assert_eq!(seen.lists.member_changes, 3, "the changed one once, the owner not at all");
    assert_eq!(lists(&sides(&before, &before, &status).lists.after)[0], (LITERALS, vec![(said("open"), None)]));
    assert_eq!(was.last().unwrap().1, [(said("shop"), None)], "the same owner is plain");
}

#[test]
fn the_lists_keep_the_order_of_the_box() {
    use archforge_uml::{data_type, enumeration};
    let (mut s, shop, ..) = uml_project();
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": shop, "name": "Status" }));
    run(&mut s, "uml.literal.add", json!({ "enumeration": status, "name": "open" }));
    assert!(archforge_uml::ENUMERATION_LITERAL < archforge_uml::OPERATION, "the ids alone would put the literals first");
    let both = edited(&state(&s), |st| {
        let e = st.by_uuid(uuid(&status)).unwrap();
        let parts =
            [(archforge_uml::OPERATION, data_type::OWNED_OPERATION, "next", 1), (archforge_uml::PROPERTY, data_type::OWNED_ATTRIBUTE, "code", 2)];
        for (class, prop, name, n) in parts {
            let o = st.create_with_uuid(class, Uuid([n; 16])).unwrap();
            st.set(o, archforge_uml::named_element::NAME, Value::str(name)).unwrap();
            st.push(e, prop, Value::Ref(o)).unwrap();
        }
        assert_eq!(st.list(e, enumeration::OWNED_LITERAL).unwrap().len(), 1);
    });
    let kinds = |of: &[CardList]| of.iter().map(|l| l.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&sides(&both, &both, &status).lists.after), [ATTRIBUTES, OPERATIONS, LITERALS, ListKind::Ownership]);
}

fn related(before: &Rows, after: &Rows, id: &str) -> Vec<Uuid> {
    sides(before, after, id).lists.related.clone()
}

fn uuid(text: &str) -> Uuid {
    Uuid::parse(text).unwrap()
}

#[test]
fn a_uml_element_is_related_through_its_members_references() {
    let (mut s, shop, order, total) = uml_project();
    let status = run(&mut s, "uml.enumeration.add", json!({ "package": shop, "name": "Status" }));
    let lone = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Lone" }));
    let money = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Money" }));
    run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "parameters": [{ "name": "amount", "type": money }] }));
    let before = state(&s);
    run(&mut s, "uml.attribute.set", json!({ "attribute": total, "type": status }));
    let after = state(&s);
    let found = related(&before, &after, &order);
    assert!(found.contains(&uuid(&shop)) && found.contains(&uuid(&status)), "{}", found.len());
    assert!(found.contains(&uuid(&money)), "through a member's own parameter");
    assert!(!found.contains(&uuid(&order)) && !found.contains(&uuid(&total)) && !found.contains(&uuid(&lone)), "not itself, its own or a stranger");
    assert!(related(&before, &after, &status).contains(&uuid(&total)), "who uses it");
    assert!(related(&after, &before, &order).contains(&uuid(&status)), "on the before side alone");
    let once = related(&after, &after, &order);
    assert_eq!(once.iter().collect::<BTreeSet<_>>().len(), once.len(), "each once");
}

#[test]
fn an_er_element_is_related_through_its_relationships() {
    let (mut s, shop, customer, _) = project();
    let order = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "order" }));
    let joined = run(&mut s, "er.relationship.add", json!({ "from": customer, "to": order }));
    let now = state(&s);
    for end in [&customer, &order] {
        assert!(related(&now, &now, end).contains(&uuid(&joined)), "{end}");
    }
    assert!(related(&now, &now, &joined).contains(&uuid(&customer)) && related(&now, &now, &joined).contains(&uuid(&order)));
}

#[test]
fn the_owner_is_one_row_and_a_side_alone_has_no_marks() {
    let (mut s, _, order, _) = uml_project();
    let outer = run(&mut s, "uml.package.add", json!({ "name": "outer" }));
    let twin = run(&mut s, "uml.package.add", json!({ "name": "shop", "parent": outer }));
    let before = state(&s);
    run(&mut s, "uml.class.move", json!({ "class": order, "package": twin }));
    let at_twin = state(&s);
    let moved = sides(&before, &at_twin, &order);
    let owner = |of: &[CardList]| lists(of).last().unwrap().1.clone();
    assert_eq!(moved.lists.member_changes, 0, "an owner is not a member");
    assert_eq!(
        (owner(&moved.lists.before), owner(&moved.lists.after)),
        (vec![(said("shop"), Some(ChangeKind::Changed))], vec![(said("shop"), Some(ChangeKind::Changed))])
    );
    run(&mut s, "uml.package.rename", json!({ "package": twin, "name": "store" }));
    let renamed = sides(&at_twin, &state(&s), &order);
    assert_eq!(
        (owner(&renamed.lists.before), owner(&renamed.lists.after)),
        (vec![(said("shop"), None)], vec![(said("store"), None)]),
        "the same owner"
    );
    let mut at = sides(&before, &before, &order).lists.after.last().unwrap().rows[0].clone();
    for _ in 0..8 {
        if at.name != Named::Nothing {
            at = sides(&before, &before, &at.id.to_string()).lists.after.last().unwrap().rows[0].clone();
        }
    }
    assert_eq!(at.name, Named::Nothing, "the root says it has no owner");

    let (mut s, _, customer, _) = project();
    let before = state(&s);
    let email = run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    let after = state(&s);
    let columns = lists(&sides(&before, &after, &customer).lists.after);
    assert_eq!(columns[0].1, [(said("id : BIGINT"), None), (said("email : TEXT"), Some(ChangeKind::Added))], "{columns:?}");
    assert!(lists(&sides(&before, &after, &email).lists.after).iter().all(|l| l.1.iter().all(|r| r.1.is_none())), "only on the after side");
}

fn rows_of(seen: &ElementSides, kind: ListKind) -> Vec<(Named, Option<ChangeKind>)> {
    lists(&seen.lists.after).into_iter().find(|l| l.0 == kind).map(|l| l.1).unwrap_or_default()
}

fn made(text: &str) -> (Named, Option<ChangeKind>) {
    (Named::Made(text.to_string()), None)
}

fn told_card(rows: &Rows, id: &str) -> (Option<String>, bool) {
    let card = sides(rows, rows, id).after.unwrap();
    let made = card.own != card.name;
    (card.name, made)
}

#[test]
fn er_elements_without_a_name_go_by_what_they_join() {
    let (mut s, shop, customer, _) = project();
    let order = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "order" }));
    let owner = run(&mut s, "er.attribute.add", json!({ "entity": order, "name": "owner", "type": "BIGINT" }));
    let email = run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    let vip = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "vip" }));
    let places = run(&mut s, "er.relationship.add", json!({ "from": customer, "to": order, "from_end": "exactly-one", "to_end": "zero-or-more" }));
    let subtype = run(&mut s, "er.generalization.add", json!({ "supertype": customer, "subtype": vip }));
    run(&mut s, "er.unique.add", json!({ "entity": customer, "columns": [email] }));
    run(&mut s, "er.check.add", json!({ "entity": customer, "expression": "id > 0" }));
    let index = run(&mut s, "er.index.add", json!({ "entity": customer, "columns": [{ "expression": "lower(email)" }] }));
    let by_column = run(&mut s, "er.index.add", json!({ "entity": customer, "columns": [{ "attribute": email }] }));
    let money = run(&mut s, "er.domain.add", json!({ "schema": shop, "name": "money", "base_type": "NUMERIC", "checks": ["value >= 0"] }));
    run(&mut s, "er.foreign-key.add", json!({ "entity": order, "references": customer, "columns": [owner] }));
    let before = state(&s);
    assert_eq!(told_card(&before, &places), (Some("customer → order".into()), true));
    assert_eq!(told_card(&before, &subtype), (Some("vip → customer".into()), true));
    let table = sides(&before, &before, &customer);
    assert_eq!(rows_of(&table, COLUMNS).len(), 2, "{table:?}");
    assert_eq!(
        rows_of(&table, ListKind::Members),
        [made("pk_customer"), made("uq_customer_email"), made("ck_customer_1"), made("ix_customer_expr"), made("ix_customer_email")]
    );
    assert_eq!(rows_of(&sides(&before, &before, &index), ListKind::Members), [made("lower(email)")]);
    assert_eq!(rows_of(&sides(&before, &before, &by_column), ListKind::Members), [made("email")]);
    assert_eq!(rows_of(&sides(&before, &before, &money), ListKind::Members), [made("value >= 0")]);
    assert_eq!(rows_of(&sides(&before, &before, &order), ListKind::Members), [made("order → customer")]);
    run(&mut s, "er.entity.rename", json!({ "entity": customer, "name": "client" }));
    let after = state(&s);
    let line = sides(&before, &after, &places);
    assert_eq!(line.after.as_ref().unwrap().name.as_deref(), Some("client → order"), "the words follow the table");
    assert!(!line.after.as_ref().unwrap().renamed_from(line.before.as_ref().unwrap()), "but nothing renamed the line");
    let seen = sides(&before, &after, &order);
    assert_eq!((rows_of(&seen, ListKind::Members), seen.lists.member_changes), (vec![made("order → client")], 0), "{seen:?}");
    run(&mut s, "er.relationship.rename", json!({ "relationship": places, "name": "places" }));
    let named = sides(&after, &state(&s), &places);
    assert!(named.after.as_ref().unwrap().renamed_from(named.before.as_ref().unwrap()), "given a name of its own, it was named");
}

#[test]
fn a_made_row_is_marked_by_its_own_change() {
    let (mut s, _, customer, id) = project();
    let email = run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    let key = run(&mut s, "er.unique.add", json!({ "entity": customer, "columns": [email] }));
    run(&mut s, "er.index.add", json!({ "entity": customer, "columns": [{ "attribute": id }, { "attribute": email }] }));
    let before = state(&s);
    run(&mut s, "er.unique.set", json!({ "unique": key, "columns": [id], "name": "", "nulls_distinct": false }));
    let after = state(&s);
    let rows = rows_of(&sides(&before, &after, &customer), ListKind::Members);
    assert!(rows.contains(&(Named::Made("uq_customer_id".into()), Some(ChangeKind::Changed))), "{rows:?}");
    run(&mut s, "element.remove", json!({ "ids": [email] }));
    let rows = rows_of(&sides(&after, &state(&s), &customer), ListKind::Members);
    assert!(rows.contains(&(Named::Made("ix_customer_id".into()), Some(ChangeKind::Changed))), "a part gone is on the before side only: {rows:?}");
}

#[test]
fn an_er_enums_literals_are_listed_and_marked_by_their_text() {
    let (mut s, shop, ..) = project();
    let states = run(&mut s, "er.enum.add", json!({ "schema": shop, "name": "state", "literals": ["open", "paid"] }));
    let before = state(&s);
    run(&mut s, "er.enum.set", json!({ "enum": states, "name": "state", "literals": ["open", "sent"] }));
    let seen = sides(&before, &state(&s), &states);
    let row = |text, change| (said(text), change);
    assert_eq!(rows_of(&seen, ENUM_LITERALS), [row("open", None), row("sent", Some(ChangeKind::Added))]);
    assert_eq!(lists(&seen.lists.before)[0], (ENUM_LITERALS, vec![row("open", None), row("paid", Some(ChangeKind::Removed))]));
    assert_eq!(seen.lists.member_changes, 2);
    let schema = sides(&before, &before, &shop);
    assert_eq!(schema.lists.after.iter().map(|l| l.kind).collect::<Vec<_>>(), [ListKind::Members, ListKind::Ownership], "the schema's member");
}

#[test]
fn a_constraint_is_marked_by_more_than_its_words() {
    let (mut s, _, order, _) = uml_project();
    let long = "x".repeat(100);
    let rule = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": format!("{long} a") }));
    for edit in [format!("{long} b"), format!("{long}  b")] {
        let before = state(&s);
        run(&mut s, "uml.constraint.set", json!({ "constraint": rule, "expression": edit }));
        let seen = sides(&before, &state(&s), &order);
        assert_eq!((rows_of(&seen, ListKind::Members)[0].1, seen.lists.member_changes), (Some(ChangeKind::Changed), 1), "{seen:?}");
    }
}

#[test]
fn uml_elements_without_a_name_go_by_what_they_join_or_state() {
    let (mut s, shop, order, _) = uml_project();
    let payment = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Payment" }));
    let payable = run(&mut s, "uml.interface.add", json!({ "package": shop, "name": "Payable" }));
    let holds = run(&mut s, "uml.association.add", json!({ "from": order, "to": payment }));
    let needs = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": payable }));
    let is_a = run(&mut s, "uml.generalization.add", json!({ "specific": order, "general": payment }));
    let realizes = run(&mut s, "uml.realization.add", json!({ "class": order, "interface": payable }));
    let rule = run(&mut s, "uml.constraint.add", json!({ "context": order, "expression": "total > 0" }));
    let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit", "package": shop }));
    run(&mut s, "uml.profile.apply", json!({ "package": shop, "profile": audit }));
    run(&mut s, "element.describe", json!({ "element": payment, "text": "Money\nreceived" }));
    let count = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "count", "default": "3" }));
    let pay = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "returns": "Boolean" }));
    run(&mut s, "element.describe", json!({ "element": payable, "text": "x".repeat(100) }));
    let before = state(&s);
    assert!(rows_of(&sides(&before, &before, &shop), ListKind::Members).contains(&made("Audit")));
    assert_eq!(rows_of(&sides(&before, &before, &payment), ListKind::Members), [made("Money received")], "on one line");
    assert_eq!(rows_of(&sides(&before, &before, &count), ListKind::Members), [made("3")]);
    assert_eq!(rows_of(&sides(&before, &before, &payable), ListKind::Members), [made(&format!("{}…", "x".repeat(80)))], "cut");
    assert_eq!(rows_of(&sides(&before, &before, &pay), ListKind::Members), [(Named::Unnamed, None)], "nothing to go by: left to its kind");
    for (id, words) in [(&holds, "Order → Payment"), (&needs, "Order → Payable"), (&is_a, "Order → Payment"), (&realizes, "Order → Payable")]
    {
        assert_eq!(told_card(&before, id), (Some(words.into()), true), "{id}");
    }
    assert_eq!(told_card(&before, &rule), (Some("{total > 0}".into()), true));
    run(&mut s, "uml.constraint.set", json!({ "constraint": rule, "expression": "total >= 0" }));
    run(&mut s, "uml.class.rename", json!({ "class": payment, "name": "Charge" }));
    run(&mut s, "element.describe", json!({ "element": realizes, "text": "A part only the after side has." }));
    let seen = sides(&before, &state(&s), &order);
    let rows = rows_of(&seen, ListKind::Members);
    assert!(rows.contains(&(Named::Made("{total >= 0}".into()), Some(ChangeKind::Changed))), "{rows:?}");
    assert_eq!(seen.lists.member_changes, 1, "the constraint: {rows:?}");
    assert_eq!(seen.lists.relationship_changes, 1, "the described realization, not the lines to the renamed class");
}

#[test]
fn an_actor_moved_is_a_change_of_the_actor() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [member, _, clerk] = ["Member", "Guest", "Clerk"].map(|n| run(&mut s, "uml.actor.add", json!({ "package": desk, "name": n })));
    let class = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Till" }));
    let before = state(&s);
    let changed = |id: &String| (id.clone(), Area::Model, ChangeKind::Changed);
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": shop }));
    let moved = differences(&before, &state(&s));
    assert_eq!(areas(&moved), [changed(&member)]);
    assert_eq!(told(&moved[0]), (ChangeKind::Changed, Some("Member"), vec!["Library", "Library", "Shop"]));
    let card = sides(&before, &state(&s), &member);
    assert_eq!((&card.before, &card.after), (&card.after, &self::card(archforge_uml::ACTOR, "Member")));
    let owner = |of: &[CardList]| lists(of).last().unwrap().1.clone();
    assert_eq!(owner(&card.lists.before), [(said("Desk"), Some(ChangeKind::Changed))]);
    assert_eq!(owner(&card.lists.after), [(said("Shop"), Some(ChangeKind::Changed))]);
    for (package, side, kind) in [(&desk, 0, ChangeKind::Removed), (&shop, 1, ChangeKind::Added)] {
        let seen = sides(&before, &state(&s), package);
        let side = [&seen.lists.before, &seen.lists.after][side];
        let rows = lists(side).into_iter().find(|l| l.0 == ListKind::Members).unwrap().1;
        assert!(rows.contains(&(said("Member"), Some(kind))), "{package}: {rows:?}");
    }
    run(&mut s, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
    assert_eq!(areas(&differences(&before, &state(&s))), [changed(&member)]);
    run(&mut s, "uml.actor.move", json!({ "actor": clerk, "package": shop }));
    run(&mut s, "uml.class.move", json!({ "class": class, "package": shop }));
    let all = [&desk, &shop, &member, &clerk].map(changed);
    assert_eq!(areas(&differences(&before, &state(&s))), all, "the class's move is its packages'");
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let member = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    let before = state(&s);
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": shop }));
    run(&mut s, "element.remove", json!({ "ids": [desk] }));
    let found = differences(&before, &state(&s));
    assert_eq!(areas(&found), [(desk, Area::Model, ChangeKind::Removed), changed(&member)], "out of a package removed since");
}

#[test]
fn a_use_case_moved_is_one_change_of_the_use_case() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Kiosk" }));
    let add = |s: &mut Session, owner: &String, name: &str| run(s, "uml.use-case.add", json!({ "owner": owner, "name": name }));
    let to = |s: &mut Session, goal: &String, owner: &String| run(s, "uml.use-case.move", json!({ "use_case": goal, "owner": owner }));
    let [lend, run_it] = [(&desk, "Lend"), (&shop, "Run")].map(|(owner, name)| add(&mut s, owner, name));
    let scan = add(&mut s, &lend, "Scan");
    let changed = |id: &String| (id.clone(), Area::Model, ChangeKind::Changed);
    let steps = [
        (&shop, "Shop", "Library/Library/Shop"),
        (&kiosk, "Kiosk", "Library/Library/Desk/Kiosk"),
        (&run_it, "Run", "Library/Library/Shop/Run"),
        (&desk, "Desk", "Library/Library/Desk"),
    ];
    let mut was = "Desk";
    for (owner, is, path) in steps {
        let before = state(&s);
        to(&mut s, &lend, owner);
        let after = state(&s);
        let moved = differences(&before, &after);
        assert_eq!(areas(&moved), [changed(&lend)], "{path}");
        assert_eq!((moved[0].name.as_deref(), moved[0].path.join("/").as_str(), moved[0].class), (Some("Lend"), path, archforge_uml::USE_CASE));
        let card = sides(&before, &after, &lend);
        let owner = |of: &[CardList]| lists(of).last().unwrap().1.clone();
        assert_eq!(owner(&card.lists.before), [(said(was), Some(ChangeKind::Changed))]);
        assert_eq!(owner(&card.lists.after), [(said(is), Some(ChangeKind::Changed))]);
        was = is;
    }
    let before = state(&s);
    to(&mut s, &lend, &kiosk);
    to(&mut s, &scan, &shop);
    run(&mut s, "uml.class.move", json!({ "class": kiosk, "package": shop }));
    let found = differences(&before, &state(&s));
    assert!(found.iter().all(|d| d.kind == ChangeKind::Changed), "{found:?}");
    let ids: BTreeSet<String> = areas(&found).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(ids, BTreeSet::from([desk, shop, lend, scan]), "the class's move is its packages'");
}

#[test]
fn a_use_case_made_renamed_described_offered_and_removed_is_listed_as_a_use_case() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let desk = run(&mut s, "uml.package.add", json!({ "name": "Desk" }));
    let kiosk = run(&mut s, "uml.class.add", json!({ "package": desk, "name": "Kiosk" }));
    let mut at = state(&s);
    let mut step = |s: &Session| {
        let now = state(s);
        let found = differences(&at, &now);
        at = now;
        found.iter().map(|d| (d.class, d.kind, d.name.clone().unwrap(), d.path.join("/"))).collect::<Vec<_>>()
    };
    let goal = |kind, name: &str| vec![(archforge_uml::USE_CASE, kind, name.to_string(), "Library/Library/Desk/Kiosk".to_string())];
    let lend = run(&mut s, "uml.use-case.add", json!({ "owner": kiosk, "name": "Lend" }));
    assert_eq!(step(&s), goal(ChangeKind::Added, "Lend"));
    run(&mut s, "uml.use-case.rename", json!({ "use_case": lend, "name": "Lend a book" }));
    assert_eq!(step(&s), goal(ChangeKind::Changed, "Lend a book"));
    for command in ["uml.use-case.subject.add", "uml.use-case.subject.remove"] {
        run(&mut s, command, json!({ "use_case": lend, "subject": kiosk }));
        assert_eq!(step(&s), goal(ChangeKind::Changed, "Lend a book"), "{command}: the link is the use case's");
    }
    run(&mut s, "element.describe", json!({ "element": lend, "text": "Takes it home." }));
    let [(_, ChangeKind::Added, text, path)] = &step(&s)[..] else { panic!("its description alone") };
    assert_eq!((text.as_str(), path.as_str()), ("Takes it home.", "Library/Library/Desk/Kiosk/Lend a book"));
    run(&mut s, "element.remove", json!({ "ids": [lend] }));
    let gone = step(&s);
    assert!(gone.iter().any(|g| *g == goal(ChangeKind::Removed, "Lend a book")[0]), "{gone:?}");
}

#[test]
fn a_component_made_renamed_described_moved_and_removed_is_listed_as_a_component() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let back = run(&mut s, "uml.use-case.add", json!({ "owner": desk, "name": "Return" }));
    let mut at = state(&s);
    let mut step = |s: &Session| {
        let now = state(s);
        let found = differences(&at, &now);
        at = now;
        found.iter().map(|d| (d.class, d.kind, d.name.clone().unwrap(), d.path.join("/"))).collect::<Vec<_>>()
    };
    let one = |kind, name: &str, package: &str| (archforge_uml::COMPONENT, kind, name.to_string(), format!("Library/Library/{package}"));
    let kiosk = run(&mut s, "uml.component.add", json!({ "package": desk, "name": "Kiosk" }));
    assert_eq!(step(&s), [one(ChangeKind::Added, "Kiosk", "Desk")]);
    run(&mut s, "uml.component.rename", json!({ "component": kiosk, "name": "Night kiosk" }));
    assert_eq!(step(&s), [one(ChangeKind::Changed, "Night kiosk", "Desk")]);
    let lend = run(&mut s, "uml.use-case.add", json!({ "owner": kiosk, "name": "Lend" }));
    let goal = |kind, name: &str, path: &str| (archforge_uml::USE_CASE, kind, name.to_string(), format!("Library/Library/{path}"));
    assert_eq!(step(&s), [goal(ChangeKind::Added, "Lend", "Desk/Night kiosk")]);
    run(&mut s, "uml.use-case.subject.add", json!({ "use_case": back, "subject": kiosk }));
    assert_eq!(step(&s), [goal(ChangeKind::Changed, "Return", "Desk")], "the link is the use case's");
    run(&mut s, "element.describe", json!({ "element": kiosk, "text": "At the door." }));
    let [(_, ChangeKind::Added, text, path)] = &step(&s)[..] else { panic!("its description alone") };
    assert_eq!((text.as_str(), path.as_str()), ("At the door.", "Library/Library/Desk/Night kiosk"));
    let before = state(&s);
    run(&mut s, "uml.component.move", json!({ "component": kiosk, "package": shop }));
    assert_eq!(step(&s), [one(ChangeKind::Changed, "Night kiosk", "Shop")], "one change, whatever it holds");
    let card = sides(&before, &state(&s), &kiosk);
    assert_eq!((&card.before, &card.after), (&card.after, &self::card(archforge_uml::COMPONENT, "Night kiosk")));
    let owner = |of: &[CardList]| lists(of).last().unwrap().1.clone();
    assert_eq!(owner(&card.lists.before), [(said("Desk"), Some(ChangeKind::Changed))]);
    assert_eq!(owner(&card.lists.after), [(said("Shop"), Some(ChangeKind::Changed))]);
    run(&mut s, "uml.use-case.move", json!({ "use_case": lend, "owner": desk }));
    assert_eq!(step(&s), [goal(ChangeKind::Changed, "Lend", "Desk")]);
    run(&mut s, "element.remove", json!({ "ids": [kiosk] }));
    let gone = step(&s);
    assert!(gone.contains(&one(ChangeKind::Removed, "Night kiosk", "Shop")), "{gone:?}");
    assert!(!gone.iter().any(|(class, ..)| *class == archforge_uml::USE_CASE), "the use case it offered stays as it is: {gone:?}");
}

#[test]
fn an_actors_description_is_listed_under_the_actor() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let member = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    let steps =
        [("Borrows\nbooks.", ChangeKind::Added, "Borrows books."), ("Reads.", ChangeKind::Changed, "Reads."), ("", ChangeKind::Removed, "Reads.")];
    for (text, kind, words) in steps {
        let before = state(&s);
        run(&mut s, "element.describe", json!({ "element": member, "text": text }));
        let found = differences(&before, &state(&s));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(told(&found[0]), (kind, Some(words), vec!["Library", "Library", "Desk", "Member"]), "{text:?}");
        let card = sides(&before, &state(&s), &member);
        assert_eq!(card.lists.member_changes, 1, "{card:?}");
    }
    let before = state(&s);
    run(&mut s, "element.describe", json!({ "element": member, "text": "Reads." }));
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": shop }));
    let found = differences(&before, &state(&s));
    let paths: Vec<_> = found.iter().map(|d| (d.name.as_deref().unwrap(), d.path.join("/"))).collect();
    assert_eq!(paths, [("Member", "Library/Library/Shop".to_string()), ("Reads.", "Library/Library/Shop/Member".to_string())]);
}

#[test]
fn a_uml_package_import_goes_by_the_packages_it_joins() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (importing, imported, visibility, words) in [(&sales, &shared, "public", "Sales → Shared"), (&shared, &sales, "private", "Shared → Sales")]
    {
        let at = s.token();
        let p = json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility, "expected_revision": { "history": at.history, "revision": at.revision } });
        let i = run(&mut s, "uml.package-import.add", p);
        assert_eq!(told_card(&state(&s), &i), (Some(words.into()), true), "{visibility}");
    }
}

#[test]
fn a_uml_package_import_is_listed_on_both_packages_by_its_visibility() {
    use archforge_uml::{VisibilityKind, package_import};
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let mut add = |importing: &str, imported: &str, visibility: &str| {
        let at = s.token();
        let p = json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility, "expected_revision": { "history": at.history, "revision": at.revision } });
        run(&mut s, "uml.package-import.add", p)
    };
    let (import, access) = (add(&sales, &shared, "public"), add(&shared, &sales, "private"));
    let now = state(&s);
    let by = |v: VisibilityKind| Some((package_import::VISIBILITY, v.index()));
    let (public, private) = (by(VisibilityKind::Public), by(VisibilityKind::Private));
    for (id, worded) in [(&import, public), (&access, private)] {
        assert_eq!(sides(&now, &now, id).after.unwrap().worded_by, worded, "{id}");
    }
    for (package, far) in [(&sales, &shared), (&shared, &sales)] {
        let seen = sides(&now, &now, package);
        let rows = &seen.lists.after.iter().find(|l| l.kind == ListKind::Relationships).expect("its imports").rows;
        let listed: Vec<_> =
            rows.iter().map(|r| (r.id.to_string(), r.class, r.to.as_ref().and_then(|t| t.0).map(|u| u.to_string()), r.worded_by)).collect();
        let to = Some(far.clone());
        let want =
            [(import.clone(), archforge_uml::PACKAGE_IMPORT, to.clone(), public), (access.clone(), archforge_uml::PACKAGE_IMPORT, to, private)];
        assert_eq!(listed.len(), 2, "{package}: {listed:?}");
        assert!(want.iter().all(|w| listed.contains(w)), "{package}: {listed:?}");
        assert!(rows_of(&seen, ListKind::Members).is_empty(), "{package}: an import is no member");
    }
}

#[test]
fn a_uml_dependency_at_a_package_goes_by_the_packages_name_and_path() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let [billing, sales] = ["Billing", "Sales"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let ledger = run(&mut s, "uml.package.add", json!({ "name": "Ledger", "parent": billing }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": billing, "name": "Billing" }));
    let [l, o] = [(&ledger, 0), (&order, 400)].map(|(e, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": e, "x": x, "y": 0 })));
    let before = state(&s);
    let dep = run(&mut s, "uml.dependency.add", json!({ "client": ledger, "supplier": order, "diagram": d, "source": l, "target": o }));
    let after = state(&s);
    let path = vec!["Commerce", "Commerce", "Billing", "Ledger"];
    assert_eq!(told(about(&differences(&before, &after), &dep)), (ChangeKind::Added, Some("Ledger → Order"), path.clone()));
    let to = |id: &str, name: &str| Some((Some(uuid(id)), said(name)));
    for (end, far, name) in [(&ledger, &order, "Order"), (&order, &ledger, "Ledger")] {
        let seen = sides(&before, &after, end);
        let row = seen.lists.after.iter().find(|l| l.kind == ListKind::Relationships).map(|l| l.rows.iter().map(|r| r.id).collect::<Vec<_>>());
        assert_eq!(row, Some(vec![uuid(&dep)]), "listed on {name}'s far end");
        assert_eq!(joins(&seen), [(said(""), to(far, name), String::new(), Some(ChangeKind::Added))], "to {name}");
    }
    assert!(rows_of(&sides(&before, &after, &ledger), ListKind::Members).is_empty(), "no member of Ledger");
    let apart_of = |seen: &DiagramSides| {
        let model: Vec<_> = seen.apart.model.iter().map(|m| (m.name.clone(), m.kind)).collect();
        let layout: Vec<_> = seen.apart.layout.iter().map(|m| (m.name.clone(), m.kind, m.line)).collect();
        (model, layout)
    };
    let words = Some("Ledger → Order".to_string());
    let drawn = diagram_sides(&NOTATIONS, &before, &after, uuid(&d), |_| {}).unwrap().unwrap();
    assert_eq!(apart_of(&drawn), (vec![(words.clone(), ChangeKind::Added)], vec![(words, Placing::Placed, true)]));
    run(&mut s, "element.remove", json!({ "ids": [ledger] }));
    assert_eq!(told(about(&differences(&after, &state(&s)), &dep)), (ChangeKind::Removed, Some("Ledger → Order"), path));
}

fn edited(rows: &Rows, edit: impl FnOnce(&mut Store)) -> Rows {
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = rows::restore_into_empty(archforge_notations::NOTATIONS.store(other_ids()).unwrap(), rows, &tables, &junctions).unwrap();
    edit(&mut st);
    rows::snapshot(&st, &tables, &junctions).unwrap()
}

fn joins(seen: &ElementSides) -> Vec<(Named, Option<(Option<Uuid>, Named)>, String, Option<ChangeKind>)> {
    let list = seen.lists.after.iter().find(|l| l.kind == ListKind::Relationships);
    list.map_or_else(Vec::new, |l| l.rows.iter().map(|r| (r.name.clone(), r.to.clone(), r.note.clone(), r.change)).collect())
}

#[test]
fn relationships_are_listed_on_the_cards_of_what_they_join() {
    use archforge_uml::{association, class, property};
    let (mut s, shop, order, _) = uml_project();
    let line = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "OrderLine" }));
    let shape = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Shape" }));
    let holds = run(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    run(&mut s, "uml.association.set-end", json!({ "association": holds, "end": 1, "role": "lines", "multiplicity": "1..*" }));
    let is_a = run(&mut s, "uml.generalization.add", json!({ "specific": order, "general": shape }));
    let at = |st: &Store, id: &str| st.by_uuid(uuid(id)).unwrap();
    let before = edited(&state(&s), |st| {
        let (a, o) = (at(st, &holds), at(st, &order));
        let end = st.list(a, association::MEMBER_END).unwrap()[1].as_ref().unwrap();
        st.remove_value(a, association::OWNED_END, &Value::Ref(end)).unwrap();
        st.push(o, class::OWNED_ATTRIBUTE, Value::Ref(end)).unwrap();
        st.push(a, association::MEMBER_END, Value::Ref(end)).unwrap();
        assert_eq!(st.get(end, property::ASSOCIATION).unwrap().as_ref(), Some(a), "still the association's end");
    });
    let to = |id: &str, name: &str| Some((Some(uuid(id)), said(name)));
    let seen = sides(&before, &before, &order);
    assert_eq!(joins(&seen), [(said(""), to(&shape, "Shape"), String::new(), None), (said("lines"), to(&line, "OrderLine"), " [1..*]".into(), None)]);
    assert_eq!(rows_of(&seen, ATTRIBUTES), [(said("- total"), None)], "the end is no attribute");
    assert_eq!(joins(&sides(&before, &before, &line)), [(said(""), to(&order, "Order"), String::new(), None)], "on the other end's card");
    assert!(rows_of(&sides(&before, &before, &shop), ListKind::Members).contains(&made("Order → OrderLine")), "the package's own line");
    let edit = |change: &dyn Fn(&mut Store)| sides(&before, &edited(&before, change), &order);
    let rename =
        |st: &mut Store, o, name: &str| st.set(o, st.universe().info(st.class_of(o).unwrap()).unwrap().name_prop.unwrap(), Value::str(name)).unwrap();
    let renamed = edit(&|st| rename(st, at(st, &line), "Line"));
    assert_eq!((joins(&renamed)[1].1.clone(), joins(&renamed)[1].3), (to(&line, "Line"), None), "renamed elsewhere: unmarked");
    let far = |st: &Store| st.list(at(st, &holds), association::MEMBER_END).unwrap()[1].as_ref().unwrap();
    let role = edit(&|st| rename(st, far(st), "items"));
    assert_eq!((joins(&role)[1].3, role.lists.relationship_changes, role.lists.member_changes), (Some(ChangeKind::Changed), 1, 0));
    let reach = edit(&|st| {
        let upper = st.get(far(st), archforge_uml::multiplicity_element::UPPER_VALUE).unwrap().as_ref().unwrap();
        st.set(upper, archforge_uml::literal_unlimited_natural::VALUE, Value::Unlimited(Some(5))).unwrap();
    });
    assert_eq!((joins(&reach)[1].2.as_str(), joins(&reach)[1].3), (" [1..5]", Some(ChangeKind::Changed)), "its multiplicity");
    let typeless = edit(&|st| st.set(far(st), archforge_uml::typed_element::TYPE, Value::Null).unwrap());
    assert_eq!((joins(&typeless)[1].1.clone(), joins(&typeless)[1].3), (Some((None, Named::Unavailable)), Some(ChangeKind::Changed)), "no type");
    let moved = edit(&|st| st.set(at(st, &is_a), archforge_uml::generalization::GENERAL, Value::Ref(at(st, &line))).unwrap());
    assert_eq!((joins(&moved)[0].1.clone(), joins(&moved)[0].3), (to(&line, "OrderLine"), Some(ChangeKind::Changed)), "joined elsewhere");

    let (mut s, shop, customer, _) = project();
    let order = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "order" }));
    let places = run(&mut s, "er.relationship.add", json!({ "from": customer, "to": order }));
    let now = state(&s);
    let rel = archforge_er::RELATIONSHIP;
    assert_eq!(joins(&sides(&now, &now, &order)), [(said(""), to(&customer, "customer"), String::new(), None)], "from either end");
    let cut = edited(&now, |st| st.set(at(st, &places), archforge_er::relationship::TO, Value::Null).unwrap());
    let seen = sides(&now, &cut, &customer);
    assert_eq!(joins(&seen), [(said(""), Some((None, Named::Unavailable)), String::new(), Some(ChangeKind::Changed))]);
    assert_eq!(seen.lists.after.iter().find(|l| l.kind == ListKind::Relationships).unwrap().rows[0].class, rel);
}

#[test]
fn a_binding_is_listed_on_the_bound_element_and_the_template() {
    let (mut s, shop, order, _) = uml_project();
    let pair = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Pair" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": pair, "name": "T" }));
    let item = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Item" }));
    let before = state(&s);
    run(&mut s, "uml.template-binding.add", json!({ "bound": order, "template": pair, "arguments": { "T": item } }));
    let after = state(&s);
    let to = |id: &str, name: &str| Some((Some(uuid(id)), said(name)));
    let binds = (said(""), to(&pair, "Pair"), String::new(), Some(ChangeKind::Added));
    assert_eq!(joins(&sides(&before, &after, &order)), [binds], "on the bound element's card");
    assert_eq!(joins(&sides(&before, &after, &pair)), [(said(""), to(&order, "Order"), String::new(), Some(ChangeKind::Added))], "on the template's");
}

#[test]
fn a_card_shows_each_side_as_an_opening_repairs_it() {
    use archforge_diagram::node::HEIGHT;
    let (mut s, shop, customer, _) = project();
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop }));
    let node = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 0, "y": 0, "width": 100, "height": 40 }));
    let before = state(&s);
    run(&mut s, "diagram.resize", json!({ "node": node, "width": 100, "height": 200 }));
    let after = state(&s);
    let raw = sides(&before, &after, &node);
    assert_eq!((field(&raw, HEIGHT).before.clone(), field(&raw, HEIGHT).changed), (Some(Value::Real(40.0)), true));
    assert_eq!(raw.after.and_then(|c| c.name).as_deref(), Some("customer"));
    let fit = |st: &mut Store| {
        let nodes: Vec<_> = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::NODE)).collect();
        for n in nodes {
            st.set(n, HEIGHT, Value::Real(200.0)).unwrap();
        }
    };
    let id = Uuid::parse(&node).unwrap();
    for (one, other) in [(&before, &after), (&after, &before)] {
        let seen = element_sides(&archforge_notations::NOTATIONS, one, other, id, fit).unwrap().unwrap();
        assert_eq!((field(&seen, HEIGHT).before.clone(), field(&seen, HEIGHT).changed), (Some(Value::Real(200.0)), false));
    }
}

#[test]
fn fields_line_up_by_property_when_the_class_differs() {
    use archforge_uml::{class, classifier, packageable_element};
    let (mut s, shop, order, _) = uml_project();
    let port = run(&mut s, "uml.interface.add", json!({ "package": shop, "name": "Port" }));
    let before = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [order] }));
    let (mut after, from, to) = (state(&s), Uuid::parse(&port).unwrap(), Uuid::parse(&order).unwrap());
    after.tables.iter_mut().flatten().flatten().filter(|c| **c == Cell::Id(from)).for_each(|c| *c = Cell::Id(to));
    for (owner, _, value) in after.junctions.iter_mut().flatten() {
        *owner = if *owner == from { to } else { *owner };
        *value = if *value == Cell::Id(from) { Cell::Id(to) } else { value.clone() };
    }
    let seen = sides(&before, &after, &order);
    assert_eq!((seen.before.clone(), seen.after.clone()), (card(archforge_uml::CLASS, "Order"), card(archforge_uml::INTERFACE, "Port")));
    let shared = field(&seen, packageable_element::VISIBILITY);
    assert!(shared.before.is_some() && shared.before == shared.after && !shared.changed, "{shared:?}");
    let only_before = field(&seen, class::IS_ABSTRACT);
    assert!(only_before.before.is_some() && only_before.after.is_none() && only_before.changed, "{only_before:?}");
    let at = |prop| seen.fields.iter().position(|f| f.prop == prop).unwrap();
    let only_after = field(&seen, classifier::IS_ABSTRACT);
    assert!(only_after.before.is_none() && only_after.after.is_some() && only_after.changed, "{only_after:?}");
    assert!(at(class::IS_ABSTRACT) < at(classifier::IS_ABSTRACT), "the after side's own ones follow");
}

#[test]
fn an_unknown_element_is_none_and_an_unreadable_side_is_named() {
    let (s, _, customer, _) = project();
    let good = state(&s);
    let id = Uuid::parse(&customer).unwrap();
    assert_eq!(element_sides(&archforge_notations::NOTATIONS, &good, &good, Uuid([7; 16]), |_| {}), Ok(None));
    assert!(matches!(
        element_sides(&archforge_notations::NOTATIONS, &Rows::default(), &good, id, |_| {}),
        Err(ClassifyError::Unreadable { side: "before", .. })
    ));
    assert!(matches!(
        element_sides(&archforge_notations::NOTATIONS, &good, &Rows::default(), id, |_| {}),
        Err(ClassifyError::Unreadable { side: "after", .. })
    ));
}

const BINDING: Uuid = Uuid([0xb1; 16]);

fn bound_project() -> (Rows, Rows, String, String, String) {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let overview = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" }));
    let detail = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales detail" }));
    let without = edited(&state(&s), |st| {
        for made in archforge_diagram::defaults::bindings(st) {
            st.destroy(made).unwrap();
        }
    });
    let with = edited(&without, |st| {
        use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
        let (package, diagram) = (st.by_uuid(uuid(&sales)).unwrap(), st.by_uuid(uuid(&overview)).unwrap());
        let mut model = package;
        while let Some((up, _)) = st.container(model).unwrap() {
            model = up;
        }
        assert_eq!(st.class_of(model).unwrap(), archforge_core::MODEL, "the project's model holds the binding");
        let binding = st.create_with_uuid(archforge_diagram::DEFAULT_DIAGRAM_BINDING, BINDING).unwrap();
        st.set(binding, OWNER_ELEMENT, Value::Ref(package)).unwrap();
        st.set(binding, DEFAULT_DIAGRAM, Value::Ref(diagram)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(binding)).unwrap();
    });
    (without, with, sales, overview, detail)
}

fn retargeted(rows: &Rows, diagram: &str) -> Rows {
    edited(rows, |st| {
        let to = st.by_uuid(uuid(diagram)).unwrap();
        st.set(st.by_uuid(BINDING).unwrap(), archforge_diagram::default_diagram_binding::DEFAULT_DIAGRAM, Value::Ref(to)).unwrap();
    })
}

#[test]
fn a_first_diagram_comes_with_its_binding_added() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let before = state(&s);
    let overview = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" }));
    let [binding] = archforge_diagram::defaults::bindings(s.doc())[..] else { panic!("the first diagram is bound") };
    let found = differences(&before, &state(&s));
    let binding = about(&found, &s.doc().uuid(binding).unwrap().to_string());
    assert_eq!((binding.class, binding.area), (archforge_diagram::DEFAULT_DIAGRAM_BINDING, Area::Model));
    assert_eq!(told(binding), (ChangeKind::Added, Some("Sales → Sales overview"), vec!["Commerce"]));
    assert_eq!(about(&found, &overview).kind, ChangeKind::Added, "{found:?}");
}

#[test]
fn a_retargeted_default_diagram_is_one_changed_model_element() {
    let (_, with, _, _, detail) = bound_project();
    let found = differences(&with, &retargeted(&with, &detail));
    assert_eq!(found.len(), 1, "{found:?}");
    let binding = about(&found, &BINDING.to_string());
    assert_eq!((binding.class, binding.area), (archforge_diagram::DEFAULT_DIAGRAM_BINDING, Area::Model));
    assert_eq!(told(binding), (ChangeKind::Changed, Some("Sales → Sales detail"), vec!["Commerce"]));
}

#[test]
fn a_default_diagram_set_or_cleared_is_added_or_removed() {
    let (without, with, ..) = bound_project();
    let id = BINDING.to_string();
    for (from, to, kind) in [(&without, &with, ChangeKind::Added), (&with, &without, ChangeKind::Removed)] {
        let found = differences(from, to);
        assert_eq!(found.len(), 1, "{kind:?}: {found:?}");
        assert_eq!(about(&found, &id).area, Area::Model, "{kind:?}");
        assert_eq!(told(about(&found, &id)), (kind, Some("Sales → Sales overview"), vec!["Commerce"]));
    }
}

#[test]
fn a_default_diagram_chosen_again_is_one_changed_binding() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let overview = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" }));
    let detail = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales detail" }));
    let choose = |s: &mut Session, diagram: &str| {
        let at = s.token();
        let p = json!({ "package": sales, "diagram": diagram, "expected_revision": { "history": at.history, "revision": at.revision } });
        s.execute("uml.package.default.set", &p).unwrap().value["binding"].as_str().unwrap().to_string()
    };
    let binding = choose(&mut s, &overview);
    let before = state(&s);
    assert_eq!(choose(&mut s, &detail), binding, "the same binding names the detail");
    let found = differences(&before, &state(&s));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(told(about(&found, &binding)), (ChangeKind::Changed, Some("Sales → Sales detail"), vec!["Commerce"]));
}

#[test]
fn a_default_diagram_binding_has_element_sides() {
    let (_, with, _, _, detail) = bound_project();
    let seen = sides(&with, &retargeted(&with, &detail), &BINDING.to_string());
    let made =
        |name: &str| Some(ElementCard { class: archforge_diagram::DEFAULT_DIAGRAM_BINDING, name: Some(name.into()), own: None, worded_by: None });
    let (before, after) = (seen.before.clone().unwrap(), seen.after.clone().unwrap());
    assert_eq!((Some(before.clone()), Some(after.clone())), (made("Sales → Sales overview"), made("Sales → Sales detail")));
    assert!(!after.renamed_from(&before), "its words follow what it names");
    assert!(seen.fields.is_empty(), "{:?}", seen.fields);
    assert_eq!(rows_of(&seen, ListKind::Ownership), [(said("Commerce"), None)]);
}

fn default_in(rows: &Rows, package: &str) -> (String, String) {
    let back = NOTATIONS.session_from_rows(rows, ids()).unwrap();
    assert!(state(&back) == *rows, "the rows read back as they were");
    let (st, package) = (back.doc(), back.doc().by_uuid(uuid(package)).unwrap());
    let id = |o| st.uuid(o).unwrap().to_string();
    let bindings = archforge_diagram::defaults::bindings_of(st, package);
    let (Ok(DefaultDiagram::Bound(diagram)), [binding]) = (resolve(st, package), &bindings[..]) else { panic!("one sound binding") };
    (id(*binding), id(diagram))
}

#[test]
fn a_replaced_default_reads_back_compares_and_stays_in_an_earlier_version() {
    for create in [false, true] {
        let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
        let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
        let mut diagram =
            |name: &str| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": name }));
        let (overview, detail) = (diagram("Sales overview"), diagram("Sales detail"));
        let (before, at) = (state(&s), s.token());
        let read = json!({ "history": at.history, "revision": at.revision });
        let form = if create { json!({ "create_replacement": { "name": "Sales map" } }) } else { json!({ "replacement_diagram": detail }) };
        let mut p = json!({ "diagram": overview, "expected_revision": read });
        p.as_object_mut().unwrap().extend(form.as_object().unwrap().clone());
        let answer = s.execute("diagram.remove", &p).unwrap().value;
        let (binding, replacement) = (answer["binding"].as_str().unwrap().to_string(), answer["replacement"].as_str().unwrap().to_string());
        let after = state(&s);
        assert_eq!(default_in(&after, &sales), (binding.clone(), replacement.clone()), "{form}");
        let found = differences(&before, &after);
        let named = if create { "Sales map" } else { "Sales detail" };
        let (kept, gone) = (about(&found, &binding), about(&found, &overview));
        assert_eq!((told(kept), kept.area), ((ChangeKind::Changed, Some(&*format!("Sales → {named}")), vec!["Commerce"]), Area::Model), "{form}");
        assert_eq!((told(gone).0, told(gone).1, gone.area), (ChangeKind::Removed, Some("Sales overview"), Area::Diagram), "{form}");
        let added = found.iter().filter(|d| d.kind == ChangeKind::Added && d.class == archforge_diagram::DIAGRAM).map(|d| d.id.to_string());
        assert_eq!(added.collect::<Vec<_>>(), if create { vec![replacement.clone()] } else { vec![] }, "{form}: {found:?}");
        assert_eq!(found.iter().filter(|d| d.area == Area::Model).count(), 1, "{form}: the model changed by the binding alone");
        s.undo().unwrap();
        let undone = state(&s);
        assert!(undone == before, "{form}: one undo step");
        assert_eq!(default_in(&undone, &sales), (binding.clone(), overview.clone()), "{form}");
        s.redo().unwrap();
        assert!(state(&s) == after, "{form}: redo makes the same ids again");
        let mut earlier = NOTATIONS.session_from_rows(&before, ids()).unwrap();
        earlier.set_read_only(true).unwrap();
        let get = earlier.execute("uml.package.default.get", &json!({ "package": sales })).unwrap().value;
        assert_eq!((&get["binding"], &get["diagram"]), (&json!(binding), &json!(overview)), "{form}: the old binding");
        let own = earlier.token();
        p["expected_revision"] = json!({ "history": own.history, "revision": own.revision });
        assert!(matches!(earlier.execute("diagram.remove", &p), Err(EngineError::ReadOnly)), "{form}: on the version's own revision");
        assert!(state(&earlier) == before, "{form}: the version as it was");
        assert_eq!((earlier.token(), earlier.can_undo(), earlier.can_redo()), (own, false, false), "{form}: and its history");
    }
}

fn token(s: &Session) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

fn default_of(s: &mut Session, package: &str) -> (String, String) {
    let at = (s.token(), s.undo_label().map(str::to_string), s.can_redo());
    let get = s.execute("uml.package.default.get", &json!({ "package": package })).unwrap().value;
    let entry = s.execute("uml.package.diagram", &json!({ "package": package })).unwrap().value;
    let st = s.doc();
    let Ok(DefaultDiagram::Bound(d)) = resolve(st, st.by_uuid(uuid(package)).unwrap()) else { panic!("{package} is bound") };
    let resolved = st.uuid(d).unwrap().to_string();
    assert_eq!((get["state"].as_str(), get["diagram"].as_str(), entry["id"].as_str()), (Some("bound"), Some(&*resolved), Some(&*resolved)));
    assert_eq!(at, (s.token(), s.undo_label().map(str::to_string), s.can_redo()), "reading the default changed nothing");
    (get["binding"].as_str().unwrap().to_string(), resolved)
}

#[test]
fn one_default_is_kept_across_undo_rename_move_reopen_and_history() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let add = |s: &mut Session, kind: &str, of: &str, name: &str| run(s, "diagram.add", json!({ "kind": kind, "element": of, "name": name }));
    let invoices = add(&mut s, archforge_uml::STRUCTURE_DIAGRAM, &billing, "Invoices");
    let overview = add(&mut s, archforge_uml::STRUCTURE_DIAGRAM, &sales, "Sales overview");
    let (binding, first) = default_of(&mut s, &sales);
    let detail = add(&mut s, archforge_uml::STRUCTURE_DIAGRAM, &sales, "Sales detail");
    let earlier = state(&s);
    assert_eq!((first.as_str(), default_of(&mut s, &sales)), (overview.as_str(), (binding.clone(), overview.clone())), "case 1");
    let chosen = s.execute("uml.package.default.set", &json!({ "package": sales, "diagram": detail, "expected_revision": token(&s) }));
    assert_eq!(chosen.unwrap().value["binding"], json!(binding), "case 2: the same binding names the detail");
    let after = state(&s);
    s.undo().unwrap();
    assert_eq!((state(&s) == earlier, default_of(&mut s, &sales)), (true, (binding.clone(), overview.clone())), "case 2: undone");
    s.redo().unwrap();
    assert_eq!((state(&s) == after, default_of(&mut s, &sales)), (true, (binding.clone(), detail.clone())), "case 2: redone");
    run(&mut s, "diagram.rename", json!({ "diagram": detail, "name": "Sales map" }));
    let unmoved = state(&s);
    run(&mut s, "uml.package.move", json!({ "package": sales, "to": billing }));
    assert_eq!(default_of(&mut s, &sales), (binding.clone(), detail.clone()), "case 3: renamed and moved");
    let moved = differences(&unmoved, &state(&s));
    assert!(moved.iter().all(|d| d.id.to_string() != binding), "case 3: the move leaves the binding: {moved:?}");
    assert_eq!(archforge_uml::findings::collect(s.doc(), &s.token().into(), archforge_uml::findings::CONTRIBUTORS), [], "case 3: no finding");
    let schema = run(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let er = add(&mut s, archforge_er::DIAGRAM_KIND, &schema, "Shop");
    let missing = Uuid([0x77; 16]).to_string();
    let structure = archforge_engine::Reason::NotA { kind: "UML structure diagram", name: "Shop".into() };
    let foreign = archforge_engine::Reason::NotOwnDiagram { diagram: "Invoices".into(), package: "Sales".into(), own: true };
    for (diagram, reason) in [(&er, structure), (&invoices, foreign), (&missing, archforge_engine::Reason::NoElement { id: missing.clone() })] {
        let (rows, at, undo) = (state(&s), s.token(), s.undo_label().map(str::to_string));
        let p = json!({ "package": sales, "diagram": diagram, "expected_revision": token(&s) });
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package.default.set", &p) else { panic!("case 4: {diagram} chosen") };
        assert_eq!((error.key.as_deref(), error.reason), (Some("diagram"), Some(reason)), "case 4: {}", error.message);
        assert!(state(&s) == rows && (s.token(), s.undo_label().map(str::to_string)) == (at, undo), "case 4: nothing changed");
    }
    let saved = state(&s);
    let mut reopened = NOTATIONS.session_from_rows(&saved, ids()).unwrap();
    assert_eq!(default_of(&mut reopened, &sales), (binding.clone(), detail.clone()), "case 5: reopened");
    let mut version = NOTATIONS.session_from_rows_diagnosed(&earlier, ids(), |_| {}).unwrap();
    assert_eq!(version.problems, [], "case 5: the earlier revision is sound");
    version.session.set_read_only(true).unwrap();
    assert_eq!(default_of(&mut version.session, &sales), (binding.clone(), overview.clone()), "case 5: the default it stored");
    let p = json!({ "package": sales, "diagram": detail, "expected_revision": token(&version.session) });
    assert!(matches!(version.session.execute("uml.package.default.set", &p), Err(EngineError::ReadOnly)), "case 5: read only");
    assert!(state(&version.session) == earlier && !version.session.is_dirty(), "case 5: the version repairs nothing");
    for (rows, path) in [(&unmoved, "Commerce::Sales"), (&saved, "Commerce::Billing::Sales")] {
        let unbound = edited(rows, |st| {
            let package = st.by_uuid(uuid(&sales)).unwrap();
            for b in archforge_diagram::defaults::bindings_of(st, package) {
                st.destroy(b).unwrap();
            }
        });
        let opened = NOTATIONS.session_from_rows_diagnosed(&unbound, ids(), |_| {}).unwrap();
        let (mut lost, problems) = (opened.session, opened.problems);
        assert_eq!(problems.iter().map(|p| p.code).collect::<Vec<_>>(), ["default_diagram_missing"], "case 5: reported");
        let found: Vec<_> = archforge_uml::findings::collect(lost.doc(), &lost.token().into(), archforge_uml::findings::CONTRIBUTORS)
            .iter()
            .map(|f| (f.rule, f.paths[0].to_string()))
            .collect();
        assert_eq!(found, [("default_diagram_missing", path.to_string())], "case 3: the finding under the owning path");
        let Err(EngineError::Failed { error, .. }) = lost.execute("uml.package.diagram", &json!({ "package": sales })) else { panic!("{path}") };
        assert_eq!(
            error.reason,
            Some(archforge_engine::Reason::InvalidBinding { fault: archforge_engine::BindingFault::Missing, own: true }),
            "case 5: no first-found diagram"
        );
        assert!(state(&lost) == unbound && !lost.is_dirty(), "case 5: reported, not repaired");
    }
    s.execute("diagram.place", &json!({ "diagram": detail, "element": sales, "x": 40, "y": 40 })).unwrap();
    assert_eq!(default_of(&mut s, &sales), (binding.clone(), detail.clone()), "case 6: shown on its own default");
    assert!(s.execute("diagram.get", &json!({ "diagram": detail })).is_ok(), "case 6: read back, it ends");
}

#[test]
fn a_default_chosen_again_is_one_model_change_and_no_change_to_its_appearances() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let add = |s: &mut Session, of: &str, name: &str| {
        run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name }))
    };
    let (invoices, overview, detail) =
        (add(&mut s, &billing, "Invoices"), add(&mut s, &sales, "Sales overview"), add(&mut s, &sales, "Sales detail"));
    for on in [&invoices, &overview] {
        s.execute("diagram.place", &json!({ "diagram": on, "element": sales, "x": 0, "y": 0 })).unwrap();
    }
    let (before, (binding, _)) = (state(&s), default_of(&mut s, &sales));
    s.execute("uml.package.default.set", &json!({ "package": sales, "diagram": detail, "expected_revision": token(&s) })).unwrap();
    let found = differences(&before, &state(&s));
    let seen: Vec<_> = found.iter().map(|d| (d.id.to_string(), d.area, d.kind, d.name.as_deref())).collect();
    assert_eq!(seen, [(binding, Area::Model, ChangeKind::Changed, Some("Sales → Sales detail"))]);
}

struct Placed {
    s: Session,
    shop: String,
    customer: String,
    invoice: String,
    diagram: String,
    first: String,
    second: String,
}

fn placed() -> Placed {
    let (mut s, shop, customer, _) = project();
    let invoice = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "invoice" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Billing" }));
    let first = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 0, "y": 0 }));
    let second = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": invoice, "x": 400, "y": 0 }));
    Placed { s, shop, customer, invoice, diagram, first, second }
}

fn drawn(before: &Rows, after: &Rows, id: &str) -> DiagramSides {
    diagram_sides(&archforge_notations::NOTATIONS, before, after, Uuid::parse(id).unwrap(), |_| {}).unwrap().unwrap()
}

fn mark(seen: &DiagramSides, id: &str) -> Option<ChangeKind> {
    seen.marks.get(&Uuid::parse(id).unwrap()).copied()
}

#[test]
fn each_side_of_a_diagram_is_its_own_state() {
    fn moves_between_threads<T: Send>() {}
    moves_between_threads::<DiagramSides>();
    let Placed { mut s, customer, diagram, first, .. } = placed();
    let before = state(&s);
    run(&mut s, "er.entity.rename", json!({ "entity": customer, "name": "client" }));
    let after = state(&s);
    let name_on = |side: &DiagramSide| archforge_core::name_of(&side.store, side.store.by_uuid(Uuid::parse(&customer).unwrap()).unwrap());
    for id in [&first, &diagram] {
        let seen = drawn(&before, &after, id);
        assert_eq!((seen.id.to_string(), seen.name.as_deref()), (diagram.clone(), Some("Billing")));
        assert_eq!(seen.path, ["Commerce"]);
        assert_eq!((name_on(seen.before.as_ref().unwrap()), name_on(seen.after.as_ref().unwrap())), ("customer".into(), "client".into()));
        assert_eq!(seen.after.as_ref().unwrap().grid.len().0, 2, "both boxes");
    }
    assert!(
        diagram_sides(&archforge_notations::NOTATIONS, &before, &after, Uuid::parse(&customer).unwrap(), |_| {}).unwrap().is_none(),
        "a model element"
    );
    assert!(diagram_sides(&archforge_notations::NOTATIONS, &before, &after, Uuid([7; 16]), |_| {}).unwrap().is_none(), "an unknown id");
}

#[test]
fn a_packages_card_stays_under_a_class_over_it_on_both_sides() {
    let (mut s, ..) = project();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "shop" }));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "inner", "parent": shop }));
    let order = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": "shop" }));
    let class = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": order, "x": 40, "y": 40 }));
    run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": inner, "x": 0, "y": 0, "width": 400, "height": 300 }));
    let before = state(&s);
    run(&mut s, "uml.class.rename", json!({ "class": order, "name": "Purchase" }));
    let seen = drawn(&before, &state(&s), &diagram);
    for side in [seen.before.as_ref().unwrap(), seen.after.as_ref().unwrap()] {
        let class = side.store.by_uuid(Uuid::parse(&class).unwrap()).unwrap();
        assert_eq!(side.grid.hit(100.0, 100.0), Some(archforge_diagram::Hit::Node(class)), "the class takes the press over the package");
    }
}

#[test]
fn each_side_lays_the_larger_of_two_boundaries_behind_by_its_own_sizes() {
    let (mut s, ..) = project();
    let shop = run(&mut s, "uml.package.add", json!({ "name": "shop" }));
    let [till, desk] = ["Till", "Desk"].map(|name| run(&mut s, "uml.class.add", json!({ "package": shop, "name": name })));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": shop, "name": "Paying" }));
    let [till, desk] = [(till, 300), (desk, 500)].map(|(element, size)| {
        run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": element, "x": 0, "y": 0, "width": size, "height": size }))
    });
    let before = state(&s);
    run(&mut s, "diagram.resize", json!({ "node": till, "width": 700, "height": 700 }));
    let seen = drawn(&before, &state(&s), &diagram);
    for (side, upper) in [(seen.before.as_ref().unwrap(), &till), (seen.after.as_ref().unwrap(), &desk)] {
        let upper = side.store.by_uuid(Uuid::parse(upper).unwrap()).unwrap();
        assert_eq!(side.grid.hit(200.0, 200.0), Some(archforge_diagram::Hit::Node(upper)));
        assert_eq!(side.grid.nodes().last().unwrap().0, upper, "and is drawn last");
    }
}

#[test]
fn a_diagram_on_one_side_has_an_absent_side() {
    let Placed { mut s, diagram, .. } = placed();
    let with = state(&s);
    run(&mut s, "diagram.remove", json!({ "diagram": diagram }));
    let without = state(&s);
    let gone = drawn(&with, &without, &diagram);
    assert!(gone.before.is_some() && gone.after.is_none());
    assert_eq!((gone.name.as_deref(), gone.apart.diagram), (Some("Billing"), Some(ChangeKind::Removed)));
    let came = drawn(&without, &with, &diagram);
    assert!(came.before.is_none() && came.after.is_some());
    assert_eq!((came.name.as_deref(), came.apart.diagram), (Some("Billing"), Some(ChangeKind::Added)));
    assert_eq!(drawn(&with, &with, &diagram).apart.diagram, None, "on both sides");
}

#[test]
fn boxes_are_marked_by_their_own_change_and_by_what_they_show() {
    let Placed { mut s, diagram, first, second, .. } = placed();
    let before = state(&s);
    run(&mut s, "diagram.move", json!({ "nodes": [first], "dx": 40, "dy": 40 }));
    let seen = drawn(&before, &state(&s), &diagram);
    assert_eq!((mark(&seen, &first), mark(&seen, &second)), (Some(ChangeKind::Changed), None), "moved, and left alone");

    let Placed { mut s, shop, customer, diagram, .. } = placed();
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Other" }));
    let elsewhere = run(&mut s, "diagram.place", json!({ "diagram": other, "element": customer, "x": 0, "y": 0 }));
    let before = state(&s);
    run(&mut s, "diagram.move", json!({ "nodes": [elsewhere], "dx": 40, "dy": 40 }));
    assert_eq!(drawn(&before, &state(&s), &diagram).marks, Default::default(), "a box on another diagram");

    let Placed { mut s, customer, diagram, first, second, .. } = placed();
    let before = state(&s);
    run(&mut s, "er.entity.rename", json!({ "entity": customer, "name": "client" }));
    let seen = drawn(&before, &state(&s), &diagram);
    assert_eq!((mark(&seen, &first), mark(&seen, &second)), (Some(ChangeKind::Changed), None), "what it shows renamed");

    let Placed { mut s, diagram, first, second, .. } = placed();
    let before = state(&s);
    run(&mut s, "diagram.unplace", json!({ "nodes": [first] }));
    let after = state(&s);
    let seen = drawn(&before, &after, &diagram);
    assert_eq!((mark(&seen, &first), mark(&seen, &second)), (Some(ChangeKind::Removed), None));
    assert_eq!(mark(&drawn(&after, &before, &diagram), &first), Some(ChangeKind::Added));
}

#[test]
fn a_member_on_one_side_marks_the_box_that_lists_it() {
    let Placed { mut s, customer, diagram, first, second, .. } = placed();
    let before = state(&s);
    run(&mut s, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
    let after = state(&s);
    for (one, other) in [(&before, &after), (&after, &before)] {
        let seen = drawn(one, other, &diagram);
        assert_eq!((mark(&seen, &first), mark(&seen, &second)), (Some(ChangeKind::Changed), None));
    }
    let Placed { mut s, shop, diagram, .. } = placed();
    let before = state(&s);
    run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "unplaced" }));
    assert_eq!(drawn(&before, &state(&s), &diagram).marks, Default::default(), "a neighbour no box draws");
}

#[test]
fn a_box_moved_between_diagrams_is_removed_from_one_and_added_to_the_other() {
    let Placed { mut s, shop, diagram, first, second, .. } = placed();
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Other" }));
    let before = state(&s);
    let mut after = before.clone();
    let (from, to, moved) = (Uuid::parse(&diagram).unwrap(), Uuid::parse(&other).unwrap(), Uuid::parse(&second).unwrap());
    let row = after.junctions.iter_mut().flatten().find(|r| r.0 == from && matches!(r.2, Cell::Id(id) if id == moved)).unwrap();
    (row.0, row.1) = (to, 0);
    assert!(!differences(&before, &after).iter().any(|d| d.id == moved), "its own row is the same");
    let left = drawn(&before, &after, &diagram);
    assert_eq!((mark(&left, &second), mark(&left, &first)), (Some(ChangeKind::Removed), None));
    assert_eq!(mark(&drawn(&before, &after, &other), &second), Some(ChangeKind::Added));
}

#[test]
fn a_nested_box_is_marked_on_its_own() {
    let Placed { mut s, diagram, first, .. } = placed();
    let nested = run(&mut s, "diagram.note", json!({ "diagram": diagram, "text": "check", "parent": first, "x": 10, "y": 10 }));
    let before = state(&s);
    run(&mut s, "diagram.resize", json!({ "node": nested, "width": 100, "height": 60 }));
    let seen = drawn(&before, &state(&s), &diagram);
    assert_eq!((mark(&seen, &nested), mark(&seen, &first)), (Some(ChangeKind::Changed), None));
}

#[test]
fn only_what_a_box_lists_marks_it() {
    let (mut s, shop, order, _) = uml_project();
    let item = run(&mut s, "uml.class.add", json!({ "package": shop, "name": "Item" }));
    let pay = run(&mut s, "uml.operation.add", json!({ "class": order, "name": "pay", "parameters": [{ "name": "sum" }] }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": "Orders" }));
    let card = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": order, "x": 0, "y": 0 }));
    let before = state(&s);
    run(&mut s, "uml.generalization.add", json!({ "specific": order, "general": item }));
    let related = state(&s);
    let found = differences(&before, &related);
    assert!(found.iter().any(|d| d.class == archforge_uml::GENERALIZATION), "the class owns something new: {found:?}");
    assert_eq!(mark(&drawn(&before, &related, &diagram), &card), None);
    run(&mut s, "uml.operation.set", json!({ "operation": pay, "name": "pay", "parameters": [{ "name": "amount" }] }));
    assert_eq!(mark(&drawn(&related, &state(&s), &diagram), &card), Some(ChangeKind::Changed));
}

#[test]
fn lines_are_marked_like_boxes() {
    let Placed { mut s, customer, invoice, diagram, first, second, .. } = placed();
    let relationship = run(&mut s, "er.relationship.add", json!({ "from": customer, "to": invoice }));
    let before = state(&s);
    let line = run(&mut s, "diagram.connect", json!({ "diagram": diagram, "element": relationship, "source": first, "target": second }));
    let connected = state(&s);
    assert_eq!(told_card(&connected, &line), (Some("customer → invoice".into()), true), "a line goes by what it shows");
    assert_eq!(mark(&drawn(&before, &connected, &diagram), &line), Some(ChangeKind::Added));
    run(&mut s, "diagram.route", json!({ "edge": line, "points": [{ "x": 200, "y": 300 }] }));
    let seen = drawn(&connected, &state(&s), &diagram);
    assert_eq!((mark(&seen, &line), mark(&seen, &first)), (Some(ChangeKind::Changed), None), "the bend is the line's");
    run(&mut s, "diagram.style", json!({ "ids": [line], "fill": "#112233" }));
    let styled = state(&s);
    run(&mut s, "diagram.style", json!({ "ids": [line], "fill": "#445566" }));
    assert_eq!(mark(&drawn(&styled, &state(&s), &diagram), &line), Some(ChangeKind::Changed), "its look is a part of it");
    let restyled = state(&s);
    run(&mut s, "diagram.label", json!({ "edge": line, "kind": "name", "dx": 9 }));
    assert_eq!(mark(&drawn(&restyled, &state(&s), &diagram), &line), Some(ChangeKind::Changed), "so is its label");
    let labelled = state(&s);
    run(&mut s, "er.entity.rename", json!({ "entity": invoice, "name": "bill" }));
    let shown = sides(&labelled, &state(&s), &line);
    assert_eq!(shown.after.as_ref().unwrap().name.as_deref(), Some("customer → bill"));
    assert!(!shown.after.as_ref().unwrap().renamed_from(shown.before.as_ref().unwrap()), "words it shows aren't its name");
}

#[test]
fn a_repair_marks_nothing() {
    let Placed { mut s, diagram, first, .. } = placed();
    let before = state(&s);
    run(&mut s, "diagram.resize", json!({ "node": first, "width": 100, "height": 200 }));
    let after = state(&s);
    let fit = |st: &mut Store| {
        let nodes: Vec<_> = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::NODE)).collect();
        for n in nodes {
            st.set(n, archforge_diagram::node::HEIGHT, Value::Real(200.0)).unwrap();
            st.set(n, archforge_diagram::node::WIDTH, Value::Real(100.0)).unwrap();
        }
    };
    assert_eq!(mark(&drawn(&before, &after, &diagram), &first), Some(ChangeKind::Changed), "without the repair it differs");
    let seen = diagram_sides(&archforge_notations::NOTATIONS, &before, &after, Uuid::parse(&diagram).unwrap(), fit).unwrap().unwrap();
    assert_eq!(seen.marks, Default::default());
}

fn apart(seen: &Apart) -> (Vec<(&str, ChangeKind)>, Vec<(&str, Placing, bool)>, bool) {
    let model = seen.model.iter().map(|m| (m.name.as_deref().unwrap_or_default(), m.kind)).collect();
    let layout = seen.layout.iter().map(|l| (l.name.as_deref().unwrap_or_default(), l.kind, l.line)).collect();
    (model, layout, seen.itself)
}

#[test]
fn model_and_layout_changes_are_kept_apart() {
    let Placed { mut s, shop, customer, invoice, diagram, first, second } = placed();
    let before = state(&s);
    run(&mut s, "er.entity.rename", json!({ "entity": customer, "name": "client" }));
    assert_eq!(apart(&drawn(&before, &state(&s), &diagram).apart), (vec![("client", ChangeKind::Changed)], vec![], false), "the model only");

    let renamed = state(&s);
    run(&mut s, "diagram.move", json!({ "nodes": [second], "dx": 40, "dy": 0 }));
    assert_eq!(apart(&drawn(&renamed, &state(&s), &diagram).apart), (vec![], vec![("invoice", Placing::Moved, false)], false), "the layout only");

    let moved = state(&s);
    let order = run(&mut s, "er.entity.add", json!({ "schema": shop, "name": "order" }));
    let ordered = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": order, "x": 0, "y": 400 }));
    run(&mut s, "diagram.unplace", json!({ "nodes": [first] }));
    let seen = drawn(&moved, &state(&s), &diagram);
    let both = (vec![("order", ChangeKind::Added)], vec![("client", Placing::TakenOff, false), ("order", Placing::Placed, false)], false);
    assert_eq!(apart(&seen.apart), both, "a box taken off leaves its element as it was");
    assert_eq!(apart(&drawn(&state(&s), &moved, &diagram).apart).0, [("order", ChangeKind::Removed)], "swapped");

    let relationship = run(&mut s, "er.relationship.add", json!({ "from": order, "to": invoice }));
    let line = run(&mut s, "diagram.connect", json!({ "diagram": diagram, "element": relationship, "source": ordered, "target": second }));
    let connected = state(&s);
    run(&mut s, "diagram.route", json!({ "edge": line, "points": [{ "x": 200, "y": 300 }] }));
    run(&mut s, "diagram.rename", json!({ "diagram": diagram, "name": "Invoices" }));
    let seen = drawn(&connected, &state(&s), &diagram);
    let (model, layout, itself) = apart(&seen.apart);
    assert_eq!((model, layout.len(), layout[0].1, layout[0].2, itself), (vec![], 1, Placing::Changed, true, true), "rerouted and renamed");
}

struct Owned {
    s: Session,
    sales: String,
    orders: String,
    billing: String,
    sales_d: String,
    billing_d: String,
}

fn owned() -> Owned {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let mut diagram =
        |of: &str, name: &str| run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name }));
    let (sales_d, billing_d) = (diagram(&sales, "Sales"), diagram(&billing, "Billing"));
    run(&mut s, "diagram.place", json!({ "diagram": sales_d, "element": orders, "x": 40, "y": 60 }));
    Owned { s, sales, orders, billing, sales_d, billing_d }
}

fn areas(found: &[Difference]) -> Vec<(String, Area, ChangeKind)> {
    found.iter().map(|d| (d.id.to_string(), d.area, d.kind)).collect()
}

#[test]
fn a_package_move_is_a_model_change_of_its_owners_alone() {
    let Owned { mut s, sales, orders, billing, sales_d, billing_d } = owned();
    let before = state(&s);
    run(&mut s, "uml.package.move", json!({ "package": orders, "to": billing }));
    let moved = state(&s);
    let found = differences(&before, &moved);
    assert_eq!(areas(&found), [(sales.clone(), Area::Model, ChangeKind::Changed), (billing.clone(), Area::Model, ChangeKind::Changed)]);
    assert_eq!(told(about(&found, &billing)), (ChangeKind::Changed, Some("Billing"), vec!["Commerce", "Commerce"]));
    let owner = |of: &[CardList]| lists(of).last().unwrap().1.clone();
    let card = sides(&before, &moved, &orders);
    assert_eq!(
        (owner(&card.lists.before), owner(&card.lists.after)),
        (vec![(said("Sales"), Some(ChangeKind::Changed))], vec![(said("Billing"), Some(ChangeKind::Changed))])
    );
    let held = |of: &[CardList]| lists(of).into_iter().find(|l| l.0 == ListKind::Members).map(|l| l.1).unwrap_or_default();
    assert_eq!(held(&sides(&before, &moved, &sales).lists.before), [(said("Orders"), Some(ChangeKind::Removed))]);
    assert_eq!(held(&sides(&before, &moved, &billing).lists.after), [(said("Orders"), Some(ChangeKind::Added))]);
    for d in [&sales_d, &billing_d] {
        let seen = drawn(&before, &moved, d);
        assert_eq!((seen.marks, seen.apart), Default::default(), "{d} is drawn as it was");
    }
}

#[test]
fn a_later_placement_is_a_diagram_change_kept_apart_from_the_move() {
    let Owned { mut s, sales, orders, billing, sales_d, billing_d } = owned();
    let start = state(&s);
    run(&mut s, "uml.package.move", json!({ "package": orders, "to": billing }));
    let moved = state(&s);
    let node = run(&mut s, "diagram.place", json!({ "diagram": billing_d, "element": orders, "x": 300, "y": 40 }));
    let placed = state(&s);
    let found = differences(&moved, &placed);
    assert_eq!(areas(&found), [(node.clone(), Area::Diagram, ChangeKind::Added)]);
    assert_eq!(told(&found[0]), (ChangeKind::Added, Some("Orders"), vec!["Commerce", "Billing"]), "named by what it shows, on Billing's diagram");
    let on_billing = drawn(&moved, &placed, &billing_d);
    assert_eq!(apart(&on_billing.apart), (vec![], vec![("Orders", Placing::Placed, false)], false), "the layout alone");
    assert_eq!(drawn(&moved, &placed, &sales_d).marks, Default::default(), "Sales's diagram as it was");

    let both = differences(&start, &placed);
    let each = [(sales, Area::Model, ChangeKind::Changed), (billing, Area::Model, ChangeKind::Changed), (node, Area::Diagram, ChangeKind::Added)];
    assert_eq!(areas(&both), each, "the move's two owners and the box, each in its own area");
    let on_billing = drawn(&start, &placed, &billing_d);
    assert_eq!(apart(&on_billing.apart), (vec![], vec![("Orders", Placing::Placed, false)], false), "the move isn't drawn");
    assert_eq!(drawn(&start, &placed, &sales_d).marks, Default::default());
}

struct Mixed {
    s: Session,
    orders: String,
    order: String,
    dependency: String,
    diagram: String,
    package_box: String,
    class_box: String,
    line: String,
}

fn mixed() -> (Rows, Mixed) {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": orders }));
    let model = state(&s);
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let package_box = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": orders, "x": 400, "y": 40 }));
    let class_box = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": order, "x": 40, "y": 40 }));
    let line = run(&mut s, "diagram.connect", json!({ "diagram": diagram, "element": dependency, "source": class_box, "target": package_box }));
    (model, Mixed { s, orders, order, dependency, diagram, package_box, class_box, line })
}

#[test]
fn a_mixed_structure_diagram_is_compared_in_the_diagram_area() {
    let (model, Mixed { s, orders, order, dependency, diagram, package_box, class_box, line }) = mixed();
    let drawn_rows = state(&s);
    let found = differences(&model, &drawn_rows);
    let in_diagrams: Vec<(String, Area, ChangeKind)> = areas(&found).into_iter().filter(|(_, area, _)| *area == Area::Diagram).collect();
    let st = s.doc();
    let look = st.uuid(st.get(st.by_uuid(uuid(&diagram)).unwrap(), archforge_diagram::diagram::STYLE).unwrap().as_ref().unwrap()).unwrap();
    let expected = [&diagram, &look.to_string(), &package_box, &class_box, &line].map(|id| (id.clone(), Area::Diagram, ChangeKind::Added));
    assert_eq!(in_diagrams, expected, "the diagram, its look, its two boxes and its line, added");
    let in_model: Vec<(ClassId, Area, ChangeKind)> = found.iter().filter(|d| d.area != Area::Diagram).map(|d| (d.class, d.area, d.kind)).collect();
    assert_eq!(in_model, [(archforge_diagram::DEFAULT_DIAGRAM_BINDING, Area::Model, ChangeKind::Added)], "no element changed");
    assert!(!found.iter().any(|d| [&orders, &order, &dependency].contains(&&d.id.to_string())), "{found:?}");
    let seen = drawn(&model, &drawn_rows, &package_box);
    assert_eq!((seen.id.to_string(), seen.name.as_deref()), (diagram.clone(), Some("Sales")));
    assert!(seen.before.is_none() && seen.after.is_some());
    assert_eq!(seen.apart.diagram, Some(ChangeKind::Added));
    let mut layout = apart(&seen.apart).1;
    layout.sort_by_key(|l| l.0);
    assert_eq!(layout, [("Order", Placing::Placed, false), ("Order → Orders", Placing::Placed, true), ("Orders", Placing::Placed, false)]);
    assert!(seen.apart.model.is_empty(), "the model it draws is as it was");
    assert_eq!([&package_box, &class_box, &line].map(|id| mark(&seen, id)), [Some(ChangeKind::Added); 3]);
}

#[test]
fn a_historical_revision_of_a_mixed_diagram_stays_isolated_from_the_project() {
    let (_, Mixed { mut s, orders, order, dependency, diagram, package_box, class_box, line }) = mixed();
    let then = state(&s);
    let mut revision = archforge_notations::NOTATIONS.session_from_rows(&then, ids()).unwrap();
    assert_eq!(state(&revision), then, "the revision as it was saved");
    run(&mut s, "uml.class.rename", json!({ "class": order, "name": "Purchase" }));
    run(&mut s, "diagram.unplace", json!({ "nodes": [package_box] }));
    let joined = |s: &Session| archforge_uml::figures::ends(s.doc(), s.doc().by_uuid(uuid(&dependency))?);
    let (client, supplier) = (s.doc().by_uuid(uuid(&order)).unwrap(), s.doc().by_uuid(uuid(&orders)).unwrap());
    assert_eq!(joined(&s), Some((client, supplier)), "taken off the diagram, Orders and the dependency on it stay in the model");
    assert!(s.doc().by_uuid(uuid(&line)).is_none_or(|e| !s.doc().is_alive(e)), "the line to its box is gone");
    run(&mut s, "diagram.move", json!({ "nodes": [class_box], "dx": 40, "dy": 0 }));
    let now = state(&s);
    assert_eq!(state(&revision), then, "the project's changes changed nothing in the revision");
    let reopened = archforge_notations::NOTATIONS.session_from_rows(&then, ids()).unwrap();
    assert_eq!(state(&reopened), then, "opened again, the revision as it was saved");
    assert_eq!(state(&s), now, "opening it changed nothing in the project");
    run(&mut revision, "diagram.move", json!({ "nodes": [class_box], "dx": 0, "dy": 80 }));
    assert_ne!(state(&revision), then);
    assert_eq!(state(&s), now, "changing the revision changed nothing in the project");
    let seen = drawn(&then, &now, &diagram);
    let name_on = |side: &DiagramSide| archforge_core::name_of(&side.store, side.store.by_uuid(uuid(&order)).unwrap());
    let boxes_on = |side: &DiagramSide| side.store.list(side.diagram, archforge_diagram::diagram::NODE).unwrap().len();
    let at_on = |side: &DiagramSide| {
        let n = side.store.by_uuid(uuid(&class_box)).unwrap();
        [archforge_diagram::node::X, archforge_diagram::node::Y].map(|p| side.store.get(n, p).unwrap())
    };
    let line_on =
        |side: &DiagramSide| side.store.by_uuid(uuid(&line)).and_then(|e| archforge_diagram::diagram_of(&side.store, e)) == Some(side.diagram);
    let (was, is) = (seen.before.as_ref().unwrap(), seen.after.as_ref().unwrap());
    let [x40, x80] = [Value::Real(40.0), Value::Real(80.0)];
    assert_eq!((at_on(was), at_on(is)), ([x40.clone(), x40.clone()], [x80, x40]), "the class box where each side has it");
    assert_eq!((name_on(was), boxes_on(was), line_on(was)), ("Order".to_string(), 2, true), "the revision's side");
    assert_eq!((name_on(is), boxes_on(is), line_on(is)), ("Purchase".to_string(), 1, false), "the project's side");
    let joined_on = |side: &DiagramSide| {
        let at = |id: &str| side.store.by_uuid(uuid(id));
        Some((archforge_uml::figures::ends(&side.store, at(&dependency)?), at(&order)?, at(&orders)?))
    };
    for side in [was, is] {
        let (ends, client, supplier) = joined_on(side).expect("Orders and the dependency on each side");
        assert_eq!(ends, Some((client, supplier)), "the dependency still from Order to Orders");
    }
    let marks = [&package_box, &class_box, &line].map(|id| mark(&seen, id));
    assert_eq!(marks, [Some(ChangeKind::Removed), Some(ChangeKind::Changed), Some(ChangeKind::Removed)], "the line went with the package's box");
    for _ in 0..3 {
        s.undo().unwrap();
    }
    assert_eq!(state(&s), then, "the project's history steps back to the revision");
}

struct Converting {
    s: Session,
    sales: String,
    shared: String,
    diagram: String,
    boxes: [String; 2],
}

fn converting() -> Converting {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let boxes = [(&sales, 0), (&shared, 400)].map(|(e, x)| run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": e, "x": x, "y": 0 })));
    Converting { s, sales, shared, diagram, boxes }
}

fn relate(s: &mut Session, kind: &str, (from, to): (&str, &str), visibility: &str) -> String {
    let at = s.token();
    let at = json!({ "history": at.history, "revision": at.revision });
    let (command, p) = match kind {
        "dependency" => ("uml.dependency.add", json!({ "client": from, "supplier": to })),
        "package_import" => (
            "uml.package-import.add",
            json!({ "importing_package": from, "imported_package": to, "visibility": visibility, "expected_revision": at }),
        ),
        _ => ("uml.package-merge.add", json!({ "receiving_package": from, "merged_package": to, "expected_revision": at })),
    };
    run(s, command, p)
}

fn convert(s: &mut Session, r: &str, target: &str, more: Json) -> String {
    let mut p = json!({ "relationship": r, "target_kind": target });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    p["token"] = s.execute("uml.relationship.convert.preview", &p).unwrap().value["token"].clone();
    run(s, "uml.relationship.convert.apply", p)
}

impl Converting {
    fn relate(&mut self, kind: &str, visibility: &str) -> String {
        relate(&mut self.s, kind, (&self.sales, &self.shared), visibility)
    }

    fn draw(&mut self, r: &str) -> String {
        let [from, to] = &self.boxes;
        run(&mut self.s, "diagram.connect", json!({ "diagram": self.diagram, "element": r, "source": from, "target": to }))
    }
}

fn in_the_model(found: &[Difference]) -> Vec<(String, ChangeKind, Option<&str>, Option<&Converted>)> {
    found.iter().filter(|d| d.area == Area::Model).map(|d| (d.id.to_string(), d.kind, d.name.as_deref(), d.converted.as_ref())).collect()
}

#[test]
fn each_conversion_is_one_change_saying_what_it_was_and_its_line_a_diagram_change() {
    use archforge_uml::{DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE, VisibilityKind, package_import};
    let by = |v: VisibilityKind| Some((package_import::VISIBILITY, v.index()));
    let (public, private) = (by(VisibilityKind::Public), by(VisibilityKind::Private));
    let to_import = |v: &str| json!({ "visibility": v });
    let cases = [
        (("dependency", DEPENDENCY, None), ("package_import", PACKAGE_IMPORT, public), to_import("public"), Some("«import»")),
        (("dependency", DEPENDENCY, None), ("package_merge", PACKAGE_MERGE, None), json!({}), Some("«merge»")),
        (("package_import", PACKAGE_IMPORT, private), ("dependency", DEPENDENCY, None), json!({}), None),
        (("package_import", PACKAGE_IMPORT, public), ("package_merge", PACKAGE_MERGE, None), json!({}), Some("«merge»")),
        (("package_merge", PACKAGE_MERGE, None), ("dependency", DEPENDENCY, None), json!({}), None),
        (("package_merge", PACKAGE_MERGE, None), ("package_import", PACKAGE_IMPORT, private), to_import("private"), Some("«access»")),
    ];
    for ((kind, class, worded_by), (target, now, now_worded_by), more, keyword) in cases {
        let mut c = converting();
        let original = c.relate(kind, if worded_by == private { "private" } else { "public" });
        let line = c.draw(&original);
        let before = state(&c.s);
        let became = convert(&mut c.s, &original, target, more);
        let after = state(&c.s);
        let found = differences(&before, &after);
        let was = Converted { from: uuid(&original), class, worded_by, now_worded_by, keyword: keyword.map(str::to_string) };
        assert_eq!(in_the_model(&found), [(became.clone(), ChangeKind::Changed, Some("Sales → Shared"), Some(&was))], "{kind} to {target}");
        assert_eq!(about(&found, &became).class, now, "{kind} to {target}");
        let drawing: Vec<_> = found.iter().filter(|d| d.area == Area::Diagram).map(|d| (d.id.to_string(), d.kind, d.name.as_deref())).collect();
        assert_eq!(drawing, [(line.clone(), ChangeKind::Changed, Some("Sales → Shared"))], "{kind} to {target}: the line kept");
        assert_eq!(apart(&drawn(&before, &after, &line).apart).1, [("Sales → Shared", Placing::Changed, true)], "{kind} to {target}");
    }
}

#[test]
fn a_survivor_reused_in_a_conversions_place_is_what_the_original_became() {
    use archforge_uml::commands::remove_elements;
    use archforge_uml::{comment, element};
    let mut c = converting();
    let dependency = c.relate("dependency", "");
    let import = c.relate("package_import", "public");
    let reverse = relate(&mut c.s, "package_import", (&c.shared.clone(), &c.sales.clone()), "public");
    let line = c.draw(&dependency);
    let before = state(&c.s);
    let at = |st: &Store, id: &str| st.by_uuid(uuid(id)).unwrap();
    let reused_by = |by: &str| {
        let (dependency, line, by) = (dependency.clone(), line.clone(), by.to_string());
        move |st: &mut Store| {
            let (d, i) = (at(st, &dependency), at(st, &by));
            st.set(at(st, &line), archforge_diagram::edge::ELEMENT, Value::Ref(i)).unwrap();
            remove_elements(st, &[d]).unwrap();
        }
    };
    let public = Some((archforge_uml::package_import::VISIBILITY, archforge_uml::VisibilityKind::Public.index()));
    let was = Converted {
        from: uuid(&dependency),
        class: archforge_uml::DEPENDENCY,
        worded_by: None,
        now_worded_by: public,
        keyword: Some("«import»".into()),
    };
    let found = differences(&before, &edited(&before, reused_by(&import)));
    assert_eq!(in_the_model(&found), [(import.clone(), ChangeKind::Changed, Some("Sales → Shared"), Some(&was))], "by the line taken over");
    assert_eq!(told(about(&found, &line)).0, ChangeKind::Changed, "its line a diagram change");
    let found = differences(&before, &edited(&before, reused_by(&reverse)));
    assert_eq!(in_the_model(&found), [(dependency.clone(), ChangeKind::Removed, Some("Sales → Shared"), None)], "the other way round");
    let described = edited(&before, |st| {
        st.destroy(at(st, &line)).unwrap();
        let note = st.create(archforge_uml::COMMENT).unwrap();
        st.set(note, comment::BODY, Value::str("Prices")).unwrap();
        st.push(at(st, &dependency), element::OWNED_COMMENT, Value::Ref(note)).unwrap();
    });
    let moved = edited(&described, |st| {
        let (d, i) = (at(st, &dependency), at(st, &import));
        let note = st.list(d, element::OWNED_COMMENT).unwrap()[0].as_ref().unwrap();
        st.remove_value(d, element::OWNED_COMMENT, &Value::Ref(note)).unwrap();
        st.push(i, element::OWNED_COMMENT, Value::Ref(note)).unwrap();
        remove_elements(st, &[d]).unwrap();
    });
    assert_eq!(in_the_model(&differences(&described, &moved)), [(import.clone(), ChangeKind::Changed, Some("Sales → Shared"), Some(&was))]);
    let removed = edited(&described, |st| {
        remove_elements(st, &[at(st, &dependency)]).unwrap();
    });
    let found = differences(&described, &removed);
    assert!(found.iter().all(|d| d.converted.is_none() && d.id != uuid(&import)), "{found:?}");
    assert_eq!(told(about(&found, &dependency)).0, ChangeKind::Removed);
}

#[test]
fn a_removed_and_an_added_relationship_that_are_no_conversion_stay_two_changes() {
    let cases: [&[(&str, bool)]; 4] =
        [&[("package_import", false)], &[("reversed", true)], &[("dependency", true)], &[("package_import", true), ("package_merge", true)]];
    for added in cases {
        let mut c = converting();
        let (sales, shared) = (c.sales.clone(), c.shared.clone());
        let billing = run(&mut c.s, "uml.package.add", json!({ "name": "Billing" }));
        let dependency = c.relate("dependency", "");
        let before = state(&c.s);
        run(&mut c.s, "element.remove", json!({ "ids": [dependency] }));
        let made: Vec<String> = added
            .iter()
            .map(|(kind, same)| match (*kind, same) {
                ("reversed", _) => relate(&mut c.s, "package_import", (&shared, &sales), "public"),
                (kind, true) => relate(&mut c.s, kind, (&sales, &shared), "public"),
                (kind, false) => relate(&mut c.s, kind, (&sales, &billing), "public"),
            })
            .collect();
        let found = differences(&before, &state(&c.s));
        assert!(found.iter().all(|d| d.converted.is_none()), "{added:?}: {found:?}");
        assert_eq!(told(about(&found, &dependency)).0, ChangeKind::Removed, "{added:?}");
        assert!(made.iter().all(|m| about(&found, m).kind == ChangeKind::Added), "{added:?}");
    }
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let [order, item] = ["Order", "Item"].map(|n| run(&mut s, "uml.class.add", json!({ "package": sales, "name": n })));
    let dependency = relate(&mut s, "dependency", (&order, &item), "");
    let before = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [dependency] }));
    let is_a = run(&mut s, "uml.generalization.add", json!({ "specific": order, "general": item }));
    let found = differences(&before, &state(&s));
    assert_eq!([&dependency, &is_a].map(|id| told(about(&found, id)).0), [ChangeKind::Removed, ChangeKind::Added], "{found:?}");
}

fn other_ids() -> Box<dyn FnMut() -> Uuid + Send> {
    let mut made = ids();
    Box::new(move || {
        let Uuid(mut bytes) = made();
        bytes[8] ^= 0x20;
        Uuid(bytes)
    })
}

#[test]
fn a_historical_revision_of_a_conversion_stays_isolated_from_the_project() {
    let mut c = converting();
    let dependency = c.relate("dependency", "");
    c.draw(&dependency);
    let then = state(&c.s);
    let mut revision = NOTATIONS.session_from_rows(&then, other_ids()).unwrap();
    let import = convert(&mut c.s, &dependency, "package_import", json!({ "visibility": "public" }));
    let now = state(&c.s);
    assert_eq!(state(&revision), then, "the project's conversion changed nothing in the revision");
    let merge = convert(&mut revision, &dependency, "package_merge", json!({}));
    assert_ne!(merge, import);
    assert_eq!(state(&c.s), now, "converting the revision changed nothing in the project");
    let from = |found: &[Difference]| in_the_model(found).into_iter().map(|m| (m.0, m.1, m.3.map(|w| w.from.to_string()))).collect::<Vec<_>>();
    assert_eq!(from(&differences(&then, &now)), [(import.clone(), ChangeKind::Changed, Some(dependency.clone()))], "the project's");
    assert_eq!(from(&differences(&then, &state(&revision))), [(merge, ChangeKind::Changed, Some(dependency.clone()))], "the revision's");
    c.s.undo().unwrap();
    assert_eq!(state(&c.s), then, "the project's history steps back to the revision");
}

#[test]
fn a_conversion_saved_and_opened_again_reads_back_as_applied() {
    for reuse in [false, true] {
        let mut c = converting();
        let dependency = c.relate("dependency", "");
        let survivor = reuse.then(|| c.relate("package_import", "public"));
        let line = c.draw(&dependency);
        let before = state(&c.s);
        let became = convert(&mut c.s, &dependency, "package_import", json!({ "visibility": "public" }));
        assert!(survivor.as_ref().is_none_or(|i| *i == became), "reused: {reuse}: the survivor is what it became");
        let saved = state(&c.s);
        let opened = NOTATIONS.session_from_rows(&saved, other_ids()).unwrap();
        assert!(state(&opened) == saved && !opened.is_dirty(), "reused: {reuse}: read back as saved");
        let st = opened.doc();
        let shows = st.get(st.by_uuid(uuid(&line)).unwrap(), archforge_diagram::edge::ELEMENT).unwrap();
        assert_eq!(shows, Value::Ref(st.by_uuid(uuid(&became)).unwrap()), "reused: {reuse}: the line shows it");
        assert!(st.by_uuid(uuid(&dependency)).is_none(), "reused: {reuse}: the dependency retired");
        let found = differences(&before, &state(&opened));
        let said: Vec<_> = in_the_model(&found).into_iter().map(|m| (m.0, m.1, m.3.map(|w| w.from.to_string()))).collect();
        assert_eq!(said, [(became, ChangeKind::Changed, Some(dependency))], "reused: {reuse}");
    }
}

#[test]
fn a_read_only_revision_previews_a_conversion_and_refuses_to_apply_it() {
    let mut c = converting();
    let dependency = c.relate("dependency", "");
    c.draw(&dependency);
    let then = state(&c.s);
    let mut p = json!({ "relationship": dependency, "target_kind": "package_merge" });
    let project = c.s.execute("uml.relationship.convert.preview", &p).unwrap().value;
    let mut earlier = NOTATIONS.session_from_rows(&then, other_ids()).unwrap();
    earlier.set_read_only(true).unwrap();
    let previewed = earlier.execute("uml.relationship.convert.preview", &p).unwrap().value;
    assert_eq!(previewed["token"]["digest"], project["token"]["digest"], "as the project previews it");
    p["token"] = previewed["token"].clone();
    let own = earlier.token();
    assert!(matches!(earlier.execute("uml.relationship.convert.apply", &p), Err(EngineError::ReadOnly)));
    assert!(state(&earlier) == then, "the revision as it was");
    assert_eq!((earlier.token(), earlier.can_undo(), earlier.can_redo()), (own, false, false), "and its history");
    earlier.set_read_only(false).unwrap();
    let applied = earlier.execute("uml.relationship.convert.apply", &p).unwrap().value;
    assert_eq!(applied["mapping"]["old"], json!(dependency), "the token not spent");
}

fn family() -> (Session, String, String) {
    let mut s = NOTATIONS.new_project_session("Commerce", ids()).unwrap();
    let family = run(&mut s, "uml.package.add", json!({ "name": "Family" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Person" }));
    (s, family, person)
}

fn object(s: &mut Session, package: &str, name: &str, classifiers: &[&str]) -> String {
    run(s, "uml.object.add", json!({ "package": package, "name": name, "classifiers": classifiers }))
}

#[test]
fn an_object_goes_by_its_header() {
    use archforge_uml::{SLOT, instance_specification};
    let (mut s, family, person) = family();
    let employee = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Employee" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    let node = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": person, "x": 0, "y": 0 }));
    let before = state(&s);
    let objects: Vec<(String, &str)> = [
        ("don", &[&person as &str] as &[&str], "don : Person"),
        ("jim", &[&person, &employee], "jim : Person, Employee"),
        ("", &[&person], ": Person"),
        ("", &[], ":"),
        ("rex", &[], "rex"),
    ]
    .into_iter()
    .map(|(name, of, header)| (object(&mut s, &family, name, of), header))
    .collect();
    let after = state(&s);
    let path = vec!["Commerce", "Commerce", "Family"];
    let added = differences(&before, &after);
    for (id, header) in &objects {
        assert_eq!(told(about(&added, id)), (ChangeKind::Added, Some(*header), path.clone()));
    }
    let don = &objects[0].0;
    let mut slot = String::new();
    let shown = edited(&after, |st| {
        let [don, node] = [don, &node].map(|id| st.by_uuid(uuid(id)).unwrap());
        let s = st.create(SLOT).unwrap();
        st.push(don, instance_specification::SLOT, Value::Ref(s)).unwrap();
        st.set(node, archforge_diagram::node::ELEMENT, Value::Ref(don)).unwrap();
        slot = st.uuid(s).unwrap().to_string();
    });
    let found = differences(&after, &shown);
    assert_eq!(told(about(&found, &slot)).2.last(), Some(&"don : Person"), "the path of what it contains");
    assert_eq!(told(about(&found, &node)).1, Some("don : Person"), "a box that shows it");
    run(&mut s, "element.remove", json!({ "ids": objects.iter().map(|o| &o.0).collect::<Vec<_>>() }));
    run(&mut s, "uml.class.rename", json!({ "class": person, "name": "Human" }));
    let removed = differences(&after, &state(&s));
    for (id, header) in &objects {
        assert_eq!(told(about(&removed, id)), (ChangeKind::Removed, Some(*header), path.clone()));
    }
}

#[test]
fn a_changed_slot_names_its_object_and_its_attribute() {
    let (mut s, family, person) = family();
    let age = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age" }));
    let don = object(&mut s, &family, "don", &[&person]);
    let mut step = |command: &str, values: Json| {
        let before = state(&s);
        let mut p = json!({ "object": don, "feature": age });
        if !values.is_null() {
            p["values"] = values;
        }
        run(&mut s, command, p);
        differences(&before, &state(&s))
    };
    let all = |found: &[Difference]| -> Vec<(ChangeKind, String, String)> {
        let mut all: Vec<_> = found
            .iter()
            .map(|d| {
                assert_eq!((d.area, &d.path[..3]), (Area::Model, &["Commerce", "Commerce", "Family"].map(String::from)[..]));
                (d.kind, d.name.clone().unwrap_or_default(), d.path[3..].join(" / "))
            })
            .collect();
        all.sort_by(|a, b| a.2.cmp(&b.2));
        all
    };
    let row = |kind, name: &str, path: &str| (kind, name.to_string(), path.to_string());
    let (added, changed, removed) = (ChangeKind::Added, ChangeKind::Changed, ChangeKind::Removed);
    let set = step("uml.slot.set", json!(["42"]));
    assert_eq!(all(&set), [row(added, "age = 42", "don : Person"), row(added, "42", "don : Person / age = 42")]);
    let again = step("uml.slot.set", json!(["43"]));
    assert_eq!(all(&again), [row(changed, "43", "don : Person / age = 43")]);
    assert_eq!(again[0].id, set.iter().find(|d| d.name.as_deref() == Some("42")).unwrap().id, "the same value");
    let null = step("uml.slot.set", json!([null]));
    let mut kinds: Vec<_> = null.iter().map(|d| (d.kind, d.path.last().unwrap().as_str())).collect();
    kinds.sort_by_key(|k| k.1);
    assert_eq!(kinds, [(removed, "age = 43"), (added, "age = null")]);
    assert!(null.iter().any(|d| d.kind == added && d.name.as_deref() == Some("null")), "a null value is not unnamed: {null:?}");
    let cleared = step("uml.slot.clear", Json::Null);
    assert_eq!(all(&cleared)[0], row(removed, "age = null", "don : Person"));
}

#[test]
fn a_value_naming_an_object_reads_as_that_object() {
    let (mut s, family, person) = family();
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "boss", "type": person }));
    let [don, jim, nameless] = ["don", "jim", ""].map(|name| object(&mut s, &family, name, &[&person]));
    let mut step = |command: &str, p: Json| -> Vec<(ChangeKind, String, String)> {
        let before = state(&s);
        run(&mut s, command, p);
        let found = differences(&before, &state(&s));
        let mut all: Vec<_> = found.iter().map(|d| (d.kind, d.name.clone().unwrap_or_default(), d.path[3..].join(" / "))).collect();
        all.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
        all
    };
    let set = |boss: &str| json!({ "object": don, "feature": "boss", "values": [boss] });
    let row = |kind, name: &str, path: &str| (kind, name.to_string(), path.to_string());
    let (added, changed, removed) = (ChangeKind::Added, ChangeKind::Changed, ChangeKind::Removed);
    let first = step("uml.slot.set", set("jim"));
    assert_eq!(first, [row(added, "boss = jim", "don : Person"), row(added, "jim", "don : Person / boss = jim")]);
    let another = step("uml.slot.set", set(&nameless));
    assert_eq!(another, [row(changed, ": Person", "don : Person / boss = : Person")]);
    let gone = step("element.remove", json!({ "ids": [nameless] }));
    let value = row(removed, ": Person", "don : Person / boss = : Person");
    assert_eq!(gone, [row(removed, ": Person", ""), row(removed, "boss = : Person", "don : Person"), value]);
    step("uml.slot.set", set("jim"));
    let gone = step("element.remove", json!({ "ids": [jim] }));
    let value = row(removed, "jim", "don : Person / boss = jim");
    assert_eq!(gone, [row(removed, "jim : Person", ""), row(removed, "boss = jim", "don : Person"), value]);
}

#[test]
fn an_object_placed_is_a_layout_change_named_by_its_header() {
    let (mut s, family, person) = family();
    let don = object(&mut s, &family, "don", &[&person]);
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    let before = state(&s);
    let node = run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": don, "x": 0, "y": 0 }));
    let found = differences(&before, &state(&s));
    let told: Vec<_> = found.iter().map(|d| (d.id.to_string(), d.area, d.kind, d.name.as_deref())).collect();
    assert_eq!(told, [(node, Area::Diagram, ChangeKind::Added, Some("don : Person"))]);
}

#[test]
fn an_object_is_renamed_by_its_own_name_alone() {
    let (mut s, family, person) = family();
    let employee = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Employee" }));
    let don = object(&mut s, &family, "don", &[&person]);
    let steps = [
        ("uml.object.rename", json!({ "object": don, "name": "donald" }), ["don : Person", "donald : Person"], true, Some(ChangeKind::Changed)),
        ("uml.class.rename", json!({ "class": person, "name": "Human" }), ["donald : Person", "donald : Human"], false, None),
        (
            "uml.object.set",
            json!({ "object": don, "classifiers": [employee] }),
            ["donald : Human", "donald : Employee"],
            false,
            Some(ChangeKind::Changed),
        ),
        ("uml.object.rename", json!({ "object": don, "name": "" }), ["donald : Employee", ": Employee"], true, Some(ChangeKind::Changed)),
    ];
    for (command, params, headers, renamed, mark) in steps {
        let before = state(&s);
        run(&mut s, command, params);
        let after = state(&s);
        let seen = sides(&before, &after, &don);
        let (was, is) = (seen.before.unwrap(), seen.after.unwrap());
        assert_eq!([was.name.as_deref(), is.name.as_deref()], headers.map(Some), "{command}");
        assert_eq!(is.renamed_from(&was), renamed, "{command} to {}", headers[1]);
        let package = sides(&before, &after, &family);
        let row = |of: &[CardList]| of.iter().flat_map(|l| &l.rows).find(|r| r.id == uuid(&don)).map(|r| (r.name.clone(), r.change));
        let expected = headers.map(|header| Some((Named::Made(header.to_string()), mark)));
        assert_eq!([row(&package.lists.before), row(&package.lists.after)], expected, "{command} to {}", headers[1]);
        assert_eq!(package.lists.member_changes, 1, "{command}: the object or the class, never both");
    }
}

struct Linked {
    s: Session,
    family: String,
    person: String,
    parenthood: String,
    don: String,
    jim: String,
    sue: String,
}

fn linked() -> Linked {
    let (mut s, family, person) = family();
    let parenthood = run(&mut s, "uml.association.add", json!({ "from": person, "to": person, "name": "parenthood" }));
    for (end, role) in [(0, "father"), (1, "son")] {
        run(&mut s, "uml.association.set-end", json!({ "association": parenthood, "end": end, "role": role }));
    }
    let [don, jim, sue] = ["don", "jim", "sue"].map(|name| object(&mut s, &family, name, &[&person]));
    Linked { s, family, person, parenthood, don, jim, sue }
}

fn link(s: &mut Session, association: &str, ends: &[&str]) -> String {
    run(s, "uml.link.add", json!({ "association": association, "ends": ends }))
}

#[test]
fn a_link_added_reconnected_or_removed_is_one_difference() {
    let Linked { mut s, parenthood, don, jim, sue, .. } = linked();
    let without = state(&s);
    let fathers = link(&mut s, &parenthood, &[&don, &jim]);
    let added = state(&s);
    run(&mut s, "uml.link.reconnect", json!({ "link": fathers, "end": 0, "object": sue }));
    let reconnected = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [fathers] }));
    let steps = [
        (&without, &added, ChangeKind::Added, "don —father/son— jim"),
        (&added, &reconnected, ChangeKind::Changed, "sue —father/son— jim"),
        (&reconnected, &state(&s), ChangeKind::Removed, "sue —father/son— jim"),
    ];
    for (before, after, kind, name) in steps {
        let found = differences(before, after);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(told(about(&found, &fathers)), (kind, Some(name), vec!["Commerce", "Commerce", "Family"]));
    }
}

#[test]
fn a_link_object_and_its_values_are_one_difference() {
    let Linked { mut s, person, don, jim, sue, .. } = linked();
    let mentoring = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": person, "name": "Mentoring" }));
    for (end, role) in [(0, "mentor"), (1, "pupil")] {
        run(&mut s, "uml.association.set-end", json!({ "association": mentoring, "end": end, "role": role }));
    }
    run(&mut s, "uml.attribute.add", json!({ "class": mentoring, "name": "since", "type": "Integer" }));
    let without = state(&s);
    let mentors = link(&mut s, &mentoring, &[&don, &jim]);
    run(&mut s, "uml.slot.set", json!({ "object": mentors, "feature": "since", "values": ["2020"] }));
    let added = state(&s);
    run(&mut s, "uml.slot.set", json!({ "object": mentors, "feature": "since", "values": ["2021"] }));
    let valued = state(&s);
    let st = s.doc();
    let pupil = st.uuid(archforge_uml::nary::ends(st, st.by_uuid(uuid(&mentoring)).unwrap())[1]).unwrap().to_string();
    run(&mut s, "uml.slot.set", json!({ "object": mentors, "feature": pupil, "values": [sue] }));
    let moved = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [mentors] }));
    let steps = [
        (&without, &added, ChangeKind::Added, "don —mentor/pupil— jim"),
        (&added, &valued, ChangeKind::Changed, "don —mentor/pupil— jim"),
        (&valued, &moved, ChangeKind::Changed, "don —mentor/pupil— sue"),
        (&moved, &state(&s), ChangeKind::Removed, "don —mentor/pupil— sue"),
    ];
    for (before, after, kind, name) in steps {
        assert_eq!(in_the_model(&differences(before, after)), [(mentors.clone(), kind, Some(name), None)]);
    }
}

#[test]
fn a_links_difference_is_named_by_its_ends() {
    let Linked { mut s, family, person, parenthood, don, jim, sue } = linked();
    let dog = run(&mut s, "uml.class.add", json!({ "package": family, "name": "Dog" }));
    let walk = run(&mut s, "uml.association.add-nary", json!({ "classes": [person, person, dog], "name": "walk" }));
    let (nobody, rex) = (object(&mut s, &family, "", &[&person]), object(&mut s, &family, "rex", &[&dog]));
    let before = state(&s);
    let fathers = link(&mut s, &parenthood, &[&don, &nobody]);
    let walks = link(&mut s, &walk, &[&don, &jim, &rex]);
    let after = state(&s);
    assert_eq!(
        in_the_model(&differences(&before, &after)),
        [
            (fathers.clone(), ChangeKind::Added, Some("don —father/son— : Person"), None),
            (walks.clone(), ChangeKind::Added, Some("walk(don, jim, rex)"), None)
        ]
    );
    run(&mut s, "uml.link.reconnect", json!({ "link": walks, "end": 1, "object": sue }));
    let moved = state(&s);
    assert_eq!(in_the_model(&differences(&after, &moved)), [(walks, ChangeKind::Changed, Some("walk(don, sue, rex)"), None)]);
    run(&mut s, "uml.object.rename", json!({ "object": rex, "name": "max" }));
    let renamed = state(&s);
    assert_eq!(in_the_model(&differences(&moved, &renamed)), [(rex, ChangeKind::Changed, Some("max : Dog"), None)]);
    run(&mut s, "element.remove", json!({ "ids": [nobody] }));
    assert_eq!(
        in_the_model(&differences(&renamed, &state(&s))),
        [(nobody, ChangeKind::Removed, Some(": Person"), None), (fathers.clone(), ChangeKind::Removed, Some("don —father/son— : Person"), None)]
    );
    let name =
        |name: &str| edited(&after, |st| st.set(st.by_uuid(uuid(&fathers)).unwrap(), archforge_uml::named_element::NAME, Value::str(name)).unwrap());
    let (first, second) = (name("first"), name("second"));
    let words = "don —father/son— : Person";
    assert_eq!(in_the_model(&differences(&first, &second)), [(fathers.clone(), ChangeKind::Changed, Some(words), None)]);
    let seen = sides(&first, &second, &fathers);
    assert!(!seen.after.unwrap().renamed_from(&seen.before.unwrap()), "a name nothing shows");
}

#[test]
fn a_data_value_set_edited_or_cleared_is_one_difference_of_its_slot() {
    let (mut s, family, person) = family();
    let geo = run(&mut s, "uml.data-type.add", json!({ "package": family, "name": "Geo" }));
    run(&mut s, "uml.attribute.add", json!({ "class": geo, "name": "lat", "type": "Real" }));
    let address = run(&mut s, "uml.data-type.add", json!({ "package": family, "name": "Address" }));
    run(&mut s, "uml.attribute.add", json!({ "class": address, "name": "street", "type": "String" }));
    run(&mut s, "uml.attribute.add", json!({ "class": address, "name": "geo", "type": geo, "multiplicity": "0..1" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "address", "type": address }));
    let ann = object(&mut s, &family, "ann", &[&person]);
    let without = state(&s);
    let given = json!([{ "fields": { "street": "1 Main St", "geo": { "fields": { "lat": "1.5" } } } }]);
    let out = s.execute("uml.slot.set", &json!({ "object": ann, "feature": "address", "values": given })).unwrap().value;
    let (slot, n) = (out["slot"].as_str().unwrap().to_string(), out["values"][0]["id"].as_str().unwrap().to_string());
    let set = state(&s);
    run(&mut s, "uml.slot.set", json!({ "object": n, "feature": "street", "values": ["2 Elm St"] }));
    let edited = state(&s);
    run(&mut s, "uml.slot.clear", json!({ "object": ann, "feature": "address" }));
    let steps = [
        (&without, &set, ChangeKind::Added, "address = (street = \"1 Main St\", geo = (lat = 1.5))"),
        (&set, &edited, ChangeKind::Changed, "address = (street = \"2 Elm St\", geo = (lat = 1.5))"),
        (&edited, &state(&s), ChangeKind::Removed, "address = (street = \"2 Elm St\", geo = (lat = 1.5))"),
    ];
    for (before, after, kind, name) in steps {
        let found = differences(before, after);
        assert_eq!(in_the_model(&found), [(slot.clone(), kind, Some(name), None)], "{kind:?}");
    }
}

#[test]
fn an_opened_link_marks_the_end_that_changed() {
    let Linked { mut s, family, parenthood, don, jim, sue, .. } = linked();
    let without = state(&s);
    let fathers = link(&mut s, &parenthood, &[&don, &jim]);
    let before = state(&s);
    run(&mut s, "uml.link.reconnect", json!({ "link": fathers, "end": 0, "object": sue }));
    let after = state(&s);
    let seen = sides(&before, &after, &fathers);
    let names = [&seen.before, &seen.after].map(|card| card.as_ref().unwrap().name.as_deref());
    assert_eq!(names, [Some("don —father/son— jim"), Some("sue —father/son— jim")]);
    assert!(!seen.after.as_ref().unwrap().renamed_from(seen.before.as_ref().unwrap()), "reconnected, not renamed");
    let changed = |text: &str| (Named::Made(text.to_string()), Some(ChangeKind::Changed));
    assert_eq!(lists(&seen.lists.before)[0], (ListKind::Members, vec![changed("father = don"), made("son = jim")]));
    assert_eq!(lists(&seen.lists.after)[0], (ListKind::Members, vec![changed("father = sue"), made("son = jim")]));
    assert_eq!(seen.lists.member_changes, 1);
    let package = sides(&before, &after, &family);
    assert!(rows_of(&package, ListKind::Members).contains(&changed("sue —father/son— jim")), "{package:?}");
    assert_eq!(package.lists.member_changes, 1);

    let st = s.doc();
    let father = archforge_uml::nary::ends(st, st.by_uuid(uuid(&parenthood)).unwrap())[0];
    for end in [&don, &st.uuid(father).unwrap().to_string()] {
        assert!(related(&without, &before, end).contains(&uuid(&fathers)), "{end}");
    }
}

#[test]
fn a_drawn_link_is_one_change_of_the_model_and_one_line() {
    let Linked { mut s, family, parenthood, don, jim, sue, .. } = linked();
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    let nodes = [&don, &jim, &sue].map(|o| {
        run(
            &mut s,
            "diagram.place",
            json!({ "diagram": diagram, "element": o, "x": if *o == don { 0 } else { 400 }, "y": if *o == sue { 300 } else { 0 } }),
        )
    });
    let without = state(&s);
    let fathers = link(&mut s, &parenthood, &[&don, &jim]);
    let line = run(&mut s, "diagram.connect", json!({ "diagram": diagram, "element": fathers, "source": nodes[0], "target": nodes[1] }));
    let with = state(&s);
    let words = "don —father/son— jim";
    let listed: Vec<_> = differences(&without, &with).iter().map(|d| (d.id.to_string(), d.area, d.name.clone())).collect();
    let mut expected = [(fathers.clone(), Area::Model, Some(words.to_string())), (line.clone(), Area::Diagram, Some(words.to_string()))];
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(listed, expected);
    let seen = drawn(&without, &with, &diagram);
    assert_eq!(apart(&seen.apart), (vec![(words, ChangeKind::Added)], vec![(words, Placing::Placed, true)], false));
    run(&mut s, "uml.link.reconnect", json!({ "link": fathers, "end": 1, "object": sue }));
    let moved = state(&s);
    let seen = drawn(&with, &moved, &diagram);
    let words = "don —father/son— sue";
    assert_eq!(apart(&seen.apart), (vec![(words, ChangeKind::Changed)], vec![(words, Placing::Changed, true)], false));
    run(&mut s, "element.remove", json!({ "ids": [fathers] }));
    let seen = drawn(&moved, &state(&s), &diagram);
    assert_eq!(apart(&seen.apart), (vec![(words, ChangeKind::Removed)], vec![(words, Placing::TakenOff, true)], false));
}

#[test]
fn a_drawn_nary_link_is_one_change_of_the_model() {
    let Linked { mut s, family, person, don, jim, sue, .. } = linked();
    let walk = run(&mut s, "uml.association.add-nary", json!({ "classes": [person, person, person], "name": "walk" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family" }));
    let place = |s: &mut Session, o: &str, x: i32| run(s, "diagram.place", json!({ "diagram": diagram, "element": o, "x": x, "y": 0 }));
    let nodes = [(&don, 0), (&jim, 400), (&sue, 800)].map(|(o, x)| place(&mut s, o, x));
    let without = state(&s);
    let out = s.execute("uml.link.add", &json!({ "association": walk, "ends": [don, jim, jim] })).unwrap().value;
    let walks = out["id"].as_str().unwrap().to_string();
    let diamond = place(&mut s, &walks, 1200);
    let legs = [(0, 0), (1, 1), (2, 1)].map(|(i, at)| {
        run(&mut s, "diagram.connect", json!({ "diagram": diagram, "element": out["slots"][i], "source": diamond, "target": nodes[at] }))
    });
    let with = state(&s);
    let seen = drawn(&without, &with, &diagram);
    let (model, layout, _) = apart(&seen.apart);
    assert_eq!(model, [("walk(don, jim, jim)", ChangeKind::Added)], "once, not by each leg");
    let named: Vec<_> = layout.iter().map(|(name, _, line)| (*name, *line)).collect();
    assert_eq!(named, [("person = don", true), ("person2 = jim", true), ("person3 = jim", true), ("walk(don, jim, jim)", false)]);
    run(&mut s, "uml.link.reconnect", json!({ "link": walks, "end": 2, "object": sue }));
    let seen = drawn(&with, &state(&s), &diagram);
    assert_eq!(apart(&seen.apart).0, [("walk(don, jim, sue)", ChangeKind::Changed)]);
    let changed = Some(ChangeKind::Changed);
    assert_eq!([&legs[0], &legs[1], &legs[2], &diamond].map(|id| mark(&seen, id)), [None, None, changed, changed]);
}

#[test]
fn only_a_links_own_parts_are_folded_into_it() {
    use archforge_uml::{LITERAL_STRING, SLOT, instance_specification, literal_string, slot};
    let Linked { mut s, person, parenthood, don, jim, .. } = linked();
    let name = run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "name" }));
    let fathers = link(&mut s, &parenthood, &[&don, &jim]);
    let before = state(&s);
    let at = |st: &Store, id: &str| st.by_uuid(uuid(id)).unwrap();
    let said = |found: &[Difference]| -> Vec<(ChangeKind, Option<String>, Option<String>)> {
        let mut said: Vec<_> = found.iter().map(|d| (d.kind, d.name.clone(), d.path.last().cloned())).collect();
        said.sort_by(|a, b| a.1.cmp(&b.1));
        said
    };
    let row = |kind, name: &str, within: &str| (kind, Some(name.to_string()), Some(within.to_string()));
    let own = edited(&before, |st| {
        let (s, v) = (st.create(SLOT).unwrap(), st.create(LITERAL_STRING).unwrap());
        st.set(v, literal_string::VALUE, Value::str("Don")).unwrap();
        st.set(s, slot::DEFINING_FEATURE, Value::Ref(at(st, &name))).unwrap();
        st.push(s, slot::VALUE, Value::Ref(v)).unwrap();
        st.push(at(st, &don), instance_specification::SLOT, Value::Ref(s)).unwrap();
    });
    assert_eq!(
        said(&differences(&before, &own)),
        [row(ChangeKind::Added, "Don", "name = \"Don\""), row(ChangeKind::Added, "name = \"Don\"", "don : Person")]
    );
    let moved = edited(&before, |st| {
        let (l, o) = (at(st, &fathers), at(st, &don));
        let s = archforge_uml::objects::slots(st, l)[0];
        st.remove_value(l, instance_specification::SLOT, &Value::Ref(s)).unwrap();
        st.push(o, instance_specification::SLOT, Value::Ref(s)).unwrap();
        st.set(s, slot::DEFINING_FEATURE, Value::Ref(at(st, &name))).unwrap();
    });
    assert_eq!(
        said(&differences(&before, &moved)),
        [
            row(ChangeKind::Changed, "? —father/son— jim", "Family"),
            row(ChangeKind::Changed, "don : Person", "Family"),
            row(ChangeKind::Changed, "name = don", "don : Person")
        ]
    );
    let commented = edited(&before, |st| {
        let c = st.create(archforge_uml::COMMENT).unwrap();
        st.set(c, archforge_uml::comment::BODY, Value::str("Since 1970")).unwrap();
        st.push(at(st, &fathers), archforge_uml::element::OWNED_COMMENT, Value::Ref(c)).unwrap();
    });
    assert_eq!(said(&differences(&before, &commented)), [row(ChangeKind::Added, "Since 1970", "don —father/son— jim")]);
}

#[test]
#[ignore = "a measurement"]
fn comparing_500_objects_and_1000_links() {
    const OBJECTS: usize = 500;
    const LINKS: usize = 1000;
    const RUNS: usize = 10;
    let Linked { mut s, family, person, parenthood, .. } = linked();
    let objects: Vec<String> = (0..OBJECTS).map(|k| object(&mut s, &family, &format!("person{k}"), &[&person])).collect();
    let without = state(&s);
    let links: Vec<String> =
        (0..LINKS).map(|k| link(&mut s, &parenthood, &[&objects[k % OBJECTS], &objects[(k + 1 + k / OBJECTS) % OBJECTS]])).collect();
    let with = state(&s);
    for (k, link) in links.iter().enumerate() {
        run(&mut s, "uml.link.reconnect", json!({ "link": link, "end": 0, "object": objects[(k + 7) % OBJECTS] }));
    }
    let reconnected = state(&s);
    for (case, before, after) in [("added", &without, &with), ("reconnected", &with, &reconnected)] {
        let (mut count, mut times) = (0, Vec::new());
        for _ in 0..RUNS {
            let started = std::time::Instant::now();
            count = differences(before, after).len();
            times.push(started.elapsed());
        }
        times.sort();
        println!("{LINKS} links {case}: {count} differences, min {:?}, median {:?}, max {:?}", times[0], times[RUNS / 2], times[RUNS - 1]);
    }
}

#[test]
fn a_list_that_names_a_moved_actor_is_its_owners_change() {
    let mut s = NOTATIONS.new_project_session("Library", ids()).unwrap();
    let [desk, shop] = ["Desk", "Shop"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let member = run(&mut s, "uml.actor.add", json!({ "package": desk, "name": "Member" }));
    let rule = run(&mut s, "uml.constraint.add", json!({ "context": desk, "name": "rule", "expression": "true", "constrained": [shop] }));
    let before = state(&s);
    run(&mut s, "uml.actor.move", json!({ "actor": member, "package": shop }));
    let mut after = state(&s);
    let (_, junctions) = NOTATIONS.storage();
    let named = junctions.iter().position(|j| j.name == "uml_constraint_constrained_element").unwrap();
    let id = |id: &str| Uuid::parse(id).unwrap();
    after.junctions[named].push((id(&rule), 1, Cell::Id(id(&member))));
    let changed = |id: &String| (id.clone(), Area::Model, ChangeKind::Changed);
    assert_eq!(areas(&differences(&before, &after)), [changed(&member), changed(&rule)]);
}

#[test]
fn an_association_of_an_actor_and_a_use_case_is_told_by_both_names() {
    let (mut s, shop, _, _) = uml_project();
    let [member, clerk] = ["Member", "Clerk"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": shop, "name": name })));
    let [buy, pay] = ["Buy", "Pay"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": shop, "name": name })));
    let empty = state(&s);
    let line = run(&mut s, "uml.association.add", json!({ "from": buy, "to": member }));
    let made = state(&s);
    let mut steps = vec![(empty.clone(), made.clone(), ChangeKind::Added, "Member → Buy")];
    for (end, onto, now) in [("source", &clerk, "Clerk → Buy"), ("target", &pay, "Clerk → Pay")] {
        let before = state(&s);
        run(&mut s, "uml.relationship.reconnect", json!({ "relationship": line, "end": end, "class": onto }));
        steps.push((before, state(&s), ChangeKind::Changed, now));
    }
    let moved = state(&s);
    run(&mut s, "uml.relationship.rename", json!({ "relationship": line, "name": "settles" }));
    let named = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [pay] }));
    for (before, after, kind, name) in steps {
        let found = differences(&before, &after);
        let about_it: Vec<_> = found.iter().filter(|d| d.id == uuid(&line) || d.path.iter().any(|up| up == name)).collect();
        assert!(!about_it.is_empty() && about_it.len() == found.len(), "{name}: {found:?}");
        assert!(found.iter().all(|d| d.kind == kind), "{name}: {found:?}");
    }
    assert_eq!(about(&differences(&moved, &named), &line).name.as_deref(), Some("settles"));
    assert_eq!(told(about(&differences(&named, &state(&s)), &line)).0, ChangeKind::Removed);
    let joined = |of: &str| {
        let sides = sides(&made, &moved, of);
        [&sides.lists.before, &sides.lists.after].map(|side| {
            let rows = side.iter().filter(|l| l.kind == ListKind::Relationships).flat_map(|l| &l.rows);
            rows.map(|row| (row.to.clone().unwrap().1, row.change)).collect::<Vec<_>>()
        })
    };
    assert_eq!(joined(&member), [vec![(said("Buy"), Some(ChangeKind::Removed))], vec![]]);
    assert_eq!(joined(&pay), [vec![], vec![(said("Clerk"), Some(ChangeKind::Added))]]);
}

#[test]
fn a_kept_association_of_an_actor_and_a_component_is_told_by_both_names() {
    use archforge_uml::{association, package, typed_element};
    let (mut s, shop, _, _) = uml_project();
    let member = run(&mut s, "uml.actor.add", json!({ "package": shop, "name": "Member" }));
    let [kiosk, scanner] = ["Kiosk", "Scanner"].map(|name| run(&mut s, "uml.component.add", json!({ "package": shop, "name": name })));
    let without = state(&s);
    let (line, ends) = (Uuid([7; 16]), [Uuid([8; 16]), Uuid([9; 16])]);
    let made = edited(&without, |st| {
        let of = |st: &Store, id: &str| st.by_uuid(uuid(id)).unwrap();
        let (held_by, types) = (of(st, &shop), [&member, &kiosk].map(|id| of(st, id)));
        let a = st.create_with_uuid(archforge_uml::ASSOCIATION, line).unwrap();
        st.push(held_by, package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
        for (id, ty) in ends.into_iter().zip(types) {
            let end = st.create_with_uuid(archforge_uml::PROPERTY, id).unwrap();
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
            st.push(a, association::MEMBER_END, Value::Ref(end)).unwrap();
            st.push(a, association::OWNED_END, Value::Ref(end)).unwrap();
        }
    });
    let mut s = NOTATIONS.session_from_rows(&made, Box::new(other_ids())).unwrap();
    assert_eq!(state(&s), made);
    let all_about_it = |before: &Rows, after: &Rows, kind: ChangeKind, name: &str| {
        let found = differences(before, after);
        let about_it = |d: &&Difference| d.id == line || d.path.iter().any(|up| up == name);
        assert!(!found.is_empty() && found.iter().all(|d| d.kind == kind && about_it(&d)), "{name}: {found:?}");
    };
    all_about_it(&without, &made, ChangeKind::Added, "Member → Kiosk");
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": line.to_string(), "end": "target", "class": scanner }));
    let moved = state(&s);
    all_about_it(&made, &moved, ChangeKind::Changed, "Member → Scanner");
    let joined = |of: &str| joins(&sides(&made, &moved, of)).into_iter().filter_map(|(_, to, ..)| Some(to?.1)).collect::<Vec<_>>();
    assert_eq!((joined(&kiosk), joined(&scanner)), (vec![], vec![said("Member")]));
    run(&mut s, "uml.component.rename", json!({ "component": scanner, "name": "Reader" }));
    let [renamed] = &differences(&moved, &state(&s))[..] else { panic!("the component alone") };
    assert_eq!((renamed.class, renamed.name.as_deref()), (archforge_uml::COMPONENT, Some("Reader")));
    let before = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [scanner] }));
    let gone = differences(&before, &state(&s));
    assert!(gone.iter().all(|d| d.kind == ChangeKind::Removed), "{gone:?}");
    for id in [line, uuid(&scanner)] {
        assert!(gone.iter().any(|d| d.id == id), "{gone:?}");
    }
}

#[test]
fn an_include_is_told_by_both_names_and_listed_at_both_use_cases() {
    let (mut s, shop, _, _) = uml_project();
    let [reserve, renew, check, find] = ["Reserve a book", "Renew a loan", "Check availability", "Find a copy"]
        .map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": shop, "name": name })));
    let empty = state(&s);
    let line = run(&mut s, "uml.include.add", json!({ "including": reserve, "included": check }));
    let made = state(&s);
    let mut steps = vec![(empty, made.clone(), ChangeKind::Added, "Reserve a book → Check availability")];
    for (end, onto, now) in [("target", &find, "Reserve a book → Find a copy"), ("source", &renew, "Renew a loan → Find a copy")] {
        let before = state(&s);
        run(&mut s, "uml.relationship.reconnect", json!({ "relationship": line, "end": end, "class": onto }));
        steps.push((before, state(&s), ChangeKind::Changed, now));
    }
    let moved = state(&s);
    run(&mut s, "element.remove", json!({ "ids": [line] }));
    steps.push((moved.clone(), state(&s), ChangeKind::Removed, "Renew a loan → Find a copy"));
    for (before, after, kind, name) in steps {
        let found = differences(&before, &after);
        assert_eq!(
            found.iter().map(|d| (&d.id, d.class, d.kind, d.name.as_deref())).collect::<Vec<_>>(),
            [(&uuid(&line), archforge_uml::INCLUDE, kind, Some(name))]
        );
    }
    let joined = |of: &str| {
        let sides = sides(&made, &moved, of);
        [&sides.lists.before, &sides.lists.after].map(|side| {
            let rows = side.iter().filter(|l| l.kind == ListKind::Relationships).flat_map(|l| &l.rows);
            rows.map(|row| (row.class, row.to.clone().unwrap().1, row.incoming, row.change)).collect::<Vec<_>>()
        })
    };
    let row = |to: &str, incoming, change| vec![(archforge_uml::INCLUDE, said(to), incoming, Some(change))];
    assert_eq!(joined(&reserve), [row("Check availability", false, ChangeKind::Removed), vec![]]);
    assert_eq!(joined(&check), [row("Reserve a book", true, ChangeKind::Removed), vec![]]);
    assert_eq!(joined(&find), [vec![], row("Renew a loan", true, ChangeKind::Added)]);
}

#[test]
fn a_relationship_moved_to_other_elements_says_so_on_its_own_card() {
    let (mut s, shop, order, _) = uml_project();
    let [line, invoice] = ["OrderLine", "Invoice"].map(|n| run(&mut s, "uml.class.add", json!({ "package": shop, "name": n })));
    let goals = ["Reserve a book", "Check availability", "Find a copy"].map(|n| run(&mut s, "uml.use-case.add", json!({ "owner": shop, "name": n })));
    let include = run(&mut s, "uml.include.add", json!({ "including": goals[0], "included": goals[1] }));
    let is_a = run(&mut s, "uml.generalization.add", json!({ "specific": order, "general": line }));
    let holds = run(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    let before = state(&s);
    let moved = |after: &Rows, id: &str| sides(&before, after, id).lists.ends_moved;
    run(&mut s, "uml.use-case.rename", json!({ "use_case": goals[1], "name": "Check the shelf" }));
    run(&mut s, "uml.class.rename", json!({ "class": line, "name": "Line" }));
    run(&mut s, "element.describe", json!({ "element": include, "text": "Always." }));
    assert!([&include, &is_a, &holds, &order].iter().all(|id| !moved(&state(&s), id)), "renamed and described, they join the same");
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": include, "end": "target", "class": goals[2] }));
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": is_a, "end": "source", "class": invoice }));
    run(&mut s, "uml.relationship.reconnect", json!({ "relationship": holds, "end": "target", "class": order }));
    let after = state(&s);
    assert_eq!([&include, &is_a, &holds, &order].map(|id| moved(&after, id)), [true, true, false, false], "an association lists its ends as members");
    assert!(sides(&before, &after, &holds).lists.member_changes > 0);
}
