#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::figure::{Card, EndMark, Row, Text};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::render::{Rendered, TYPE_UNRESOLVED, render};
use archforge_uml::effective::{EffectiveResult, Inspected, ResultContext, resolve};
use archforge_uml::figures::{LineKind, member_text};
use archforge_uml::findings::FindingStatus;
use archforge_uml::limits::{Budget, Limits};
use archforge_uml::{
    ACTOR, ASSOCIATION, CLASS, COMPONENT, DEPENDENCY, INCLUDE, INSTANCE_SPECIFICATION, LITERAL_INTEGER, LITERAL_UNLIMITED_NATURAL, OPERATION,
    PACKAGE, PACKAGE_MERGE, PRIMITIVE_TYPE, PROPERTY, RECEPTION, SIGNAL, USE_CASE, VisibilityKind, association, class, classifier, component,
    dependency, feature, include, literal_integer, literal_unlimited_natural, multiplicity_element, named_element, package, package_merge,
    packageable_element, signal, typed_element, use_case,
};

fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Option<(Obj, archforge_mof::PropId)>) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    if let Some((owner, prop)) = owner {
        st.push(owner, prop, Value::Ref(e)).unwrap();
    }
    if ![INCLUDE, PROPERTY, OPERATION, RECEPTION].contains(&kind) {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

fn merge(st: &mut Store, n: u8, receiving: Obj, merged: Obj) {
    let m = st.create_with_uuid(PACKAGE_MERGE, id(n)).unwrap();
    st.set(m, package_merge::MERGED_PACKAGE, Value::Ref(merged)).unwrap();
    st.push(receiving, package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
}

fn of(st: &Store, n: u8) -> EffectiveResult {
    let ctx = ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) };
    resolve(st, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap()
}

fn said(word: &'static str) -> String {
    format!("<{word}>")
}

fn card<'a>(rendered: &'a Rendered, sources: &[u8]) -> (usize, &'a Card) {
    let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
    let at = rendered.map.cards.iter().position(|c| c.card.key.local.sources() == sources).unwrap_or_else(|| panic!("a card of {sources:?}"));
    (at, &rendered.cards[at])
}

fn row(text: String, underlined: bool) -> Row {
    Row { underlined, ..Row::plain(text) }
}

#[test]
fn identical_authored_and_effective_values_give_identical_rows() {
    let mut st = store();
    let [p1, p2] = [(1, "P1"), (2, "P2")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let order = element(&mut st, CLASS, 10, "Order", Some((p1, package::PACKAGED_ELEMENT)));
    let money = element(&mut st, PRIMITIVE_TYPE, 11, "Money", Some((p1, package::PACKAGED_ELEMENT)));
    let total = element(&mut st, PROPERTY, 12, "total", Some((order, class::OWNED_ATTRIBUTE)));
    st.set(total, typed_element::TYPE, Value::Ref(money)).unwrap();
    st.set(total, named_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.set(total, feature::IS_STATIC, Value::Bool(true)).unwrap();
    let lower = st.create_with_uuid(LITERAL_INTEGER, id(14)).unwrap();
    st.set(lower, literal_integer::VALUE, Value::Int(0)).unwrap();
    st.set(total, multiplicity_element::LOWER_VALUE, Value::Ref(lower)).unwrap();
    let upper = st.create_with_uuid(LITERAL_UNLIMITED_NATURAL, id(15)).unwrap();
    st.set(upper, literal_unlimited_natural::VALUE, Value::Unlimited(None)).unwrap();
    st.set(total, multiplicity_element::UPPER_VALUE, Value::Ref(upper)).unwrap();
    let pay = element(&mut st, OPERATION, 13, "pay", Some((order, class::OWNED_OPERATION)));
    merge(&mut st, 30, p2, p1);
    let authored = [vec![row(member_text(&st, total), true)], vec![row(member_text(&st, pay), false)]];
    assert_eq!(authored[0][0].text, "+ total : Money [*]", "the authored row the effective one is held to");
    for package in [1, 2] {
        let result = of(&st, package);
        let rendered = render(&st, &result, &mut Budget::new(), &said).unwrap();
        let (at, order) = card(&rendered, &[10]);
        assert_eq!((&order.eyebrow, &*order.title.text()), (&Text::said("Class"), "Order"), "P{package}");
        assert_eq!(order.compartments, authored, "P{package}: the rows the authored card lists");
        let rows = &rendered.map.cards[at].rows;
        let member = |n: u8| result.members.iter().find(|m| m.key.sources() == [id(n)]).unwrap();
        assert_eq!((&rows[0][0].key.local, &rows[1][0].key.local), (&member(12).key, &member(13).key), "P{package}: each row's result");
        let made = |n: u8| result.provenance.contributions.iter().filter(move |c| c.result.sources() == [id(n)]).map(|c| c.source.clone());
        assert_eq!(rows[0][0].sources.to_vec(), made(12).collect::<Vec<_>>(), "P{package}: every source of the row");
        assert_eq!(rows[0][0].key.context, result.header.context);
        assert!(rendered.findings.is_empty(), "P{package}: every kind has its card");
    }
}

#[test]
fn an_unsupported_kind_is_a_generic_card_with_a_finding() {
    let mut st = store();
    let [p, q] = [(1, "P"), (2, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    element(&mut st, INSTANCE_SPECIFICATION, 10, "i", Some((p, package::PACKAGED_ELEMENT)));
    element(&mut st, ACTOR, 13, "Member", Some((p, package::PACKAGED_ELEMENT)));
    element(&mut st, USE_CASE, 14, "Lend", Some((p, package::PACKAGED_ELEMENT)));
    let a = element(&mut st, CLASS, 11, "A", Some((p, package::PACKAGED_ELEMENT)));
    let b = element(&mut st, CLASS, 20, "B", Some((q, package::PACKAGED_ELEMENT)));
    let uses = element(&mut st, DEPENDENCY, 12, "uses", Some((p, package::PACKAGED_ELEMENT)));
    st.push(uses, dependency::CLIENT, Value::Ref(a)).unwrap();
    st.push(uses, dependency::SUPPLIER, Value::Ref(b)).unwrap();
    let result = of(&st, 1);
    let rendered = render(&st, &result, &mut Budget::new(), &said).unwrap();
    for (n, metatype, name) in [(10, "InstanceSpecification", "i"), (12, "Dependency", "uses"), (13, "Actor", "Member"), (14, "UseCase", "Lend")] {
        let (at, generic) = card(&rendered, &[n]);
        assert_eq!((&generic.eyebrow, &*generic.title.text()), (&Text::Plain(metatype.into()), name), "{name}");
        assert_eq!(generic.compartments, vec![vec![row("P".into(), false)]], "{name}: its path");
        assert_eq!(rendered.map.cards[at].card.sources.iter().map(|s| s.source).collect::<Vec<_>>(), [id(n)], "{name}");
    }
    let found: Vec<_> =
        rendered.findings.iter().map(|f| (f.rule, f.status, f.subjects.to_vec(), f.paths.iter().map(ToString::to_string).collect())).collect();
    let about = |n: u8| ("unsupportedRendering", FindingStatus::Diagnostic, vec![id(n)], vec!["P".to_string()]);
    assert_eq!(found, [about(10), about(13), about(14), about(12)]);
    assert!(rendered.lines.is_empty() && rendered.map.lines.is_empty(), "a relationship with an end outside is not drawn");
    assert_eq!(card(&rendered, &[11]).1.eyebrow, Text::said("Class"), "A has its own card");
}

#[test]
fn a_generic_card_and_a_generic_row_keep_their_members() {
    let mut st = store();
    let r = element(&mut st, PACKAGE, 2, "R", None);
    let p = element(&mut st, PACKAGE, 1, "P", Some((r, package::PACKAGED_ELEMENT)));
    let s = element(&mut st, SIGNAL, 10, "S", Some((p, package::PACKAGED_ELEMENT)));
    let x = element(&mut st, PROPERTY, 11, "x", Some((s, signal::OWNED_ATTRIBUTE)));
    let a = element(&mut st, CLASS, 20, "A", Some((p, package::PACKAGED_ELEMENT)));
    element(&mut st, RECEPTION, 21, "ping", Some((a, class::OWNED_RECEPTION)));
    let result = of(&st, 1);
    let rendered = render(&st, &result, &mut Budget::new(), &said).unwrap();
    let (at, generic) = card(&rendered, &[10]);
    assert_eq!(generic.compartments, vec![vec![row("R › P".into(), false)], vec![row(member_text(&st, x), false)]]);
    assert_eq!(rendered.map.cards[at].rows[1][0].key.local.sources(), [id(11)], "the attribute's row is mapped to it");
    let (at, a) = card(&rendered, &[20]);
    assert_eq!(a.compartments, vec![vec![], vec![], vec![row("Reception · ping · R › P › A".into(), false)]]);
    assert_eq!(rendered.map.cards[at].rows[2][0].key.local.sources(), [id(21)], "the generic row is mapped to the reception");
    let found: Vec<_> = rendered.findings.iter().map(|f| (f.rule, f.subjects.to_vec(), f.paths.iter().map(ToString::to_string).collect())).collect();
    let about = |n: u8, path: &str| ("unsupportedRendering", vec![id(n)], vec![path.to_string()]);
    assert_eq!(found, [about(10, "R::P"), about(21, "R::P::A")]);
}

#[test]
fn a_use_case_inside_a_classifier_is_a_generic_card_merged_with_its_like() {
    let mut st = store();
    let [p1, p2] = [(1, "P1"), (2, "P2")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    for (package, n) in [(p1, 10), (p2, 20)] {
        let kiosk = element(&mut st, CLASS, n, "Kiosk", Some((package, package::PACKAGED_ELEMENT)));
        let lend = element(&mut st, USE_CASE, n + 1, "Lend", Some((kiosk, classifier::OWNED_USE_CASE)));
        st.push(lend, use_case::SUBJECT, Value::Ref(kiosk)).unwrap();
    }
    let lend = st.by_uuid(id(21)).unwrap();
    element(&mut st, USE_CASE, 22, "Scan", Some((lend, classifier::OWNED_USE_CASE)));
    merge(&mut st, 30, p2, p1);
    for (package, kiosk, lend, inside) in [(1, &[10][..], &[11][..], None), (2, &[10, 20], &[11, 21], Some(22))] {
        let rendered = render(&st, &of(&st, package), &mut Budget::new(), &said).unwrap();
        let kiosk = card(&rendered, kiosk).1;
        assert_eq!((&kiosk.eyebrow, &kiosk.compartments), (&Text::said("Class"), &vec![vec![], vec![]]), "P{package}");
        let mut goals = vec![(lend, "Lend", format!("P{package} › Kiosk"))];
        let inside: Vec<u8> = inside.into_iter().collect();
        if !inside.is_empty() {
            goals.push((&inside, "Scan", format!("P{package} › Kiosk › Lend")));
        }
        assert_eq!((rendered.cards.len(), rendered.findings.len()), (goals.len() + 1, goals.len()), "P{package}");
        for (sources, name, path) in goals {
            let goal = card(&rendered, sources).1;
            assert_eq!((&goal.eyebrow, &*goal.title.text()), (&Text::Plain("UseCase".into()), name), "P{package}");
            assert_eq!(goal.compartments, vec![vec![row(path, false)]], "P{package}: {name}");
        }
    }
}

#[test]
fn an_include_is_a_line_with_its_keyword_between_its_use_cases_cards() {
    let mut st = store();
    let shop = element(&mut st, PACKAGE, 1, "Shop", None);
    let [reserve, check] =
        [(10, "Reserve"), (11, "Check")].map(|(n, name)| element(&mut st, USE_CASE, n, name, Some((shop, package::PACKAGED_ELEMENT))));
    let include = element(&mut st, INCLUDE, 12, "", Some((reserve, use_case::INCLUDE)));
    st.set(include, include::ADDITION, Value::Ref(check)).unwrap();
    let rendered = render(&st, &of(&st, 1), &mut Budget::new(), &said).unwrap();
    assert_eq!((rendered.cards.len(), rendered.findings.len()), (2, 2), "the use cases, and no card for the include");
    let [line] = &rendered.lines[..] else { panic!("{:?}", rendered.lines) };
    assert_eq!((line.kind, line.line.keyword.as_deref(), line.line.dashed), (LineKind::Include, Some("«include»"), true));
    assert_eq!([&line.line.ends[0].mark, &line.line.ends[1].mark], [&EndMark::None, &EndMark::OpenArrow]);
}

#[test]
fn components_are_generic_cards_merged_with_their_like_and_never_with_a_class() {
    let mut st = store();
    let [p1, p2] = [(1, "P1"), (2, "P2")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    for (package, n) in [(p1, 10), (p2, 20)] {
        let kiosk = element(&mut st, COMPONENT, n, "Kiosk", Some((package, package::PACKAGED_ELEMENT)));
        let lend = element(&mut st, USE_CASE, n + 1, "Lend", Some((kiosk, classifier::OWNED_USE_CASE)));
        element(&mut st, USE_CASE, n + 2, "Scan", Some((kiosk, component::PACKAGED_ELEMENT)));
        st.push(lend, use_case::SUBJECT, Value::Ref(kiosk)).unwrap();
    }
    element(&mut st, CLASS, 13, "Till", Some((p1, package::PACKAGED_ELEMENT)));
    element(&mut st, COMPONENT, 23, "Till", Some((p2, package::PACKAGED_ELEMENT)));
    merge(&mut st, 30, p2, p1);
    for (package, cards) in [
        (1, [(&[10][..], "Component", "Kiosk"), (&[11], "UseCase", "Lend"), (&[12], "UseCase", "Scan")]),
        (2, [(&[10, 20], "Component", "Kiosk"), (&[11, 21], "UseCase", "Lend"), (&[12, 22], "UseCase", "Scan")]),
    ] {
        let rendered = render(&st, &of(&st, package), &mut Budget::new(), &said).unwrap();
        for (sources, metatype, name) in cards {
            let shown = card(&rendered, sources).1;
            let path = if metatype == "Component" { format!("P{package}") } else { format!("P{package} › Kiosk") };
            assert_eq!((&shown.eyebrow, &*shown.title.text()), (&Text::Plain(metatype.into()), name), "P{package}");
            assert_eq!(shown.compartments, vec![vec![row(path, false)]], "P{package}: {name}");
        }
        assert_eq!(card(&rendered, &[13]).1.eyebrow, Text::said("Class"), "P{package}: the class Till is no component's like");
        assert_eq!(rendered.cards.len(), if package == 1 { 4 } else { 5 }, "P{package}");
    }
    let rendered = render(&st, &of(&st, 2), &mut Budget::new(), &said).unwrap();
    assert_eq!(card(&rendered, &[23]).1.eyebrow, Text::Plain("Component".into()), "the component Till stands beside it");
}

#[test]
fn every_member_record_is_a_mapped_row() {
    let mut st = store();
    let [p, p2] = [(1, "P"), (2, "P2")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let [a, b, c] = [(10, "A"), (11, "B"), (12, "C")].map(|(n, name)| element(&mut st, CLASS, n, name, Some((p, package::PACKAGED_ELEMENT))));
    let end = |st: &mut Store, n: u8, name: &str, ty: Obj| {
        let e = element(st, PROPERTY, n, name, None);
        st.set(e, typed_element::TYPE, Value::Ref(ty)).unwrap();
        e
    };
    let binary = element(&mut st, ASSOCIATION, 20, "has", Some((p, package::PACKAGED_ELEMENT)));
    let held = end(&mut st, 21, "b", b);
    st.push(a, class::OWNED_ATTRIBUTE, Value::Ref(held)).unwrap();
    st.push(binary, association::MEMBER_END, Value::Ref(held)).unwrap();
    let own = end(&mut st, 22, "a", a);
    st.push(binary, association::OWNED_END, Value::Ref(own)).unwrap();
    let nary = element(&mut st, ASSOCIATION, 30, "meets", Some((p, package::PACKAGED_ELEMENT)));
    for (n, name, ty) in [(31, "x", a), (32, "y", b), (33, "z", c)] {
        let e = end(&mut st, n, name, ty);
        st.push(nary, association::OWNED_END, Value::Ref(e)).unwrap();
    }
    merge(&mut st, 40, p2, p);
    for package in [1, 2] {
        let result = of(&st, package);
        let rendered = render(&st, &result, &mut Budget::new(), &said).unwrap();
        let rows: Vec<_> = rendered.map.cards.iter().flat_map(|c| c.rows.iter().flatten()).map(|r| &r.key.local).collect();
        for member in &result.members {
            assert!(rows.contains(&&member.key), "P{package}: {:?} is a row", member.key.sources());
            assert!(result.elements.iter().any(|e| Some(&e.key) == member.key.parent()), "P{package}: an element holds it");
        }
        assert!(!result.members.is_empty(), "P{package}: A's end b is a member");
        let shown: Vec<_> = rendered.map.lines.iter().chain(rendered.map.cards.iter().map(|c| &c.card)).map(|s| &s.key.local).collect();
        for relationship in &result.relationships {
            assert!(shown.contains(&&relationship.key), "P{package}: {:?} is shown", relationship.key.sources());
        }
        assert_eq!(result.relationships.len(), 2, "P{package}: both associations");
    }
}

#[test]
fn an_unresolved_type_reads_type_unresolved_and_an_absent_one_stays_absent() {
    let mut st = store();
    let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let [ra, pa] = [(10, r), (20, p)].map(|(n, owner)| element(&mut st, CLASS, n, "A", Some((owner, package::PACKAGED_ELEMENT))));
    let [money, gold] = [(31, "Money"), (32, "Gold")].map(|(n, name)| element(&mut st, CLASS, n, name, Some((lib, package::PACKAGED_ELEMENT))));
    for (n, owner, name, ty) in [(11, ra, "odd", Some(money)), (21, pa, "odd", Some(gold)), (12, ra, "bare", None), (22, pa, "bare", None)] {
        let attribute = element(&mut st, PROPERTY, n, name, Some((owner, class::OWNED_ATTRIBUTE)));
        if let Some(ty) = ty {
            st.set(attribute, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    merge(&mut st, 30, r, p);
    let rendered = render(&st, &of(&st, 1), &mut Budget::new(), &said).unwrap();
    let texts: Vec<&str> = card(&rendered, &[10, 20]).1.compartments[0].iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, [&format!("+ odd : <{TYPE_UNRESOLVED}>"), "+ bare"]);
    assert_eq!(TYPE_UNRESOLVED, "Type unresolved");
}
