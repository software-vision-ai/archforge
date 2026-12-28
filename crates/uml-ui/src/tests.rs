//! UML's screens tested without the shell (ADR 0005, "Tests follow the plugin"): what UML's own
//! code draws or decides, driven through UML's interfaces over the shell's interfaces' test
//! context (`archforge_shell_api::testing`). A test opens a project's session in a context given
//! UML alone, runs commands through the narrow context as the shell's panels do, and asks UML's
//! hooks or draws UML's Properties body in a harness, as the shell draws it under the heading of
//! the element selected.
//!
//! What the shell does around UML's screens (its canvas, Models, menus, Chat, the Properties
//! panel's scroll and keys) is tested with the whole window in the app.

use archforge_mof::{ClassId, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::set_language;
use archforge_shell_api::notation_ui::{NotationUi, Subject};
use archforge_shell_api::testing::{self, TestContext, click};
use egui_kittest::Harness;

use crate::effective::worker::Requester;
use crate::uml_state::UmlState;
use crate::uml_ui::UmlUi;

mod links;
mod object_findings;
mod removal;
mod slot_paths;
mod slots;

/// UML alone, as a test context is given it.
static UIS: &[&dyn NotationUi] = &[&UmlUi];

/// The width of the Properties panel, as the shell first gives it.
const PANEL_WIDTH: f32 = 280.0;

/// The two appearances a screen is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Appearance {
    Light,
    Dark,
}

/// Ids for a test's model: version 7 from a counter, no clock.
fn test_ids() -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n: u64 = 0;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// A test context given UML, in English, with a new project's session open, as the shell opens
/// one.
fn context() -> TestContext {
    set_language("en");
    let mut tc = TestContext::new(UIS).unwrap();
    tc.session = Some(archforge_notations::NOTATIONS.new_project_session("Commerce platform", test_ids()).unwrap());
    tc
}

/// Runs the command `cmd` through the narrow context, as the shell's panels do: a refusal is said
/// as the panel says it.
fn run(tc: &mut TestContext, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    tc.cx(|cx: &mut Ctx| archforge_shell_api::panels::run_cx(cx, cmd, params))
}

/// What the delete dialog says goes with the element `id`, before it is removed.
fn goes_with(session: &mut archforge_notations::Session, id: Uuid) -> Vec<String> {
    let obj = session.doc().by_uuid(id).unwrap();
    archforge_shell_api::explorer::Delete::of(UIS, session, &[obj], Vec::new()).unwrap().consequences
}

/// The id of the live element of `class` named `name`.
fn named(tc: &TestContext, class: ClassId, name: &str) -> Uuid {
    let st = tc.session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).expect(name);
    st.uuid(o).unwrap()
}

/// The session's revision.
fn revision(tc: &TestContext) -> u64 {
    tc.session.as_ref().unwrap().revision()
}

/// UML's own state in the context.
fn uml(tc: &TestContext) -> &UmlState {
    crate::uml_state::uml(&tc.notation_states).expect("the context's notations hold UML")
}

/// UML's own state in the context, to change.
fn uml_mut(tc: &mut TestContext) -> &mut UmlState {
    crate::uml_state::uml_mut(&mut tc.notation_states).expect("the context's notations hold UML")
}

/// Opens the diagram `d` through the narrow context, as the shell's canvas opens one.
fn open(tc: &mut TestContext, d: Uuid) {
    tc.cx(|cx| archforge_shell_api::canvas::open_cx(cx, d));
}

/// Selects the element `id`, as a click on it in Models or on the canvas selects it.
fn select(tc: &mut TestContext, id: &str) {
    tc.session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
}

/// UML's Properties for the element selected in `tc`, drawn in a harness of `size` in English and
/// the appearance `theme`, as the shell draws it: each frame UML is told of the selection, then
/// draws its own panel in place of the selection's when it has one, else the body of the element
/// selected, what was open for another closed first, in a column of the panel's width at the window's
/// right, from its top. The shell's heading, description and scroll around the body are not drawn:
/// the harness is tall enough for the whole body.
fn properties(tc: TestContext, theme: Appearance, size: egui::Vec2) -> Harness<'static, TestContext> {
    let mut h = testing::harness(tc, "en", theme == Appearance::Dark, size, |cx, ui, p| {
        let full = ui.max_rect();
        let r = egui::Rect::from_min_max(egui::pos2(full.right() - PANEL_WIDTH, full.top()), full.max);
        let selected = cx.session.as_ref().and_then(|s| s.view().selection.first().copied().filter(|o| s.doc().is_alive(*o)));
        let id = selected.and_then(|o| cx.session.as_ref().and_then(|s| s.doc().uuid(o).ok()));
        UmlUi.selection_moved(cx, id);
        if UmlUi.properties_in_place(cx, ui, p, r, 0.0) {
            return;
        }
        let subject = cx.session.as_ref().zip(selected).and_then(|(s, o)| {
            let st = s.doc();
            Some(Subject::of(o, st.uuid(o).ok(), st.class_of(o).ok(), UmlUi.words(st, o)?))
        });
        if let Some(subject) = subject {
            if cx.panels.editors_for != subject.id {
                cx.panels.editors_for = subject.id;
                cx.notation_states.close_editors(&mut cx.panels.menu);
            }
            UmlUi.body(cx, ui, p, r, 0.0, &subject);
        }
    })
    .unwrap();
    h.run();
    h
}

/// The automation ids of the controls the last frame drew, in the order drawn.
fn ids(h: &Harness<'static, TestContext>) -> Vec<String> {
    h.state().registry.entries().iter().map(|e| e.id.clone()).collect()
}

/// Where the last frame drew the control `id`.
fn rect_of(h: &Harness<'static, TestContext>, id: &str) -> egui::Rect {
    let e = h.state().registry.entries().iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no control {id}"));
    egui::Rect::from_min_max(egui::pos2(e.rect[0], e.rect[1]), egui::pos2(e.rect[2], e.rect[3]))
}

/// A press and release of `key` with `modifiers`, and the frames they start.
fn key(h: &mut Harness<'static, TestContext>, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_down_modifiers(modifiers, key);
    h.key_up_modifiers(modifiers, key);
    h.run();
}

/// Every text the last frame painted, with the box its galley took, in the order painted.
fn text_boxes(h: &Harness<'static, TestContext>) -> Vec<(String, egui::Rect)> {
    /// The texts of the shape `s` and of the shapes it holds.
    fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), egui::Rect::from_min_size(t.pos, t.galley.size()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// Every text the last frame painted, in the order painted.
fn painted(h: &Harness<'static, TestContext>) -> Vec<String> {
    text_boxes(h).into_iter().map(|(t, _)| t).collect()
}

/// Clicks the field `id`, selects what it holds and types `text` over it.
fn retype(h: &mut Harness<'static, TestContext>, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run();
    if text.is_empty() {
        key(h, egui::Key::Backspace, egui::Modifiers::NONE);
    } else {
        h.event(egui::Event::Text(text.into()));
        h.run();
    }
}

/// Picks the type labelled `label` from the open editor's type select `id`.
fn pick_type(h: &mut Harness<'static, TestContext>, id: &str, label: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    let i = crate::uml_panel::type_choices(h.state().session.as_ref().unwrap().doc(), None).iter().position(|(l, _)| l == label).expect(label);
    let at = rect_of(h, &format!("{id}.{i}")).center();
    click(h, at);
}

/// Selects the live element of `class` named `name`, and gives its id.
fn select_named(h: &mut Harness<'static, TestContext>, class: ClassId, name: &str) -> Uuid {
    let id = named(h.state(), class, name);
    select(h.state_mut(), &id.to_string());
    h.run();
    id
}

/// A new project's session in a test context given UML, its Properties drawn in a harness of
/// `size` in the appearance `theme`.
fn project_harness(theme: Appearance, size: egui::Vec2) -> Harness<'static, TestContext> {
    properties(context(), theme, size)
}

/// The sample class model open, with the node of each class on its diagram by name.
fn related_sample() -> (Harness<'static, TestContext>, std::collections::BTreeMap<String, String>) {
    related_sample_in(Appearance::Light, egui::vec2(1600.0, 1000.0))
}

/// [`related_sample`] in `theme` in a window of `size`.
fn related_sample_in(theme: Appearance, size: egui::Vec2) -> (Harness<'static, TestContext>, std::collections::BTreeMap<String, String>) {
    let mut h = project_harness(theme, size);
    h.state_mut().cx(crate::uml_ui::open_sample).unwrap();
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap()).unwrap();
    let nodes = st
        .list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter_map(|n| {
            let c = st.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
            Some((archforge_core::name_of(st, c), st.uuid(n).ok()?.to_string()))
        })
        .collect();
    (h, nodes)
}

/// The sample class model in `theme` with two enumerations, OrderStatus and ClosingStatus, placed in
/// its empty bottom row: the harness, every card's node by name, and the enumerations' nodes.
fn enumeration_sample(theme: Appearance) -> (Harness<'static, TestContext>, std::collections::BTreeMap<String, String>, [String; 2]) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state().canvas.active.unwrap().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let commerce =
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
    let commerce = st.uuid(commerce).unwrap().to_string();
    let mut place = |name: &str, x: i32| {
        let id = s.execute("uml.enumeration.add", &serde_json::json!({ "package": commerce, "name": name })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        let n =
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": x, "y": 1000, "width": 290, "height": 136 })).unwrap();
        n.value["id"].as_str().unwrap().to_string()
    };
    let enumerations = [place("OrderStatus", 560), place("ClosingStatus", 1040)];
    h.run();
    (h, nodes, enumerations)
}

/// The id of the literal of `enumeration` named `name`.
fn literal_named(h: &Harness<'static, TestContext>, enumeration: archforge_mof::Uuid, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let l = archforge_uml::commands::literals(st, st.by_uuid(enumeration).unwrap()).into_iter().find(|l| archforge_core::name_of(st, *l) == name);
    st.uuid(l.expect(name)).unwrap()
}

/// The names of the enumeration `enumeration`'s literals, in their order.
fn literal_names(h: &Harness<'static, TestContext>, enumeration: archforge_mof::Uuid) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::commands::literals(st, st.by_uuid(enumeration).unwrap()).into_iter().map(|l| archforge_core::name_of(st, l)).collect()
}

/// [`enumeration_sample`] with OrderStatus holding `literals` and selected: the harness, every
/// card's node by name, OrderStatus and its node.
fn literal_sample(
    theme: Appearance,
    literals: &[&str],
) -> (Harness<'static, TestContext>, std::collections::BTreeMap<String, String>, archforge_mof::Uuid, String) {
    let (mut h, nodes, [status_node, _]) = enumeration_sample(theme);
    let status = named(h.state(), archforge_uml::ENUMERATION, "OrderStatus");
    if !literals.is_empty() {
        h.state_mut().cx(|cx| crate::uml_ui::put_literals(cx, status, literals)).unwrap();
    }
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [status.to_string()] })).unwrap();
    h.run();
    (h, nodes, status, status_node)
}

/// The multiplicity of each end of `a` in the model, and as its line writes it at each end.
fn end_multiplicities(h: &Harness<'static, TestContext>, a: archforge_mof::Uuid) -> ([String; 2], [String; 2]) {
    let st = h.state().session.as_ref().unwrap().doc();
    let a = st.by_uuid(a).unwrap();
    let model = archforge_uml::figures::member_ends(st, a).unwrap().map(|e| archforge_uml::figures::multiplicity(st, e));
    let line = archforge_uml::figures::line(st, a).unwrap();
    (model, line.ends.map(|e| e.text.unwrap_or_default()))
}

/// The sample class model in `theme` and a window of `size`, its association "paid by" (Order to
/// Payment) selected and its Properties shown; its id.
fn paid_by(theme: Appearance, size: egui::Vec2) -> (Harness<'static, TestContext>, archforge_mof::Uuid) {
    let (mut h, _) = related_sample_in(theme, size);
    let paid = {
        let st = h.state().session.as_ref().unwrap().doc();
        let a =
            st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION) && archforge_core::name_of(st, *o) == "paid by").unwrap();
        st.uuid(a).unwrap()
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [paid.to_string()] })).unwrap();
    h.run();
    (h, paid)
}

/// The multiplicity field of end `i` as typed.
fn typed_multiplicity(h: &Harness<'static, TestContext>, i: usize) -> String {
    uml(h.state()).ends.as_ref().unwrap().multiplicity[i].clone()
}

/// The qualifier box's rows the association's line draws at its two ends.
fn qualifier_rows(h: &Harness<'static, TestContext>, a: &str) -> [Vec<String>; 2] {
    let st = h.state().session.as_ref().unwrap().doc();
    let l = archforge_uml::figures::line(st, st.by_uuid(archforge_mof::Uuid::parse(a).unwrap()).unwrap()).unwrap();
    [l.ends[0].qualifiers.clone(), l.ends[1].qualifiers.clone()]
}

/// Order and OrderLine joined by `contains`, its OrderLine end `line` at 0..1, on two class
/// diagrams of the package Shop, the first open and the association selected with Properties
/// shown (AR-127). Gives the ids by name: Order, OrderLine, contains, diagram, second.
fn qualifiers_sample(theme: Appearance) -> (Harness<'static, TestContext>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = project_harness(theme, egui::vec2(1600.0, 1500.0));
    let mut ids = std::collections::BTreeMap::new();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
        let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
        let line = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "OrderLine" }));
        let contains = run("uml.association.add", serde_json::json!({ "from": order, "to": line, "name": "contains" }));
        run("uml.association.set-end", serde_json::json!({ "association": contains, "end": 0, "role": "order", "multiplicity": "1" }));
        run("uml.association.set-end", serde_json::json!({ "association": contains, "end": 1, "role": "line", "multiplicity": "0..1" }));
        let mut diagrams = Vec::new();
        for (name, x) in [("Shop", 600), ("Overview", 120)] {
            let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": name }));
            for (element, cx) in [(&order, 80), (&line, x)] {
                run("diagram.place", serde_json::json!({ "diagram": d, "element": element, "x": cx, "y": if cx == 80 { 120 } else { 420 } }));
            }
            run("diagram.connect-all", serde_json::json!({ "diagram": d }));
            diagrams.push(d);
        }
        for (k, v) in
            [("Order", order), ("OrderLine", line), ("contains", contains.clone()), ("diagram", diagrams[0].clone()), ("second", diagrams[1].clone())]
        {
            ids.insert(k, v);
        }
    }
    open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [ids["contains"]] })).unwrap();
    h.run();
    (h, ids)
}

/// The sample class model's Recommendations diagram (AR-128): Customer and Product side by side,
/// Catalog under them; `drawn`, the n-ary association recommends between them. In `theme`, in a
/// window tall enough for an end's editor. Gives the ids by name, as `put_recommends` does.
fn nary_sample(theme: Appearance, drawn: bool) -> (Harness<'static, TestContext>, std::collections::BTreeMap<&'static str, String>) {
    nary_sample_in(theme, drawn, egui::vec2(1600.0, 1200.0))
}

/// [`nary_sample`] in a window of `size`.
fn nary_sample_in(
    theme: Appearance,
    drawn: bool,
    size: egui::Vec2,
) -> (Harness<'static, TestContext>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = project_harness(theme, size);
    h.state_mut().cx(crate::uml_ui::open_sample).unwrap();
    h.run();
    let ids = h.state_mut().cx(|cx| crate::uml_nary::put_recommends(cx, drawn)).unwrap();
    h.run();
    (h, ids)
}

/// The n-ary associations of the model, each with its ends as `role : Class [multiplicity]`.
fn naries(h: &Harness<'static, TestContext>) -> Vec<(archforge_mof::Obj, Vec<String>)> {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive()
        .filter(|o| archforge_uml::nary::is_nary(st, *o))
        .map(|a| {
            let ends = archforge_uml::nary::ends(st, a)
                .into_iter()
                .map(|e| {
                    let ty = archforge_uml::nary::end_type(st, e).map(|t| archforge_core::name_of(st, t)).unwrap_or_default();
                    format!("{} : {ty} [{}]", archforge_core::name_of(st, e), archforge_uml::figures::multiplicity(st, e))
                })
                .collect();
            (a, ends)
        })
        .collect()
}

/// The legs of n-ary association ends on diagram `d` (the active one when none is given).
fn legs_on(h: &Harness<'static, TestContext>, d: Option<&str>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = match d {
        Some(d) => st.by_uuid(archforge_mof::Uuid::parse(d).unwrap()).unwrap(),
        None => st.by_uuid(h.state().canvas.active.unwrap()).unwrap(),
    };
    st.list(d, archforge_diagram::diagram::EDGE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|e| {
            st.get(*e, archforge_diagram::edge::ELEMENT)
                .ok()
                .and_then(|v| v.as_ref())
                .is_some_and(|x| archforge_uml::nary::association_of_end(st, x).is_some())
        })
        .count()
}

/// The diamonds on the active diagram.
fn diamonds_here(h: &Harness<'static, TestContext>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap()).unwrap();
    st.list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|n| st.get(*n, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()).is_some_and(|e| archforge_uml::nary::is_nary(st, e)))
        .count()
}

/// A package's own UML structure diagram, made as a workflow makes one (AR-581): by `diagram.add`,
/// named like the package and its default from the start, the selection left as it was.
fn own_diagram(s: &mut archforge_notations::Session, package: archforge_mof::Uuid) -> archforge_mof::Uuid {
    let st = s.doc();
    let name = archforge_core::name_of(st, st.by_uuid(package).unwrap());
    let kept: Vec<String> = s.view().selection.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect();
    let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package.to_string(), "name": name });
    let d = archforge_mof::Uuid::parse(s.execute("diagram.add", &p).unwrap().value["id"].as_str().unwrap()).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": kept })).unwrap();
    d
}

/// A relationship rule broken is said in the chosen language in the canvas's words, never in the
/// engine's English: a generalization's kinds, a final general one by its name, a repeat and a
/// cycle, a realization's ends, an association's and an n-ary one's end at an enumeration or a
/// primitive type, an association class's end at an interface and at itself, and a role another
/// end has (AR-436).
#[test]
fn a_relationship_rule_broken_is_said_in_the_chosen_language() {
    use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let mut id = |cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id("uml.package.add", json!({ "name": "Sales" }));
    let [order, invoice] = ["Order", "Invoice"].map(|n| id("uml.class.add", json!({ "package": sales, "name": n })));
    let priced = id("uml.interface.add", json!({ "package": sales, "name": "Priced" }));
    let tier = id("uml.enumeration.add", json!({ "package": sales, "name": "Tier" }));
    let sku = id("uml.primitive-type.add", json!({ "package": sales, "name": "Sku" }));
    let sealed = id("uml.class.add", json!({ "package": sales, "name": "Sealed" }));
    id("uml.classifier.set", json!({ "classifier": sealed, "final": true }));
    id("uml.generalization.add", json!({ "specific": invoice, "general": order }));
    let quote = id("uml.association-class.add", json!({ "from": order, "to": invoice, "name": "Quote" }));
    let line = id("uml.association.add", json!({ "from": order, "to": invoice }));
    id("uml.association.set-end", json!({ "association": line, "end": 0, "role": "buyer" }));
    let named = |key: &str, name: &str| fmt(&tr("There is {what} named {name} already."), &[("what", &tr_ctx("refusal", key)), ("name", name)]);
    let final_words = fmt(&tr("{name} is final: nothing may specialise it. Clear \"No subclasses\" in its Properties first."), &[("name", "Sealed")]);
    for (cmd, params, said) in [
        ("uml.generalization.add", json!({ "specific": priced, "general": order }), tr("An interface specializes only an interface")),
        ("uml.generalization.add", json!({ "specific": order, "general": tier }), tr("Only an enumeration specializes an enumeration")),
        ("uml.generalization.add", json!({ "specific": order, "general": priced }), tr("A class cannot specialize an interface")),
        ("uml.generalization.add", json!({ "specific": order, "general": sealed }), final_words),
        ("uml.generalization.add", json!({ "specific": invoice, "general": order }), tr("This one specializes that one already")),
        (
            "uml.generalization.add",
            json!({ "specific": order, "general": invoice }),
            tr("That one specializes this one already, which would make a cycle"),
        ),
        ("uml.realization.add", json!({ "class": priced, "interface": priced }), tr("Only a class implements an interface")),
        ("uml.realization.add", json!({ "class": order, "interface": invoice }), tr("A class realizes only an interface")),
        ("uml.association.add", json!({ "from": order, "to": tier }), tr("An enumeration is a data type and joins no association")),
        ("uml.association.add-nary", json!({ "classes": [order, invoice, sku] }), tr("A primitive type joins no association")),
        ("uml.association-class.add", json!({ "from": priced, "to": order }), tr("An association class joins only classes")),
        (
            "uml.relationship.reconnect",
            json!({ "relationship": quote, "end": "target", "class": quote }),
            tr("An association class does not join itself"),
        ),
        ("uml.association.set-end", json!({ "association": line, "end": 1, "role": "BUYER" }), named("an association end", "buyer")),
    ] {
        let refused = run(tc, cmd, params).err().unwrap_or_default();
        assert_eq!(refused, said, "{cmd}: in German");
        assert!(!refused.is_empty() && !refused.contains(" only ") && !refused.contains(" already"), "{cmd}: not English: {refused}");
    }
    set_language("en");
}

/// A package import is worded by its visibility in the chosen language (AR-593): by the literal a
/// comparison holds, a private one as a package access and a public one as a package import,
/// and no other class's or property's literal; in a refusal, with its article.
#[test]
fn a_package_import_is_worded_by_its_visibility_in_the_chosen_language() {
    use archforge_uml::{PACKAGE_IMPORT, VisibilityKind, named_element, package_import};
    let _tc = context();
    let (public, private) = (VisibilityKind::Public.index(), VisibilityKind::Private.index());
    for (language, import, access, refused) in
        [("en", "Package import", "Package access", "a package import"), ("de", "Paketimport", "Paketzugriff", "ein Paketimport")]
    {
        set_language(language);
        let by = |class, prop, literal| UmlUi.kind_word_by(class, prop, literal);
        assert_eq!(by(PACKAGE_IMPORT, package_import::VISIBILITY, private).as_deref(), Some(access), "{language}");
        assert_eq!(by(PACKAGE_IMPORT, package_import::VISIBILITY, public).as_deref(), Some(import), "{language}");
        assert_eq!(by(PACKAGE_IMPORT, named_element::VISIBILITY, private), None, "{language}: another property");
        assert_eq!(by(archforge_uml::CLASS, package_import::VISIBILITY, private), None, "{language}: another class");
        assert_eq!(UmlUi.a_kind("package import").as_deref(), Some(refused), "{language}");
    }
    set_language("en");
}

/// The reuse chooser's rows of unnamed imports, of unnamed merges, and of unnamed dependencies, whose ids end in the
/// same eight characters show as many more as tell them apart, the whole id where only its first
/// differs, so no two rows, tooltips or accessible names read the same; one whose last eight are
/// its own, and a named one, keep theirs; in English and German.
#[test]
fn unnamed_reuse_rows_whose_ids_end_alike_show_enough_of_each_id_to_tell_them_apart() {
    use crate::uml_relate::Relate;
    let tc = context();
    let st = tc.session.as_ref().unwrap().doc();
    let model = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap()).unwrap().to_string();
    let ids = [
        "019a2bc3-2280-7000-8000-000011112222",
        "019a2bc3-2280-7000-8000-000111112222",
        "019a2bc3-2280-7000-8000-000000003333",
        "119a2bc3-2280-7000-8000-000000004444",
        "019a2bc3-2280-7000-8000-000000004444",
        "019a2bc3-2280-7000-8000-100000003333",
    ];
    for (language, import, merge, dependency) in
        [("en", "Import", "Merge", "Unnamed dependency"), ("de", "Import", "Verschmelzung", "Unbenannte Abhängigkeit")]
    {
        set_language(language);
        for (kind, word, [from, to]) in [
            (Relate::PackageImport, import, ["importing_package", "imported_package"]),
            (Relate::PackageMerge, merge, ["receiving_package", "merged_package"]),
            (Relate::Dependency, dependency, ["client", "supplier"]),
        ] {
            // The last a named one, which ends as the third does but tells itself apart by its name.
            let candidates: Vec<serde_json::Value> = ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    let name = if i == 5 { "Named" } else { "" };
                    serde_json::json!({ "id": id, "name": name, from: model, to: model, "detail": { "visibility": "public" } })
                })
                .collect();
            let rows = crate::uml_relate::rows(st, kind, &candidates);
            let names: Vec<String> = rows.iter().map(|c| c.name.clone()).collect();
            let shown = ["011112222", "111112222", "00003333", "119a2bc3-2280-7000-8000-000000004444", "019a2bc3-2280-7000-8000-000000004444"];
            let mut said: Vec<String> = shown.iter().map(|id| format!("{word} · {id}")).collect();
            said.push("Named".into());
            assert_eq!(names, said, "{language} {kind:?}");
            let mut accessible: Vec<String> = rows.iter().map(|c| c.accessible_name()).collect();
            accessible.sort();
            accessible.dedup();
            assert_eq!(accessible.len(), rows.len(), "{language} {kind:?}: every row's accessible name its own");
        }
    }
    set_language("en");
}

/// A template binding rule broken is said in the chosen language in the canvas's words, never in
/// the engine's English: an enumeration binding, a class with no parameter as the template, a data
/// type binding a class template, a template binding itself, a second binding and a cycle; on the
/// canvas in the same words (AR-436).
#[test]
fn a_binding_rule_broken_is_said_in_the_chosen_language() {
    use archforge_shell_api::i18n::tr;
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let mut id = |cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id("uml.package.add", json!({ "name": "Sales" }));
    let [repository, order, entity] = ["Repository", "Order", "Entity"].map(|n| id("uml.class.add", json!({ "package": sales, "name": n })));
    let status = id("uml.enumeration.add", json!({ "package": sales, "name": "Status" }));
    let money = id("uml.data-type.add", json!({ "package": sales, "name": "Money" }));
    id("uml.template-parameter.add", json!({ "classifier": repository, "name": "T" }));
    id("uml.template-parameter.add", json!({ "classifier": order, "name": "U" }));
    let bind = |bound: &str, template: &str| json!({ "bound": bound, "template": template, "arguments": { "T": entity } });
    id("uml.template-binding.add", bind(&order, &repository));
    for (params, said) in [
        (bind(&status, &repository), tr("Only a class, an interface or a data type binds a template")),
        (bind(&entity, &money), tr("A binding ends at a template: a class, an interface or a data type with template parameters")),
        (bind(&money, &repository), tr("A template is bound by a classifier of its own kind")),
        (bind(&repository, &repository), tr("A template does not bind itself")),
        (bind(&order, &repository), tr("This one binds that template already")),
        (bind(&repository, &order), tr("That template binds this one already, which would make a cycle")),
    ] {
        let st = tc.session.as_ref().unwrap().doc();
        let at = |key: &str| st.by_uuid(archforge_mof::Uuid::parse(params[key].as_str().unwrap()).unwrap()).unwrap();
        let drawn = crate::uml_bindings::refusal(tc.notation_uis, st, at("bound"), at("template"), None);
        assert_eq!(drawn.as_ref(), Some(&said), "the canvas says it as the engine's refusal is said");
        let refused = run(tc, "uml.template-binding.add", params).err().unwrap_or_default();
        assert_eq!(refused, said, "in German");
        assert!(!refused.is_empty() && !refused.contains(" template") && !refused.contains(" already"), "not English: {refused}");
    }
    set_language("en");
}

/// A binding argument rule broken is said in the chosen language in the binding editor's words,
/// never in the engine's English: an argument that does not fit, one missing and two missing, both
/// named with their kinds; and, as said, a constrained parameter's misfit and a built-in type's
/// name taken (AR-442).
#[test]
fn an_argument_rule_broken_is_said_in_the_chosen_language() {
    use archforge_engine::{Parameter, Reason};
    use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let mut id = |cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id("uml.package.add", json!({ "name": "Sales" }));
    let [repository, entity] = ["Repository", "Entity"].map(|n| id("uml.class.add", json!({ "package": sales, "name": n })));
    let money = id("uml.data-type.add", json!({ "package": sales, "name": "Money" }));
    id("uml.template-parameter.add", json!({ "classifier": repository, "name": "T" }));
    id("uml.template-parameter.add", json!({ "classifier": repository, "name": "K", "kind": "data-type" }));
    let bind = |arguments: serde_json::Value| json!({ "bound": entity, "template": repository, "arguments": arguments });
    let named = |name: &str, kind: &str| fmt(&tr("{name} ({kind})"), &[("name", name), ("kind", &tr(kind))]);
    let both = fmt(&tr("{names} and {last}"), &[("names", &named("T", "class")), ("last", &named("K", "data type"))]);
    let each = "{names} have no default, so each needs an argument.";
    assert_ne!(tr(each), each, "the two missing are said in German");
    for (params, said) in [
        (bind(json!({ "T": money, "K": money })), fmt(&tr("Arguments for {name} must be classes."), &[("name", "T")])),
        (bind(json!({ "K": money })), fmt(&tr("{name} needs an argument: pick a class."), &[("name", "T")])),
        (bind(json!({})), fmt(&tr(each), &[("names", &both)])),
    ] {
        let refused = run(tc, "uml.template-binding.add", params).err().unwrap_or_default();
        assert_eq!(refused, said, "in German");
    }
    let taken = Reason::BuiltInTaken { kind: "class", name: "Integer".into() };
    let words = &tr("The package {types} holds {what} named {name}, where that built-in type is kept: rename it to use the built-in type.");
    assert_ne!(words, "The package {types} holds {what} named {name}, where that built-in type is kept: rename it to use the built-in type.");
    let what = tr_ctx("refusal", "a class");
    assert_eq!(archforge_shell_api::panels::said(UIS, &taken), Some(fmt(words, &[("types", "Types"), ("what", &what), ("name", "Integer")])));
    let constrained = Parameter { name: "T".into(), kind: "class", constraint: Some("Entity".into()), ..Parameter::default() };
    let words = fmt(&tr("Arguments for {name} must be {constraint} or specialise it."), &[("name", "T"), ("constraint", "Entity")]);
    assert_eq!(archforge_shell_api::panels::said(UIS, &Reason::Misfit(Box::new(constrained))), Some(words));
    set_language("en");
}

/// What UML's commands refuse that a screen shows as it is given is said in every language, never in
/// the engine's English and never with an id (AR-1052): something else that has the name of the package
/// Types where Archforge would make it (found by AR-998), what the package Types keeps, a multiplicity
/// that does not read, two parameters of one name, an extension's name, a stereotype's property typed by
/// a class, and more literals, qualifiers or classifiers than there may be.
#[test]
fn what_a_command_refuses_is_said_in_every_language() {
    use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
    use serde_json::json;
    type Case = (&'static str, serde_json::Value, &'static str, Vec<(&'static str, String)>);
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    // Each case with the English its row is keyed by and the parts of it; "a class" and "a profile" are
    // said in the language too.
    let in_every_language = |tc: &mut TestContext, cases: Vec<Case>| {
        for language in ["en", "de", "es", "fr", "ja", "pt-PT", "zh-Hans"] {
            set_language(language);
            for (cmd, params, words, parts) in &cases {
                assert_eq!(tr(words) == *words, language == "en", "{language}: a row for {words}");
                let parts: Vec<(&str, String)> =
                    parts.iter().map(|(key, part)| (*key, if *key == "what" { tr_ctx("refusal", part) } else { part.clone() })).collect();
                let parts: Vec<(&str, &str)> = parts.iter().map(|(key, part)| (*key, part.as_str())).collect();
                assert_eq!(run(tc, cmd, params.clone()).err(), Some(fmt(&tr(words), &parts)), "{language}: {cmd}");
            }
        }
        set_language("en");
    };

    let tc = &mut context();
    id(tc, "uml.profile.add", json!({ "name": "types" }));
    let sales = id(tc, "uml.package.add", json!({ "name": "Sales" }));
    let order = id(tc, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let taken = "There is {what} named {name} where Archforge would make a package of its own. Rename {name} first.";
    let parts = vec![("what", "a profile".into()), ("name", "types".into())];
    in_every_language(tc, vec![("uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }), taken, parts)]);

    let tc = &mut context();
    let sales = id(tc, "uml.package.add", json!({ "name": "Sales" }));
    let order = id(tc, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    id(tc, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let types = named(tc, archforge_uml::PACKAGE, archforge_uml::members::TYPES).to_string();
    let integer = named(tc, archforge_uml::PRIMITIVE_TYPE, "Integer").to_string();
    let profile = id(tc, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = id(tc, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let association = id(tc, "uml.association.add", json!({ "from": order, "to": order }));
    let tier = id(tc, "uml.enumeration.add", json!({ "package": sales, "name": "Tier" }));
    let object = id(tc, "uml.object.add", json!({ "package": sales }));
    for i in 0..archforge_uml::members::MAX_LITERALS {
        id(tc, "uml.literal.add", json!({ "enumeration": tier, "name": format!("l{i}") }));
    }
    for i in 0..archforge_uml::qualifiers::MAX_QUALIFIERS {
        id(tc, "uml.qualifier.add", json!({ "association": association, "end": 0, "name": format!("q{i}") }));
    }
    let many: Vec<String> = (0..=archforge_uml::objects::MAX_CLASSIFIERS)
        .map(|i| id(tc, "uml.class.add", json!({ "package": sales, "name": format!("C{i}") })))
        .collect();
    let pay = |parameters: serde_json::Value| json!({ "class": order, "name": "pay", "parameters": parameters });
    let counted = |typed: &str| pay(json!([{ "name": "to", "multiplicity": typed }]));
    let attribute = |name: &str, ty: &str| json!({ "class": entity, "name": name, "type": ty });
    let words = |key, part: &str| vec![(key, part.to_string())];
    let most = |key, n: usize| vec![(key, n.to_string())];
    in_every_language(
        tc,
        vec![
            (
                "uml.primitive-type.rename",
                json!({ "primitive_type": integer, "name": "Whole" }),
                "{name} is a built-in type. It never changes and stays in {types}.",
                vec![("name", "Integer".into()), ("types", "Types".into())],
            ),
            (
                "uml.class.add",
                json!({ "package": types, "name": "String" }),
                "The package {owner} keeps the name {name} for a built-in type.",
                vec![("owner", "Types".into()), ("name", "String".into())],
            ),
            ("uml.operation.add", counted("some"), "Type a whole number, a range such as 2..5, or *.", Vec::new()),
            ("uml.operation.add", counted("*..2"), "The lower bound cannot be *.", Vec::new()),
            ("uml.operation.add", counted("5..2"), "The upper bound must be at least {lower}.", words("lower", "5")),
            (
                "uml.operation.add",
                counted("9999999999"),
                "A bound can be at most {max}.",
                vec![("max", archforge_uml::members::MAX_BOUND.to_string())],
            ),
            (
                "uml.operation.add",
                pay(json!([{ "name": "to" }, { "name": "to" }])),
                "Two parameters are named {name}. Give one of them another name.",
                words("name", "to"),
            ),
            (
                "uml.attribute.add",
                attribute("base_Class", ""),
                "A stereotype keeps names that start with {prefix} for its extensions. Give {name} another name.",
                vec![("prefix", archforge_uml::profiles::BASE.into()), ("name", "base_Class".into())],
            ),
            (
                "uml.attribute.add",
                attribute("of", &order),
                "{name} is {what}. A stereotype's property is typed by a primitive type, an enumeration or a data type.",
                vec![("name", "Order".into()), ("what", "a class".into())],
            ),
            (
                "uml.literal.add",
                json!({ "enumeration": tier, "name": "more" }),
                "An enumeration holds at most {n} literals.",
                most("n", archforge_uml::members::MAX_LITERALS),
            ),
            (
                "uml.qualifier.add",
                json!({ "association": association, "end": 0, "name": "more" }),
                "An end holds at most {max} qualifiers.",
                most("max", archforge_uml::qualifiers::MAX_QUALIFIERS),
            ),
            (
                "uml.object.set",
                json!({ "object": object, "classifiers": many }),
                "An object has at most {max} classifiers.",
                most("max", archforge_uml::objects::MAX_CLASSIFIERS),
            ),
        ],
    );
}

/// A generalization set's grouping rule, an association end's aggregation rule and an n-ary
/// association's count of ends broken are said in the chosen language, never in the engine's
/// English: a set of no member, of too many, of generalizations to different classes, an end
/// aggregating beside one that does, a composition's whole allowing more than one or made
/// navigable, an n-ary end aggregating, and too few or too many ends (AR-442).
#[test]
fn a_set_or_an_association_end_rule_broken_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    use archforge_shell_api::i18n::{fmt, tr, trn};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id(tc, "uml.package.add", json!({ "name": "Sales" }));
    let [payment, card, product, voucher, order, line] =
        ["Payment", "Card", "Product", "Voucher", "Order", "Line"].map(|n| id(tc, "uml.class.add", json!({ "package": sales, "name": n })));
    let to_payment = id(tc, "uml.generalization.add", json!({ "specific": card, "general": payment }));
    let to_product = id(tc, "uml.generalization.add", json!({ "specific": voucher, "general": product }));
    let binary = id(tc, "uml.association.add", json!({ "from": order, "to": line }));
    let nary = id(tc, "uml.association.add-nary", json!({ "classes": [order, line, card] }));
    let end = |e: u8, field: &str, value: serde_json::Value| json!({ "association": binary, "end": e, field: value });
    let set_end = "uml.association.set-end";
    let refused = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).err().unwrap_or_default();
    let set = |gens: Vec<&String>| json!({ "generalizations": gens, "name": "Kinds" });
    assert_eq!(refused(tc, "uml.generalization-set.add", set(vec![])), tr("A set groups at least one generalization."));
    let pair = |specific: &str, general: &str| fmt(&tr("{specific} specialises {general}"), &[("specific", specific), ("general", general)]);
    let both = fmt(&tr("{names} and {last}"), &[("names", &pair("Card", "Payment")), ("last", &pair("Voucher", "Product"))]);
    let differ = format!("{both}. {}", tr("A set groups generalizations of one class."));
    let said = refused(tc, "uml.generalization-set.add", set(vec![&to_payment, &to_product]));
    assert_eq!(said, differ, "in German");
    id(tc, set_end, end(0, "multiplicity", json!("*")));
    let whole_many = tr("A composition's whole allows one at most: set the other end's multiplicity to 1 or 0..1 first.");
    assert_eq!(refused(tc, set_end, end(1, "aggregation", json!("composite"))), whole_many);
    id(tc, set_end, end(0, "multiplicity", json!("1")));
    id(tc, set_end, end(1, "aggregation", json!("composite")));
    for (cmd, p, said) in [
        (set_end, end(0, "aggregation", json!("shared")), tr("The other end has an aggregation already: only the part's end has one.")),
        (set_end, end(0, "multiplicity", json!("*")), tr("This end is a composition's whole, which allows one at most.")),
        (set_end, end(0, "navigable", json!(true)), tr("The whole's end of an aggregation or composition is not navigable.")),
        (
            set_end,
            json!({ "association": nary, "end": 0, "aggregation": "shared" }),
            tr("An n-ary association's ends are not aggregations: only a binary association has a whole and a part."),
        ),
        ("uml.association.add-nary", json!({ "classes": [order, line] }), tr("An n-ary association needs three ends or more.")),
        ("uml.association.add-nary", json!({ "classes": vec![&order; 33] }), fmt(&tr("An association takes at most {n} ends"), &[("n", "32")])),
        ("uml.association.remove-end", json!({ "association": nary, "end": 0 }), tr("An n-ary association needs three ends or more.")),
    ] {
        assert_eq!(refused(tc, cmd, p), said, "in German");
    }
    // A set's most members, said with the plural form its count takes: one and many differ.
    let most = |max: usize| archforge_shell_api::panels::said(UIS, &Reason::TooMany { kind: "generalization", max });
    let form = |n| trn("A set groups at most {n} generalization.", "A set groups at most {n} generalizations.", n);
    assert_eq!((most(256), most(1)), (Some(form(256)), Some(form(1))));
    assert_ne!(form(1), form(256).replace("256", "1"), "German has a singular");
    set_language("en");
}

/// A package merge refused by a merge rule is said in the chosen language, naming the packages by
/// their paths: a cycle of merges it would close, by its route, saying how many packages a route
/// cut short leaves out, and a merged package that holds the receiving one or that the receiving
/// one holds, each the right way round; another merge rule is left to the engine's sentence
/// (AR-610).
#[test]
fn a_merge_violation_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let token = |tc: &TestContext| {
        let at = tc.session.as_ref().unwrap().token();
        json!({ "history": at.history, "revision": at.revision })
    };
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let merge = |tc: &mut TestContext, receiving: &str, merged: &str| {
        let p = json!({ "receiving_package": receiving, "merged_package": merged, "expected_revision": token(tc) });
        run(tc, "uml.package-merge.add", p)
    };
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(tc, "uml.package.add", json!({ "name": n })));
    let orders = id(tc, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    merge(tc, &sales, &shared).unwrap();
    let root = "Commerce platform";
    let cycle = format!(
        "Diese Verschmelzung würde einen Kreis von Verschmelzungen schließen: {root}::Shared → {root}::Sales → {root}::Shared. \
         Ein Paket verschmilzt nie mit sich selbst, weder direkt noch über andere. Es wurde nichts geändert."
    );
    assert_eq!(merge(tc, &shared, &sales), Err(cycle));
    let holds = format!(
        "{root}::Sales enthält {root}::Sales::Orders, und ein Paket kann kein Paket verschmelzen, in dem es selbst liegt. \
         Wählen Sie ein Paket, das {root}::Sales::Orders nicht enthält. Es wurde nichts geändert."
    );
    assert_eq!(merge(tc, &orders, &sales), Err(holds));
    let held = format!(
        "{root}::Sales enthält {root}::Sales::Orders, und ein Paket kann kein Paket verschmelzen, das in ihm liegt. \
         Wählen Sie ein Paket außerhalb von {root}::Sales. Es wurde nichts geändert."
    );
    assert_eq!(merge(tc, &sales, &orders), Err(held));
    let violation = |rule, route: &[&str], omitted| {
        let route = route.iter().map(|p| (*p).into()).collect();
        Reason::MergeViolation(Box::new(archforge_engine::MergeViolation { rule, route, omitted }))
    };
    // A route cut short says how many packages it leaves out before the receiving package.
    let cut = |omitted| archforge_shell_api::panels::said(UIS, &violation("merge.general.C1", &["A", "B", "A"], omitted));
    let said = |more: &str| {
        format!(
            "Diese Verschmelzung würde einen Kreis von Verschmelzungen schließen: A → B → {more}A. \
             Ein Paket verschmilzt nie mit sich selbst, weder direkt noch über andere. Es wurde nichts geändert."
        )
    };
    assert_eq!([cut(0), cut(1), cut(5)], [said(""), said("… und 1 weiteres Paket → "), said("… und 5 weitere Pakete → ")].map(Some));
    let other = violation("merge.general.C4", &["Sales"], 0);
    assert_eq!(archforge_shell_api::panels::said(UIS, &other), None, "another rule: the engine's sentence");
    let short = violation("merge.general.C2", &["Sales"], 0);
    assert_eq!(archforge_shell_api::panels::said(UIS, &short), None, "a route without both packages: the engine's sentence");
    set_language("en");
}

/// A package merge's finding is said in the chosen language by its rule's clause and its sources
/// (401-20): broken, not checkable, or told; a rule the merge rules do not hold, by its id. Each
/// source's path joins its names by ` › ` as every path in the window does, so a name holding `::`
/// stays whole, and a merge's two ends by ` → `.
#[test]
fn a_merge_finding_is_said_by_its_rules_clause_in_the_chosen_language() {
    use archforge_uml::findings::Site;
    let _ = context();
    let site = |names: &[&str]| Site::Element(names.iter().copied().collect());
    let totals = [site(&["Sales", "Order", "total"]), site(&["Shared", "Order", "total"])];
    let said = |status| crate::uml_findings::merge_said("merge.property.C1", status, &totals);
    let sources = "Sales › Order › total · Shared › Order › total";
    assert_eq!(
        [said("violation"), said("unresolved"), said("diagnostic")],
        [
            format!("Package merge rule UML 2.5.1 §12.2.3.6 C1 is broken: {sources}"),
            format!("Package merge rule UML 2.5.1 §12.2.3.6 C1 could not be checked: {sources}"),
            format!("Package merge rule UML 2.5.1 §12.2.3.6 C1: {sources}"),
        ]
    );
    assert_eq!(
        crate::uml_findings::merge_said("merge.retired.C9", "violation", &[site(&["Sales"])]),
        "Package merge rule merge.retired.C9 is broken: Sales"
    );
    let between = Site::Between([["Model", "Sales"].into_iter().collect(), ["Model", "A::B"].into_iter().collect()]);
    assert_eq!(
        crate::uml_findings::merge_said("merge.general.C5", "unresolved", &[between]),
        "Package merge rule UML 2.5.1 §12.2.3.3 C5 could not be checked: Model › Sales → Model › A::B"
    );
    set_language("de");
    assert_eq!(
        [said("violation"), said("unresolved")],
        [
            format!("Merge-Regel UML 2.5.1 §12.2.3.6 C1 ist verletzt: {sources}"),
            format!("Merge-Regel UML 2.5.1 §12.2.3.6 C1 konnte nicht geprüft werden: {sources}"),
        ]
    );
    set_language("en");
}

/// A merge's validation is clean only without violations (401-20): every other status, a refused
/// read among them, has the warning mark before its words, so they never rest on colour alone; a
/// status the listing does not give, or a merge it does not name, says nothing.
#[test]
fn only_a_merge_without_violations_is_said_without_a_warning_mark() {
    use crate::uml_merges::{Validation, status_said};
    let _ = context();
    let read = |status: Option<&str>, total| -> Result<Validation, String> {
        Ok(Validation { status: status.map(str::to_string), total, findings: Vec::new(), omitted: 0 })
    };
    let clean = |read: Result<Validation, String>| status_said(&read).map(|(_, clean)| clean);
    let statuses = [
        read(Some("noViolations"), 0),
        read(Some("notFullyVerified"), 1),
        read(Some("violations"), 0),
        read(Some("violations"), 2),
        Err("refused".into()),
    ];
    assert_eq!(statuses.map(clean), [Some(true), Some(false), Some(false), Some(false), Some(false)]);
    assert_eq!([read(None, 0), read(Some("retired"), 0)].map(clean), [None, None], "nothing said");
}

/// A page of `total` findings from `offset`, `size` of them, as `uml.package-merge.findings` answers,
/// its next cursor the offset after it while findings follow, or always with `endless`.
fn findings_page(total: u64, offset: u64, size: u64, endless: bool) -> serde_json::Value {
    let findings: Vec<_> = (offset..(offset + size).min(total))
        .map(|i| serde_json::json!({ "rule": "merge.property.C1", "status": "violation", "subjects": [], "paths": [format!("p{i}")], "path_names": [[[format!("p{i}")]]] }))
        .collect();
    let mut page = serde_json::json!({ "total": total, "findings": findings });
    if endless || offset + size < total {
        page["next_cursor"] = serde_json::json!((offset + size).to_string());
    }
    page
}

/// A merge's Properties read every page of its findings, however many (401-20): 2,500 findings,
/// 25 pages, all listed, none omitted, each page asked for by the cursor the one before gave.
#[test]
fn a_merge_with_thousands_of_findings_lists_every_page() {
    let mut asked = Vec::new();
    let (total, found, omitted) = crate::uml_merges::pages(|cursor| {
        asked.push(cursor.clone());
        let offset = cursor.as_str().map_or(0, |c| c.parse().unwrap());
        Ok(findings_page(2_500, offset, 100, false))
    })
    .unwrap();
    assert_eq!((total, found.len(), omitted, asked.len()), (2_500, 2_500, 0, 25));
    assert_eq!(found.last().unwrap().paths, [archforge_uml::findings::Site::Element(["p2499"].into_iter().collect())]);
    assert_eq!(asked[..2], [serde_json::Value::Null, serde_json::json!("100")]);
}

/// A cursor that never ends, as no page should give, is followed one page past those its total
/// fills, then stopped (401-20): what was read is listed, and the status says the list is partial
/// with how many findings it leaves out, never silently, under the warning mark. In English and
/// German.
#[test]
fn a_cursor_that_never_ends_is_stopped_and_the_list_is_said_partial() {
    use crate::uml_merges::{Validation, status_said};
    let _ = context();
    let mut asked = 0;
    let (total, findings, omitted) = crate::uml_merges::pages(|_| {
        asked += 1;
        Ok(findings_page(250, 0, 1, true))
    })
    .unwrap();
    assert_eq!((total, findings.len(), omitted, asked), (250, 4, 246, 4), "three pages its total fills, and one more");
    let read = Ok(Validation { status: Some("violations".into()), total, findings, omitted });
    let words = [
        ("en", "Violations: 250 merge rule findings. The list is partial: 246 findings could not be read."),
        ("de", "Verstöße: 250 Befunde der Merge-Regeln. Die Liste ist unvollständig: 246 Befunde konnten nicht gelesen werden."),
    ];
    for (language, said) in words {
        set_language(language);
        assert_eq!(status_said(&read), Some((said.to_string(), false)), "{language}");
    }
    let clean = Ok(Validation { status: Some("noViolations".into()), total: 0, findings: Vec::new(), omitted: 1 });
    assert_eq!(status_said(&clean).map(|(_, clean)| clean), Some(false), "a partial list is never clean");
    set_language("en");
}

/// AR-632: a model whose stored merges break a merge rule about their two packages alone is invalid
/// as stored, in the chosen language: what was found, a cycle of merges or a merge of nested
/// packages, and each such merge on itself, by its route or its two packages and the way to resolve
/// it. A model whose merges break none is not.
#[test]
fn the_merges_of_a_model_invalid_as_stored_are_said_in_the_chosen_language() {
    use serde_json::json;
    let tc = &mut context();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(tc, "uml.package.add", json!({ "name": n })));
    let orders = id(tc, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let at = tc.session.as_ref().unwrap().token();
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
    let first = id(tc, "uml.package-merge.add", p);
    let doc = tc.session.as_ref().unwrap().doc();
    assert_eq!(UmlUi.invalid_stored(doc), None, "merges that break none");
    let notations = &archforge_notations::NOTATIONS;
    let (tables, junctions) = notations.storage();
    let rows = archforge_mof::rows::snapshot(doc, &tables, &junctions).unwrap();
    // The model with stored merges no edit makes, each `(receiving, merged)`, given back with them.
    let stored = |merges: &[(&str, &str)]| {
        let later = std::sync::atomic::AtomicU64::new(1);
        let ids = move || Uuid::v7(1_761_670_900_000 + later.fetch_add(1, std::sync::atomic::Ordering::Relaxed), [9; 10]);
        let mut st = notations.store(Box::new(ids)).unwrap();
        archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
        let obj = |st: &archforge_mof::Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        let made: Vec<archforge_mof::Obj> = merges
            .iter()
            .map(|(receiving, merged)| {
                let m = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
                st.set(m, archforge_uml::package_merge::MERGED_PACKAGE, archforge_mof::Value::Ref(obj(&st, merged))).unwrap();
                st.push(obj(&st, receiving), archforge_uml::package::PACKAGE_MERGE, archforge_mof::Value::Ref(m)).unwrap();
                m
            })
            .collect();
        let first = obj(&st, &first);
        (st, first, made)
    };
    set_language("de");
    let root = "Commerce platform";
    let remove = "Entfernen Sie eine Verschmelzung, um diesen Befund zu beheben.";
    let this = "Entfernen Sie diese Verschmelzung, um diesen Befund zu beheben.";
    let (st, first, made) = stored(&[(&shared, &sales), (&orders, &sales)]);
    let found = UmlUi.invalid_stored(&st).unwrap();
    assert_eq!(found.found, "Kreis von Verschmelzungen gefunden. Verschmelzung verschachtelter Pakete gefunden.");
    assert_eq!(found.total, 3);
    let said: std::collections::BTreeSet<(archforge_mof::Obj, String)> = found.findings.into_iter().map(|f| (f.element, f.text)).collect();
    let want = [
        (first, format!("Kreis von Verschmelzungen: {root}::Sales → {root}::Shared → {root}::Sales. {remove}")),
        (made[0], format!("Kreis von Verschmelzungen: {root}::Shared → {root}::Sales → {root}::Shared. {remove}")),
        (made[1], format!("{root}::Sales::Orders verschmilzt {root}::Sales, das es enthält. {this}")),
    ];
    assert_eq!(said, want.into_iter().collect(), "each on its merge");
    let (st, _, made) = stored(&[(&sales, &orders)]);
    let found = UmlUi.invalid_stored(&st).unwrap();
    assert_eq!((found.found.as_str(), found.total), ("Verschmelzung verschachtelter Pakete gefunden.", 1), "no cycle");
    let held = format!("{root}::Sales verschmilzt {root}::Sales::Orders, das in ihm liegt. {this}");
    assert_eq!(found.findings, [archforge_shell_api::notation_ui::Problem { element: made[0], text: held }]);
    set_language("en");
}

/// A merge check that reached its depth or work limit is said in the chosen language with the cap,
/// and that trying again reaches it as well (AR-627); a limit no sentence names is left to the
/// engine's sentence.
#[test]
fn a_merge_check_that_reached_its_limits_is_said_with_the_cap() {
    use archforge_engine::{Reason, ResourceLimit};
    let said = |resource, attempted, cap| {
        archforge_shell_api::panels::said(UIS, &Reason::ResourceLimit(Box::new(ResourceLimit { resource, attempted, cap })))
    };
    let _ = context();
    let depth = "The package merge rules could not all be checked: what they read is nested more than 256 levels deep. \
                 Nothing is stored unchecked, and trying again reaches the same limit. Nothing was changed.";
    let work = "The package merge rules could not all be checked: checking them would take more than 2000000 steps. \
                Nothing is stored unchecked, and trying again reaches the same limit. Nothing was changed.";
    assert_eq!([said("depth", 257, 256), said("work", 2_000_001, 2_000_000)], [Some(depth.into()), Some(work.into())]);
    assert_eq!(said("bytes", 9, 8), None, "a limit no sentence names");
    set_language("de");
    let german = "Die Regeln der Paketverschmelzung konnten nicht alle geprüft werden: Was sie lesen, ist mehr als 256 Ebenen tief verschachtelt. \
                  Ungeprüft wird nichts gespeichert, und ein erneuter Versuch erreicht dieselbe Grenze. Es wurde nichts geändert.";
    assert_eq!(said("depth", 257, 256).as_deref(), Some(german));
    set_language("en");
}

/// A package import's end that is no package of the model is said by which end it is and what it
/// is, in the chosen language (400-14); an end with no direction, or a kind no catalogue names, is
/// left to the engine's sentence.
#[test]
fn a_package_imports_wrong_end_is_said_by_the_end() {
    use archforge_engine::{End, Reason};
    let wrong = |end, kind| archforge_shell_api::panels::said(UIS, &Reason::WrongEnd { relationship: "package import", end, kind });
    let _ = context();
    let importing = "The importing end is a class, not a package of this model. A package import joins two packages; nothing was changed.";
    let imported = "The imported end is an interface, not a package of this model. A package import joins two packages; nothing was changed.";
    assert_eq!([wrong(End::Source, "class"), wrong(End::Target, "interface")], [Some(importing.into()), Some(imported.into())]);
    assert_eq!(wrong(End::Any, "class"), None, "no direction");
    assert_eq!(wrong(End::Source, "widget"), None, "a kind no catalogue names");
    set_language("de");
    let german = "Das importierte Ende ist eine Klasse, kein Paket dieses Modells. Ein Paketimport verbindet zwei Pakete; es wurde nichts geändert.";
    assert_eq!(wrong(End::Target, "class").as_deref(), Some(german));
    set_language("en");
}

/// A conversion's refusals are said in the chosen language (AR-708): a merge's end that is no
/// package of the model by which end it is, the kind the relationship is already by that kind, and
/// an import's visibility not given; a kind no sentence names is left to the engine's sentence.
#[test]
fn a_conversion_refused_is_said_in_the_chosen_language() {
    use archforge_engine::{End, Reason};
    let said = |reason: Reason| archforge_shell_api::panels::said(UIS, &reason);
    let merge_end = |end| Reason::WrongEnd { relationship: "package merge", end, kind: "class" };
    let same = |relationship| Reason::SameKind { relationship };
    let _ = context();
    let english = [
        "The receiving end is a class, not a package of this model. A package merge joins two packages; nothing was changed.",
        "The merged end is a class, not a package of this model. A package merge joins two packages; nothing was changed.",
        "This relationship is a dependency already. Choose a package import or a package merge.",
        "This relationship is a package import already. Choose a dependency or a package merge.",
        "This relationship is a package merge already. Choose a dependency or a package import.",
        "A package import is public or private. Choose one of the two; nothing was changed.",
    ];
    let all = || {
        [merge_end(End::Source), merge_end(End::Target), same("dependency"), same("package import"), same("package merge"), Reason::VisibilityNeeded]
            .map(said)
    };
    assert_eq!(all(), english.map(|e| Some(e.to_string())));
    assert_eq!((said(merge_end(End::Any)), said(same("association"))), (None, None), "no direction, a kind no sentence names");
    set_language("de");
    let german = [
        "Das empfangende Ende ist eine Klasse, kein Paket dieses Modells. Eine Paketverschmelzung verbindet zwei Pakete; es wurde nichts geändert.",
        "Das verschmolzene Ende ist eine Klasse, kein Paket dieses Modells. Eine Paketverschmelzung verbindet zwei Pakete; es wurde nichts geändert.",
        "Diese Beziehung ist bereits eine Abhängigkeit. Wählen Sie einen Paketimport oder eine Paketverschmelzung.",
        "Diese Beziehung ist bereits ein Paketimport. Wählen Sie eine Abhängigkeit oder eine Paketverschmelzung.",
        "Diese Beziehung ist bereits eine Paketverschmelzung. Wählen Sie eine Abhängigkeit oder einen Paketimport.",
        "Ein Paketimport ist öffentlich oder privat. Wählen Sie eines von beiden; es wurde nichts geändert.",
    ];
    assert_eq!(all(), german.map(|g| Some(g.to_string())));
    set_language("en");
}

/// A conversion refused over its lines is said in the chosen language (AR-709): a label of a text
/// slot neither kind has, by the slot and the diagram, and a relationship shown as more than one
/// line, by the diagram and the lines.
#[test]
fn a_conversion_refused_over_its_lines_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    let said = |reason: &Reason| archforge_shell_api::panels::said(UIS, reason);
    let slot = Reason::InvalidLabelSlot { slot: "colour".into(), diagram: "Sales overview".into() };
    let twice = Reason::DuplicateAppearanceIntegrity { diagram: "Sales overview".into(), edges: Box::new(["e1".into(), "e2".into()]) };
    let _ = context();
    let english = [
        "A line of this relationship on the diagram Sales overview has a label of the unknown text colour, which a conversion cannot weigh. Remove that label first; nothing was changed.",
        "The diagram Sales overview shows this relationship as more than one line: e1, e2. Remove the extra lines first; nothing was changed.",
    ];
    assert_eq!([said(&slot), said(&twice)], english.map(|e| Some(e.to_string())));
    set_language("de");
    let german = [
        "Eine Linie dieser Beziehung im Diagramm Sales overview hat eine Beschriftung des unbekannten Texts colour, die eine Umwandlung nicht beurteilen kann. Entfernen Sie diese Beschriftung zuerst; es wurde nichts geändert.",
        "Das Diagramm Sales overview zeigt diese Beziehung als mehr als eine Linie: e1, e2. Entfernen Sie zuerst die überzähligen Linien; es wurde nichts geändert.",
    ];
    assert_eq!([said(&slot), said(&twice)], german.map(|g| Some(g.to_string())));
    set_language("en");
}

/// A conversion refused over the model's references to it is said in the chosen language
/// (AR-710): a reference the new kind cannot fill, by the referrer and the field; a stereotype that
/// does not extend the new kind; and one the relationship chosen in its place carries with other
/// values. And over the relationship to reuse in its place (AR-711): several, none chosen. And a
/// conversion applied (AR-712): no longer the one reviewed; and its token applied already, none a
/// preview gave, or one the session cannot vouch for (AR-713).
#[test]
fn a_conversion_refused_over_its_references_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    let said = |reason: &Reason| archforge_shell_api::panels::said(UIS, reason);
    let reasons = [
        Reason::UnsupportedReferenceMapping { referrer: "Audit trail".into(), field: "supplier".into() },
        Reason::InapplicableStereotype { stereotype: "Legacy".into(), metaclass: "PackageImport".into() },
        Reason::ConflictingStereotype { stereotype: "Tracked".into(), property: "level".into() },
        Reason::SurvivorNeeded { candidates: Box::new(["d-1".into(), "d-2".into()]) },
        Reason::ReviewRequired,
        Reason::PreviewSpent { old: "d-1".into(), new: "i-1".into() },
        Reason::PreviewTokenMissing,
        Reason::PreviewUnverifiable,
    ];
    let _ = context();
    let english = [
        "Audit trail refers to this relationship as its supplier, which the new kind cannot be. Change that reference first; nothing was changed.",
        "The stereotype «Legacy» on this relationship does not extend PackageImport, the new kind. Remove it from this relationship first; nothing was changed.",
        "«Tracked» is applied to the relationship chosen in its place too, with other values of level. Make them agree first; nothing was changed.",
        "Several relationships of the new kind join these two elements in this direction already. Choose the one to reuse in its place; nothing was changed.",
        "The model has changed since this conversion was reviewed. Review it again before applying it; nothing was changed.",
        "This conversion has been applied already, so it is not applied again. Review it again to convert once more; nothing was changed.",
        "This conversion has no review to apply. Review it first, then apply it; nothing was changed.",
        "This conversion's review can no longer be checked. Review it again before applying it; nothing was changed.",
    ];
    assert_eq!(reasons.each_ref().map(said), english.map(|e| Some(e.to_string())));
    set_language("de");
    let german = [
        "Audit trail verweist auf diese Beziehung als supplier, was die neue Art nicht sein kann. Ändern Sie zuerst diesen Verweis; es wurde nichts geändert.",
        "Der Stereotyp «Legacy» an dieser Beziehung erweitert nicht PackageImport, die neue Art. Entfernen Sie ihn zuerst von dieser Beziehung; es wurde nichts geändert.",
        "«Tracked» ist auch auf die an ihrer Stelle gewählte Beziehung angewendet, mit anderen Werten von level. Gleichen Sie sie zuerst an; es wurde nichts geändert.",
        "Mehrere Beziehungen der neuen Art verbinden diese beiden Elemente bereits in dieser Richtung. Wählen Sie die, die an ihrer Stelle wiederverwendet werden soll; es wurde nichts geändert.",
        "Das Modell hat sich geändert, seit diese Umwandlung geprüft wurde. Prüfen Sie sie erneut, bevor Sie sie anwenden; es wurde nichts geändert.",
        "Diese Umwandlung wurde bereits angewendet und wird daher nicht erneut angewendet. Prüfen Sie sie erneut, um noch einmal umzuwandeln; es wurde nichts geändert.",
        "Zu dieser Umwandlung gibt es keine Prüfung, die angewendet werden kann. Prüfen Sie sie zuerst und wenden Sie sie dann an; es wurde nichts geändert.",
        "Die Prüfung dieser Umwandlung lässt sich nicht mehr bestätigen. Prüfen Sie sie erneut, bevor Sie sie anwenden; es wurde nichts geändert.",
    ];
    assert_eq!(reasons.each_ref().map(said), german.map(|g| Some(g.to_string())));
    set_language("en");
}

/// A profile's and a stereotype's own rules, refused by the engine, are said in the chosen language:
/// a profile applied twice or not applied, the metaclasses a stereotype may not extend, an
/// extension end, a property whose values are set, and a full profile (AR-445).
#[test]
fn a_profile_rule_refused_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    use archforge_shell_api::i18n::{fmt, tr, trn};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let refused = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).err().unwrap_or_default();
    let [commerce, tools] = ["Commerce", "Tools"].map(|n| id(tc, "uml.package.add", json!({ "name": n })));
    let [order, customer] = ["Order", "Customer"].map(|n| id(tc, "uml.class.add", json!({ "package": commerce, "name": n })));
    let persistence = id(tc, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = id(tc, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    let table = id(tc, "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    id(tc, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    let pair = |package: &str| [("package", package.to_string()), ("profile", "Persistence".to_string())];
    let filled = |template: String, args: &[(&str, String)]| fmt(&template, &args.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>());
    let already = filled(tr("{package} applies {profile} already."), &pair("Commerce"));
    assert_eq!(already, "Commerce wendet Persistence bereits an.", "the language is German");
    assert_eq!(refused(tc, "uml.profile.apply", json!({ "package": commerce, "profile": persistence })), already);
    let not_applied = filled(tr("{package} does not apply {profile}."), &pair("Tools"));
    assert_eq!(refused(tc, "uml.profile.unapply", json!({ "package": tools, "profile": persistence })), not_applied);
    // The metaclasses a stereotype may not extend, with the ones it may.
    let offered = "Class, Interface, Enumeration, DataType, Property, Operation, Association, Generalization, Package".to_string();
    let extends = |names: serde_json::Value| json!({ "stereotype": entity, "extends": names });
    let named = |name: &str| [("name", name.to_string()), ("metaclasses", offered.clone())];
    let not_yet = filled(tr("Stereotypes can't extend the UML metaclass {name} yet. A stereotype extends {metaclasses}."), &named("Actor"));
    assert_eq!(refused(tc, "uml.stereotype.set", extends(json!(["Actor"]))), not_yet);
    let none = filled(tr("{name} is not a metaclass a stereotype can extend. A stereotype extends {metaclasses}."), &named("Table"));
    assert_eq!(refused(tc, "uml.stereotype.set", extends(json!(["Table"]))), none);
    let twice = fmt(&tr("{name} is named twice. Name each metaclass once."), &[("name", "Class")]);
    assert_eq!(refused(tc, "uml.stereotype.set", extends(json!(["Class", "Class"]))), twice);
    let most = fmt(&tr("A stereotype extends at most {max} metaclasses."), &[("max", "9")]);
    assert_eq!(refused(tc, "uml.stereotype.set", extends(json!(vec!["Class"; 10]))), most);
    // An extension's end, and a property whose values are set on one element, then on two.
    let base = {
        let st = tc.session.as_ref().unwrap().doc();
        let stereotype = st.by_uuid(archforge_mof::Uuid::parse(&entity).unwrap()).unwrap();
        st.uuid(archforge_uml::profiles::extensions(st, stereotype)[0].base).unwrap().to_string()
    };
    let end = tr("{name} is a stereotype's extension end. Drop the metaclass from what the stereotype extends instead.");
    assert_eq!(refused(tc, "element.remove", json!({ "ids": [base] })), fmt(&end, &[("name", "base_Class")]));
    for (class, n) in [(&order, 1), (&customer, 2)] {
        id(tc, "uml.stereotype.apply", json!({ "element": class, "stereotype": entity }));
        id(tc, "uml.stereotype.set-value", json!({ "element": class, "stereotype": entity, "property": "table", "values": ["t"] }));
        let set = trn("{name} has values on {n} element. Remove those first.", "{name} has values on {n} elements. Remove those first.", n);
        let set = fmt(&set, &[("name", "table")]);
        assert!(set.starts_with(&format!("table hat Werte an {n} Element")), "{set}");
        assert_eq!(refused(tc, "element.remove", json!({ "ids": [table] })), set);
    }
    // A full profile, which takes 256 stereotypes to reach, is said from its reason.
    let full = archforge_shell_api::panels::said(UIS, &Reason::TooMany { kind: "stereotype", max: 256 });
    assert_eq!(full, Some(fmt(&tr("A profile holds at most {max} stereotypes."), &[("max", "256")])));
    assert_eq!(full.as_deref(), Some("Ein Profil fasst höchstens 256 Stereotypen."));
    set_language("en");
}

/// A property that objects set, refused for removal, is said from its reason in the chosen
/// language: the objects named, one or two, or counted, then to clear the values first (AR-952).
#[test]
fn a_property_objects_set_is_said_in_the_chosen_language() {
    use archforge_engine::{Instance, Reason};
    let _tc = context();
    let said = |objects: &[&str], count: usize| {
        let objects: Box<[String]> = objects.iter().map(|o| o.to_string()).collect();
        archforge_shell_api::panels::said(UIS, &Reason::ObjectsSet { name: "age".into(), objects, count, kind: Instance::Object })
    };
    assert_eq!(said(&["alice"], 1).as_deref(), Some("The object alice sets age. Clear the value first."));
    assert_eq!(said(&["bob", "alice"], 2).as_deref(), Some("The objects bob and alice set age. Clear the values first."));
    assert_eq!(said(&[], 1).as_deref(), Some("1 object sets age. Clear the value first."));
    assert_eq!(said(&[], 3).as_deref(), Some("3 objects set age. Clear the values first."));
    set_language("de");
    assert_eq!(said(&["bob", "alice"], 2).as_deref(), Some("age ist in den Objekten bob und alice gesetzt. Leeren Sie zuerst die Werte."));
    assert_eq!(said(&[], 3).as_deref(), Some("age ist in 3 Objekten gesetzt. Leeren Sie zuerst die Werte."));
    set_language("en");
}

/// A classifier that objects stay classified by, refused for removal, is said from its reason in
/// the chosen language: the objects named, one or two, or counted, then to remove them or change
/// their classifiers first (AR-948, AR-940).
#[test]
fn a_classifier_of_objects_is_said_in_the_chosen_language() {
    use archforge_engine::{Instance, Reason};
    let _tc = context();
    let said = |objects: &[&str], count: usize| {
        let objects: Box<[String]> = objects.iter().map(|o| o.to_string()).collect();
        archforge_shell_api::panels::said(UIS, &Reason::ObjectsClassified { name: "Person".into(), objects, count, kind: Instance::Object })
    };
    assert_eq!(said(&["alice"], 1).as_deref(), Some("Person classifies the object alice. Remove it or change its classifiers first."));
    assert_eq!(
        said(&["bob", "alice"], 2).as_deref(),
        Some("Person classifies the objects bob and alice. Remove them or change their classifiers first.")
    );
    assert_eq!(said(&[], 1).as_deref(), Some("Person classifies 1 object. Remove it or change its classifiers first."));
    assert_eq!(said(&[], 3).as_deref(), Some("Person classifies 3 objects. Remove them or change their classifiers first."));
    set_language("de");
    assert_eq!(
        said(&["bob", "alice"], 2).as_deref(),
        Some("Person klassifiziert die Objekte bob und alice. Entfernen Sie sie zuerst oder ändern Sie ihre Klassifizierer.")
    );
    assert_eq!(said(&[], 1).as_deref(), Some("Person klassifiziert 1 Objekt. Entfernen Sie es zuerst oder ändern Sie seine Klassifizierer."));
    set_language("en");
}

/// An instance no package holds, given where an object is taken, is said from its reason in the
/// chosen language as no object, never as a stereotype application (AR-948).
#[test]
fn an_instance_no_package_holds_is_said_as_no_object_in_the_chosen_language() {
    use archforge_engine::Reason;
    let _tc = context();
    let said = || archforge_shell_api::panels::said(UIS, &Reason::NotA { kind: "object", name: "alice".into() });
    assert_eq!(said().as_deref(), Some("alice is not an object. No package holds it."));
    set_language("de");
    assert_eq!(said().as_deref(), Some("alice ist kein Objekt. Kein Paket enthält es."));
    set_language("en");
}

/// An element given as an object's classifier that classifies no object is said from its reason in
/// the chosen language: a stereotype as applied instead, an association as classifying links, and
/// any other by its kind (AR-962, AR-964); an object named as taken is said as an object.
#[test]
fn what_classifies_no_object_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    let _tc = context();
    let said = |name: &str, kind| archforge_shell_api::panels::said(UIS, &Reason::ClassifiesNoObject { name: name.into(), kind });
    assert_eq!(said("Entity", "stereotype").as_deref(), Some("Entity is a stereotype. It is applied to an element and classifies no object."));
    assert_eq!(said("places", "association").as_deref(), Some("places is an association. Its instances are links between objects, never objects."));
    assert_eq!(
        said("Sales", "package").as_deref(),
        Some("Sales is a package, which classifies no object. Only classes, interfaces and data types of any kind do.")
    );
    let taken = || archforge_shell_api::panels::said(UIS, &Reason::NameTaken { kind: "object", name: "don".into() });
    let taken_en = taken().unwrap_or_default();
    assert!(taken_en.contains("an object") && taken_en.contains("don"), "{taken_en}");
    set_language("de");
    assert_eq!(
        said("Entity", "stereotype").as_deref(),
        Some("Entity ist ein Stereotyp. Er wird auf ein Element angewendet und klassifiziert kein Objekt.")
    );
    assert_eq!(
        said("Sales", "package").as_deref(),
        Some("Sales ist ein Paket und klassifiziert kein Objekt. Das tun nur Klassen, Schnittstellen und Datentypen jeder Art.")
    );
    assert!(taken().is_some_and(|t| t.contains("ein Objekt")), "{:?}", taken());
    set_language("en");
}

/// What links stand in the way of is said from its reason in the chosen language, never as
/// objects to change in the file: an association that classifies links, and an end a link has an
/// object at, each followed by removing them first, as a link is removed (AR-964); a link named by
/// its text (AR-940).
#[test]
fn what_links_stand_in_the_way_of_is_said_in_the_chosen_language() {
    use archforge_engine::{Instance, Reason};
    let _tc = context();
    let classified = |count: usize| {
        archforge_shell_api::panels::said(
            UIS,
            &Reason::ObjectsClassified { name: "places".into(), objects: Box::new([]), count, kind: Instance::Link },
        )
    };
    let set = |count: usize| {
        archforge_shell_api::panels::said(UIS, &Reason::ObjectsSet { name: "son".into(), objects: Box::new([]), count, kind: Instance::Link })
    };
    assert_eq!(classified(1).as_deref(), Some("places classifies 1 link. Remove it first."));
    assert_eq!(classified(2).as_deref(), Some("places classifies 2 links. Remove them first."));
    assert_eq!(set(3).as_deref(), Some("3 links have an object at son. Remove them first."));
    let named = Reason::ObjectsSet { name: "son".into(), objects: Box::new(["don —father/son— jim".into()]), count: 1, kind: Instance::Link };
    let named = || archforge_shell_api::panels::said(UIS, &named);
    assert_eq!(named().as_deref(), Some("The link don —father/son— jim has an object at son. Remove it first."));
    set_language("de");
    assert_eq!(classified(2).as_deref(), Some("places klassifiziert 2 Links. Entfernen Sie sie zuerst."));
    set_language("en");
}

/// A link refused is said from its reason in the chosen language: another number of objects than
/// its association has ends, an object of another classifier at an end, and an element that is no
/// object (AR-964).
#[test]
fn a_link_refused_is_said_in_the_chosen_language() {
    use archforge_engine::{EndMisfit, Reason};
    let _tc = context();
    let said = |reason: &Reason| archforge_shell_api::panels::said(UIS, reason);
    let count = Reason::EndCount { association: "father/son".into(), ends: 2, given: 1 };
    let misfit = Reason::EndMisfit(Box::new(EndMisfit { object: "rex".into(), end: "son".into(), ty: "Person".into() }));
    let no_object = Reason::NotAnObject { name: "Person".into(), kind: "class" };
    assert_eq!(said(&count).as_deref(), Some("A link of father/son has an object at each of its 2 ends."));
    assert_eq!(said(&misfit).as_deref(), Some("rex is not an instance of Person, the type of the end son."));
    assert_eq!(said(&no_object).as_deref(), Some("Person is a class, not an object."));
    set_language("fr");
    assert_eq!(said(&misfit).as_deref(), Some("rex n’est pas une instance de Person, le type de l’extrémité son."));
    assert_eq!(said(&no_object).as_deref(), Some("Person est une classe, pas un objet."));
    set_language("en");
}

/// A slot refused is said from its reason in the chosen language: a feature its object's classifiers do
/// not have, a name several share, several slots for one feature, none to clear, no value a path could
/// be drawn for (AR-951), and values a slot does not take, none given or null beside another (AR-952),
/// or naming no object, several, no object at all or one of another class where its values are objects,
/// and an object a slot names given classifiers its type does not take (AR-955).
#[test]
fn a_slot_refused_is_said_in_the_chosen_language() {
    use archforge_engine::{EndMend, Reason, SlotNames, SlotRule, ValueMisfit, Values};
    let _tc = context();
    let said = |reason: &Reason| archforge_shell_api::panels::said(UIS, reason);
    let slot = |why| Reason::SlotRefused { object: "don : Person".into(), feature: "age".into(), why };
    let values = |misfit| Reason::Values(Box::new(Values { property: "age".into(), misfit }));
    let objects = |misfit| Reason::Values(Box::new(Values { property: "owner".into(), misfit }));
    let names = || Reason::SlotNames(Box::new(SlotNames { slot: "rex.owner".into(), object: "jim".into(), ty: "Person".into() }));
    let no_object = || ValueMisfit::NoObject { value: "bill".into() };
    let no_instance = || ValueMisfit::NoInstance { object: "rex".into(), ty: "Person".into() };
    for (reason, words) in [
        (slot(SlotRule::NotItsFeature), "No classifier of the object don : Person has age."),
        (slot(SlotRule::SharedName), "Several attributes of the object don : Person are named age. Give the id of one."),
        (slot(SlotRule::HasSeveral), "The object don : Person has several slots for age. Clear them first."),
        (slot(SlotRule::HasNone), "The object don : Person has no slot for age, so there is nothing to clear."),
        (slot(SlotRule::HasNoneToShow), "The object don : Person has no slot for age, so there is no type to show."),
        (slot(SlotRule::NoPath), "There is no path to draw for age of the object don : Person: this diagram shows no object it would lead to."),
        (slot(SlotRule::LineEnd), "The line of the link object don : Person shows its end age, so that end is never drawn as a path."),
        (slot(SlotRule::NotItsValue), "The object don : Person does not have that value for age. Give the id of one it has."),
        (slot(SlotRule::EndShape(EndMend::Clear)), "The link object don : Person has several slots for its end age. Clear them first."),
        (slot(SlotRule::EndShape(EndMend::Redraw)), "The link don : Person has several slots for its end age. Remove the link and draw it again."),
        (slot(SlotRule::EndShape(EndMend::Set)), "The link don : Person does not name exactly one object at age. Set that end first."),
        (values(ValueMisfit::Missing), "No value of age is given. Give one, or clear its slot."),
        (values(ValueMisfit::NullAmongValues), "Null stands alone: age is null or holds values, never both."),
        (objects(no_object()), "No object has the name or the id bill. Give an object without a name by its id."),
        (objects(ValueMisfit::SeveralObjects { name: "jim".into(), count: 2 }), "owner takes 2 objects named jim. Give the id of one."),
        (objects(ValueMisfit::NotAnObject { name: "Person".into(), kind: "class" }), "Person is a class, not an object."),
        (objects(ValueMisfit::NotAnObject { name: "0f".into(), kind: "link" }), "0f is a link, not an object."),
        (objects(no_instance()), "rex is not an instance of Person, the type of owner."),
        (names(), "rex.owner names jim as an instance of Person. Clear that value first."),
    ] {
        assert_eq!(said(&reason).as_deref(), Some(words), "{reason:?}");
    }
    set_language("fr");
    assert_eq!(said(&slot(SlotRule::HasNone)).as_deref(), Some("L’objet don : Person n’a pas d’emplacement pour age, il n’y a donc rien à effacer."));
    assert_eq!(
        said(&values(ValueMisfit::Missing)).as_deref(),
        Some("Aucune valeur de age n’est indiquée. Indiquez-en une ou effacez son emplacement.")
    );
    assert_eq!(
        said(&objects(no_object())).as_deref(),
        Some("Aucun objet n’a le nom ou l’identifiant bill. Indiquez un objet sans nom par son identifiant.")
    );
    assert_eq!(said(&objects(no_instance())).as_deref(), Some("rex n’est pas une instance de Person, le type de owner."));
    assert_eq!(said(&names()).as_deref(), Some("rex.owner désigne jim comme instance de Person. Effacez d’abord cette valeur."));
    set_language("en");
}

/// A stereotype's property made unique while elements set it to one value twice is said from its own
/// reason in the chosen language as a repeat, the elements counted (AR-948).
#[test]
fn values_repeated_under_unique_are_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    let _tc = context();
    let on = |elements: usize| archforge_shell_api::panels::said(UIS, &Reason::ValuesRepeat { name: "tags".into(), elements });
    assert_eq!(on(1).as_deref(), Some("1 element sets tags to one value twice."));
    assert_eq!(on(2).as_deref(), Some("2 elements set tags to one value twice."));
    set_language("de");
    assert_eq!(on(2).as_deref(), Some("2 Elemente setzen tags zweimal auf denselben Wert."));
    set_language("en");
}

/// A literal that values objects set name, refused for removal, is said from its reason in the
/// chosen language with the property and the literal: the objects named, one or two, or counted,
/// then to clear the values first (AR-952).
#[test]
fn a_literal_objects_set_is_said_in_the_chosen_language() {
    use archforge_engine::{Instance, ObjectsName, Reason};
    let _tc = context();
    let said = |objects: &[&str], count: usize| {
        let objects: Box<[String]> = objects.iter().map(|o| o.to_string()).collect();
        let named = ObjectsName { named: "Active".into(), property: "status".into(), objects, count, kind: Instance::Object };
        archforge_shell_api::panels::said(UIS, &Reason::ObjectsName(Box::new(named)))
    };
    assert_eq!(said(&["alice"], 1).as_deref(), Some("The object alice sets status to Active. Clear the value first."));
    assert_eq!(said(&["bob", "alice"], 2).as_deref(), Some("The objects bob and alice set status to Active. Clear the values first."));
    assert_eq!(said(&[], 1).as_deref(), Some("1 object sets status to Active. Clear the value first."));
    assert_eq!(said(&[], 3).as_deref(), Some("3 objects set status to Active. Clear the values first."));
    set_language("de");
    assert_eq!(said(&["alice"], 1).as_deref(), Some("Das Objekt alice setzt status auf Active. Leeren Sie zuerst den Wert."));
    assert_eq!(said(&["bob", "alice"], 2).as_deref(), Some("Die Objekte bob und alice setzen status auf Active. Leeren Sie zuerst die Werte."));
    assert_eq!(said(&[], 3).as_deref(), Some("3 Objekte setzen status auf Active. Leeren Sie zuerst die Werte."));
    set_language("en");
}

/// What literals set, refused as what objects set is, is said from its reason in the chosen
/// language as the literals', never as objects': a property they set and a literal their values name,
/// the literals named, one or two, or counted, then where to change them (AR-948).
#[test]
fn what_literals_set_is_said_as_the_literals_in_the_chosen_language() {
    use archforge_engine::{Instance, ObjectsName, Reason};
    let _tc = context();
    let names = |literals: &[&str]| -> Box<[String]> { literals.iter().map(|l| l.to_string()).collect() };
    let set = |literals: &[&str], count: usize| Reason::ObjectsSet { name: "code".into(), objects: names(literals), count, kind: Instance::Literal };
    let naming = |literals: &[&str], count: usize| {
        let named = ObjectsName { named: "Retired".into(), property: "next".into(), objects: names(literals), count, kind: Instance::Literal };
        Reason::ObjectsName(Box::new(named))
    };
    let said = |reason: Reason| archforge_shell_api::panels::said(UIS, &reason);
    assert_eq!(said(set(&["Active"], 1)).as_deref(), Some("The literal Active sets code. Change it in the file first."));
    assert_eq!(said(set(&["Active", "Retired"], 2)).as_deref(), Some("The literals Active and Retired set code. Change them in the file first."));
    assert_eq!(said(set(&[], 3)).as_deref(), Some("3 literals set code. Change them in the file first."));
    assert_eq!(said(naming(&["Active"], 1)).as_deref(), Some("The literal Active sets next to Retired. Change it in the file first."));
    assert_eq!(said(naming(&[], 3)).as_deref(), Some("3 literals set next to Retired. Change them in the file first."));
    set_language("de");
    assert_eq!(said(set(&["Active"], 1)).as_deref(), Some("code ist im Literal Active gesetzt. Ändern Sie es zuerst in der Datei."));
    assert_eq!(said(naming(&["Active"], 1)).as_deref(), Some("Das Literal Active setzt next auf Retired. Ändern Sie es zuerst in der Datei."));
    set_language("en");
}

/// An element that takes no stereotype, and a stereotype that may not be applied to one, refused by
/// the engine, are said in the chosen language, in the picker's own words where it has them
/// (AR-446).
#[test]
fn an_application_refused_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    use archforge_shell_api::i18n::{fmt, tr};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let refused = |tc: &mut TestContext, element: &str, stereotype: &str| {
        run(tc, "uml.stereotype.apply", json!({ "element": element, "stereotype": stereotype })).err().unwrap_or_default()
    };
    let commerce = id(tc, "uml.package.add", json!({ "name": "Commerce" }));
    let order = id(tc, "uml.class.add", json!({ "package": commerce, "name": "Order" }));
    let status = id(tc, "uml.enumeration.add", json!({ "package": commerce, "name": "Status" }));
    let open = id(tc, "uml.literal.add", json!({ "enumeration": status, "name": "open" }));
    let [persistence, logging] = ["Persistence", "Logging"].map(|n| id(tc, "uml.profile.add", json!({ "name": n })));
    let made = |tc: &mut TestContext, profile: &str, name: &str, extends: &[&str]| {
        id(tc, "uml.stereotype.add", json!({ "profile": profile, "name": name, "extends": extends }))
    };
    let entity = made(tc, &persistence, "Entity", &["Class"]);
    let key = made(tc, &persistence, "Id", &["Property", "Operation"]);
    let bare = made(tc, &persistence, "Bare", &[]);
    let tracked = made(tc, &logging, "Tracked", &["Class"]);
    id(tc, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    let instance = id(tc, "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));
    let already = fmt(&tr("«{stereotype}» is applied to {name} already."), &[("stereotype", "Entity"), ("name", "Order")]);
    assert_eq!(already, "«Entity» ist bereits auf Order angewendet.", "the language is German");
    assert_eq!(refused(tc, &order, &entity), already);
    let other = tr("«{stereotype}» does not extend {metaclass}: it extends {metaclasses}.");
    let other = fmt(&other, &[("stereotype", "Id"), ("metaclass", "Class"), ("metaclasses", "Property, Operation")]);
    assert_eq!(refused(tc, &order, &key), other);
    assert_eq!(refused(tc, &order, &bare), fmt(&tr("«{stereotype}» extends no metaclass yet."), &[("stereotype", "Bare")]));
    let out = tr("Its profile {profile} is not applied to {package} or a package around it.");
    assert_eq!(refused(tc, &order, &tracked), fmt(&out, &[("profile", "Logging"), ("package", "Commerce")]));
    // What takes none: a profile's own element, a literal and an application.
    let own = fmt(&tr("{name} belongs to a profile, which defines stereotypes and takes none."), &[("name", "Entity")]);
    assert_eq!(refused(tc, &entity, &entity), own);
    let offered = "Class, Interface, Enumeration, DataType, Property, Operation, Association, Generalization, Package";
    let none = fmt(&tr("{name} takes no stereotype. A stereotype extends {metaclasses}."), &[("name", "open"), ("metaclasses", offered)]);
    assert_eq!(refused(tc, &open, &entity), none);
    let application = tr("A stereotype application takes no stereotype. Stereotypes apply to the model's elements.");
    assert_eq!(refused(tc, &instance, &entity), application);
    // The model itself, and an element that carries the most, are said from their reasons.
    let outside = archforge_shell_api::panels::said(UIS, &Reason::NotInModel);
    assert_eq!(outside, Some(tr("This is no element of the model, so no stereotype applies to it.")));
    let most = archforge_shell_api::panels::said(UIS, &Reason::TooMany { kind: "applied stereotype", max: 32 });
    assert_eq!(most, Some(fmt(&tr("An element carries at most {max} stereotypes."), &[("max", "32")])));
    assert_eq!(most.as_deref(), Some("Ein Element trägt höchstens 32 Stereotypen."));
    set_language("en");
}

/// Values that do not fit their stereotype property, a property reshaped so the values set would
/// not fit, and a literal a value names removed, refused by the engine, are said in the chosen
/// language, the values in their field's own words (AR-458).
#[test]
fn a_value_refused_is_said_in_the_chosen_language() {
    use archforge_engine::{Accepted, Reason, ValueMisfit, Values};
    use archforge_shell_api::i18n::{fmt, tr, trn};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let refused = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).err().unwrap_or_default();
    let commerce = id(tc, "uml.package.add", json!({ "name": "Commerce" }));
    let order = id(tc, "uml.class.add", json!({ "package": commerce, "name": "Order" }));
    let status = id(tc, "uml.enumeration.add", json!({ "package": commerce, "name": "Status" }));
    let open = id(tc, "uml.literal.add", json!({ "enumeration": status, "name": "open" }));
    id(tc, "uml.literal.add", json!({ "enumeration": status, "name": "shut" }));
    let persistence = id(tc, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = id(tc, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    let tags = id(tc, "uml.attribute.add", json!({ "class": entity, "name": "tags", "type": "String", "multiplicity": "0..2" }));
    id(tc, "uml.attribute.add", json!({ "class": entity, "name": "state", "type": status }));
    let phase = id(tc, "uml.enumeration.add", json!({ "package": commerce, "name": "Phase" }));
    id(tc, "uml.attribute.add", json!({ "class": entity, "name": "phase", "type": phase }));
    id(tc, "uml.attribute.add", json!({ "class": entity, "name": "rows", "type": "Integer" }));
    id(tc, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    id(tc, "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));
    let set = |property: &str, values: serde_json::Value| {
        ("uml.stereotype.set-value", json!({ "element": order, "stereotype": entity, "property": property, "values": values }))
    };
    let (cmd, p) = set("tags", json!(["a", "a"]));
    let twice = fmt(&tr("{name} holds each value once, and {value} is there twice."), &[("name", "tags"), ("value", "a")]);
    assert_eq!(twice, "tags fasst jeden Wert einmal, und a steht zweimal da.", "the language is German");
    assert_eq!(refused(tc, cmd, p), twice);
    let (cmd, p) = set("tags", json!(["a", "b", "c"]));
    let count = fmt(
        &trn("{name} holds [{bounds}] values; {n} is given.", "{name} holds [{bounds}] values; {n} are given.", 3),
        &[("name", "tags"), ("bounds", "0..2")],
    );
    assert_eq!(refused(tc, cmd, p), count);
    let (cmd, p) = set("tags", json!([" "]));
    assert_eq!(refused(tc, cmd, p), tr("A value is empty. Clear the field to show the default."));
    let (cmd, p) = set("tags", json!(["x".repeat(1001)]));
    assert_eq!(refused(tc, cmd, p), fmt(&tr("A value is longer than {n} characters."), &[("n", "1000")]));
    let (cmd, p) = set("state", json!(["closed"]));
    let unread = fmt(
        &tr("{value} is no value of {name}. {accepted}"),
        &[("value", "closed"), ("name", "state"), ("accepted", &fmt(&tr("One of {literals}."), &[("literals", "open, shut")]))],
    );
    assert_eq!(refused(tc, cmd, p), unread);
    let (cmd, p) = set("phase", json!(["x"]));
    assert_eq!(refused(tc, cmd, p), "x ist kein Wert von phase. Die Aufzählung Phase hat noch keine Literale.");
    // A whole number past what its type keeps names the limit, as a value and as a default (AR-944).
    let (cmd, p) = set("rows", json!(["9223372036854775808"]));
    let past = fmt(&tr("{value} is larger than the largest Integer, {n}."), &[("value", "9223372036854775808"), ("n", "9223372036854775807")]);
    assert_eq!(past, "9223372036854775808 ist größer als der größte Integer, 9223372036854775807.");
    assert_eq!(refused(tc, cmd, p), past);
    let default = |ty: &str, value: &str| json!({ "class": order, "name": "n", "type": ty, "default": value });
    let below = refused(tc, "uml.attribute.add", default("Integer", "-9223372036854775809"));
    assert_eq!(below, "-9223372036854775809 ist kleiner als der kleinste Integer, -9223372036854775808.");
    let unlimited = refused(tc, "uml.attribute.add", default("UnlimitedNatural", "9223372036854775808"));
    assert_eq!(unlimited, "9223372036854775808 ist größer als der größte UnlimitedNatural, 9223372036854775807. * steht für keine Grenze.");
    // What each type reads, said from its reason.
    let types = [
        (Accepted::Integer, tr("A whole number, such as 42 or -7.")),
        (Accepted::Real, tr("A number, such as 2.5 or -1e3.")),
        (Accepted::Boolean, tr("true or false.")),
        (Accepted::UnlimitedNatural, tr("A whole number of 0 or more, or *.")),
        (Accepted::Text, tr("Any text.")),
    ];
    for (accepted, words) in types {
        let misfit = ValueMisfit::Unread { value: "x".into(), accepted };
        let said = archforge_shell_api::panels::said(UIS, &Reason::Values(Box::new(Values { property: "n".into(), misfit })));
        let unread = fmt(&tr("{value} is no value of {name}. {accepted}"), &[("value", "x"), ("name", "n"), ("accepted", &words)]);
        assert_eq!(said, Some(unread));
    }
    let most = Reason::Values(Box::new(Values { property: "tags".into(), misfit: ValueMisfit::TooMany { max: 256 } }));
    assert_eq!(
        archforge_shell_api::panels::said(UIS, &most),
        Some(fmt(&tr("{name} holds at most {n} values."), &[("name", "tags"), ("n", "256")])),
        ""
    );
    // A property reshaped so the values set would not fit, and a literal a value names.
    for (property, values) in [("tags", json!(["a", "b"])), ("state", json!(["open"]))] {
        let (cmd, p) = set(property, values);
        run(tc, cmd, p).unwrap();
    }
    let retyped = fmt(
        &trn("{name} has values on {n} element. Remove those first.", "{name} has values on {n} elements. Remove those first.", 1),
        &[("name", "tags")],
    );
    assert_eq!(refused(tc, "uml.attribute.set", json!({ "attribute": tags, "type": "Integer" })), retyped);
    let narrower = fmt(
        &trn("Values on {n} element don't fit {name} [{bounds}].", "Values on {n} elements don't fit {name} [{bounds}].", 1),
        &[("name", "tags"), ("bounds", "0..1")],
    );
    assert_eq!(refused(tc, "uml.attribute.set", json!({ "attribute": tags, "multiplicity": "0..1" })), narrower);
    let valued = refused(tc, "element.remove", json!({ "ids": [open] }));
    assert_eq!(valued, "Das Literal open ist der Wert von state in «Entity» auf Order. Setzen Sie dort zuerst einen anderen Wert.");
    set_language("en");
}

/// The applications' parameters refused by the engine are said in the chosen language: an id
/// missing, as what the parameter takes, or of no element, an element of the wrong kind, a template parameter's classifier, a
/// stereotype not applied, a property it lacks, with or without others, and values that are no list
/// of texts or too many; so is an element gone (AR-473).
#[test]
fn an_application_parameter_refused_is_said_in_the_chosen_language() {
    use archforge_shell_api::i18n::{fmt, tr};
    use serde_json::json;
    let tc = &mut context();
    set_language("de");
    let ok = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| ok(tc, cmd, p)["id"].as_str().unwrap().to_string();
    let refused = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).err().unwrap_or_default();
    let commerce = id(tc, "uml.package.add", json!({ "name": "Commerce" }));
    let order = id(tc, "uml.class.add", json!({ "package": commerce, "name": "Order" }));
    let count = id(tc, "uml.attribute.add", json!({ "class": order, "name": "count", "type": "Integer" }));
    let persistence = id(tc, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = id(tc, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    id(tc, "uml.attribute.add", json!({ "class": entity, "name": "table", "type": "String" }));
    let key = id(tc, "uml.stereotype.add", json!({ "profile": persistence, "name": "Key", "extends": ["Property"] }));
    id(tc, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    id(tc, "uml.stereotype.apply", json!({ "element": count, "stereotype": key }));
    let apply = |element: &str, stereotype: &str| ("uml.stereotype.apply", json!({ "element": element, "stereotype": stereotype }));
    let (cmd, p) = apply("", &entity);
    assert_eq!(refused(tc, cmd, p), "Es ist kein Element angegeben. Geben Sie seine ID an.", "the language is German");
    let (cmd, p) = apply(&order, "");
    assert_eq!(refused(tc, cmd, p), tr("No stereotype is given. Give its id."));
    let unnamed = refused(tc, "uml.stereotype.show-values", json!({ "diagram": "", "show": true }));
    assert_eq!(unnamed, tr("No UML structure diagram is given. Give its id."));
    let (cmd, p) = apply("nope", &entity);
    assert_eq!(refused(tc, cmd, p), fmt(&tr("There is no element with the id {id}."), &[("id", "nope")]));
    let (cmd, p) = apply(&order, &order);
    assert_eq!(refused(tc, cmd, p), fmt(&tr("{name} is not a stereotype."), &[("name", "Order")]));
    let shown = refused(tc, "uml.stereotype.show-values", json!({ "diagram": order, "show": true }));
    assert_eq!(shown, fmt(&tr("{name} is not a UML structure diagram."), &[("name", "Order")]));
    let t = ok(tc, "uml.template-parameter.add", json!({ "classifier": order, "name": "T" }))["element"].as_str().unwrap().to_string();
    let (cmd, p) = apply(&t, &entity);
    let parameter = fmt(&tr("{name} is a template parameter of {template} and types only its members."), &[("name", "T"), ("template", "Order")]);
    assert_eq!(refused(tc, cmd, p), parameter);
    // Values set where the stereotype is not applied, on a property it lacks, and values no list.
    let set = |element: &str, stereotype: &str, property: &str, values: serde_json::Value| {
        ("uml.stereotype.set-value", json!({ "element": element, "stereotype": stereotype, "property": property, "values": values }))
    };
    let (cmd, p) = set(&order, &entity, "table", json!(["x"]));
    let unapplied = fmt(&tr("«{stereotype}» is not applied to {name}."), &[("stereotype", "Entity"), ("name", "Order")]);
    assert_eq!(refused(tc, cmd, p), unapplied);
    id(tc, "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));
    let (cmd, p) = set(&order, &entity, "colour", json!(["x"]));
    let lacks = fmt(
        &tr("«{stereotype}» has no property {name}. It has {properties}."),
        &[("stereotype", "Entity"), ("name", "colour"), ("properties", "table")],
    );
    assert_eq!(refused(tc, cmd, p), lacks);
    let (cmd, p) = set(&order, &entity, "", json!(["x"]));
    assert_eq!(refused(tc, cmd, p), tr("No property is given. Give its name or id."));
    let (cmd, p) = set(&count, &key, "x", json!(["x"]));
    let none = fmt(&tr("«{stereotype}» has no property {name}. It has no properties yet."), &[("stereotype", "Key"), ("name", "x")]);
    assert_eq!(refused(tc, cmd, p), none);
    let (cmd, p) = set(&order, &entity, "table", json!([1]));
    assert_eq!(refused(tc, cmd, p), tr("Give the values as a list of texts."));
    let (cmd, p) = set(&order, &entity, "table", json!(vec!["x"; 257]));
    assert_eq!(refused(tc, cmd, p), fmt(&tr("{name} holds at most {n} values."), &[("name", "table"), ("n", "256")]));
    assert_eq!(archforge_shell_api::panels::said(UIS, &archforge_engine::Reason::Gone), Some(tr("This element is gone.")));
    set_language("en");
}

/// A package moved back by Properties into a package whose diagram shows it already keeps that one
/// card, and the move is not refused (AR-561); moved where it is not shown, it is not placed there,
/// nor is a diagram made for its new owner (AR-568).
#[test]
fn a_package_moved_back_where_it_is_shown_keeps_its_one_card() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let mut h = project_harness(theme, egui::vec2(1600.0, 1000.0));
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        // Sales on the root's diagram, then moved into Billing: the move keeps its card there (AR-567).
        let (top, sales, billing, card) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value).to_string();
            let top = own_diagram(s, archforge_mof::Uuid::parse(&root).unwrap());
            let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
            let billing = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Billing" })).unwrap().value);
            let at = serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 80, "y": 80, "width": 240, "height": 148 });
            let card = id(s.execute("diagram.place", &at).unwrap().value);
            s.execute("uml.package.move", &serde_json::json!({ "package": sales.to_string(), "to": billing.to_string() })).unwrap();
            (top, sales, billing, card)
        };
        h.run();
        // Where Sales is shown: the uuids of the diagrams of its cards, and of the cards.
        let shown = |h: &Harness<'static, TestContext>| {
            let st = h.state().session.as_ref().unwrap().doc();
            let nodes = archforge_diagram::views_of(st, st.by_uuid(sales).unwrap()).2;
            let mut on: Vec<_> =
                nodes.into_iter().map(|n| (st.uuid(archforge_diagram::diagram_of(st, n).unwrap()).unwrap(), st.uuid(n).unwrap())).collect();
            on.sort();
            on
        };
        let parent = |h: &Harness<'static, TestContext>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::commands::package_of(st, st.by_uuid(sales).unwrap()).map(|o| archforge_core::name_of(st, o))
        };
        assert_eq!(shown(&h), vec![(top, card)], "{theme:?}: shown on the root's diagram alone");
        let pick = |h: &mut Harness<'static, TestContext>, to: &str| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [sales.to_string()] })).unwrap();
            h.run();
            let at = rect_of(h, "workspace.properties.package.parent").center();
            click(h, at);
            let at = rect_of(h, &format!("workspace.properties.package.parent.{to}")).center();
            click(h, at);
        };
        // Back into the root by Properties: moved, not refused, its one card kept.
        pick(&mut h, "0");
        assert_eq!(h.state().panels.notice, None, "{theme:?}: not refused");
        assert_eq!(parent(&h).as_deref(), Some("Commerce platform"), "{theme:?}: back in the root");
        assert_eq!(shown(&h), vec![(top, card)], "{theme:?}: the one card it had");
        // One step: Undo takes Sales back into Billing, its card kept; Redo moves it again.
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!((parent(&h).as_deref(), shown(&h)), (Some("Billing"), vec![(top, card)]), "{theme:?}: undone");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        assert_eq!(parent(&h).as_deref(), Some("Commerce platform"), "{theme:?}: redone");
        // Into Billing, which has no diagram: moved, its one card kept, and Billing still has none.
        pick(&mut h, "1");
        assert_eq!(h.state().panels.notice, None, "{theme:?}: not refused");
        assert_eq!(parent(&h).as_deref(), Some("Billing"), "{theme:?}: in Billing");
        assert_eq!(shown(&h), vec![(top, card)], "{theme:?}: the one card it had, none placed");
        let st = h.state().session.as_ref().unwrap().doc();
        let none_yet = Ok(archforge_uml::defaults::DefaultDiagram::NoDiagramYet);
        assert_eq!(archforge_uml::defaults::resolve(st, st.by_uuid(billing).unwrap()), none_yet, "{theme:?}: no diagram made");
    }
}

/// A package's parent menu longer than the window keeps within it: the wheel scrolls it to its last
/// choice, which a click picks; from the keyboard the arrows bring a choice out of sight into view,
/// and Enter picks it.
#[test]
fn a_parent_package_menu_longer_than_the_window_scrolls_to_its_last_choice() {
    let mut h = project_harness(Appearance::Light, egui::vec2(1600.0, 700.0));
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let mover = {
        let s = h.state_mut().session.as_mut().unwrap();
        for i in 0..40 {
            s.execute("uml.package.add", &serde_json::json!({ "name": format!("Package {i:02}") })).unwrap();
        }
        id(s.execute("uml.package.add", &serde_json::json!({ "name": "Mover" })).unwrap().value)
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [mover.to_string()] })).unwrap();
    h.run();
    let at = rect_of(&h, "workspace.properties.package.parent").center();
    click(&mut h, at);
    let window = h.ctx.content_rect();
    let choices =
        |h: &Harness<'static, TestContext>| ids(h).into_iter().filter(|i| i.starts_with("workspace.properties.package.parent.")).collect::<Vec<_>>();
    // The root and the forty packages: 41 choices, not all in sight at once.
    let last = "workspace.properties.package.parent.40".to_string();
    assert!(!choices(&h).contains(&last), "the last choice starts out of sight");
    let first = rect_of(&h, "workspace.properties.package.parent.0");
    assert!(window.contains_rect(first), "the menu keeps within the window");
    for _ in 0..30 {
        h.event(egui::Event::PointerMoved(first.center()));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -200.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(10);
        if choices(&h).contains(&last) {
            break;
        }
    }
    assert!(choices(&h).contains(&last), "scrolled to the last choice");
    let at = rect_of(&h, &last);
    assert!(window.contains_rect(at), "in the window");
    click(&mut h, at.center());
    let st = h.state().session.as_ref().unwrap().doc();
    let parent = archforge_uml::commands::package_of(st, st.by_uuid(mover).unwrap()).map(|p| archforge_core::name_of(st, p));
    assert_eq!(parent.as_deref(), Some("Package 39"), "the last choice, picked");
    // From the keyboard: the arrow keys reach a choice out of sight, scrolled into view; Enter picks it.
    h.run();
    let at = rect_of(&h, "workspace.properties.package.parent").center();
    click(&mut h, at);
    for _ in 0..41 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    assert!(choices(&h).contains(&last), "the last choice brought into sight");
    // The last choice is Package 39 (the root comes first); one row up is Package 38.
    key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let st = h.state().session.as_ref().unwrap().doc();
    let parent = archforge_uml::commands::package_of(st, st.by_uuid(mover).unwrap()).map(|p| archforge_core::name_of(st, p));
    assert_eq!(parent.as_deref(), Some("Package 38"), "picked from the keyboard");
}

/// Sales with its own diagram, named like it and its default, then a second, Sales overview, and
/// Billing with its own: the harness with Sales selected, and the ids of Sales and its two diagrams.
fn sales_with_two_diagrams(theme: Appearance, size: egui::Vec2) -> (Harness<'static, TestContext>, Uuid, [Uuid; 2]) {
    let mut h = project_harness(theme, size);
    let id = |v: serde_json::Value| Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let (sales, diagrams) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
        let first = own_diagram(s, sales);
        let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales overview" });
        let second = id(s.execute("diagram.add", &p).unwrap().value);
        let billing = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Billing" })).unwrap().value);
        own_diagram(s, billing);
        (sales, [first, second])
    };
    select(h.state_mut(), &sales.to_string());
    h.run();
    (h, sales, diagrams)
}

/// The default diagram of the package `p` as its binding names it; none without one.
fn bound_default(h: &Harness<'static, TestContext>, p: Uuid) -> Option<Uuid> {
    let st = h.state().session.as_ref().unwrap().doc();
    match archforge_uml::defaults::resolve(st, st.by_uuid(p).unwrap()) {
        Ok(archforge_uml::defaults::DefaultDiagram::Bound(d)) => st.uuid(d).ok(),
        _ => None,
    }
}

/// A package's Default diagram sits below Parent package and names the diagram its binding names:
/// a second diagram made for the package leaves it as it was. Its menu lists the package's own UML
/// structure diagrams alone, by name with the path of the package that owns them; the keys open
/// it, move and pick. Picking another runs `uml.package.default.set`, one undo step, which Undo
/// takes back; the default picked again writes nothing. Its accessible name gives the diagram and
/// the package (AR-584). Its list is built only while the menu is open. In light and dark, and in a
/// narrow window.
#[test]
fn a_package_s_default_diagram_is_chosen_in_properties_from_the_keys_in_one_undo_step() {
    use egui_kittest::kittest::Queryable;
    let built = || crate::uml_panel::DEFAULT_CHOICES_BUILT.with(std::cell::Cell::get);
    let field = crate::uml_panel::DEFAULT_DIAGRAM_ID;
    let open = |h: &Harness<'static, TestContext>| h.state().panels.menu == Some(crate::uml_state::menus::PACKAGE_DEFAULT);
    let rows = |h: &Harness<'static, TestContext>| ids(h).into_iter().filter(|i| i.starts_with(&format!("{field}."))).collect::<Vec<_>>();
    for (theme, size) in [
        (Appearance::Light, egui::vec2(1600.0, 1000.0)),
        (Appearance::Dark, egui::vec2(1600.0, 1000.0)),
        (Appearance::Light, egui::vec2(480.0, 520.0)),
    ] {
        crate::uml_panel::DEFAULT_CHOICES_BUILT.with(|n| n.set(0));
        let (mut h, sales, [first, second]) = sales_with_two_diagrams(theme, size);
        let parent = rect_of(&h, "workspace.properties.package.parent");
        assert!(rect_of(&h, field).top() > parent.bottom(), "{theme:?} {size:?}: below Parent package");
        assert_eq!(bound_default(&h, sales), Some(first), "{theme:?}: the second diagram changed nothing");
        assert!(h.query_by_label("Default diagram of Sales: Sales").is_some(), "{theme:?}: the diagram and the package");
        // The menu's list is built only while it is open: the field alone, over frames, builds none.
        h.run_steps(3);
        assert_eq!(built(), 0, "{theme:?}: no list while the menu is closed");
        // From the keys: Enter on the field opens its menu, the arrows move, Enter picks.
        h.ctx.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(field)));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(open(&h), "{theme:?}: Enter opens the menu");
        assert!(built() > 0, "{theme:?}: the open menu's list");
        assert_eq!(rows(&h), [format!("{field}.0"), format!("{field}.1")], "{theme:?}: Sales's own two, not Billing's");
        for row in ["Sales · Commerce platform › Sales", "Sales overview · Commerce platform › Sales"] {
            assert!(h.query_by_label(row).is_some(), "{theme:?}: {row}");
            assert!(h.ctx.content_rect().contains_rect(rect_of(&h, &format!("{field}.0"))), "{theme:?}: in the window");
        }
        let before = revision(h.state());
        for k in [egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Enter] {
            key(&mut h, k, egui::Modifiers::NONE);
        }
        assert!(!open(&h), "{theme:?}: a pick closes the menu");
        let then = built();
        h.run_steps(3);
        assert_eq!(built(), then, "{theme:?}: closed again, it builds none");
        assert_eq!(bound_default(&h, sales), Some(second), "{theme:?}: picked from the keys");
        assert!(h.query_by_label("Default diagram of Sales: Sales overview").is_some(), "{theme:?}");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set default diagram"), "{theme:?}");
        let after = revision(h.state());
        assert_ne!(after, before, "{theme:?}: written");
        // The default picked again writes nothing.
        for id in [field.to_string(), format!("{field}.1")] {
            let at = rect_of(&h, &id).center();
            click(&mut h, at);
        }
        assert_eq!((revision(h.state()), bound_default(&h, sales)), (after, Some(second)), "{theme:?}: nothing written");
        // One undo step: Undo takes the first back.
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((revision(h.state()), bound_default(&h, sales)), (before, Some(first)), "{theme:?}: undone");
        assert!(h.query_by_label("Default diagram of Sales: Sales").is_some(), "{theme:?}: the field follows");
    }
}

/// A choice of default diagram refused, as a model that cannot be changed refuses it, shows under
/// the field in the user's words and is the field's description; nothing is written. A choice
/// written takes it away. While a version shows, the menu does not open, its list is not built,
/// and nothing is written (AR-584).
#[test]
fn a_refused_default_diagram_shows_under_its_field_and_a_version_lets_none_be_chosen() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let field = crate::uml_panel::DEFAULT_DIAGRAM_ID;
    let (mut h, sales, [first, second]) = sales_with_two_diagrams(Appearance::Light, egui::vec2(1600.0, 1000.0));
    let pick = |h: &mut Harness<'static, TestContext>| {
        for id in [field.to_string(), format!("{field}.1")] {
            let at = rect_of(h, &id).center();
            click(h, at);
        }
    };
    h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
    let before = revision(h.state());
    // The default picked again asks nothing of the model, so nothing refuses it.
    for id in [field.to_string(), format!("{field}.0")] {
        let at = rect_of(&h, &id).center();
        click(&mut h, at);
    }
    assert_eq!(uml(h.state()).default_refused, None, "the default picked again");
    pick(&mut h);
    let why = archforge_shell_api::panels::refusal(UIS, &archforge_engine::EngineError::ReadOnly);
    assert_eq!((revision(h.state()), bound_default(&h, sales)), (before, Some(first)), "nothing written");
    assert_eq!(uml(h.state()).default_refused, Some((sales, why.clone())));
    assert!(rect_of(&h, &format!("{field}.refusal")).top() >= rect_of(&h, field).bottom(), "under the field");
    assert!(painted(&h).contains(&why), "{why}");
    let node = h.get_by_label("Default diagram of Sales: Sales");
    let said = (node.accesskit_node().description(), node.accesskit_node().data().invalid());
    assert_eq!(said, (Some(why.clone()), Some(egui::accesskit::Invalid::True)));
    // A choice written takes the refusal away.
    h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
    pick(&mut h);
    assert_eq!((bound_default(&h, sales), uml(h.state()).default_refused.clone()), (Some(second), None));
    assert!(!ids(&h).contains(&format!("{field}.refusal")));
    // A version showing: the field is there, but its menu does not open and nothing is written.
    h.state_mut().looking_only = true;
    let before = revision(h.state());
    let built = crate::uml_panel::DEFAULT_CHOICES_BUILT.with(std::cell::Cell::get);
    let at = rect_of(&h, field).center();
    click(&mut h, at);
    h.run();
    assert_eq!(h.state().panels.menu, None, "no menu while a version shows");
    assert_eq!(crate::uml_panel::DEFAULT_CHOICES_BUILT.with(std::cell::Cell::get), built, "nor its list");
    assert!(!ids(&h).contains(&format!("{field}.0")));
    assert_eq!((revision(h.state()), bound_default(&h, sales)), (before, Some(second)));
}

/// A package whose binding names another package's diagram, with none of its own (AR-584): its
/// Default diagram is disabled, says why in its description, opens no menu on a click, and no list
/// of choices is built for it, the field's check stopping at whether any exists. Under it, New
/// diagram is its one fix, with no Choose… (396-K).
#[test]
fn a_package_with_nothing_to_choose_shows_its_default_diagram_disabled() {
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    use egui_kittest::kittest::{NodeT, Queryable};
    let field = crate::uml_panel::DEFAULT_DIAGRAM_ID;
    let mut tc = context();
    let (lost, stray) = {
        let s = tc.session.as_mut().unwrap();
        let id = |v: serde_json::Value| Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let lost = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Lost" })).unwrap().value);
        own_diagram(s, lost);
        (lost, id(s.execute("uml.package.add", &serde_json::json!({ "name": "Stray" })).unwrap().value))
    };
    // As no command leaves it: a binding of Stray naming Lost's diagram, the project opened from it.
    let rows = {
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let mut st = archforge_notations::NOTATIONS.store(Box::new(|| Uuid::v7(1_761_670_800_000, [0xee; 10]))).unwrap();
        let now = archforge_mof::rows::snapshot(tc.session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
        archforge_mof::rows::restore(&mut st, &now, &tables, &junctions).unwrap();
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let lost_diagram = archforge_diagram::views_of(&st, st.by_uuid(lost).unwrap()).0[0];
        let binding = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
        st.set(binding, OWNER_ELEMENT, archforge_mof::Value::Ref(st.by_uuid(stray).unwrap())).unwrap();
        st.set(binding, DEFAULT_DIAGRAM, archforge_mof::Value::Ref(lost_diagram)).unwrap();
        st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(binding)).unwrap();
        archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap()
    };
    tc.session = Some(archforge_notations::NOTATIONS.session_from_rows(&rows, Box::new(|| Uuid::v7(1_761_670_800_000, [0xef; 10]))).unwrap());
    select(&mut tc, &stray.to_string());
    crate::uml_panel::DEFAULT_CHOICES_BUILT.with(|n| n.set(0));
    let mut h = properties(tc, Appearance::Light, egui::vec2(1600.0, 1000.0));
    let why = "Stray has no UML structure diagram of its own to choose. Create one for it first.";
    let node = h.get_by_label("Default diagram of Stray: No valid default diagram");
    assert!(node.accesskit_node().is_disabled(), "disabled");
    assert_eq!(node.accesskit_node().description().as_deref(), Some(why));
    assert!(rect_of(&h, &format!("{field}.new")).top() >= rect_of(&h, field).bottom(), "New diagram under it");
    assert!(!ids(&h).iter().any(|i| *i == format!("{field}.choose") || *i == format!("{field}.none")), "no Choose…, no caption");
    let at = rect_of(&h, field).center();
    click(&mut h, at);
    h.run();
    assert_eq!(h.state().panels.menu, None, "no menu");
    assert_eq!(crate::uml_panel::DEFAULT_CHOICES_BUILT.with(std::cell::Cell::get), 0, "no list of choices built");
}

/// Lost, whose binding is gone (Missing), Twice, bound twice to its own diagram (Duplicate), and
/// Stray, with no diagram of its own, bound to Lost's (WrongOwner), as no command leaves them (396-K):
/// the context opened from them, and their ids.
fn unsound_defaults() -> (TestContext, [Uuid; 3]) {
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    let mut tc = context();
    let packages = {
        let s = tc.session.as_mut().unwrap();
        let id = |v: serde_json::Value| Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let packages = ["Lost", "Twice", "Stray"].map(|n| id(s.execute("uml.package.add", &serde_json::json!({ "name": n })).unwrap().value));
        own_diagram(s, packages[0]);
        own_diagram(s, packages[1]);
        packages
    };
    let rows = {
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let mut st = archforge_notations::NOTATIONS.store(Box::new(|| Uuid::v7(1_761_670_800_000, [0xee; 10]))).unwrap();
        let now = archforge_mof::rows::snapshot(tc.session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
        archforge_mof::rows::restore(&mut st, &now, &tables, &junctions).unwrap();
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let [lost, twice, stray] = packages.map(|p| st.by_uuid(p).unwrap());
        let [lost_diagram, twice_diagram] = [lost, twice].map(|p| archforge_diagram::views_of(&st, p).0[0]);
        st.destroy(archforge_diagram::defaults::bindings_of(&st, lost)[0]).unwrap();
        for (n, owner, target) in [(1u8, twice, twice_diagram), (2, stray, lost_diagram)] {
            let binding = st.create_with_uuid(archforge_diagram::DEFAULT_DIAGRAM_BINDING, Uuid::v7(1_761_670_800_000, [n; 10])).unwrap();
            st.set(binding, OWNER_ELEMENT, archforge_mof::Value::Ref(owner)).unwrap();
            st.set(binding, DEFAULT_DIAGRAM, archforge_mof::Value::Ref(target)).unwrap();
            st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(binding)).unwrap();
        }
        archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap()
    };
    let mut n: u64 = 0;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0xdd; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_900_000, r)
    });
    tc.session = Some(archforge_notations::NOTATIONS.session_from_rows(&rows, ids).unwrap());
    (tc, packages)
}

/// What UML finds in the context's model at its session's revision, by the element each sits on,
/// as the shell reads it for the canvas's badges and Properties' Problems.
fn uml_problems(tc: &TestContext) -> std::collections::BTreeMap<archforge_mof::Obj, Vec<String>> {
    let s = tc.session.as_ref().unwrap();
    let mut out = Vec::new();
    UmlUi.problems(UIS, s.doc(), s.token(), &mut out);
    let mut map: std::collections::BTreeMap<archforge_mof::Obj, Vec<String>> = std::collections::BTreeMap::new();
    for p in out {
        map.entry(p.element).or_default().push(p.text);
    }
    map
}

/// A missing default, a duplicate one and one of another package's are each a problem on their
/// package, naming it in the words its Diagram preview uses, listed under Problems in its
/// Properties (396-K). What UML found is kept for the state it was asked at: asked at that
/// revision again, with the store unchanged, it is not collected again; at the next it is found
/// again. In light and dark.
#[test]
fn a_missing_or_unsound_default_is_a_problem_in_properties_kept_for_its_revision() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut tc, [lost, twice, stray]) = unsound_defaults();
        let said = ["Lost has no default diagram", "Twice has no valid default diagram", "Stray has no valid default diagram"].map(String::from);
        let found = uml_problems(&tc);
        let st = tc.session.as_ref().unwrap().doc();
        let on: Vec<(Uuid, Vec<String>)> = found.iter().map(|(o, t)| (st.uuid(*o).unwrap(), t.clone())).collect();
        let mut expected = vec![(lost, vec![said[0].clone()]), (twice, vec![said[1].clone()]), (stray, vec![said[2].clone()])];
        expected.sort();
        let mut on_sorted = on.clone();
        on_sorted.sort();
        assert_eq!(on_sorted, expected, "{theme:?}: one on each package");
        // Lost mended: found again at the next revision, and kept for it.
        let at = tc.session.as_ref().unwrap().token();
        let lost_diagram = {
            let st = tc.session.as_ref().unwrap().doc();
            st.uuid(archforge_diagram::views_of(st, st.by_uuid(lost).unwrap()).0[0]).unwrap()
        };
        let token = serde_json::json!({ "history": at.history, "revision": at.revision });
        let p = serde_json::json!({ "package": lost.to_string(), "diagram": lost_diagram.to_string(), "expected_revision": token });
        run(&mut tc, "uml.package.default.set", p).unwrap();
        let collected = archforge_uml::findings::shared_collections();
        assert_eq!(uml_problems(&tc).len(), 2, "{theme:?}: found again at the next");
        assert_eq!(uml_problems(&tc).len(), 2, "{theme:?}: the same asked again");
        assert_eq!(archforge_uml::findings::shared_collections(), collected + 1, "{theme:?}: collected once for that state");
        // Properties lists each package's own under Problems.
        for (package, words) in [(twice, &said[1]), (stray, &said[2])] {
            let mut tc = unsound_defaults().0;
            tc.problems = uml_problems(&tc);
            select(&mut tc, &package.to_string());
            let h = properties(tc, theme, egui::vec2(1600.0, 1000.0));
            let shown = painted(&h);
            assert!(shown.iter().any(|t| t == "Problems · 1"), "{theme:?}: {shown:?}");
            assert!(shown.iter().any(|t| t == words), "{theme:?}: {words} in {shown:?}");
            assert!(ids(&h).contains(&"workspace.properties.problem.0".to_string()), "{theme:?}");
            assert!(rect_of(&h, "workspace.properties.problem.0").top() > rect_of(&h, crate::uml_panel::DEFAULT_DIAGRAM_ID).bottom());
        }
    }
}

/// A binding that names no owner, which no session holds since opening refuses it, is a finding of
/// the model but no problem the interface shows: it would sit on the binding, which nothing selects
/// or mends (396-K).
#[test]
fn a_binding_with_no_owner_is_found_but_shown_on_nothing() {
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let mut st = archforge_notations::NOTATIONS.store(test_ids()).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    let binding = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
    st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(binding)).unwrap();
    let found = archforge_uml::defaults::findings(&st, &archforge_uml::effective::Inspected::Working { history: 1, revision: 1 });
    assert_eq!(found.iter().map(|f| f.subjects.to_vec()).collect::<Vec<_>>(), [vec![st.uuid(binding).unwrap()]], "the model's finding");
    // A revision no session has: nothing kept for it.
    let mut out = Vec::new();
    UmlUi.problems(UIS, &st, archforge_engine::Revision { history: u64::MAX, revision: 7 }, &mut out);
    assert_eq!(out, [], "no problem on the binding");
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    assert!(archforge_notations::NOTATIONS.session_from_rows(&rows, test_ids()).is_err(), "no session holds one");
}

/// A model with a finding of every import rule but the two a namespace past a limit gets (400-10a2):
/// Sales imports Shared and, privately, Billing, each with an Order, and owns a Money that Shared's
/// hides and Secret, protected; Reports imports Billing, protected, and Loose, outside the model,
/// and holds an element import of nothing; Loop imports itself; A and B import each other, A also
/// C and B also D, each with an Order. The store, and its objects by name.
fn imports_model() -> (archforge_mof::Store, std::collections::BTreeMap<&'static str, archforge_mof::Obj>) {
    use archforge_mof::Value;
    use archforge_uml::{VisibilityKind, element_import, named_element, namespace, package, package_import, packageable_element};
    let mut st = archforge_notations::NOTATIONS.store(test_ids()).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    let mut by = std::collections::BTreeMap::new();
    for name in ["Sales", "Shared", "Billing", "Reports", "Loop", "A", "B", "C", "D", "Loose"] {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(p, named_element::NAME, Value::str(name)).unwrap();
        if name != "Loose" {
            st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        }
        by.insert(name, p);
    }
    for (owner, name, visibility) in [
        ("Shared", "Order", VisibilityKind::Public),
        ("Shared", "Money", VisibilityKind::Public),
        ("Billing", "Order", VisibilityKind::Public),
        ("Sales", "Money", VisibilityKind::Public),
        ("Sales", "Secret", VisibilityKind::Protected),
        ("C", "Order", VisibilityKind::Public),
        ("D", "Order", VisibilityKind::Public),
    ] {
        let c = st.create(archforge_uml::CLASS).unwrap();
        st.set(c, named_element::NAME, Value::str(name)).unwrap();
        st.set(c, packageable_element::VISIBILITY, Value::Enum(visibility.index())).unwrap();
        st.push(by[owner], package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
    }
    for (from, to, visibility) in [
        ("Sales", "Shared", VisibilityKind::Public),
        ("Sales", "Billing", VisibilityKind::Private),
        ("Reports", "Billing", VisibilityKind::Protected),
        ("Reports", "Loose", VisibilityKind::Public),
        ("Loop", "Loop", VisibilityKind::Public),
        ("A", "B", VisibilityKind::Public),
        ("B", "A", VisibilityKind::Public),
        ("A", "C", VisibilityKind::Public),
        ("B", "D", VisibilityKind::Public),
    ] {
        let i = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
        st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(by[to])).unwrap();
        st.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).unwrap();
        st.push(by[from], namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
    }
    let nothing = st.create(archforge_uml::ELEMENT_IMPORT).unwrap();
    st.set(nothing, element_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(by["Reports"], namespace::ELEMENT_IMPORT, Value::Ref(nothing)).unwrap();
    (st, by)
}

/// Every import rule's finding is a problem in its words, on the element it concerns first: a
/// stored import's on the import, whose line the canvas badges, a packaged element's visibility on
/// the element, and an imported member a namespace leaves out or cannot settle on the namespace,
/// each source named by its path joined by ` › `; in English and in German (400-10b).
#[test]
fn each_import_rule_is_a_problem_in_its_words_on_the_element_it_concerns() {
    let (st, by) = imports_model();
    let import_of = |from: &str, to: Option<&str>| {
        st.list(by[from], archforge_uml::namespace::PACKAGE_IMPORT)
            .unwrap()
            .iter()
            .filter_map(archforge_mof::Value::as_ref)
            .find(|i| st.get(*i, archforge_uml::package_import::IMPORTED_PACKAGE).ok().and_then(|v| v.as_ref()) == to.map(|t| by[t]))
            .unwrap()
    };
    let element_import = st.list(by["Reports"], archforge_uml::namespace::ELEMENT_IMPORT).unwrap()[0].as_ref().unwrap();
    let secret = st.alive().find(|o| archforge_core::name_of(&st, *o) == "Secret").unwrap();
    let nothing = format!("Reports › {}", st.uuid(element_import).unwrap());
    let expected = |de: bool| -> Vec<(archforge_mof::Obj, String)> {
        let pick = |en: &str, de_text: &str| if de { de_text.to_string() } else { en.to_string() };
        let mut v = vec![
            (
                import_of("Reports", Some("Loose")),
                pick("Reports → Loose does not join two packages of the model", "Reports → Loose verbindet nicht zwei Pakete des Modells"),
            ),
            (
                element_import,
                pick(
                    &format!("{nothing} is held outside the model or imports nothing"),
                    &format!("{nothing} liegt außerhalb des Modells oder importiert nichts"),
                ),
            ),
            (import_of("Loop", Some("Loop")), pick("Loop imports itself", "Loop importiert sich selbst")),
            (
                import_of("Reports", Some("Billing")),
                pick("Reports → Billing is neither public nor private", "Reports → Billing ist weder öffentlich noch privat"),
            ),
            (secret, pick("Sales › Secret is neither public nor private", "Sales › Secret ist weder öffentlich noch privat")),
            (
                by["Sales"],
                pick(
                    "Shared › Order is not imported into Sales: it cannot be told apart from Billing › Order",
                    "Shared › Order wird nicht in Sales importiert: Es ist von Billing › Order nicht zu unterscheiden",
                ),
            ),
            (
                by["Sales"],
                pick(
                    "Billing › Order is not imported into Sales: it cannot be told apart from Shared › Order",
                    "Billing › Order wird nicht in Sales importiert: Es ist von Shared › Order nicht zu unterscheiden",
                ),
            ),
            (
                by["Sales"],
                pick(
                    "Shared › Money is not imported into Sales: it is hidden by Sales › Money",
                    "Shared › Money wird nicht in Sales importiert: Es wird von Sales › Money verdeckt",
                ),
            ),
        ];
        for ns in ["A", "B"] {
            for order in ["C › Order", "D › Order"] {
                let en = format!("Whether {order} is imported into {ns} cannot be decided: the imports of A, B go round in a cycle");
                let de_text = format!("Ob {order} in {ns} importiert wird, lässt sich nicht entscheiden: Die Importe von A, B bilden einen Zyklus");
                v.push((by[ns], pick(&en, &de_text)));
            }
        }
        v.sort();
        v
    };
    for (language, revision) in [("en", 1), ("de", 2)] {
        set_language(language);
        let mut out = Vec::new();
        UmlUi.problems(UIS, &st, archforge_engine::Revision { history: u64::MAX - 1, revision }, &mut out);
        let mut found: Vec<(archforge_mof::Obj, String)> = out.into_iter().map(|p| (p.element, p.text)).collect();
        found.sort();
        assert_eq!(found, expected(language == "de"), "{language}");
    }
    set_language("en");
}

/// A namespace whose imported members cannot be checked gets each exclusion rule's unresolved
/// finding about it alone, said as not checked, never as a member left out; a rule no words are
/// given for, such as one a later version retired, shows nothing (400-10b), while a merge's is said
/// by its clause (401-20).
#[test]
fn an_unchecked_namespace_is_said_as_not_checked_and_an_unworded_rule_shows_nothing() {
    use archforge_uml::findings::{Finding, FindingStatus};
    let _tc = context();
    let (st, by) = imports_model();
    let sales = st.uuid(by["Sales"]).unwrap();
    let finding = |rule, status| Finding {
        rule,
        status,
        subjects: Box::new([sales]),
        paths: Box::new([archforge_uml::findings::Site::Element(["Sales"].into_iter().collect())]),
        inspected: archforge_uml::effective::Inspected::Working { history: 1, revision: 1 },
    };
    let said = |rule, status| crate::uml_findings::said(&st, &finding(rule, status), by["Sales"]);
    assert_eq!(
        said("ns.members-distinguishable", FindingStatus::Unresolved).as_deref(),
        Some("Whether the members imported into Sales can be told apart could not be checked")
    );
    assert_eq!(said("ns.shadowing", FindingStatus::Unresolved).as_deref(), Some("Whether members of Sales hide imported ones could not be checked"));
    assert_eq!(said("ns.retired", FindingStatus::Violation), None, "no words for a retired rule");
    assert_eq!(said("merge.general.C1", FindingStatus::Violation).as_deref(), Some("Package merge rule UML 2.5.1 §12.2.3.3 C1 is broken: Sales"));
}

/// Each fix of a missing or unsound default changes the model only when chosen (396-K): frames go
/// by without a write. Choose… opens the Default diagram menu, where a pick makes the default; New
/// diagram makes a UML structure diagram for the package named like it and its default, one undo
/// step that Undo takes back, and opens no tab. A package with none of its own has no Choose…. In
/// light and dark.
#[test]
fn each_fix_of_an_unsound_default_changes_the_model_only_when_chosen() {
    let field = crate::uml_panel::DEFAULT_DIAGRAM_ID;
    for theme in [Appearance::Light, Appearance::Dark] {
        for (i, fix, shown) in [(0, "choose", "No default diagram"), (1, "new", "No valid default diagram"), (2, "new", "No valid default diagram")] {
            let (mut tc, packages) = unsound_defaults();
            let package = packages[i];
            select(&mut tc, &package.to_string());
            let mut h = properties(tc, theme, egui::vec2(1600.0, 1000.0));
            let name = ["Lost", "Twice", "Stray"][i];
            assert!(
                egui_kittest::kittest::Queryable::query_by_label(&h, &format!("Default diagram of {name}: {shown}")).is_some(),
                "{theme:?} {name}"
            );
            assert_eq!(ids(&h).contains(&format!("{field}.choose")), i < 2, "{theme:?} {name}: Choose… with one of its own to choose");
            assert!(rect_of(&h, &format!("{field}.new")).top() >= rect_of(&h, field).bottom(), "{theme:?} {name}: New diagram under it");
            // Nothing is mended without a choice.
            let before = revision(h.state());
            h.run_steps(3);
            assert_eq!((revision(h.state()), bound_default(&h, package)), (before, None), "{theme:?} {name}: nothing written");
            let tabs = h.state().canvas.tabs.clone();
            let at = rect_of(&h, &format!("{field}.{fix}")).center();
            click(&mut h, at);
            if fix == "choose" {
                assert_eq!(h.state().panels.menu, Some(crate::uml_state::menus::PACKAGE_DEFAULT), "{theme:?} {name}: Choose… opens the menu");
                assert_eq!(revision(h.state()), before, "{theme:?} {name}: opening writes nothing");
                let at = rect_of(&h, &format!("{field}.0")).center();
                click(&mut h, at);
                let st = h.state().session.as_ref().unwrap().doc();
                let own = st.uuid(archforge_diagram::views_of(st, st.by_uuid(package).unwrap()).0[0]).ok();
                assert_eq!(bound_default(&h, package), own, "{theme:?} {name}: its own, picked");
            } else {
                let st = h.state().session.as_ref().unwrap().doc();
                let made = bound_default(&h, package).and_then(|d| st.by_uuid(d)).expect("a new default");
                assert_eq!(archforge_core::name_of(st, made), name, "{theme:?}: named like its package");
                assert_eq!(archforge_diagram::views_of(st, st.by_uuid(package).unwrap()).0.len(), if i == 2 { 1 } else { 2 }, "{theme:?}: one made");
                assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("New default diagram"), "{theme:?} {name}");
                assert_eq!(h.state().canvas.tabs, tabs, "{theme:?} {name}: no tab opened");
                h.state_mut().session.as_mut().unwrap().undo().unwrap();
                h.run();
                assert_eq!((revision(h.state()), bound_default(&h, package)), (before, None), "{theme:?} {name}: one undo step");
                continue;
            }
            assert!(
                !ids(&h).iter().any(|c| c.starts_with(&format!("{field}.")) && c != &format!("{field}.refusal")),
                "{theme:?} {name}: mended, no fixes"
            );
        }
    }
}

/// While a version shows, a package's Default diagram is disabled and says why, on hover and in its
/// description, in the shell's words; it offers no fix, opens no menu and nothing is written, sound
/// or not (396-K).
#[test]
fn a_version_shows_the_default_diagram_read_only_and_mends_nothing() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let field = crate::uml_panel::DEFAULT_DIAGRAM_ID;
    let (mut tc, [lost, ..]) = unsound_defaults();
    tc.looking_only = true;
    select(&mut tc, &lost.to_string());
    let mut h = properties(tc, Appearance::Light, egui::vec2(1600.0, 1000.0));
    let why = archforge_shell_api::panels::off_words_cx(&h.state_mut().cx_ref());
    assert_eq!(why, "Read only while viewing a version");
    let node = h.get_by_label("Default diagram of Lost: No default diagram");
    assert!(node.accesskit_node().is_disabled(), "disabled");
    assert_eq!(node.accesskit_node().description().as_deref(), Some(why.as_str()));
    assert!(!ids(&h).iter().any(|i| *i == format!("{field}.choose") || *i == format!("{field}.new")), "no fix offered");
    let before = revision(h.state());
    let at = rect_of(&h, field).center();
    click(&mut h, at);
    h.run_steps(3);
    assert_eq!(h.state().panels.menu, None, "no menu");
    assert_eq!((revision(h.state()), bound_default(&h, lost)), (before, None), "nothing written");
}

/// Properties lists an enumeration's literals under `Literals · n`, each with its pencil: `+` and
/// the pencil open the literal editor (Name; Remove, Move up and Move down on the left, Cancel and
/// Apply on the right), Apply or Enter writes one undo step and grows the card to show a literal
/// added, Cancel or Escape discards, a clashing name is refused in the editor and changes nothing.
/// In light and dark.
#[test]
fn an_enumeration_s_literals_are_added_edited_moved_and_removed_in_properties() {
    use crate::uml_panel::MemberKind;
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut h, _, status, node) = literal_sample(theme, &["Placed", "Paid", "Shipped"]);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Literals · 3"));
        let found = ids(&h);
        for name in ["Placed", "Paid", "Shipped"] {
            let id = format!("workspace.properties.literal.{}.edit", literal_named(&h, status, name));
            assert!(found.contains(&id), "{id}");
        }
        // + opens the editor: its name alone, the name taking the keys; Enter writes it.
        let at = rect_of(&h, "workspace.properties.literals.add").center();
        click(&mut h, at);
        let edit = uml(h.state()).member.clone().expect("the editor");
        assert_eq!((edit.kind, edit.target), (MemberKind::Literal, None));
        let found = ids(&h);
        assert!(found.iter().any(|i| i == "workspace.properties.member.name"));
        for none in ["workspace.properties.member.visibility", "workspace.properties.member.type", "workspace.properties.member.remove"] {
            assert!(!found.iter().any(|i| i == none), "{none} in a new literal's editor");
        }
        h.event(egui::Event::Text("Cancelled".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(uml(h.state()).member.is_none(), "{:?}", uml(h.state()).member);
        assert_eq!(literal_names(&h, status), ["Placed", "Paid", "Shipped", "Cancelled"]);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add literal"), "one undo step");
        // Its card grew to show it, in the same step.
        let st = h.state().session.as_ref().unwrap().doc();
        let height = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&node).unwrap()).unwrap()).height;
        assert!(height >= crate::uml_ui::literals_height(4), "{height}");
        assert!(painted(&h).iter().any(|t| t == "Cancelled") && painted(&h).iter().any(|t| t == "Literals · 4"));
        // The pencil opens the editor in the row's place; a name another has is refused, nothing written.
        let paid = literal_named(&h, status, "Paid");
        let at = rect_of(&h, &format!("workspace.properties.literal.{paid}.edit")).center();
        click(&mut h, at);
        assert_eq!(uml(h.state()).member.as_ref().map(|e| (e.target, e.name.clone())), Some((Some(paid), "Paid".to_string())));
        let found = ids(&h);
        for id in ["remove", "up", "down", "cancel", "apply"] {
            assert!(found.iter().any(|i| *i == format!("workspace.properties.member.{id}")), "{id}");
        }
        // Remove and the moves on the left, Cancel and Apply on the right.
        let (remove, cancel, apply) = (
            rect_of(&h, "workspace.properties.member.remove"),
            rect_of(&h, "workspace.properties.member.cancel"),
            rect_of(&h, "workspace.properties.member.apply"),
        );
        assert!(
            remove.right() < rect_of(&h, "workspace.properties.member.down").left() + 1.0
                && rect_of(&h, "workspace.properties.member.down").right() < cancel.left()
        );
        assert!(cancel.right() < apply.left() && (remove.top() - apply.top()).abs() < 1.0);
        let revision = h.state().session.as_ref().unwrap().revision();
        uml_mut(h.state_mut()).member.as_mut().unwrap().name = "shipped".into();
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        let refused = uml(h.state()).member.as_ref().and_then(|e| e.refused.clone()).expect("refused");
        assert_eq!(refused, "There is a literal named Shipped already.");
        assert!(painted(&h).contains(&refused), "said in the editor");
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "nothing written");
        // Apply renames it: the same literal, one undo step.
        uml_mut(h.state_mut()).member.as_mut().unwrap().name = "Settled".into();
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert_eq!(literal_names(&h, status), ["Placed", "Settled", "Shipped", "Cancelled"]);
        assert_eq!(literal_named(&h, status, "Settled"), paid);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Rename literal"));
        // Move up and Move down, each one step, the editor staying open on it.
        let shipped = literal_named(&h, status, "Shipped");
        let at = rect_of(&h, &format!("workspace.properties.literal.{shipped}.edit")).center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.member.up").center();
        click(&mut h, at);
        assert_eq!(literal_names(&h, status), ["Placed", "Shipped", "Settled", "Cancelled"]);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Move literal"));
        let at = rect_of(&h, "workspace.properties.member.down").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.member.down").center();
        click(&mut h, at);
        assert_eq!(literal_names(&h, status), ["Placed", "Settled", "Cancelled", "Shipped"]);
        assert_eq!(literal_named(&h, status, "Shipped"), shipped, "it keeps its identity");
        // Cancel and Escape discard what was typed.
        uml_mut(h.state_mut()).member.as_mut().unwrap().name = "Lost".into();
        let at = rect_of(&h, "workspace.properties.member.cancel").center();
        click(&mut h, at);
        assert!(uml(h.state()).member.is_none());
        let at = rect_of(&h, &format!("workspace.properties.literal.{shipped}.edit")).center();
        click(&mut h, at);
        uml_mut(h.state_mut()).member.as_mut().unwrap().name = "Lost".into();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(uml(h.state()).member.is_none());
        assert_eq!(literal_names(&h, status), ["Placed", "Settled", "Cancelled", "Shipped"]);
        // Remove takes it away, one step; undo brings it back in its place.
        let at = rect_of(&h, &format!("workspace.properties.literal.{shipped}.edit")).center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.member.remove").center();
        click(&mut h, at);
        assert_eq!(literal_names(&h, status), ["Placed", "Settled", "Cancelled"]);
        assert!(painted(&h).iter().any(|t| t == "Literals · 3"));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(literal_names(&h, status), ["Placed", "Settled", "Cancelled", "Shipped"]);
    }
}

/// An end's Multiplicity takes a preset or typing, each written as one undo step that its line
/// follows; its menu offers none to many once, as `*`, which `0..*` typed reads as and ticks.
#[test]
fn an_association_end_multiplicity_is_picked_or_typed_one_undo_step_each_its_line_following_and_kept_on_reopen() {
    let size = egui::vec2(1600.0, 1000.0);
    for theme in [Appearance::Light, Appearance::Dark] {
        let (h, _) = paid_by(theme, size);
        let found = ids(&h);
        for i in 0..2 {
            for id in [format!("workspace.properties.end.{i}.multiplicity"), format!("workspace.properties.end.{i}.multiplicity.menu")] {
                assert!(found.contains(&id), "{theme:?}: {id}");
            }
        }
    }
    let (mut h, paid) = paid_by(Appearance::Light, size);
    let s = |a: [&str; 2]| a.map(String::from);
    assert_eq!(end_multiplicities(&h, paid), (s(["1", "0..1"]), s(["1", "0..1"])));
    // The chevron opens the presets, the hint and Clear; a pick writes at once, one undo step.
    let at = rect_of(&h, "workspace.properties.end.0.multiplicity.menu").center();
    click(&mut h, at);
    assert_eq!(h.state().panels.menu, Some(crate::uml_state::menus::END_MULTIPLICITY.at(0)));
    let found = ids(&h);
    for item in ["0", "1", "2", "3", "clear"] {
        assert!(found.contains(&format!("workspace.properties.end.0.multiplicity.menu.{item}")), "{item} in {found:?}");
    }
    assert!(!found.contains(&"workspace.properties.end.0.multiplicity.menu.4".to_string()), "none to many is offered once");
    assert!(painted(&h).iter().any(|t| t == "Or type a number or range"));
    let at = rect_of(&h, "workspace.properties.end.0.multiplicity.menu.3").center();
    click(&mut h, at);
    assert_eq!(h.state().panels.menu, None, "a pick closes the menu");
    assert_eq!(end_multiplicities(&h, paid), (s(["1..*", "0..1"]), s(["1..*", "0..1"])));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(end_multiplicities(&h, paid).0, s(["1", "0..1"]));
    assert_eq!(typed_multiplicity(&h, 0), "1", "the field follows the undo");
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
    assert_eq!((end_multiplicities(&h, paid).0, typed_multiplicity(&h, 0)), (s(["1..*", "0..1"]), "1..*".to_string()));
    // Typed on the other end and Enter: written there, the first end keeping its own.
    retype(&mut h, "workspace.properties.end.1.multiplicity", "2..5");
    assert_eq!(end_multiplicities(&h, paid).0[1], "0..1", "typing writes nothing until it is committed");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(end_multiplicities(&h, paid), (s(["1..*", "2..5"]), s(["1..*", "2..5"])));
    // A reversed range is refused under the field and stays there to correct; nothing is written.
    let before = revision(h.state());
    retype(&mut h, "workspace.properties.end.1.multiplicity", "5..2");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(painted(&h).iter().any(|t| t == "The upper bound must be at least 5."), "{:?}", painted(&h));
    assert_eq!(typed_multiplicity(&h, 1), "5..2");
    assert_eq!(end_multiplicities(&h, paid), (s(["1..*", "2..5"]), s(["1..*", "2..5"])));
    assert_eq!(revision(h.state()), before);
    // Escape brings the written value back and the reason goes.
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(typed_multiplicity(&h, 1), "2..5");
    assert!(!painted(&h).iter().any(|t| t == "The upper bound must be at least 5."));
    assert_eq!(revision(h.state()), before);
    // Each malformed text is refused with its reason, never coerced.
    for (bad, why) in [
        ("-1", "Type a whole number, a range such as 2..5, or *."),
        ("1...*", "Type a whole number, a range such as 2..5, or *."),
        ("99999999999", "A bound can be at most 1000000."),
        ("*..1", "The lower bound cannot be *."),
    ] {
        retype(&mut h, "workspace.properties.end.1.multiplicity", bad);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(uml(h.state()).ends.as_ref().unwrap().refused[1].as_deref(), Some(why), "{bad}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    assert_eq!(revision(h.state()), before);
    // Saved and opened again, as the project's rows: the ends keep their multiplicities.
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let rows = archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
    let back = archforge_notations::NOTATIONS.session_from_rows(&rows, Box::new(|| archforge_mof::Uuid::v7(1_761_670_900_000, [9; 10]))).unwrap();
    let st = back.doc();
    let ends = archforge_uml::figures::member_ends(st, st.by_uuid(paid).unwrap()).unwrap();
    assert_eq!(ends.map(|e| archforge_uml::figures::multiplicity(st, e)), s(["1..*", "2..5"]));
    // Clear takes it away, as empty text does; each one undo step.
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu.clear").center();
    click(&mut h, at);
    assert_eq!(end_multiplicities(&h, paid), (s(["1..*", ""]), s(["1..*", ""])));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(end_multiplicities(&h, paid).0, s(["1..*", "2..5"]));
    retype(&mut h, "workspace.properties.end.0.multiplicity", "");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(end_multiplicities(&h, paid), (s(["", "2..5"]), s(["", "2..5"])));
    assert!(painted(&h).iter().any(|t| t == "—"), "an empty field shows the placeholder");
}

/// An association end's multiplicity presets open from the field with Alt+Down at the current one,
/// follow the arrows and pick with Enter; Escape closes the menu before it cancels what was typed,
/// leaving the field writes it, and the menu offers none to many once, as `*`.
#[test]
fn an_end_multiplicity_menu_follows_the_keys_and_escape_closes_it_before_it_cancels_the_edit() {
    let (mut h, paid) = paid_by(Appearance::Dark, egui::vec2(1600.0, 1000.0));
    let open = |h: &Harness<'static, TestContext>| h.state().panels.menu == Some(crate::uml_state::menus::END_MULTIPLICITY.at(1));
    // Alt+Down in the field opens the presets at the current one; the arrows move; Enter picks.
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity").center();
    click(&mut h, at);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::ALT);
    assert!(open(&h));
    assert_eq!(h.state().panels.highlight, Some(0), "0..1 is the current one");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(h.state().panels.highlight, Some(1));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!open(&h));
    assert_eq!(end_multiplicities(&h, paid).0[1], "1");
    // Typed but not committed: Escape closes the menu first, then brings the written value back.
    let before = revision(h.state());
    retype(&mut h, "workspace.properties.end.1.multiplicity", "3");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::ALT);
    assert!(open(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!open(&h));
    assert_eq!(typed_multiplicity(&h, 1), "3", "closing the menu keeps the typing");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(typed_multiplicity(&h, 1), "1");
    assert_eq!(revision(h.state()), before, "nothing was written");
    // Leaving the field writes what was typed: `0..*` reads as `*`.
    retype(&mut h, "workspace.properties.end.1.multiplicity", "0..*");
    let at = rect_of(&h, "workspace.properties.end.1.role").center();
    click(&mut h, at);
    assert_eq!(end_multiplicities(&h, paid).0[1], "*");
    assert_eq!(typed_multiplicity(&h, 1), "*");
    // Its menu offers none to many once, as `*`, and ticks it (AR-191).
    {
        use egui_kittest::kittest::{NodeT, Queryable};
        let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu").center();
        click(&mut h, at);
        assert!(h.query_all_by_label("0..*").next().is_none(), "no 0..* row beside *");
        let star = archforge_shell_api::widgets::egui_id("workspace.properties.end.1.multiplicity.menu.2").accesskit_id();
        let field = h.get_by_label("End at Payment · Multiplicity").accesskit_node().data().clone();
        assert_eq!(field.active_descendant(), Some(star), "the menu opens on its `*` row");
        let ticked = h.query_all_by_label("*").filter(|n| n.accesskit_node().data().is_selected() == Some(true)).count();
        assert_eq!(ticked, 1, "the `*` row is ticked");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    // The keys reach the end chosen: the Order end kept its own.
    assert_eq!(end_multiplicities(&h, paid).0[0], "1");
}

/// A refused multiplicity's reason stays while its text stays unwritten, through writes to another
/// field of the end, and goes once the field holds what the model has; a refusal reads in full.
#[test]
fn a_multiplicity_refusal_stays_until_its_own_field_is_written_and_reads_in_full() {
    let (mut h, paid) = paid_by(Appearance::Light, egui::vec2(1600.0, 1000.0));
    let refused = |h: &Harness<'static, TestContext>, i: usize| uml(h.state()).ends.as_ref().unwrap().refused[i].clone();
    // Writing another field of the end keeps the reason while the refused text stays.
    retype(&mut h, "workspace.properties.end.1.multiplicity", "abc");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(refused(&h, 1).is_some());
    // Out of the field first, so the Navigable click writes on its own.
    let at = rect_of(&h, "workspace.properties.relationship.from").center();
    click(&mut h, at);
    assert!(refused(&h, 1).is_some());
    let at = rect_of(&h, "workspace.properties.end.1.navigable").center();
    click(&mut h, at);
    let navigable = |h: &Harness<'static, TestContext>| {
        let st = h.state().session.as_ref().unwrap().doc();
        let a = st.by_uuid(paid).unwrap();
        archforge_uml::figures::navigable(st, a, archforge_uml::figures::member_ends(st, a).unwrap()[1])
    };
    assert!(!navigable(&h), "Navigable was written");
    assert_eq!(end_multiplicities(&h, paid).0[1], "0..1");
    assert_eq!(typed_multiplicity(&h, 1), "abc");
    assert!(refused(&h, 1).is_some(), "the field still holds text that was never written");
    // Picking the value the model has already takes the reason away, though nothing is written.
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu.0").center();
    click(&mut h, at);
    assert_eq!((typed_multiplicity(&h, 1), refused(&h, 1)), ("0..1".to_string(), None));
    // A composition's whole allows one at most: the model's refusal on Enter keeps the keyboard
    // in the field and shows its whole reason under it.
    let at = rect_of(&h, "workspace.properties.end.1.aggregation").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.end.1.aggregation.2").center();
    click(&mut h, at);
    retype(&mut h, "workspace.properties.end.0.multiplicity", "2");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let why = refused(&h, 0).expect("the model refuses");
    assert!(why.contains("composition's whole"), "{why}");
    assert_eq!(end_multiplicities(&h, paid).0[0], "1");
    let id = archforge_shell_api::widgets::egui_id("workspace.properties.end.0.multiplicity");
    assert!(h.ctx.memory(|m| m.has_focus(id)), "the field keeps the keyboard");
    /// The galleys of the shape `s` and of the shapes it holds.
    fn galleys(s: &egui::Shape, out: &mut Vec<std::sync::Arc<egui::Galley>>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| galleys(s, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for clipped in h.output().shapes.iter() {
        galleys(&clipped.shape, &mut all);
    }
    let said = all.iter().find(|g| g.text() == why).expect("the reason is drawn");
    assert!(!said.elided && said.rows.len() > 1, "the reason wraps instead of being cut: {:?} rows", said.rows.len());
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!((typed_multiplicity(&h, 0), refused(&h, 0)), ("1".to_string(), None));
}

/// A multiplicity typed over the written one stays a draft while the chevron's menu is open:
/// nothing is written and the field keeps the keyboard; Escape closes the menu, then brings the
/// written one back; a preset picked after typing is written as one step, which one undo takes back.
#[test]
fn the_chevron_keeps_a_typed_multiplicity_a_draft_so_a_pick_is_one_step_and_escape_still_cancels() {
    let (mut h, paid) = paid_by(Appearance::Light, egui::vec2(1600.0, 1000.0));
    let id = archforge_shell_api::widgets::egui_id("workspace.properties.end.0.multiplicity");
    // Typed over the written 1, then the chevron: nothing is written and the field keeps the keyboard.
    let before = revision(h.state());
    retype(&mut h, "workspace.properties.end.0.multiplicity", "3");
    let at = rect_of(&h, "workspace.properties.end.0.multiplicity.menu").center();
    click(&mut h, at);
    assert_eq!(h.state().panels.menu, Some(crate::uml_state::menus::END_MULTIPLICITY.at(0)));
    assert_eq!((end_multiplicities(&h, paid).0[0].as_str(), typed_multiplicity(&h, 0)), ("1", "3".to_string()));
    assert_eq!(revision(h.state()), before);
    assert!(h.ctx.memory(|m| m.has_focus(id)));
    // Escape closes the menu, then brings the 1 back; still nothing written.
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!((typed_multiplicity(&h, 0), revision(h.state())), ("1".to_string(), before));
    // Typed, then a preset picked: the preset is written as one step, which one undo takes back.
    retype(&mut h, "workspace.properties.end.0.multiplicity", "3");
    let at = rect_of(&h, "workspace.properties.end.0.multiplicity.menu").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.end.0.multiplicity.menu.3").center();
    click(&mut h, at);
    assert_eq!(end_multiplicities(&h, paid).0[0], "1..*");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(end_multiplicities(&h, paid).0[0], "1", "one undo goes back past the pick to the 1, not to a 3");
}

/// Leaving a multiplicity field closes its menu; its rows, its ticked preset, the row the arrows
/// reach and its refusal reach assistive technology.
#[test]
fn leaving_a_multiplicity_closes_its_menu_and_its_rows_and_refusal_reach_assistive_technology() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let (mut h, paid) = paid_by(Appearance::Light, egui::vec2(1600.0, 1000.0));
    let open = |h: &Harness<'static, TestContext>| h.state().panels.menu == Some(crate::uml_state::menus::END_MULTIPLICITY.at(1));
    // The menu's rows and the chevron carry their words.
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity.menu").center();
    click(&mut h, at);
    assert!(open(&h));
    assert!(h.query_by_label("End at Payment · Pick a multiplicity").is_some());
    assert!(h.query_by_label("End at Order · Pick a multiplicity").is_some(), "each chevron names its end");
    for word in ["0..1", "1", "*", "1..*", "Clear"] {
        assert!(!h.query_all_by_label(word).collect::<Vec<_>>().is_empty(), "{word} has an accessible name");
    }
    // The ticked row is selected; the open field is expanded, the row the keys reach its active
    // descendant, so a screen reader follows the arrows.
    let field_node = |h: &Harness<'static, TestContext>| h.get_by_label("End at Payment · Multiplicity").accesskit_node().data().clone();
    assert_eq!(h.get_by_label("0..1").accesskit_node().data().is_selected(), Some(true));
    assert_eq!(h.get_by_label("1..*").accesskit_node().data().is_selected(), Some(false));
    assert_eq!(field_node(&h).is_expanded(), Some(true));
    let row = |k: &str| archforge_shell_api::widgets::egui_id(&format!("workspace.properties.end.1.multiplicity.menu.{k}")).accesskit_id();
    assert_eq!(field_node(&h).active_descendant(), Some(row("0")));
    // Tab out of the field with the menu open and a row reached: the menu closes, and Enter
    // afterwards picks nothing.
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(h.state().panels.highlight, Some(2), "from the current 0..1 down to *");
    assert_eq!(field_node(&h).active_descendant(), Some(row("2")));
    for _ in 0..4 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    assert_eq!(field_node(&h).active_descendant(), Some(row("clear")), "the arrows stop at Clear");
    key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(!open(&h), "leaving the field closes its menu");
    assert_eq!((field_node(&h).is_expanded(), field_node(&h).active_descendant()), (Some(false), None));
    assert_eq!(end_multiplicities(&h, paid).0[1], "0..1", "nothing was picked");
    // Tab reached the chevron, whose Enter opens the menu again; Escape closes it.
    let chevron = archforge_shell_api::widgets::egui_id("workspace.properties.end.1.multiplicity.menu");
    assert!(h.ctx.memory(|m| m.has_focus(chevron)));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(open(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!open(&h));
    // Typing with the menu open takes over from the row reached: Enter writes the typing.
    let at = rect_of(&h, "workspace.properties.end.1.multiplicity").center();
    click(&mut h, at);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::ALT);
    assert_eq!((open(&h), h.state().panels.highlight), (true, Some(0)));
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.event(egui::Event::Text("2..*".into()));
    h.run();
    assert_eq!(h.state().panels.highlight, None);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(end_multiplicities(&h, paid).0[1], "2..*");
    // A refusal is the field's description, and the field says it is invalid.
    retype(&mut h, "workspace.properties.end.1.multiplicity", "5..2");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let field = h.get_by_label("End at Payment · Multiplicity");
    assert_eq!(field.accesskit_node().description().as_deref(), Some("The upper bound must be at least 5."));
    assert_eq!(field.accesskit_node().data().invalid(), Some(egui::accesskit::Invalid::True));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    let field = h.get_by_label("End at Payment · Multiplicity");
    assert_eq!((field.accesskit_node().description(), field.accesskit_node().data().invalid()), (None, None));
}

/// A new association's ends have no multiplicity in the model or on its line, and each end's field
/// shows the placeholder, never a value.
#[test]
fn a_new_association_shows_both_ends_without_a_multiplicity() {
    let (mut h, _) = related_sample();
    let class = |h: &Harness<'static, TestContext>, name: &str| {
        let st = h.state().session.as_ref().unwrap().doc();
        let c = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == name).unwrap();
        st.uuid(c).unwrap().to_string()
    };
    let (from, to) = (class(&h, "Catalog"), class(&h, "Product"));
    let s = h.state_mut().session.as_mut().unwrap();
    let a = s.execute("uml.association.add", &serde_json::json!({ "from": from, "to": to })).unwrap().value["id"].as_str().unwrap().to_string();
    s.execute("view.select", &serde_json::json!({ "ids": [a.clone()] })).unwrap();
    h.run();
    let a = archforge_mof::Uuid::parse(&a).unwrap();
    let none = [String::new(), String::new()];
    assert_eq!(end_multiplicities(&h, a), (none.clone(), none));
    assert_eq!(painted(&h).iter().filter(|t| *t == "—").count(), 2, "each end shows the placeholder, never a value");
}

/// A second qualifier named like the end's first, whatever the case, is refused in place (design
/// frame A6): the reason under the fields, the editor open, the model and its history unchanged;
/// corrected, it is written. In light and dark.
#[test]
fn a_duplicate_qualifier_name_is_refused_in_place_and_nothing_is_written() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut h, made) = qualifiers_sample(theme);
        let a = made["contains"].clone();
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.qualifier.add", &serde_json::json!({ "association": a, "end": 0, "name": "lineNo", "type": "Integer" }))
            .unwrap();
        h.run();
        let before = (qualifier_rows(&h, &a), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
        let at = rect_of(&h, "workspace.properties.end.0.qualifiers.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("LineNo".into()));
        h.run();
        pick_type(&mut h, "workspace.properties.end.0.qualifier.1.type", "String");
        let at = rect_of(&h, "workspace.properties.end.0.qualifier.1.apply").center();
        click(&mut h, at);
        let edit = uml(h.state()).qualifier.clone().expect("the editor stays open");
        assert_eq!(edit.refused_at, Some("name"));
        assert_eq!(edit.refused.as_deref(), Some("This end already has a qualifier named lineNo. Pick another name."));
        assert!(painted(&h).iter().any(|t| t == "This end already has a qualifier named lineNo. Pick another name."), "said in place");
        assert_eq!((qualifier_rows(&h, &a), h.state().session.as_ref().unwrap().undo_label().map(str::to_string)), before, "nothing written");
        // Typing again takes the reason away; another name is written.
        let at = rect_of(&h, "workspace.properties.end.0.qualifier.1.name").center();
        click(&mut h, at);
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        h.event(egui::Event::Text("kind".into()));
        h.run();
        assert!(uml(h.state()).qualifier.as_ref().is_some_and(|e| e.refused.is_none()));
        let at = rect_of(&h, "workspace.properties.end.0.qualifier.1.apply").center();
        click(&mut h, at);
        assert_eq!(qualifier_rows(&h, &a)[0], ["lineNo : Integer", "kind : String"]);
    }
}

/// An end's editor writes its role, multiplicity, navigability, ordering and uniqueness as one
/// undo step; a role another end has, whatever the case, is refused in place, the editor open and
/// nothing written. In light and dark.
#[test]
fn an_n_ary_end_s_editor_applies_as_one_step_and_refuses_a_duplicate_role_in_place() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut h, made) = nary_sample(theme, true);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made["recommends"]] })).unwrap();
        h.run();
        let at = rect_of(&h, "workspace.properties.end.2.edit").center();
        click(&mut h, at);
        for id in ["role", "type", "multiplicity", "navigable", "ordered", "unique", "remove", "cancel", "apply"] {
            assert!(ids(&h).iter().any(|i| *i == format!("workspace.properties.end.2.{id}")), "{theme:?}: {id}");
        }
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.properties.end.2.aggregation")), "no aggregation");
        retype(&mut h, "workspace.properties.end.2.role", "source");
        retype(&mut h, "workspace.properties.end.2.multiplicity", "0..1");
        for b in ["navigable", "ordered", "unique"] {
            let at = rect_of(&h, &format!("workspace.properties.end.2.{b}")).center();
            click(&mut h, at);
        }
        let at = rect_of(&h, "workspace.properties.end.2.apply").center();
        click(&mut h, at);
        assert!(uml(h.state()).nary_end.is_none(), "{theme:?}: applied, the editor closes");
        assert_eq!(naries(&h)[0].1[2], "source : Catalog [0..1]");
        let (a, end) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let a = st.by_uuid(archforge_mof::Uuid::parse(&made["recommends"]).unwrap()).unwrap();
            (a, archforge_uml::nary::ends(st, a)[2])
        };
        let st = h.state().session.as_ref().unwrap().doc();
        let (_, _, ordered, unique) = archforge_uml::modifiers::flags(st, end);
        assert!(archforge_uml::figures::navigable(st, a, end) && ordered && !unique, "{theme:?}: the checks written");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set association end"));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(naries(&h)[0].1[2], "catalog : Catalog [1]", "{theme:?}: one step");
        h.run();
        // A duplicate role, refused in place.
        let before = revision(h.state());
        let at = rect_of(&h, "workspace.properties.end.1.edit").center();
        click(&mut h, at);
        retype(&mut h, "workspace.properties.end.1.role", "CUSTOMER");
        let at = rect_of(&h, "workspace.properties.end.1.apply").center();
        click(&mut h, at);
        let said = "Another end has the role customer already. Pick another role.";
        assert!(uml(h.state()).nary_end.as_ref().is_some_and(|e| e.refused.as_ref().is_some_and(|(at, why)| *at == Some("role") && why == said)));
        assert!(painted(&h).iter().any(|t| t == said), "{theme:?}: said under the field");
        assert_eq!(revision(h.state()), before, "{theme:?}: nothing written");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(uml(h.state()).nary_end.is_none(), "Escape cancels");
    }
}

/// The bin of one of four ends removes it at once, one undo step said by a toast; of three it asks
/// (A5), Keep 3 ends focused: Keep and Escape change nothing, Make it binary turns it into a plain
/// association between the two classes left, its diamond giving way to a line, one undo step. In
/// light and dark.
#[test]
fn removing_an_end_of_four_is_one_step_and_one_of_three_asks_to_keep_or_make_it_binary() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut h, ids) = nary_sample(theme, true);
        let a = ids["recommends"].clone();
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.association.add-end", &serde_json::json!({ "association": a, "class": ids["Customer"] }))
            .unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [a] })).unwrap();
        h.run();
        let at = rect_of(&h, "workspace.properties.end.3.edit").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.end.3.remove").center();
        click(&mut h, at);
        assert_eq!(naries(&h)[0].1.len(), 3, "{theme:?}: removed at once");
        assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("End customer2 removed"));
        assert_eq!(legs_on(&h, None), 3);
        // One of three asks.
        let before = revision(h.state());
        let ask = |h: &mut Harness<'static, TestContext>| {
            let at = rect_of(h, "workspace.properties.end.2.edit").center();
            click(h, at);
            let at = rect_of(h, "workspace.properties.end.2.remove").center();
            click(h, at);
            assert!(uml(h.state()).nary_remove.is_some(), "asked");
            let shown = painted(h);
            for said in ["Two ends would remain", "Keep 3 ends", "Make it binary"] {
                assert!(shown.iter().any(|t| t == said), "{said} in {shown:?}");
            }
        };
        ask(&mut h);
        let keep = "workspace.properties.association.ends.removeConfirm.keep";
        assert!(h.ctx.memory(|m| m.has_focus(archforge_shell_api::widgets::egui_id(keep))), "{theme:?}: Keep 3 ends focused");
        let at = rect_of(&h, keep).center();
        click(&mut h, at);
        assert!(
            uml(h.state()).nary_remove.is_none() && revision(h.state()) == before && naries(&h)[0].1.len() == 3,
            "{theme:?}: Keep changes nothing"
        );
        ask(&mut h);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(uml(h.state()).nary_remove.is_none() && revision(h.state()) == before, "{theme:?}: Escape keeps");
        ask(&mut h);
        let at = rect_of(&h, "workspace.properties.association.ends.removeConfirm.binary").center();
        click(&mut h, at);
        assert!(naries(&h).is_empty(), "{theme:?}: binary now");
        assert_eq!(diamonds_here(&h), 0, "its diamond gave way");
        let st = h.state().session.as_ref().unwrap().doc();
        let ao = st.by_uuid(archforge_mof::Uuid::parse(&a).unwrap()).unwrap();
        assert!(st.is_alive(ao) && archforge_uml::figures::member_ends(st, ao).is_some(), "a binary association");
        assert_eq!(archforge_diagram::views_of(st, ao).1.len(), 1, "a line in its place");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Remove association end"));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((naries(&h).len(), diamonds_here(&h), legs_on(&h, None)), (1, 1, 3), "{theme:?}: one undo step");
    }
}

/// A binary association keeps its two ends' sections, and its Delete still removes it.
#[test]
fn a_binary_association_keeps_its_ends_sections_beside_n_ary_ones() {
    let (mut h, _) = nary_sample(Appearance::Light, true);
    let places = {
        let st = h.state().session.as_ref().unwrap().doc();
        let a = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION) && archforge_core::name_of(st, *o) == "places").unwrap();
        st.uuid(a).unwrap().to_string()
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [places] })).unwrap();
    h.run();
    let shown = painted(&h);
    assert!(shown.iter().any(|t| t == "End at Customer") && shown.iter().any(|t| t == "End at Order"), "{shown:?}");
    assert!(!shown.iter().any(|t| t.starts_with("Ends · ")), "no n-ary ends section");
    assert!(ids(&h).iter().any(|i| i == "workspace.properties.end.0.aggregation"), "aggregation offered");
}

/// An association end's part of Properties has a Stereotypes section of its own, beside the
/// association's, its ids its own: its picker applies a stereotype extending Property to that end
/// alone, one undo step (AR-135).
#[test]
fn an_association_end_takes_stereotypes_in_its_part_of_properties() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 2000.0));
        h.state_mut().cx(|cx| crate::uml_profiles::put_profiles(cx, false)).unwrap();
        let places = select_named(&mut h, archforge_uml::ASSOCIATION, "places");
        h.run();
        let ids_now = ids(&h);
        assert!(ids_now.iter().any(|i| i == "workspace.properties.stereotypes.add"), "{theme:?}: the association's own");
        assert!(ids_now.iter().any(|i| i == "workspace.properties.end.0.stereotypes.add"), "{theme:?}: {ids_now:?}");
        let id_stereotype = {
            let st = h.state().session.as_ref().unwrap().doc();
            let s = st.alive().find(|o| archforge_uml::profiles::is_stereotype(st, *o) && archforge_core::name_of(st, *o) == "Id").unwrap();
            st.uuid(s).unwrap()
        };
        let at = rect_of(&h, "workspace.properties.end.0.stereotypes.add").center();
        click(&mut h, at);
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.properties.stereotypes.add.")), "{theme:?}: only the end's picker opens");
        let at = rect_of(&h, &format!("workspace.properties.end.0.stereotypes.add.{id_stereotype}")).center();
        click(&mut h, at);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Apply stereotype"));
        let st = h.state().session.as_ref().unwrap().doc();
        let a = st.by_uuid(places).unwrap();
        let ends = archforge_uml::figures::member_ends(st, a).unwrap();
        assert_eq!(archforge_uml::applications::keywords(st, ends[0]).as_deref(), Some("«Id»"), "{theme:?}");
        assert_eq!(archforge_uml::applications::keywords(st, ends[1]), None);
        assert_eq!(archforge_uml::applications::keywords(st, a), None);
    }
}

/// A UML card's menu as UML answers it: its new row after Open in Models, named as its second
/// adorner names it (a class's attribute, an enumeration's literal), in the platform's keys; a
/// primitive type's adds none.
#[test]
fn a_uml_cards_menu_adds_the_row_its_adorner_names() {
    use archforge_shell_api::kinds::DiagramKind;
    let mut st = archforge_notations::NOTATIONS.store(test_ids()).unwrap();
    let [class, enumeration, primitive] =
        [archforge_uml::CLASS, archforge_uml::ENUMERATION, archforge_uml::PRIMITIVE_TYPE].map(|c| st.create(c).unwrap());
    let rows =
        |e, mac| crate::uml_ui::UmlKind.menu(&st, e, mac).unwrap().iter().map(|r| (r.key, r.label, r.keys, r.live, r.first)).collect::<Vec<_>>();
    assert_eq!(rows(class, true), [("add-row", "Add attribute", "⌘↩", true, false)]);
    assert_eq!(rows(class, false), [("add-row", "Add attribute", "Ctrl Enter", true, false)]);
    assert_eq!(rows(enumeration, false), [("add-row", "Add literal", "Ctrl Enter", true, false)]);
    assert!(rows(primitive, false).is_empty(), "a primitive type's menu adds nothing");
}

/// UML starts an n-ary association's leg at its diamond's outline rather than where the route
/// meets the diamond's node, and leaves a class card's line where its route meets the card, without
/// asking where the card is (AR-788). ER's default is held by
/// `the_canvas_starts_n_ary_legs_where_umls_kind_says`. In light and dark.
#[test]
fn umls_legs_start_at_the_diamond() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (h, ids) = nary_sample(theme, true);
        let st = h.state().session.as_ref().unwrap().doc();
        let node = |k: &str| st.by_uuid(archforge_mof::Uuid::parse(&ids[k]).unwrap()).unwrap();
        let (diamond, customer) = (node("diamond"), node("customer"));
        // A route leaving the node's left side at a quarter of its height: the diamond's outline is
        // further in, halfway between the side and the middle.
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(40.0, 40.0));
        let (tip, next) = (egui::pos2(100.0, 110.0), egui::pos2(60.0, 110.0));
        let at = crate::uml_nary::leg_start(st, diamond, || rect, tip, next);
        assert!(at.is_some_and(|p| (p - egui::pos2(110.0, 110.0)).length() < 1e-3), "{theme:?}: on the diamond's outline: {at:?}");
        let card = crate::uml_nary::leg_start(st, customer, || panic!("a class card's place is not asked"), tip, next);
        assert_eq!(card, None, "{theme:?}: a class's line starts at its card");
    }
}

/// A package's Diagram preview draws each card of the diagram it shows where that diagram's index
/// holds it, measured as the index is built and not again (AR-946): drawn a frame, the preview of a
/// diagram of three classes measures their cards as often as building the diagram's index alone does.
#[test]
fn a_package_preview_measures_its_diagrams_cards_only_as_their_index_is_built() {
    let mut tc = context();
    let s = tc.session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let package = run("uml.package.add", serde_json::json!({ "name": "Sales" }));
    let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Sales" }));
    for (i, name) in ["Order", "Customer", "Invoice"].into_iter().enumerate() {
        let class = run("uml.class.add", serde_json::json!({ "package": package, "name": name }));
        run("diagram.place", serde_json::json!({ "diagram": d, "element": class, "x": 300 * i, "y": 100 }));
    }
    let s = tc.session.as_ref().unwrap();
    let (store, notations) = (s.doc(), s.view());
    let d = store.by_uuid(Uuid::parse(&d).unwrap()).unwrap();
    let measured = archforge_uml::testing::measured;
    let before = measured();
    let _ = archforge_shell_api::canvas::grid(store, notations, d);
    let built = measured() - before;
    assert!(built >= 3, "building the index measures each card: {built}");
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(240.0, 160.0));
    let before = measured();
    let shown = crate::uml_package::preview(store, notations, d, area).expect("the diagram shows its cards");
    assert_eq!(measured() - before, built, "the preview measures its cards as the index is built, none again");
    assert_eq!(shown.cards.len(), 3, "each card shown");
}

/// A package's Diagram preview gives way to its name only while another figure lies wholly inside
/// it (AR-571): a figure partly over it, one around the card, one with no area and the package's own
/// card leave it; of several, one inside is enough; a package lying inside it, with a class inside
/// that package's own preview, collapses both previews, and the inner package's alone where the
/// outer's does not enclose it.
#[test]
fn a_package_preview_is_enclosed_only_by_a_figure_lying_wholly_inside_it() {
    use crate::uml_package::preview_enclosed;
    let at = |x: f32, y: f32, w: f32, h: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    let card = at(200.0, 160.0, 320.0, 200.0);
    let area = card.shrink(10.0);
    let inside = at(260.0, 220.0, 120.0, 80.0);
    assert!(preview_enclosed(area, [inside]), "a class wholly inside");
    assert!(preview_enclosed(area, [area]), "one as large as the preview, edge on edge");
    assert!(!preview_enclosed(area, []), "nothing on the diagram");
    assert!(!preview_enclosed(area, [card]), "the package's own card");
    assert!(!preview_enclosed(area, [at(100.0, 100.0, 600.0, 400.0)]), "a figure around the card");
    for (side, partly) in [
        ("left", at(150.0, 220.0, 120.0, 80.0)),
        ("right", at(450.0, 220.0, 120.0, 80.0)),
        ("top", at(260.0, 120.0, 120.0, 80.0)),
        ("bottom", at(260.0, 320.0, 120.0, 80.0)),
    ] {
        assert!(!preview_enclosed(area, [partly]), "partly over its {side} edge");
    }
    assert!(!preview_enclosed(area, [at(300.0, 250.0, 0.0, 40.0), at(300.0, 250.0, 40.0, 0.0)]), "a figure with no area");
    assert!(!preview_enclosed(area, [at(300.0, 250.0, f32::NAN, 40.0)]), "nor one not laid out");
    assert!(preview_enclosed(area, [card, at(150.0, 220.0, 120.0, 80.0), inside]), "one of several inside is enough");
    // Nested: Inner inside the card's preview, a class inside Inner's own preview.
    let inner = at(230.0, 190.0, 240.0, 148.0);
    let class = at(260.0, 220.0, 100.0, 60.0);
    assert!(preview_enclosed(area, [card, inner, class]), "the outer preview, enclosing Inner");
    assert!(preview_enclosed(inner.shrink(10.0), [card, inner, class]), "Inner's, enclosing the class");
    let beside = at(400.0, 190.0, 240.0, 148.0);
    assert!(!preview_enclosed(area, [card, beside, at(430.0, 220.0, 100.0, 60.0)]), "Inner partly out: the outer preview stays");
    assert!(preview_enclosed(beside.shrink(10.0), [card, beside, at(430.0, 220.0, 100.0, 60.0)]), "and Inner's gives way");
}

/// A dependency's end is named in Properties by its kind (AR-702, R1): Package for a package, the
/// classifier's own kind for each classifier, and Element for an end of any other metaclass, which
/// the model refuses to make but a damaged file could hold.
#[test]
fn a_dependency_end_is_named_by_its_kind_and_any_other_as_an_element() {
    use serde_json::json;
    let tc = &mut context();
    let mut id = |cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id("uml.package.add", json!({ "name": "Sales" }));
    let order = id("uml.class.add", json!({ "package": sales, "name": "Order" }));
    let tier = id("uml.enumeration.add", json!({ "package": sales, "name": "Tier" }));
    let total = id("uml.attribute.add", json!({ "class": order, "name": "total" }));
    let st = tc.session.as_ref().unwrap().doc();
    let kind = |id: &str| crate::uml_relate::end_kind(st, st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
    assert_eq!([kind(&sales), kind(&order), kind(&tier), kind(&total)], ["Package", "Class", "Enumeration", "Element"]);
}

/// A commit check for the test alone: it keeps no change that leaves a dependency on an element
/// named Class 1 or Package 1, the names a new supplier takes first.
fn no_new_supplier(st: &archforge_mof::Store, _: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    let on_new = |d: archforge_mof::Obj| {
        archforge_uml::figures::ends(st, d).is_some_and(|(_, s)| ["Class 1", "Package 1"].contains(&archforge_core::name_of(st, s).as_str()))
    };
    let refused = st.alive().any(|o| st.class_of(o).ok() == Some(archforge_uml::DEPENDENCY) && on_new(o));
    if refused { Err(archforge_engine::CommandError::new("no new supplier is kept")) } else { Ok(()) }
}

/// A new supplier whose step a commit check refuses, a class or a package with its own diagram
/// and binding made before the dependency, leaves nothing made: the model, its history and the
/// selection as they were, the refusal said at the canvas's top.
#[test]
fn a_new_supplier_whose_step_is_refused_leaves_nothing_made() {
    use archforge_notations::NOTATIONS;
    for kind in [archforge_uml::CLASS, archforge_uml::PACKAGE] {
        let mut tc = context();
        let mut st = NOTATIONS.store(test_ids()).unwrap();
        let model = st.create(archforge_core::MODEL).unwrap();
        st.set(model, archforge_core::named_element::NAME, archforge_mof::Value::str("Commerce platform")).unwrap();
        let checked = NOTATIONS.registry_checked(no_new_supplier).unwrap();
        tc.session = Some(archforge_engine::Session::with_view(checked, st, 1, archforge_engine::Options::default(), NOTATIONS.view()));
        let mut id = |cmd: &str, params: serde_json::Value| Uuid::parse(run(&mut tc, cmd, params).unwrap()["id"].as_str().unwrap()).unwrap();
        let root = id("uml.model.root", serde_json::json!({}));
        let d = id("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" }));
        let order = id("uml.class.add", serde_json::json!({ "package": root.to_string(), "name": "Order" }));
        let p = serde_json::json!({ "diagram": d.to_string(), "element": order.to_string(), "x": 40, "y": 80, "width": 160, "height": 96 });
        let node = id("diagram.place", p);
        let (tables, junctions) = NOTATIONS.storage();
        let state = |tc: &TestContext| {
            let s = tc.session.as_ref().unwrap();
            (
                archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap(),
                s.revision(),
                s.undo_label().map(str::to_string),
                s.view().selection.clone(),
            )
        };
        let before = state(&tc);
        let pending = crate::uml_supplier::Pending { source: order, node, diagram: d, package: root, at: (400.0, 300.0) };
        tc.cx(|cx: &mut Ctx| crate::uml_supplier::create(cx, &pending, kind));
        assert!(state(&tc) == before, "{kind:?}: nothing made");
        assert_eq!((tc.canvas.notice.as_deref(), tc.canvas.rename.is_none()), (Some("No new supplier is kept."), true), "{kind:?}");
    }
}

/// The conversion review (402-N2) says what the preview lists as it lists it: each diagram with
/// its owning path, read from the model when the diagram is there and from the preview when not,
/// which lines it shows and what becomes of them, its lines before and after, each label removed
/// by its text or, with none, its slot, and the note links moved and removed; that no diagram
/// shows it; only the comments moved from the original, each reference redirected or already
/// held by the survivor, named or by its id, and each stereotype carried or joined; and a
/// survivor's values against those requested, each change or each value kept, and what an
/// import's visibility does onward, a merge reused having none; what a dependency does, and what
/// the relationship converted stops doing (402-N5), a loss it has no words for as the preview says
/// it.
#[test]
fn the_conversion_review_words_diagrams_references_and_a_survivor_s_values() {
    use crate::uml_convert::{appearances, effects, references, values};
    use serde_json::json;
    let mut tc = context();
    let sales = run(&mut tc, "uml.package.add", json!({ "name": "Sales" })).unwrap()["id"].as_str().unwrap().to_string();
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let overview = run(&mut tc, "diagram.add", json!({ "kind": kind, "element": sales, "name": "Sales overview" })).unwrap()["id"].clone();
    let shared = run(&mut tc, "uml.package.add", json!({ "name": "Shared" })).unwrap()["id"].as_str().unwrap().to_string();
    let unnamed = run(&mut tc, "uml.dependency.add", json!({ "client": sales, "supplier": shared })).unwrap()["id"].as_str().unwrap().to_string();
    let store = tc.session.as_ref().unwrap().doc();
    let link = json!({ "link": "l", "note": "n" });
    let body = json!({ "appearances": [
        { "diagram": overview, "name": "Sales overview", "path": "Commerce platform::Sales", "kept": { "id": "e" }, "survivor_line": "s",
          "before": 2, "after": 1, "removed_labels": [{ "kind": "name", "text": "Pricing lookup" }, { "kind": "name", "text": "" }],
          "redirected_links": [link, link], "removed_links": [link] },
        { "diagram": "gone", "name": "Shared overview", "path": "Commerce platform::Shared", "kept": { "id": "e" }, "survivor_line": null,
          "before": 1, "after": 1, "removed_labels": [], "redirected_links": [link], "removed_links": [link, link] },
        { "diagram": "gone", "name": "Loose", "path": null, "kept": null, "survivor_line": "s", "before": 1, "after": 1 },
    ] });
    let both = "Sales overview · Commerce platform › Sales\nBoth lines are present: the original's is kept with its layout, and the existing one's removed.\nLines: 2 before, 1 after.\nLabel removed: Pricing lookup\nLabel removed: name\n2 note links move to the kept line.\n1 note link is removed: its note is linked to the kept line already.";
    let original = "Shared overview · Commerce platform::Shared\nThe original's line is kept with its layout.\nLines: 1 before, 1 after.\n1 note link moves to the kept line.\n2 note links are removed: their notes are linked to the kept line already.";
    let survivor = "Loose\nOnly the existing relationship's line is present; it stays as it is.\nLines: 1 before, 1 after.";
    assert_eq!(appearances(store, &body), [both, original, survivor]);
    assert_eq!(appearances(store, &json!({ "appearances": [] })), ["No diagram shows the relationship."]);
    let refs = json!({
        "comments": [{ "body": "Kept as it is", "from": "survivor" }, { "body": "Looked up nightly", "from": "original" }],
        "references": [{ "referrer": sales, "field": "constrainedElement", "joins_survivor": false }, { "referrer": "x-1", "field": "annotatedElement", "joins_survivor": true }, { "referrer": unnamed, "field": "client", "joins_survivor": false }],
        "applications": [{ "name": "Audited", "joins": null }, { "name": "Traced", "joins": "a-1" }],
    });
    let said = [
        "Comment moved: Looked up nightly",
        "constrainedElement of Sales is redirected to the result.",
        "annotatedElement of x-1 lists the existing relationship already; its reference to the original is removed.",
        &format!("client of {unnamed} is redirected to the result."),
        "Stereotype Audited is carried over.",
        "Stereotype Traced joins the existing relationship's own.",
    ];
    assert_eq!(references(store, &refs), said);
    let import = archforge_uml::PACKAGE_IMPORT;
    let reused = |existing: &str, change: Option<&str>| {
        let changes = change.map_or_else(Vec::new, |to| vec![json!({ "field": "visibility", "existing": existing, "final": to })]);
        json!({ "existing": { "owner": "o", "visibility": existing }, "requested": { "visibility": "public" }, "changes": changes, "validation": {} })
    };
    let reuse = Some(["Pricing lookup", "Sales → Shared"]);
    let head = ["Reuse the existing relationship Sales → Shared.", "Remove the original relationship Pricing lookup."];
    let said = |more: [&str; 2]| head.into_iter().chain(more).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(
        effects(import, ["Sales", "Shared"], &reused("private", None), reuse),
        said(["Visibility stays Private.", "The existing import's onward visibility is unchanged."])
    );
    assert_eq!(
        effects(import, ["Sales", "Shared"], &reused("private", Some("public")), reuse),
        said(["Visibility changes: Private → Public.", "Eligible imported members may be exposed onward."])
    );
    assert_eq!(
        effects(import, ["Sales", "Shared"], &reused("public", Some("private")), reuse),
        said(["Visibility changes: Public → Private.", "Imported members are no longer exposed onward."])
    );
    let merge = json!({ "existing": { "owner": "o" }, "changes": [], "validation": {} });
    assert_eq!(effects(archforge_uml::PACKAGE_MERGE, ["Sales", "Shared"], &merge, reuse), head, "a merge reused: nothing onward");
    let new = json!({ "existing": null, "changes": [], "validation": {} });
    assert_eq!(
        effects(import, ["Sales", "Shared"], &new, None),
        ["The members of Shared become available in Sales."],
        "a new import: nothing reused"
    );
    // What the relationship stops doing as it is (402-N5), after what the new one does, a loss the
    // review has no words for as the preview says it, and with a survivor, before its values.
    let losses = json!([{ "loss": "mergeContribution" }, { "loss": "retired.loss", "said": "Something else stops." }]);
    let lost =
        ["Sales no longer takes in the contents of Shared through this merge; no member of either package is deleted.", "Something else stops."];
    let new = json!({ "existing": null, "changes": [], "validation": {}, "losses": losses });
    let mut said = vec!["Sales depends on Shared."];
    said.extend(lost);
    assert_eq!(effects(archforge_uml::DEPENDENCY, ["Sales", "Shared"], &new, None), said, "a merge becomes a dependency");
    let mut kept = reused("private", None);
    kept["losses"] = losses;
    let said: Vec<&str> =
        head.into_iter().chain(lost).chain(["Visibility stays Private.", "The existing import's onward visibility is unchanged."]).collect();
    assert_eq!(effects(import, ["Sales", "Shared"], &kept, reuse), said, "and reusing an import in its place");
    assert_eq!(values(&reused("private", None)), ["Visibility: Private · requested conversion: Public"]);
    let dependency = json!({ "existing": { "owner": "o", "name": "Pricing lookup", "name_expression": "e-1", "visibility": null }, "requested": { "name": "", "visibility": "public" } });
    assert_eq!(
        values(&dependency),
        ["Name: Pricing lookup · requested conversion: none", "Visibility: none · requested conversion: Public"],
        "no name expression, which is an element"
    );
    let other = json!({ "existing": { "owner": "o", "count": 2 }, "requested": {} });
    assert_eq!(values(&other), ["count: 2 · requested conversion: none"], "a value of no text as the preview writes it");
}

/// The conversion review says what the merge rules found as the preview gives it (AR-871): its
/// status with the total of its findings, then each finding of the page by its rule, its status
/// and its paths, each joined as every path in the window is, in English and in German; nothing for
/// no violations or a dependency's validation.
#[test]
fn the_conversion_review_says_what_the_merge_rules_found() {
    use crate::uml_convert::effects;
    use serde_json::{Value as Json, json};
    let merge = archforge_uml::PACKAGE_MERGE;
    let (sales_id, shared_id) = (["Model", "Sales", "Order", "id"], ["Model", "Shared", "Order", "id"]);
    let paths = ["Model::Sales::Order::id", "Model::Shared::Order::id"];
    let c1 = json!({ "rule": "merge.property.C1", "status": "violation", "subjects": ["a", "b"], "paths": paths, "path_names": [[sales_id], [shared_id]] });
    let (sales, shared) = (["Model", "Sales"], ["Model", "Shared"]);
    let c5 = json!({ "rule": "merge.general.C5", "status": "unresolved", "subjects": ["m"], "paths": ["Model::Sales → Model::Shared"], "path_names": [[sales, shared]] });
    let body =
        |status: &str, total: u64, findings: Json| json!({ "changes": [], "validation": { "status": status, "total": total, "findings": findings } });
    let found = |b: &Json| effects(merge, ["Sales", "Shared"], b, None).into_iter().skip(1).collect::<Vec<String>>();
    for (language, broken, unverified, one, words) in [
        (
            "en",
            "Violations: 2 merge rule findings. The merge is made with them.",
            "Not fully verified: 1 merge rule finding.",
            "Violations: 1 merge rule finding. The merge is made with it.",
            ["violation", "unresolved", "diagnostic"],
        ),
        (
            "de",
            "Verstöße: 2 Befunde der Merge-Regeln. Das Merge wird mit ihnen angelegt.",
            "Nicht vollständig geprüft: 1 Befund der Merge-Regeln.",
            "Verstöße: 1 Befund der Merge-Regeln. Das Merge wird mit ihm angelegt.",
            ["Verstoß", "ungeklärt", "Hinweis"],
        ),
    ] {
        set_language(language);
        let c1_said = format!("merge.property.C1 ({}): Model › Sales › Order › id · Model › Shared › Order › id", words[0]);
        let c5_said = format!("merge.general.C5 ({}): Model › Sales → Model › Shared", words[1]);
        assert_eq!(found(&body("violations", 2, json!([c5, c1]))), [broken.to_string(), c5_said.clone(), c1_said], "{language}");
        assert_eq!(found(&body("notFullyVerified", 1, json!([c5]))), [unverified.to_string(), c5_said], "{language}");
        assert_eq!(found(&body("violations", 1, json!([]))), [one.to_string()], "{language}: one");
        let other = |status: &str| json!({ "rule": "merge.general.T1", "status": status, "subjects": [], "paths": ["Model::Sales"], "path_names": [[sales]] });
        let said = found(&body("notFullyVerified", 2, json!([other("diagnostic"), other("later")])));
        assert_eq!(
            said[1..],
            [format!("merge.general.T1 ({}): Model › Sales", words[2]), "merge.general.T1 (later): Model › Sales".to_string()],
            "{language}"
        );
        assert_eq!(found(&body("noViolations", 0, json!([]))), Vec::<String>::new(), "{language}: nothing found, nothing said");
    }
    set_language("en");
}

/// A preview's refusal drops the survivor chosen only for a survivor gone or reconnected, or a final
/// visibility with no survivor to take it (402-N2): never for another refusal under the survivor,
/// such as its stereotypes disagreeing, nor under another parameter, nor for another error.
#[test]
fn only_a_stale_survivor_or_final_visibility_is_dropped() {
    use archforge_engine::{CommandError, EngineError, Reason};
    let failed = |key: &str, reason: Option<Reason>| {
        let error = CommandError { key: Some(key.to_string()), reason, ..CommandError::new("refused") };
        EngineError::Failed { id: "uml.relationship.convert.preview".to_string(), error }
    };
    let stale = Reason::StaleChoice { candidates: Box::new([]) };
    let conflicting = Reason::ConflictingStereotype { stereotype: "Audited".into(), property: "level".into() };
    assert!(crate::uml_convert::stale(&failed("survivor", Some(stale.clone()))));
    assert!(crate::uml_convert::stale(&failed("final_visibility", None)));
    assert!(!crate::uml_convert::stale(&failed("survivor", Some(conflicting))), "a real refusal under the survivor stays");
    assert!(!crate::uml_convert::stale(&failed("survivor", None)));
    assert!(!crate::uml_convert::stale(&failed("target_kind", Some(stale))), "another parameter");
    assert!(!crate::uml_convert::stale(&EngineError::ReadOnly), "another error");
}

/// Each of the conversion review's menus, the survivor's and the final visibility's among them
/// (402-N2), closes with the review when a version is shown, nothing written.
#[test]
fn every_menu_of_the_conversion_review_closes_with_it() {
    use crate::uml_state::menus;
    use serde_json::json;
    for menu in menus::CONVERT {
        let mut tc = context();
        let mut id = |cmd: &str, p: serde_json::Value| run(&mut tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
        let sales = id("uml.package.add", json!({ "name": "Sales" }));
        let shared = id("uml.package.add", json!({ "name": "Shared" }));
        let d = Uuid::parse(&id("uml.dependency.add", json!({ "client": sales, "supplier": shared }))).unwrap();
        let at = tc.session.as_ref().unwrap().token();
        let revision_read = json!({ "history": at.history, "revision": at.revision });
        let import = json!({ "importing_package": sales, "imported_package": shared, "visibility": "private", "expected_revision": revision_read });
        run(&mut tc, "uml.package-import.add", import).unwrap();
        let before = revision(&tc);
        let mut review = crate::uml_convert::Review::new(d);
        (review.target, review.visibility) = (Some(1), Some(0));
        crate::uml_state::uml_mut(&mut tc.notation_states).unwrap().convert = Some(review);
        (tc.panels.menu, tc.looking_only) = (Some(menu), true);
        let mut h = testing::harness(tc, "en", false, egui::vec2(1000.0, 800.0), crate::uml_convert::draw).unwrap();
        h.run();
        assert!(uml(h.state()).convert.is_none(), "{menu:?}: closed with a version shown");
        assert_eq!(h.state().panels.menu, None, "{menu:?}: its menu closed");
        assert_eq!(revision(h.state()), before, "{menu:?}: nothing written");
    }
}

/// The conversion review (402-N1) says each field the preview removes in words, a name expression
/// without its element's id, a field or a visibility it has no words for as the preview says it,
/// or that none is removed; and while a version shows, Change kind is
/// off and an open review closes with its menu, in light and dark, nothing written.
#[test]
fn the_conversion_review_words_removed_fields_and_closes_while_a_version_shows() {
    use serde_json::json;
    let _registered = context();
    let removed = json!({ "removed": [
        { "field": "name", "value": "Pricing lookup" },
        { "field": "name_expression", "value": "019a2bc3-2280-7000-8000-000100000000" },
        { "field": "visibility", "value": "private" },
    ] });
    assert_eq!(crate::uml_convert::removed(&removed), ["Name: Pricing lookup", "Name expression", "Visibility: Private"]);
    assert_eq!(crate::uml_convert::removed(&json!({ "removed": [] })), ["Nothing is removed."]);
    // What the preview says that the review has no words for is shown as it says it, never as
    // another field or another visibility.
    let unknown = json!({ "removed": [
        { "field": "visibility", "value": "public" },
        { "field": "visibility", "value": "protected" },
        { "field": "visibility", "value": "package" },
        { "field": "visibility", "value": "friend" },
        { "field": "stereotype", "value": "Audited" },
        { "value": "Pricing lookup" },
    ] });
    let said = ["Visibility: Public", "Visibility: Protected", "Visibility: Package", "Visibility: friend", "stereotype: Audited", "Pricing lookup"];
    assert_eq!(crate::uml_convert::removed(&unknown), said);
    for dark in [false, true] {
        let mut tc = context();
        let mut id = |cmd: &str, p: serde_json::Value| run(&mut tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
        let sales = id("uml.package.add", json!({ "name": "Sales" }));
        let shared = id("uml.package.add", json!({ "name": "Shared" }));
        let d = Uuid::parse(&id("uml.dependency.add", json!({ "client": sales, "supplier": shared }))).unwrap();
        let before = revision(&tc);
        // The review is drawn until the test leaves the entry alone, to see that it opens nothing.
        let reviewed = std::rc::Rc::new(std::cell::Cell::new(true));
        let drawn = std::rc::Rc::clone(&reviewed);
        let mut h = testing::harness(tc, "en", dark, egui::vec2(1000.0, 800.0), move |cx, ui, p| {
            let _ = crate::uml_convert::entry(cx, ui, p, (egui::pos2(16.0, 16.0), crate::uml_convert::OPEN_ID), d);
            if drawn.get() {
                crate::uml_convert::draw(cx, ui, p);
            }
        })
        .unwrap();
        h.run();
        let open = crate::uml_convert::OPEN_ID;
        let at = testing::centre(&h, open).unwrap();
        click(&mut h, at);
        assert!(uml(h.state()).convert.is_some(), "dark {dark}: Change kind opens it");
        let kind = testing::centre(&h, &format!("{}.kind", crate::uml_convert::ID)).unwrap();
        click(&mut h, kind);
        assert!(h.state().panels.menu.is_some(), "dark {dark}: its kind's menu open");
        h.state_mut().looking_only = true;
        h.run();
        assert!(uml(h.state()).convert.is_none(), "dark {dark}: a version shown closes it");
        assert_eq!(h.state().panels.menu, None, "dark {dark}: and its menu");
        reviewed.set(false);
        click(&mut h, at);
        assert!(uml(h.state()).convert.is_none(), "dark {dark}: Change kind is off while a version shows");
        assert_eq!(revision(h.state()), before, "dark {dark}: nothing written");
    }
}

/// The project every worker test's results are of.
const WORKER_PROJECT: Uuid = Uuid([7; 16]);

/// The context of package `package` at working revision `revision` of the worker tests' project.
fn worker_at(package: u8, revision: u64) -> archforge_uml::effective::ResultContext {
    use archforge_uml::effective::{Inspected, ResultContext};
    ResultContext { project: WORKER_PROJECT, inspected: Inspected::Working { history: 1, revision }, package: Uuid([package; 16]) }
}

/// An empty result of `context` and its empty scene, as a resolver given a test's job answers.
fn worker_result(context: archforge_uml::effective::ResultContext) -> crate::effective::worker::Answer {
    use archforge_uml::effective::{Completeness, EffectiveResult, Header, Provenance, Status};
    let header = Header { context, completeness: Completeness::Whole, status: Status::NotChecked, path: ["Shop"].into_iter().collect() };
    let result = EffectiveResult {
        header,
        elements: Vec::new(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
        unresolved_paths: Vec::new(),
    };
    Ok(crate::effective::cache::Resolved::new(result, archforge_uml::effective::scene::Scene::Arranged(Default::default())))
}

/// A worker that answers `resolve`, its lane run only when the test runs it on the jobs given,
/// and a store to copy.
fn manual_worker(
    resolve: impl Fn(&crate::effective::worker::Job, &std::sync::atomic::AtomicBool) -> crate::effective::worker::Answer + Send + Sync + 'static,
) -> (crate::effective::worker::Worker, std::sync::Arc<craft_host::ManualJobs>, archforge_notations::Session) {
    let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker = crate::effective::worker::Worker::on(resolve, jobs.clone(), refused);
    (worker, jobs, archforge_notations::NOTATIONS.new_project_session("Shop", test_ids()).unwrap())
}

/// Runs one frame of `egui` at input time `time`, with no input events, calling `f`; gives the
/// delay after which the frame asked to be repainted.
fn worker_frame(egui: &egui::Context, time: f64, mut f: impl FnMut(&egui::Context)) -> std::time::Duration {
    let out = egui.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| f(ui.ctx()));
    let delay = out.viewport_output.get(&egui::ViewportId::ROOT).unwrap().repaint_delay;
    out.drop_without_applying_deltas();
    delay
}

/// The effective-result worker (398-I) publishes a result only for the request still wanted: a
/// job that finished for a request since replaced is not published for the newer one, which stays
/// pending until its own job answers.
#[test]
fn the_effective_worker_publishes_a_result_only_for_the_request_still_wanted() {
    use crate::effective::worker::Progress;
    use archforge_uml::limits::Limits;
    let (mut w, jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let first = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert_eq!(jobs.run_all(), 1, "the first job finishes, its answer filed");
    let second = w.request(&egui, Requester::View, worker_at(2, 1), session.doc(), Limits::DESIGN);
    w.poll(&egui, WORKER_PROJECT, &worker_at(2, 1).inspected);
    assert_eq!(w.progress(first), Progress::Unknown, "the replaced request answers nothing");
    assert_eq!(w.progress(second), Progress::Pending, "the first's answer is not the second's");
    jobs.run_all();
    w.poll(&egui, WORKER_PROJECT, &worker_at(2, 1).inspected);
    let Progress::Ready(published) = w.progress(second) else { panic!("{:?}", w.progress(second)) };
    assert_eq!(published.result.header.context, worker_at(2, 1));
    assert_eq!(w.pending(Requester::View), None);
    // An answer for an earlier request of the same context is not the later request's either.
    let earlier = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    jobs.run_all();
    w.request(&egui, Requester::View, worker_at(2, 1), session.doc(), Limits::DESIGN);
    let later = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    assert_eq!((w.progress(earlier), w.progress(later)), (Progress::Unknown, Progress::Pending));
    // An answer filed for a request cancelled since is dropped, not kept.
    jobs.run_all();
    let n = w.request(&egui, Requester::View, worker_at(3, 1), session.doc(), Limits::DESIGN);
    jobs.run_all();
    assert!(w.cancel(n));
    w.poll(&egui, WORKER_PROJECT, &worker_at(3, 1).inspected);
    assert_eq!(w.counts(), craft_host::queue::QueueCounts::default(), "nothing left");
}

/// The worker never publishes a result for a revision the project no longer shows, nor one whose
/// context is not its request's: the first fails as expired, the second as unavailable.
#[test]
fn the_effective_worker_publishes_no_result_of_another_revision_or_context() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    let (mut w, jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    jobs.run_all();
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 2).inspected);
    assert_eq!(w.progress(n), Progress::Failed(&Failure::Expired), "an edit since the request");
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    jobs.run_all();
    w.poll(&egui, Uuid([8; 16]), &worker_at(1, 1).inspected);
    assert_eq!(w.progress(n), Progress::Failed(&Failure::Expired), "another project");
    for (package, project) in [(9, WORKER_PROJECT), (1, Uuid([8; 16]))] {
        let (mut w, jobs, session) =
            manual_worker(move |_, _| worker_result(archforge_uml::effective::ResultContext { project, ..worker_at(package, 1) }));
        let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
        jobs.run_all();
        w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
        assert!(matches!(w.progress(n), Progress::Failed(Failure::Unavailable(_))), "{package}: {:?}", w.progress(n));
    }
}

/// A newer request replaces the one waiting and is never queued behind it: at most one job waits,
/// only the newest runs, and the context still pending asked again is that request.
#[test]
fn an_effective_request_pending_is_replaced_never_queued() {
    use crate::effective::worker::Progress;
    use archforge_uml::limits::Limits;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let (mut w, jobs, session) = manual_worker(move |job, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        worker_result(job.context.clone())
    });
    let egui = egui::Context::default();
    let asked: Vec<u64> = (1..=4).map(|p| w.request(&egui, Requester::View, worker_at(p, 1), session.doc(), Limits::DESIGN)).collect();
    let counts = w.counts();
    assert_eq!((counts.queued, counts.running), (1, 0), "one waits");
    assert_eq!(
        w.request(&egui, Requester::View, worker_at(4, 1), session.doc(), Limits::DESIGN),
        asked[3],
        "the same context is the request pending"
    );
    jobs.run_all();
    assert_eq!(ran.load(Ordering::SeqCst), 1, "only the newest ran");
    w.poll(&egui, WORKER_PROJECT, &worker_at(4, 1).inspected);
    assert!(matches!(w.progress(asked[3]), Progress::Ready(_)));
    for n in &asked[..3] {
        assert_eq!(w.progress(*n), Progress::Unknown);
    }
}

/// An agent's request and the window's are kept apart: a newer request of the window's replaces
/// only its own, each requester has one job, the one asked first runs first, and each answer is
/// its own requester's, so a window asking again never keeps an agent's request waiting behind it.
#[test]
fn an_agents_request_and_the_windows_each_run_and_neither_replaces_the_other() {
    use crate::effective::worker::Progress;
    use archforge_uml::limits::Limits;
    let (mut w, jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let agent = w.request(&egui, Requester::Agent, worker_at(1, 1), session.doc(), Limits::DESIGN);
    let replaced = w.request(&egui, Requester::View, worker_at(2, 1), session.doc(), Limits::DESIGN);
    let view = w.request(&egui, Requester::View, worker_at(3, 1), session.doc(), Limits::DESIGN);
    assert_eq!((w.progress(agent), w.progress(replaced), w.progress(view)), (Progress::Pending, Progress::Unknown, Progress::Pending));
    assert_eq!(w.counts().queued, 2, "a job each");
    assert!(jobs.run_next(), "one job runs");
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    let Progress::Ready(published) = w.progress(agent) else { panic!("the agent's, asked first, runs first: {:?}", w.progress(agent)) };
    assert_eq!(published.result.header.context, worker_at(1, 1));
    assert_eq!(w.progress(view), Progress::Pending);
    jobs.run_all();
    w.poll(&egui, WORKER_PROJECT, &worker_at(3, 1).inspected);
    let Progress::Ready(published) = w.progress(view) else { panic!("{:?}", w.progress(view)) };
    assert_eq!(published.result.header.context, worker_at(3, 1));
    assert!(matches!(w.progress(agent), Progress::Ready(_)), "the agent's answer stays its own");
}

/// The window and an agent asking for the same result are answered by one resolve: the second
/// asked has a job of its own, which the first one's result, drawn in time, answers in its place,
/// dropping it. Each keeps its own request, so cancelling either leaves the other's job to answer
/// it.
#[test]
fn the_windows_and_an_agents_requests_for_the_same_result_are_answered_by_one_resolve() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    use std::sync::atomic::{AtomicUsize, Ordering};
    for cancelled in [None, Some(Requester::Agent), Some(Requester::View)] {
        let resolves = std::sync::Arc::new(AtomicUsize::new(0));
        let counted = std::sync::Arc::clone(&resolves);
        let (mut w, jobs, session) = manual_worker(move |job, _| {
            counted.fetch_add(1, Ordering::Relaxed);
            worker_result(job.context.clone())
        });
        let egui = egui::Context::default();
        let agent = w.request(&egui, Requester::Agent, worker_at(1, 1), session.doc(), Limits::DESIGN);
        let view = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
        assert_ne!(agent, view, "{cancelled:?}: each its own request");
        let by = |r: Requester| if r == Requester::Agent { agent } else { view };
        if let Some(r) = cancelled {
            assert!(w.cancel(by(r)), "{cancelled:?}: its request was pending");
        }
        assert!(jobs.run_next(), "{cancelled:?}: a job runs");
        w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
        assert_eq!(w.counts(), craft_host::queue::QueueCounts::default(), "{cancelled:?}: no job left");
        jobs.run_all();
        assert_eq!(resolves.load(Ordering::Relaxed), 1, "{cancelled:?}: one resolve");
        let answered: Vec<_> = Requester::ALL.into_iter().filter(|r| Some(*r) != cancelled).map(|r| w.progress(by(r))).collect();
        let Some(Progress::Ready(first)) = answered.first() else { panic!("{cancelled:?}: answered: {answered:?}") };
        assert!(answered.iter().all(|p| matches!(p, Progress::Ready(p) if std::sync::Arc::ptr_eq(p, first))), "{cancelled:?}: {answered:?}");
        if let Some(r) = cancelled {
            assert_eq!(w.progress(by(r)), Progress::Failed(&Failure::Cancelled), "{cancelled:?}: its own cancel");
        }
    }
}

/// The window and an agent asking alike share one copy of the model, and a scene stopped at one
/// request's deadline answers only that one: the other's own job, over the same copy, answers it.
#[test]
fn requests_asked_alike_share_the_model_copy_and_a_scene_out_of_time_answers_only_its_own() {
    use crate::effective::worker::Progress;
    use archforge_uml::effective::scene::Scene;
    use archforge_uml::limits::{Limits, Resource};
    use std::sync::{Arc, Mutex};
    let copies = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&copies);
    // The first job's scene runs out of its request's time; the second's is drawn.
    let (mut w, jobs, session) = manual_worker(move |job, _| {
        let mut seen = seen.lock().unwrap();
        seen.push(Arc::clone(&job.frozen));
        let resolved = worker_result(job.context.clone())?;
        let cut = Scene::CanvasLimit { resource: Resource::Deadline, cards: 0, lines: 0, bytes: 0 };
        Ok(if seen.len() == 1 { crate::effective::cache::Resolved::new(resolved.result, cut) } else { resolved })
    });
    let egui = egui::Context::default();
    let first = w.request(&egui, Requester::Agent, worker_at(1, 1), session.doc(), Limits::DESIGN);
    let second = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert!(jobs.run_next(), "the first one's job");
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    let Progress::Ready(cut) = w.progress(first) else { panic!("{:?}", w.progress(first)) };
    assert!(cut.out_of_time(), "the first one's time ran out");
    assert_eq!(w.progress(second), Progress::Pending, "not answered by a scene cut in another's time");
    assert!(jobs.run_next(), "the second one's own job");
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    let Progress::Ready(drawn) = w.progress(second) else { panic!("{:?}", w.progress(second)) };
    assert!(!drawn.out_of_time(), "drawn by its own job: {:?}", drawn.scene);
    let copies = copies.lock().unwrap();
    assert!(copies.len() == 2 && Arc::ptr_eq(&copies[0], &copies[1]), "one copy for the two asked alike");
}

/// Each of two requests asked alike fails only at its own deadline: the agent's, asked first, is
/// past its deadline while the window's, asked later, still waits, its job still queued.
#[test]
fn requests_asked_alike_each_fail_at_their_own_deadline() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    let (mut w, _jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let inspected = worker_at(1, 1).inspected;
    let (mut agent, mut view) = (0, 0);
    worker_frame(&egui, 100.0, |e| agent = w.request(e, Requester::Agent, worker_at(1, 1), session.doc(), Limits::DESIGN));
    worker_frame(&egui, 105.0, |e| view = w.request(e, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN));
    worker_frame(&egui, 110.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
    assert_eq!(w.progress(agent), Progress::Failed(&Failure::DeadlineExceeded), "the agent's deadline");
    assert_eq!(w.progress(view), Progress::Pending, "the window's is its own");
    assert_eq!(w.counts().queued, 1, "the window's job still waits");
    worker_frame(&egui, 115.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
    assert_eq!(w.progress(view), Progress::Failed(&Failure::DeadlineExceeded), "the window's deadline");
}

/// The context still pending, asked again in another language, is a new request whose job is in
/// that language (398-M), not the one pending, whose scene would say the words of the other.
#[test]
fn an_effective_request_pending_asked_in_another_language_is_a_new_request() {
    use crate::effective::worker::Progress;
    use archforge_uml::limits::Limits;
    use std::sync::{Arc, Mutex};
    let languages = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&languages);
    let (mut w, jobs, session) = manual_worker(move |job, _| {
        seen.lock().unwrap().push(job.language);
        worker_result(job.context.clone())
    });
    let egui = egui::Context::default();
    let first = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert!(set_language("de"));
    let again = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    set_language("en");
    assert_ne!(again, first, "a new request");
    assert_eq!(w.progress(first), Progress::Unknown, "the one pending in English is dropped");
    jobs.run_all();
    assert_eq!(*languages.lock().unwrap(), ["de"], "only the German job ran");
}

/// The same context asked under other limits is a new request, never the one pending nor the
/// result kept: a scene refused under a one-card cap is arranged again when the cap is raised.
#[test]
fn an_effective_request_under_other_limits_is_neither_the_pending_nor_the_kept() {
    use crate::effective::worker::Progress;
    use archforge_uml::limits::Limits;
    use std::sync::{Arc, Mutex};
    let caps = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&caps);
    let (mut w, jobs, session) = manual_worker(move |job, _| {
        seen.lock().unwrap().push(job.limits.canvas_cards);
        worker_result(job.context.clone())
    });
    let egui = egui::Context::default();
    let one = Limits { canvas_cards: 1, ..Limits::DESIGN };
    let first = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), one);
    let raised = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert_ne!(raised, first, "not the request pending under one card");
    jobs.run_all();
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    assert!(matches!(w.progress(raised), Progress::Ready(_)), "{:?}", w.progress(raised));
    let capped = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), one);
    assert_eq!(w.progress(capped), Progress::Pending, "not the result kept under the design's caps");
    jobs.run_all();
    assert_eq!(*caps.lock().unwrap(), [Limits::DESIGN.canvas_cards, 1], "each job ran under its own caps");
}

/// A published result's bytes, which the cache's ceiling counts, are its result's and its scene's,
/// counted on the worker's thread as it answers: publishing on the interface thread takes the
/// worker's count and walks neither, so an answer counted as 7 bytes is published and kept as 7.
#[test]
fn a_published_results_bytes_are_the_workers_count() {
    use crate::effective::cache::Resolved;
    use crate::effective::worker::Progress;
    use archforge_uml::effective::scene::Scene;
    use archforge_uml::limits::Limits;
    let resolved = worker_result(worker_at(1, 1)).unwrap();
    assert_eq!(resolved.bytes, resolved.result.accounted_bytes() + resolved.scene.accounted_bytes());
    assert!(Scene::Arranged(Default::default()).accounted_bytes() > 0);
    let (mut w, jobs, session) = manual_worker(|job, _| Ok(Resolved { bytes: 7, ..worker_result(job.context.clone())? }));
    let egui = egui::Context::default();
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    jobs.run_all();
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    let Progress::Ready(published) = w.progress(n) else { panic!("{:?}", w.progress(n)) };
    assert_eq!(published.counts.bytes, 7);
    assert_eq!(w.cache().kept().1, 7, "the cache's account");
}

/// The deadline is measured from egui's input time, with no input events: while the request is
/// pending each frame asks to be repainted by the time it falls due, and at the deadline the
/// request fails as `DeadlineExceeded`. Asking again is a new request, and retries keep at most one
/// job waiting.
#[test]
fn the_effective_deadline_fails_a_pending_request_by_input_time() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    let (mut w, _jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let inspected = worker_at(1, 1).inspected;
    // A new context asks for frames of its own at first; the test starts once it no longer does.
    let settled = (0..10).map(|i| worker_frame(&egui, f64::from(i), |_| {})).any(|d| d == std::time::Duration::MAX);
    assert!(settled, "the context settles");
    let mut start = 100.0;
    for retry in 0..3 {
        let mut n = 0;
        worker_frame(&egui, start, |e| n = w.request(e, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN));
        let delay = worker_frame(&egui, start + 4.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
        assert_eq!(w.progress(n), Progress::Pending, "{retry}");
        assert!(
            delay > std::time::Duration::from_secs(5) && delay <= std::time::Duration::from_secs(6),
            "{retry}: a repaint asked for by the deadline, {delay:?}"
        );
        assert_eq!(w.counts().queued, 1, "{retry}: one job waits");
        worker_frame(&egui, start + 10.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
        assert_eq!(w.progress(n), Progress::Failed(&Failure::DeadlineExceeded), "{retry}");
        assert_eq!(w.counts().queued, 0, "{retry}: its job dropped");
        start += 20.0;
    }
}

/// What a test's resolver holds while anything holds it: `held`, which it lets go of when the
/// resolver is dropped, and only then raises `signal`, so a wait for the resolver to be let go of
/// is woken after it has been, never in between.
struct Held {
    held: Option<std::sync::Arc<()>>,
    signal: std::sync::Arc<craft_testkit::deadline::Signal>,
}

impl Drop for Held {
    /// Lets go of `held`, then raises the signal.
    fn drop(&mut self) {
        self.held.take();
        self.signal.raise();
    }
}

/// A resolver spinning until its cancel flag is set, on a real thread, raising `signal` as it
/// starts and as it ends; `ended` is set when it has seen the flag. The handle given holds one
/// count for the test, and the resolver another until it is dropped (`Held`).
fn spinning_worker(
    signal: &std::sync::Arc<craft_testkit::deadline::Signal>,
    ended: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> (crate::effective::worker::Worker, std::sync::Arc<()>) {
    use std::sync::atomic::Ordering;
    let (signal, ended) = (std::sync::Arc::clone(signal), std::sync::Arc::clone(ended));
    let handle = std::sync::Arc::new(());
    let held = Held { held: Some(std::sync::Arc::clone(&handle)), signal: std::sync::Arc::clone(&signal) };
    let worker = crate::effective::worker::Worker::new(move |_, cancel| {
        let _held = &held;
        signal.raise();
        let started = std::time::Instant::now();
        while !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::yield_now();
        }
        ended.store(cancel.load(Ordering::Relaxed), Ordering::SeqCst);
        signal.raise();
        Err(crate::effective::worker::Failure::Cancelled)
    });
    (worker, handle)
}

/// Cancelling a pending request sets its job's cancel flag, which the job sees on its thread, and
/// fails it as cancelled; a request not pending is not cancelled.
#[test]
fn cancelling_an_effective_request_stops_its_job() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let (signal, ended) = (Arc::new(craft_testkit::deadline::Signal::new()), Arc::new(AtomicBool::new(false)));
    let (mut w, _handle) = spinning_worker(&signal, &ended);
    let session = archforge_notations::NOTATIONS.new_project_session("Shop", test_ids()).unwrap();
    let egui = egui::Context::default();
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the job to run", &signal, || w.counts().running == 1);
    assert!(!w.cancel(n + 1), "no such request");
    assert_eq!(w.progress(n), Progress::Pending);
    assert!(w.cancel(n));
    assert_eq!(w.progress(n), Progress::Failed(&Failure::Cancelled));
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the job to see the cancel", &signal, || ended.load(Ordering::SeqCst));
    assert!(!w.cancel(n), "answered, no longer pending");
}

/// Closing the project drops its worker, which cancels the job that runs: the job ends on its
/// thread and nothing holds the resolver after.
#[test]
fn closing_the_project_leaves_no_effective_job() {
    use archforge_uml::limits::Limits;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let (signal, ended) = (Arc::new(craft_testkit::deadline::Signal::new()), Arc::new(AtomicBool::new(false)));
    let (w, handle) = spinning_worker(&signal, &ended);
    let mut state = UmlState { effective: w, ..UmlState::default() };
    let session = archforge_notations::NOTATIONS.new_project_session("Shop", test_ids()).unwrap();
    state.effective.request(&egui::Context::default(), Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the job to run", &signal, || state.effective.counts().running == 1);
    drop(state);
    // The resolver raises the signal as it returns, before its job lets go of it: the wait reads
    // that it has been let go of from `Held`, which raises the signal only after.
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the job to end", &signal, || {
        ended.load(Ordering::SeqCst) && Arc::strong_count(&handle) == 1
    });
}

/// A thread refused fails the request at once, so does one refused later for its lane, and a model
/// past the snapshot records fails it before any copy or job.
#[test]
fn an_effective_request_with_no_thread_or_past_the_snapshot_records_fails() {
    use crate::effective::worker::{Failure, Progress, Worker};
    use archforge_uml::limits::{Limits, Resource};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    /// Jobs whose threads are always refused.
    struct Refusing(Arc<AtomicBool>);
    impl craft_host::Jobs for Refusing {
        /// Drops `job` unrun and notes the refusal.
        fn spawn(&self, _: &str, _: Box<dyn FnOnce() + Send>) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let refused = Arc::new(AtomicBool::new(false));
    let mut w = Worker::on(|job, _| worker_result(job.context.clone()), Arc::new(Refusing(Arc::clone(&refused))), refused);
    let session = archforge_notations::NOTATIONS.new_project_session("Shop", test_ids()).unwrap();
    let egui = egui::Context::default();
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert!(matches!(w.progress(n), Progress::Failed(Failure::Unavailable(_))), "{:?}", w.progress(n));
    let jobs = Arc::new(craft_host::ManualJobs::new());
    let refused = Arc::new(AtomicBool::new(false));
    let mut w = Worker::on(|job, _| worker_result(job.context.clone()), jobs, Arc::clone(&refused));
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    refused.store(true, Ordering::Relaxed);
    w.poll(&egui, WORKER_PROJECT, &worker_at(1, 1).inspected);
    assert!(matches!(w.progress(n), Progress::Failed(Failure::Unavailable(_))), "a lane refused later: {:?}", w.progress(n));
    let (mut w, _jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let n = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits { snapshot_records: 0, ..Limits::DESIGN });
    let Progress::Failed(Failure::Limit(limit)) = w.progress(n) else { panic!("{:?}", w.progress(n)) };
    assert_eq!((limit.resource, limit.cap), (Resource::SnapshotRecords, 0));
    assert_eq!(w.counts(), craft_host::queue::QueueCounts::default(), "no job");
}

/// A request through the narrow context is keyed by what the project shows, its working revision
/// or the version shown by its commit, and UML's own worker resolves the package over the copy on
/// its thread; a version shown since the request expires it.
#[test]
fn an_effective_request_resolves_the_package_as_the_project_shows_it() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::effective::Inspected;
    use std::sync::Arc;
    let mut tc = context();
    let sales = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Sales" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let signal = Arc::new(craft_testkit::deadline::Signal::new());
    let egui = egui::Context::default();
    let raised = Arc::clone(&signal);
    egui.set_request_repaint_callback(move |_| raised.raise());
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    let token = tc.session.as_ref().unwrap().token();
    let (_, asked) = uml(&tc).effective.pending(Requester::View).unwrap();
    assert_eq!(asked.inspected, Inspected::from(token), "the working revision");
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the result", &signal, || {
        tc.cx(|cx| crate::effective::poll(cx, &egui));
        uml(&tc).effective.progress(n) != Progress::Pending
    });
    let Progress::Ready(published) = uml(&tc).effective.progress(n) else { panic!("{:?}", uml(&tc).effective.progress(n)) };
    assert!(published.result.header.path.to_string().ends_with("Sales"), "{}", published.result.header.path);
    tc.shown_commit = Some("c0ffee".into());
    let shown = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    let (_, asked) = uml(&tc).effective.pending(Requester::View).unwrap();
    assert_eq!(asked.inspected, Inspected::Version { commit: "c0ffee".into() }, "the version shown");
    tc.shown_commit = None;
    tc.cx(|cx| crate::effective::poll(cx, &egui));
    assert_eq!(uml(&tc).effective.progress(shown), Progress::Failed(&Failure::Expired));
}

/// UML's worker arranges the temporary scene with the result (398-M): Sales's classes Order and
/// Invoice are published as two placed cards and the association as a line between them, while the
/// authored diagram's nodes, its line's waypoints and the revision stay as they were. Asked again
/// in another language, the result is arranged again, in that language's words, not read from the
/// cache.
#[test]
fn the_effective_worker_arranges_the_scene_and_leaves_the_authored_diagram_as_it_was() {
    use crate::effective::worker::Progress;
    use archforge_uml::effective::Inspected;
    use archforge_uml::effective::scene::Scene;
    use serde_json::json;
    use std::sync::Arc;
    let mut tc = context();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id(&mut tc, "uml.package.add", json!({ "name": "Sales" }));
    let order = id(&mut tc, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let invoice = id(&mut tc, "uml.class.add", json!({ "package": sales, "name": "Invoice" }));
    let association = id(&mut tc, "uml.association.add", json!({ "from": order, "to": invoice }));
    let d = id(&mut tc, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let from = id(&mut tc, "diagram.place", json!({ "diagram": d, "element": order, "x": 0, "y": 300 }));
    let to = id(&mut tc, "diagram.place", json!({ "diagram": d, "element": invoice, "x": 500, "y": 300 }));
    let route = id(&mut tc, "diagram.connect", json!({ "diagram": d, "element": association, "source": from, "target": to }));
    run(&mut tc, "diagram.route", json!({ "edge": route, "points": [{ "x": 250, "y": 280 }, { "x": 250, "y": 460 }] })).unwrap();
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let authored = |tc: &TestContext| {
        let session = tc.session.as_ref().unwrap();
        (format!("{:?}", archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).unwrap()), Inspected::from(session.token()))
    };
    let before = authored(&tc);
    let signal = Arc::new(craft_testkit::deadline::Signal::new());
    let egui = egui::Context::default();
    let raised = Arc::clone(&signal);
    egui.set_request_repaint_callback(move |_| raised.raise());
    let package = Uuid::parse(&sales).unwrap();
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, package)).unwrap();
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(30), "the result", &signal, || {
        tc.cx(|cx| crate::effective::poll(cx, &egui));
        uml(&tc).effective.progress(n) != Progress::Pending
    });
    let Progress::Ready(published) = uml(&tc).effective.progress(n) else { panic!("{:?}", uml(&tc).effective.progress(n)) };
    let Scene::Arranged(scene) = &published.scene else { panic!("{:?}", published.scene) };
    let names: Vec<_> = scene.rendered.cards.iter().map(|c| c.title.text()).collect();
    assert_eq!((names.len(), scene.places.len()), (2, 2), "{names:?}");
    assert!(names.contains(&"Order".into()) && names.contains(&"Invoice".into()), "{names:?}");
    assert_eq!(scene.ends.len(), 1, "the association's line");
    assert!(matches!(scene.ends[0], Some((a, b)) if a != b), "{:?}", scene.ends);
    assert_eq!(authored(&tc), before, "the authored nodes, waypoints and revision");
    assert!(set_language("de"));
    let again = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, package)).unwrap();
    set_language("en");
    assert_eq!(uml(&tc).effective.progress(again), Progress::Pending, "asked in German, the result is arranged again");
}

/// The request's deadline is one more limit of its scene (398-M): a request whose deadline passes
/// while UML's worker draws its scene still publishes the records it resolved, ready, its members
/// paged, and its scene is `CanvasLimit` naming the deadline, never a request failed for it. Asked
/// again, the scene is drawn again rather than read from the cache, its time having run out on the
/// machine's load, while the first request's records stay paged.
#[test]
fn a_deadline_passed_while_drawing_keeps_the_records_and_names_it_as_the_scenes_limit() {
    use crate::effective::worker::{Progress, resolve_frozen};
    use archforge_uml::effective::scene::Scene;
    use archforge_uml::effective::{Inspected, ResultContext};
    use archforge_uml::limits::{Limits, Resource};
    use serde_json::json;
    let (mut tc, _, sales) = cached_context();
    let order = run(&mut tc, "uml.class.add", json!({ "package": sales.to_string(), "name": "Order" })).unwrap()["id"].clone();
    run(&mut tc, "uml.attribute.add", json!({ "class": order, "name": "total" })).unwrap();
    let (worker, jobs, _) = manual_worker(|job, cancel| resolve_frozen(&archforge_notations::NOTATIONS, job, cancel));
    uml_mut(&mut tc).effective = worker;
    let egui = egui::Context::default();
    let project = Uuid::parse(agent_request(&mut tc, &egui, sales)["context"]["project"].as_str().unwrap()).unwrap();
    let context = ResultContext { project, inspected: Inspected::from(tc.session.as_ref().unwrap().token()), package: sales };
    // A nanosecond: past before the job's drawing starts, and still ahead at the input time, which
    // stands still without frames.
    let late = Limits { deadline: std::time::Duration::from_nanos(1), ..Limits::DESIGN };
    let doc = tc.session.as_ref().unwrap().doc();
    let n = crate::uml_state::uml_mut(&mut tc.notation_states).unwrap().effective.request(&egui, Requester::Agent, context.clone(), doc, late);
    assert_eq!(jobs.run_all(), 1);
    let ready = agent_status(&mut tc, &egui, &json!(n)).unwrap();
    assert_eq!((&ready["state"], &ready["counts"]["members"]), (&json!("ready"), &json!(1)), "{ready}");
    let page = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap();
    assert_eq!(page["members"].as_array().map(Vec::len), Some(1), "{page}");
    let Progress::Ready(published) = uml(&tc).effective.progress(n) else { panic!("{:?}", uml(&tc).effective.progress(n)) };
    assert!(matches!(published.scene, Scene::CanvasLimit { resource: Resource::Deadline, .. }), "{:?}", published.scene);
    // Asked again, its scene is drawn again, not read from the cache, while its records stay paged.
    let doc = tc.session.as_ref().unwrap().doc();
    let again = crate::uml_state::uml_mut(&mut tc.notation_states).unwrap().effective.request(&egui, Requester::Agent, context, doc, late);
    assert_eq!(uml(&tc).effective.progress(again), Progress::Pending, "a job, not the cache");
    let page = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap();
    assert_eq!(page["members"].as_array().map(Vec::len), Some(1), "{page}");
}

/// A deep merge lattice, resolved and arranged by UML's worker: Sales merges A1 and B1, both
/// merging M1, which merges A2 and B2, and so on to M`levels`, which merges `orders` packages each
/// holding an Order. Sales's Order has those `orders` sources, each coming by 2^`levels` routes.
/// Gives the published result and the key of Order's card.
fn merge_lattice(levels: usize, orders: usize) -> (std::sync::Arc<crate::effective::cache::Published>, archforge_shell_api::effective::Key) {
    use archforge_shell_api::effective::Arranged;
    use serde_json::json;
    let mut tc = context();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let merge = |tc: &mut TestContext, receiving: &str, merged: &str| {
        let at = tc.session.as_ref().unwrap().token();
        let token = json!({ "history": at.history, "revision": at.revision });
        run(tc, "uml.package-merge.add", json!({ "receiving_package": receiving, "merged_package": merged, "expected_revision": token })).unwrap();
    };
    let sales = id(&mut tc, "uml.package.add", json!({ "name": "Sales" }));
    let mut top = sales.clone();
    for level in 1..=levels {
        let [a, b, m] = ["A", "B", "M"].map(|name| id(&mut tc, "uml.package.add", json!({ "name": format!("{name}{level}") })));
        for (receiving, merged) in [(&top, &a), (&top, &b), (&a, &m), (&b, &m)] {
            merge(&mut tc, receiving, merged);
        }
        top = m;
    }
    for n in 0..orders {
        let package = id(&mut tc, "uml.package.add", json!({ "name": format!("Orders{n:03}") }));
        id(&mut tc, "uml.class.add", json!({ "package": package, "name": "Order" }));
        merge(&mut tc, &top, &package);
    }
    let published = arranged(&mut tc, Uuid::parse(&sales).unwrap());
    let key = published.cards().into_iter().find(|c| c.card.title.text() == "Order").map(|c| c.key).expect("Order's card");
    (published, key)
}

/// The result of `package` as the project shows it, resolved and arranged by UML's worker.
fn arranged(tc: &mut TestContext, package: Uuid) -> std::sync::Arc<crate::effective::cache::Published> {
    use crate::effective::worker::Progress;
    let signal = std::sync::Arc::new(craft_testkit::deadline::Signal::new());
    let egui = egui::Context::default();
    let raised = std::sync::Arc::clone(&signal);
    egui.set_request_repaint_callback(move |_| raised.raise());
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, package)).unwrap();
    craft_testkit::deadline::wait_until(std::time::Duration::from_secs(120), "the result", &signal, || {
        tc.cx(|cx| crate::effective::poll(cx, &egui));
        uml(tc).effective.progress(n) != Progress::Pending
    });
    let Progress::Ready(published) = uml(tc).effective.progress(n) else { panic!("{:?}", uml(tc).effective.progress(n)) };
    std::sync::Arc::clone(published)
}

/// Each kind of relationship a result draws as a line is said by its own words, as the authored
/// canvas and Properties name the kind of the one it comes from: an association, an association
/// class, a generalization, a dependency, an interface realization, a public and a private package
/// import, and a package merge. A kind with no words would be said by its ends alone.
#[test]
fn each_kind_of_result_line_is_said_by_its_words() {
    use archforge_shell_api::effective::Arranged;
    use serde_json::json;
    let mut tc = context();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let token = |tc: &TestContext| {
        let at = tc.session.as_ref().unwrap().token();
        json!({ "history": at.history, "revision": at.revision })
    };
    let sales = id(&mut tc, "uml.package.add", json!({ "name": "Sales" }));
    let [order, invoice, document, customer] =
        ["Order", "Invoice", "Document", "Customer"].map(|name| id(&mut tc, "uml.class.add", json!({ "package": sales, "name": name })));
    let payable = id(&mut tc, "uml.interface.add", json!({ "package": sales, "name": "Payable" }));
    id(&mut tc, "uml.association.add", json!({ "from": order, "to": invoice }));
    id(&mut tc, "uml.association-class.add", json!({ "from": customer, "to": order, "name": "Purchase" }));
    id(&mut tc, "uml.generalization.add", json!({ "specific": invoice, "general": document }));
    id(&mut tc, "uml.dependency.add", json!({ "client": order, "supplier": invoice }));
    id(&mut tc, "uml.realization.add", json!({ "class": invoice, "interface": payable }));
    let [billing, ledger, archive] =
        ["Billing", "Ledger", "Archive"].map(|name| id(&mut tc, "uml.package.add", json!({ "name": name, "parent": sales })));
    for (imported, visibility) in [(&ledger, "public"), (&archive, "private")] {
        let import = json!({ "importing_package": billing, "imported_package": imported, "visibility": visibility, "expected_revision": token(&tc) });
        id(&mut tc, "uml.package-import.add", import);
    }
    let merge = json!({ "receiving_package": ledger, "merged_package": archive, "expected_revision": token(&tc) });
    id(&mut tc, "uml.package-merge.add", merge);
    let published = arranged(&mut tc, Uuid::parse(&sales).unwrap());
    let cards = published.cards();
    let titles: Vec<_> = cards.iter().map(|c| c.card.title.text()).collect();
    let mut said: Vec<[&str; 3]> = Vec::new();
    let lines = published.lines();
    for l in &lines {
        said.push([l.kind.as_deref().unwrap_or("no words"), &titles[l.ends[0]], &titles[l.ends[1]]]);
    }
    said.sort_unstable();
    let mut want = [
        ["Association", "Order", "Invoice"],
        ["Association class", "Customer", "Order"],
        ["Generalization", "Invoice", "Document"],
        ["Dependency", "Order", "Invoice"],
        ["Interface realization", "Invoice", "Payable"],
        ["Package import", "Billing", "Ledger"],
        ["Package access", "Billing", "Archive"],
        ["Package merge", "Ledger", "Archive"],
    ];
    want.sort_unstable();
    assert_eq!(said, want, "each line's kind, from and to");
}

/// Release only (AR-878): how long Properties takes to read Order's sources in a deep merge
/// lattice of 101 sources, each coming by 2, 8 and 128 routes: once when the result is picked (its
/// first hundred sources) and once on Show more (two hundreds), and how long every page of its
/// routes takes asked alone, as an agent asks for them. Each is timed 9 times, alternating, and
/// given as its median and range, with the pages and the work units the first and the last of them
/// spend asked alone. Picking and Show more each take less than a frame at 60 Hz. Run with
/// `cargo test -p archforge-uml-ui --release --lib -- --ignored --nocapture deep_merge_lattice`.
#[test]
#[ignore = "run with --release for the numbers"]
fn reading_a_deep_merge_lattices_sources() {
    use archforge_shell_api::effective::Arranged;
    use archforge_uml::effective::LocalKey;
    use archforge_uml::effective::pages::{self, ResultCursor};
    use archforge_uml::limits::Budget;
    let millis = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    for levels in [1, 3, 7] {
        let (published, key) = merge_lattice(levels, 101);
        let local = key.of::<LocalKey>().unwrap();
        let every_page = || {
            let (mut spent, mut cursor) = (Vec::new(), None::<String>);
            loop {
                let mut budget = Budget::new();
                let page = pages::sources(&published.result, 0, local, cursor.as_deref(), 100, &mut budget).unwrap();
                assert!(page.complete);
                spent.push(budget.spent());
                cursor = page.next.as_ref().map(ResultCursor::word);
                if cursor.is_none() {
                    return spent;
                }
            }
        };
        let (mut routes, mut pick, mut more) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..9 {
            let started = std::time::Instant::now();
            assert_eq!(every_page().len(), (101usize << levels).div_ceil(100));
            routes.push(millis(started.elapsed()));
            for (pages, times) in [(1, &mut pick), (2, &mut more)] {
                let started = std::time::Instant::now();
                let read = published.inspect(&key, pages).unwrap();
                times.push(millis(started.elapsed()));
                let listed = if pages == 1 { (101, true, 100) } else { (101, false, 101) };
                assert_eq!((read.sources.total, read.sources.more, read.sources.sources.len()), listed, "{levels} levels, {pages} pages");
            }
        }
        for (name, times) in [("every page asked alone", &mut routes), ("pick", &mut pick), ("show more", &mut more)] {
            times.sort_by(f64::total_cmp);
            let (median, low, high) = (times[times.len() / 2], times[0], times[times.len() - 1]);
            println!("{} routes each, {name}: median {median:.3} ms, range {low:.3} to {high:.3} ms", 1 << levels);
        }
        assert!(pick[pick.len() / 2] < 1000.0 / 60.0 && more[more.len() / 2] < 1000.0 / 60.0, "{levels} levels: within a frame");
        let spent = every_page();
        let (first, last, most) = (spent[0], spent[spent.len() - 1], spent.iter().max().unwrap());
        println!("{} routes each: {} pages of routes, units {first} on the first, {last} on the last, {most} at most", 1 << levels, spent.len());
    }
}

/// The cache key of package `package` at working revision 1 of the worker tests' project.
fn cache_key(package: u8) -> crate::effective::cache::Key {
    use archforge_uml::effective::keys::RESOLVER_VERSION;
    crate::effective::cache::Key { context: worker_at(package, 1), resolver: RESOLVER_VERSION, schema: Box::new(["s1".into()]) }
}

/// A result published for `key`, its receiving package's display path `path_bytes` long.
fn cache_entry(key: &crate::effective::cache::Key, path_bytes: usize) -> std::sync::Arc<crate::effective::cache::Published> {
    let resolved = worker_result(key.context.clone()).unwrap();
    let mut result = resolved.result;
    result.header.path = ["p".repeat(path_bytes)].into_iter().collect();
    let resolved = crate::effective::cache::Resolved::new(result, resolved.scene);
    std::sync::Arc::new(crate::effective::cache::Published::new(resolved, "en", archforge_uml::limits::Limits::DESIGN))
}

/// The effective cache (398-J) keeps four results: a fifth drops the least recently used, a result
/// read counting as used, and one kept again under its key replaces itself. A key of another
/// resolver or schema reads nothing.
#[test]
fn the_effective_cache_keeps_four_results_and_drops_the_least_recently_used() {
    use crate::effective::cache::{Cache, Key, MAX_ENTRIES};
    let mut cache = Cache::default();
    cache.observe(&worker_at(1, 1).inspected, 0);
    for package in 1..=4 {
        cache.put(cache_key(package), cache_entry(&cache_key(package), 8));
    }
    cache.put(cache_key(4), cache_entry(&cache_key(4), 8));
    assert_eq!(cache.kept().0, MAX_ENTRIES, "kept again under its key, once");
    assert!(cache.get(&cache_key(1)).is_some(), "the first read, now the most recently used");
    cache.put(cache_key(5), cache_entry(&cache_key(5), 8));
    let held: Vec<bool> = (1..=5).map(|p| cache.holds(&cache_key(p))).collect();
    assert_eq!(held, [true, false, true, true, true], "the second, least recently used, went");
    for other in [Key { resolver: cache_key(1).resolver + 1, ..cache_key(1) }, Key { schema: Box::new(["s2".into()]), ..cache_key(1) }] {
        assert!(cache.get(&other).is_none(), "{other:?}");
    }
}

/// The byte ceiling drops the least recently used results while fewer than four are kept, and a
/// result over the ceiling on its own is not kept and drops nothing.
#[test]
fn the_effective_cache_byte_ceiling_drops_the_least_recently_used() {
    use crate::effective::cache::{Cache, MAX_BYTES};
    let mut cache = Cache::default();
    cache.observe(&worker_at(1, 1).inspected, 0);
    let third = MAX_BYTES / 3 - 4096;
    for package in 1..=3 {
        cache.put(cache_key(package), cache_entry(&cache_key(package), third));
    }
    assert_eq!(cache.kept().0, 3, "three thirds fit");
    cache.put(cache_key(4), cache_entry(&cache_key(4), third));
    let held: Vec<bool> = (1..=4).map(|p| cache.holds(&cache_key(p))).collect();
    assert_eq!(held, [false, true, true, true], "the first went for the bytes");
    assert!(cache.kept().1 <= MAX_BYTES);
    cache.put(cache_key(5), cache_entry(&cache_key(5), MAX_BYTES + 1));
    assert!(!cache.holds(&cache_key(5)), "over the ceiling alone");
    assert_eq!(cache.kept().0, 3, "and nothing dropped for it");
}

/// The test context's session with a worker whose lane the test runs, in UML's state.
fn cached_context() -> (TestContext, std::sync::Arc<craft_host::ManualJobs>, Uuid) {
    let mut tc = context();
    let sales = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Sales" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let (worker, jobs, _) = manual_worker(|job, _| worker_result(job.context.clone()));
    uml_mut(&mut tc).effective = worker;
    (tc, jobs, sales)
}

/// Asks for `package` as the project shows it and, when that starts a job, runs it and publishes
/// its answer: gives whether the request was answered from the cache, ready at once with no job.
fn ask_cached(tc: &mut TestContext, jobs: &craft_host::ManualJobs, egui: &egui::Context, package: Uuid) -> bool {
    use crate::effective::worker::Progress;
    let n = tc.cx(|cx| crate::effective::request(cx, egui, Requester::View, package)).unwrap();
    let hit = matches!(uml(tc).effective.progress(n), Progress::Ready(_));
    assert_eq!(jobs.run_all(), usize::from(!hit), "a job only for a miss");
    tc.cx(|cx| crate::effective::poll(cx, egui));
    assert!(matches!(uml(tc).effective.progress(n), Progress::Ready(_)), "{:?}", uml(tc).effective.progress(n));
    hit
}

/// A request whose result the cache holds is ready at once and starts no job; Edit, Undo and Redo
/// each miss, even when Undo brings an earlier revision number back, and so do an Undo and a Redo
/// made while nothing asked, which leave the same revision number as before.
#[test]
fn edit_undo_and_redo_each_miss_the_effective_cache() {
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    let token = |tc: &TestContext| tc.session.as_ref().unwrap().token();
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "the first request resolves");
    assert!(ask_cached(&mut tc, &jobs, &egui, sales), "the same revision asked again reads the cache");
    assert_eq!(uml(&tc).effective.counts(), craft_host::queue::QueueCounts::default(), "no job");
    let first = token(&tc);
    run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Billing" })).unwrap();
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "an edit misses");
    let edited = token(&tc);
    tc.session.as_mut().unwrap().undo().unwrap();
    assert_eq!(token(&tc), first, "Undo brings the first revision number back");
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "Undo misses");
    tc.session.as_mut().unwrap().redo().unwrap();
    assert_eq!(token(&tc), edited);
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "Redo misses");
    assert!(ask_cached(&mut tc, &jobs, &egui, sales));
    tc.session.as_mut().unwrap().undo().unwrap();
    tc.session.as_mut().unwrap().redo().unwrap();
    assert_eq!(token(&tc), edited, "the same revision number, unseen changes between");
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "an Undo and a Redo unseen miss");
}

/// A version's result is read again for the same commit, after the working revision changed and
/// was asked for between; another commit misses; and versions asked for leave current work's
/// result kept.
#[test]
fn a_version_reopened_hits_the_effective_cache_and_another_commit_misses() {
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    tc.shown_commit = Some("c0ffee".into());
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "the version resolves");
    tc.shown_commit = None;
    run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Billing" })).unwrap();
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "current work, edited");
    tc.shown_commit = Some("c0ffee".into());
    assert!(ask_cached(&mut tc, &jobs, &egui, sales), "the same version reopened");
    tc.shown_commit = Some("decade".into());
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "another commit");
    tc.shown_commit = None;
    assert!(ask_cached(&mut tc, &jobs, &egui, sales), "current work unchanged since, its result kept through the versions");
}

/// Parking the project cancels the effective request pending and keeps the results; a new session
/// generation drops both; and the worker with its results goes to UML's state in the next view of
/// the project, so the project has one.
#[test]
fn parking_keeps_the_effective_cache_and_a_new_session_generation_clears_it() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_shell_api::notation_ui::NotationState;
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    let billing = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Billing" })).unwrap()["id"].as_str().unwrap()).unwrap();
    ask_cached(&mut tc, &jobs, &egui, sales);
    let pending = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, billing)).unwrap();
    uml_mut(&mut tc).set_aside();
    assert_eq!(uml(&tc).effective.progress(pending), Progress::Failed(&Failure::Cancelled), "parking cancels");
    assert_eq!(uml(&tc).effective.counts(), craft_host::queue::QueueCounts::default(), "its job dropped");
    assert_eq!(uml(&tc).effective.cache().kept().0, 1, "the result kept stays");
    let mut next = UmlState::default();
    uml_mut(&mut tc).hand_over(&mut next);
    assert_eq!((uml(&tc).effective.cache().kept().0, next.effective.cache().kept().0), (0, 1), "the next view's");
    std::mem::swap(uml_mut(&mut tc), &mut next);
    let asked = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    uml_mut(&mut tc).history_replaced();
    assert_eq!(uml(&tc).effective.progress(asked), Progress::Unknown, "the answer goes");
    assert_eq!(uml(&tc).effective.cache().kept().0, 0, "and the results kept");
    let pending = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    uml_mut(&mut tc).history_replaced();
    assert_eq!(
        (uml(&tc).effective.pending(Requester::View), uml(&tc).effective.counts()),
        (None, craft_host::queue::QueueCounts::default()),
        "{pending}"
    );
}

/// UML's control method `method` answered with `params` through UML's agent hook at `egui`.
fn agent(
    tc: &mut TestContext,
    egui: &egui::Context,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, archforge_engine::CommandError> {
    use archforge_shell_api::notation_ui::Agent;
    tc.cx(|cx| UmlUi.agent(cx, egui, Agent::Call { method, params: &params })).expect("UML answers its own methods")
}

/// `package`'s effective contents asked for by an agent, as the project shows them.
fn agent_request(tc: &mut TestContext, egui: &egui::Context, package: Uuid) -> serde_json::Value {
    agent(tc, egui, archforge_uml::methods::EFFECTIVE_REQUEST, serde_json::json!({ "package": package.to_string() })).unwrap()
}

/// How request `n` stands, or its refusal.
fn agent_status(tc: &mut TestContext, egui: &egui::Context, n: &serde_json::Value) -> Result<serde_json::Value, archforge_engine::CommandError> {
    agent(tc, egui, archforge_uml::methods::EFFECTIVE_STATUS, serde_json::json!({ "request": n }))
}

/// An agent's request for a package's effective contents (398-K1) is pending, never an empty
/// success, until its job is published; then ready, with what it was resolved from, the receiving
/// package's path, its counts and the handles of its first pages. Asked again by its number it is
/// answered as it stands with no new job; a number the worker does not hold is expiredResult. An
/// id that is not a package's, a class's included, is refused under `package`.
#[test]
fn an_agents_effective_request_is_pending_until_it_is_ready() {
    use archforge_uml::effective::pages::{List, ResultCursor};
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    let asked = agent_request(&mut tc, &egui, sales);
    let token = tc.session.as_ref().unwrap().token();
    assert_eq!(asked["state"], "pending");
    assert!(["path", "counts", "pages", "status"].iter().all(|k| asked.get(k).is_none()), "nothing reads as a result: {asked}");
    let context = &asked["context"];
    assert_eq!(
        (&context["package"], &context["history"], &context["revision"]),
        (&serde_json::json!(sales.to_string()), &serde_json::json!(token.history), &serde_json::json!(token.revision))
    );
    let n = asked["request"].clone();
    assert_eq!(agent_status(&mut tc, &egui, &n).unwrap()["state"], "pending");
    jobs.run_all();
    let ready = agent_status(&mut tc, &egui, &n).unwrap();
    assert_eq!(
        (&ready["state"], &ready["path"], &ready["status"]),
        (&serde_json::json!("ready"), &serde_json::json!("Shop"), &serde_json::json!("notChecked"))
    );
    assert_eq!(ready["counts"], serde_json::json!({ "elements": 0, "members": 0, "relationships": 0, "findings": 0, "sources": 0 }));
    let members = ResultCursor::read(ready["pages"]["members"].as_str().unwrap()).unwrap();
    assert_eq!((members.request, members.list, members.offset), (n.as_u64().unwrap(), List::Members, 0));
    assert_eq!(ResultCursor::read(ready["pages"]["findings"].as_str().unwrap()).unwrap().list, List::Findings);
    let again = serde_json::json!({ "package": sales.to_string(), "request": n });
    assert_eq!(agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_REQUEST, again).unwrap(), ready, "as it stands");
    assert_eq!(jobs.run_all(), 0, "nothing started again");
    let shop = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Shop" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let other = serde_json::json!({ "package": shop.to_string(), "request": n });
    let refused = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_REQUEST, other).unwrap_err();
    assert_eq!(refused.reason, Some(archforge_engine::Reason::ExpiredResult), "another package: {}", refused.message);
    for unknown in
        [serde_json::json!({ "package": sales.to_string(), "request": 99 }), serde_json::json!({ "package": sales.to_string(), "request": n })]
    {
        let refused = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_REQUEST, unknown).unwrap_err();
        assert_eq!(refused.reason, Some(archforge_engine::Reason::ExpiredResult), "{}", refused.message);
    }
    let class = run(&mut tc, "uml.class.add", serde_json::json!({ "package": shop.to_string(), "name": "Order" })).unwrap()["id"].clone();
    for not_a_package in [serde_json::json!({ "package": "nope" }), serde_json::json!({ "package": class })] {
        let refused = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_REQUEST, not_a_package).unwrap_err();
        assert_eq!(refused.key.as_deref(), Some("package"), "{}", refused.message);
    }
    assert_eq!(jobs.run_all(), 0, "nothing started for them");
}

/// An agent's cancel stops a request pending and changes no model, revision or undo history: the
/// request reads failed with cancelled, its job dropped, and a second cancel leaves it so.
#[test]
fn an_agents_cancel_changes_no_revision_or_undo_history() {
    let (mut tc, _jobs, sales) = cached_context();
    let egui = egui::Context::default();
    let history = |tc: &TestContext| {
        let s = tc.session.as_ref().unwrap();
        (s.token(), s.undo_label().map(str::to_string), s.journal().count())
    };
    let before = history(&tc);
    let n = agent_request(&mut tc, &egui, sales)["request"].clone();
    let cancel = serde_json::json!({ "request": n });
    let cancelled = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_CANCEL, cancel.clone()).unwrap();
    assert_eq!((&cancelled["state"], &cancelled["reason"]), (&serde_json::json!("failed"), &serde_json::json!("cancelled")));
    assert_eq!(history(&tc), before, "nothing changed");
    assert_eq!(uml(&tc).effective.counts(), craft_host::queue::QueueCounts::default(), "its job dropped");
    assert_eq!(agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_CANCEL, cancel).unwrap(), cancelled);
    assert_eq!(agent_status(&mut tc, &egui, &n).unwrap(), cancelled);
}

/// A status or a cancel of a request the project no longer holds, replaced by another or dropped
/// with its session generation, is refused as expiredResult.
#[test]
fn an_agents_status_of_a_request_no_longer_held_is_expired() {
    let (mut tc, _jobs, sales) = cached_context();
    let egui = egui::Context::default();
    let billing = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Billing" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let replaced = agent_request(&mut tc, &egui, sales)["request"].clone();
    let dropped = agent_request(&mut tc, &egui, billing)["request"].clone();
    archforge_shell_api::notation_ui::NotationState::history_replaced(uml_mut(&mut tc));
    for n in [replaced, dropped] {
        let refused = agent_status(&mut tc, &egui, &n).unwrap_err();
        assert_eq!(refused.reason, Some(archforge_engine::Reason::ExpiredResult), "{n}");
        assert!(refused.message.starts_with("expiredResult: "), "{}", refused.message);
        let refused = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_CANCEL, serde_json::json!({ "request": n })).unwrap_err();
        assert_eq!(refused.reason, Some(archforge_engine::Reason::ExpiredResult));
    }
}

/// While a version shows, an agent's request is answered about that version, by its commit; when
/// current work shows again before it is ready, it reads failed with expiredResult.
#[test]
fn an_agents_request_while_a_version_shows_is_about_that_version() {
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    tc.shown_commit = Some("c0ffee".into());
    let asked = agent_request(&mut tc, &egui, sales);
    assert_eq!(asked["context"]["version"], "c0ffee");
    assert!(asked["context"].get("revision").is_none(), "no working revision");
    jobs.run_all();
    assert_eq!(agent_status(&mut tc, &egui, &asked["request"]).unwrap()["context"]["version"], "c0ffee", "ready about the version");
    let pending = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_REQUEST, serde_json::json!({ "package": sales.to_string() })).unwrap();
    assert_eq!(pending["state"], "ready", "from the cache");
    tc.shown_commit = Some("decade".into());
    let other = agent_request(&mut tc, &egui, sales)["request"].clone();
    tc.shown_commit = None;
    let failed = agent_status(&mut tc, &egui, &other).unwrap();
    assert_eq!((&failed["state"], &failed["reason"]), (&serde_json::json!("failed"), &serde_json::json!("expiredResult")));
}

/// A failed request reads with the design's word for why: a limit reached, an import cycle with no
/// stable answer, a cancel the resolver read, a type reference to no element; and with no call, the frames UML's hook is handed
/// fail one still pending at its deadline, by input time, as deadlineExceeded.
#[test]
fn an_agents_failed_request_reads_with_the_designs_word() {
    use crate::effective::worker::Failure;
    use archforge_shell_api::notation_ui::Agent;
    use archforge_uml::effective::ResolveError;
    use archforge_uml::limits::{LimitReached, Resource, Stopped};
    let failures = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Failure>::new()));
    let (worker, jobs, _) = {
        let failures = std::sync::Arc::clone(&failures);
        manual_worker(move |_, _| Err(failures.lock().unwrap().remove(0)))
    };
    let (mut tc, _, sales) = cached_context();
    uml_mut(&mut tc).effective = worker;
    let egui = egui::Context::default();
    for (failure, word) in [
        (Failure::Limit(LimitReached { resource: Resource::Work, attempted: 9, cap: 8 }), "resourceLimit"),
        (Failure::Resolve(ResolveError::UnresolvedNamespaceResolution(Box::new([]))), "unresolvedNamespaceResolution"),
        (Failure::Resolve(ResolveError::Stopped(Stopped::Cancelled)), "cancelled"),
        (Failure::Resolve(ResolveError::DanglingType(Box::new([]))), "invalidStoredModel"),
    ] {
        failures.lock().unwrap().push(failure);
        let n = agent_request(&mut tc, &egui, sales)["request"].clone();
        jobs.run_all();
        let failed = agent_status(&mut tc, &egui, &n).unwrap();
        assert_eq!((&failed["state"], &failed["reason"]), (&serde_json::json!("failed"), &serde_json::json!(word)), "{failed}");
    }
    let mut n = serde_json::Value::Null;
    worker_frame(&egui, 100.0, |e| n = agent_request(&mut tc, e, sales)["request"].clone());
    worker_frame(&egui, 105.0, |e| assert!(tc.cx(|cx| UmlUi.agent(cx, e, Agent::Frame)).is_none(), "a frame answers nothing"));
    assert!(uml(&tc).effective.pending(Requester::Agent).is_some(), "five seconds in");
    worker_frame(&egui, 110.5, |e| _ = tc.cx(|cx| UmlUi.agent(cx, e, Agent::Frame)));
    assert!(uml(&tc).effective.pending(Requester::Agent).is_none(), "the frame failed it");
    assert_eq!(agent_status(&mut tc, &egui, &n).unwrap()["reason"], "deadlineExceeded");
}

/// The cached context's project opened again on its model with Shared, Sales merging it, and the
/// merge back, which no edit makes, stored as a project from an earlier version or edited by hand
/// may hold it: a session marked an invalid stored model. With Sales's id and the merge back's.
fn invalid_context() -> (TestContext, std::sync::Arc<craft_host::ManualJobs>, Uuid, Uuid) {
    use archforge_mof::{Value, rows};
    let (mut tc, jobs, sales) = cached_context();
    let shared = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Shared" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let at = tc.session.as_ref().unwrap().token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let merge = serde_json::json!({ "receiving_package": sales.to_string(), "merged_package": shared.to_string(), "expected_revision": revision });
    run(&mut tc, "uml.package-merge.add", merge).unwrap();
    let notations = &archforge_notations::NOTATIONS;
    let (tables, junctions) = notations.storage();
    // Ids of moments after the first session's, so neither the store nor the session reuses one.
    let later = |at: u64| -> Box<dyn FnMut() -> Uuid + Send> {
        let mut n = 0;
        Box::new(move || {
            n += 1;
            Uuid::v7(at + n, [9; 10])
        })
    };
    let mut st = notations.store(later(1_761_670_900_000)).unwrap();
    rows::restore(&mut st, &rows::snapshot(tc.session.as_ref().unwrap().doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let back = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
    st.set(back, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(st.by_uuid(sales).unwrap())).unwrap();
    st.push(st.by_uuid(shared).unwrap(), archforge_uml::package::PACKAGE_MERGE, Value::Ref(back)).unwrap();
    let back = st.uuid(back).unwrap();
    let session = notations.session_from_rows(&rows::snapshot(&st, &tables, &junctions).unwrap(), later(1_761_671_000_000)).unwrap();
    assert!(session.invalid().is_some(), "marked as it opens");
    tc.session = Some(session);
    (tc, jobs, sales, back)
}

/// 398-N (AR-676): while the session is an invalid stored model that still breaks its rules, a
/// request for a package's effective contents, the view's through the narrow context and an
/// agent's alike, fails at once as invalidStoredModel, naming what the model breaks, runs nothing
/// and drops the request pending; its status says so, and it has no pages. The model is checked
/// once for each state shown. Removing the merge back, the correction the model allows, lets the
/// next request run, and an Undo of it refuses again.
#[test]
fn an_invalid_stored_model_refuses_effective_requests_until_it_is_corrected() {
    use crate::effective::worker::{Failure, Progress};
    use craft_host::queue::QueueCounts;
    use serde_json::json;
    let (mut tc, jobs, sales, back) = invalid_context();
    let egui = egui::Context::default();
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    let Progress::Failed(Failure::InvalidStoredModel(why)) = uml(&tc).effective.progress(n) else { panic!("{:?}", uml(&tc).effective.progress(n)) };
    assert_eq!(why.total, 2, "the two merges of the cycle");
    let (_, shown) = crate::effective::shown(&tc.cx_ref()).unwrap();
    let other = archforge_notations::NOTATIONS.new_project_session("Shop", test_ids()).unwrap();
    let again = uml_mut(&mut tc).effective.invalid_stored(&shown, other.doc()).map(|found| found.total);
    assert_eq!(again, Some(2), "checked once for the state shown, not walked again");
    let asked = agent_request(&mut tc, &egui, sales);
    assert_eq!((&asked["state"], &asked["reason"]), (&json!("failed"), &json!("invalidStoredModel")), "{asked}");
    assert_eq!(agent_status(&mut tc, &egui, &asked["request"]).unwrap(), asked);
    let page = agent(&mut tc, &egui, archforge_uml::methods::EFFECTIVE_MEMBERS, json!({ "request": asked["request"] })).unwrap_err();
    assert!(matches!(page.reason, Some(archforge_engine::Reason::InvalidStoredModel(_))), "{}", page.message);
    assert_eq!((jobs.run_all(), uml(&tc).effective.counts()), (0, QueueCounts::default()), "nothing ran");
    run(&mut tc, "element.remove", json!({ "ids": [back.to_string()] })).unwrap();
    assert_eq!(agent_request(&mut tc, &egui, sales)["state"], "pending", "corrected, it runs");
    tc.session.as_mut().unwrap().undo().unwrap();
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::Agent, sales)).unwrap();
    assert!(matches!(uml(&tc).effective.progress(n), Progress::Failed(Failure::InvalidStoredModel(_))), "the cycle back");
    assert_eq!(
        (uml(&tc).effective.pending(Requester::Agent), uml(&tc).effective.counts()),
        (None, QueueCounts::default()),
        "the pending one dropped"
    );
    tc.session.as_mut().unwrap().redo().unwrap();
    let asked = agent_request(&mut tc, &egui, sales);
    assert_eq!(jobs.run_all(), 1);
    assert_eq!(agent_status(&mut tc, &egui, &asked["request"]).unwrap()["state"], "ready");
}

/// A UUID ordered as `n`.
fn ordered(n: u64) -> Uuid {
    let mut bytes = [0u8; 16];
    bytes[8..].copy_from_slice(&n.to_be_bytes());
    Uuid(bytes)
}

/// A result of `context` to page: Order with 101 attributes, `m0` to `m100`, held in reverse, the
/// source of each `ordered(1000 + i)`; findings about `B`, `A` and `A`; `m0`'s source in Lib
/// (`ordered(2)`), reached by the import `ordered(50)` and by `ordered(51)` to Mid (`ordered(3)`),
/// which imports Lib by `ordered(52)`; and `m1`'s at the end of 300 merges, past the depth cap.
fn paged_result(context: archforge_uml::effective::ResultContext) -> crate::effective::worker::Answer {
    use archforge_uml::effective::{
        Completeness, Contribution, EffectiveResult, Header, LocalKey, Origins, Provenance, Record, Role, RouteEdge, RouteKind, SourceRef, Status,
    };
    use archforge_uml::findings::{Finding, FindingStatus};
    use std::sync::Arc;
    let record = |key, name: &str, path: &str| Record {
        key,
        names: [name.into()].into(),
        path: path.split("::").collect(),
        origins: Origins { local: true, ..Origins::default() },
        ty: None,
    };
    let order = Arc::new(LocalKey::new(Role::Element, archforge_uml::CLASS, None, [ordered(10)]));
    let member = |i: u64| Arc::new(LocalKey::new(Role::Member, archforge_uml::PROPERTY, Some(Arc::clone(&order)), [ordered(1000 + i)]));
    let members: Vec<Record> = (0..101).rev().map(|i| record(member(i), &format!("m{i}"), "Shop::Order")).collect();
    let finding = |path: &str, subject: u64| Finding {
        rule: "merge.property.C1",
        status: FindingStatus::Violation,
        subjects: [ordered(subject)].into(),
        paths: [archforge_uml::findings::Site::Element(path.split("::").collect())].into(),
        inspected: context.inspected.clone(),
    };
    let source = |source, package, route, path: &str| SourceRef {
        source: ordered(source),
        package: ordered(package),
        inspected: context.inspected.clone(),
        route: Some(ordered(route)),
        path: path.split("::").collect(),
    };
    let contributions = vec![
        Contribution { result: member(0), source: source(1000, 2, 50, "Lib::Order::m0") },
        Contribution { result: member(0), source: source(1000, 2, 51, "Lib::Order::m0") },
        Contribution { result: member(1), source: source(1001, 5300, 9000, "Deep::Order::m1") },
    ];
    let edge = |relationship, kind, from, to| RouteEdge { relationship: ordered(relationship), kind, from, to };
    let deep = |i: u64| if i == 0 { context.package } else { ordered(5000 + i) };
    let mut routes = vec![
        edge(50, RouteKind::Import, context.package, ordered(2)),
        edge(51, RouteKind::Import, context.package, ordered(3)),
        edge(52, RouteKind::Import, ordered(3), ordered(2)),
    ];
    routes.extend((0..300).map(|i| edge(9000 + i, RouteKind::Merge, deep(i), deep(i + 1))));
    let provenance = Provenance { contributions, routes, carriers: Vec::new() };
    let findings = vec![finding("B", 1), finding("A", 2), finding("A", 1)];
    let header = Header { context, completeness: Completeness::Whole, status: Status::NotChecked, path: ["Shop"].into_iter().collect() };
    let (elements, relationships, unresolved_paths) = (vec![record(order, "Order", "Shop")], Vec::new(), Vec::new());
    let result = EffectiveResult { header, elements, members, relationships, provenance, findings, unresolved_paths };
    Ok(crate::effective::cache::Resolved::new(result, archforge_uml::effective::scene::Scene::Arranged(Default::default())))
}

/// The cached context with a worker that answers [`paged_result`], its jobs run when the test runs
/// them.
fn paged_context() -> (TestContext, std::sync::Arc<craft_host::ManualJobs>, Uuid) {
    let (mut tc, _, sales) = cached_context();
    let (worker, jobs, _) = manual_worker(|job, _| paged_result(job.context.clone()));
    uml_mut(&mut tc).effective = worker;
    (tc, jobs, sales)
}

/// The result request `n` published.
fn published(tc: &TestContext, n: &serde_json::Value) -> archforge_uml::effective::EffectiveResult {
    match uml(tc).effective.progress(n.as_u64().unwrap()) {
        crate::effective::worker::Progress::Ready(published) => archforge_uml::effective::EffectiveResult::clone(&published.result),
        other => panic!("{other:?}"),
    }
}

/// An agent's pages of a ready request's members, findings and sources (398-K2) are 398-G's pages
/// of the result it published, as agents read them: a page before it is ready is refused; a job
/// finished is published by the page itself; the status's handles start the pages; next_cursor
/// continues them; a member's handle pages its sources; a size outside 1 to 100 is refused; and
/// reading them changes no revision or undo history.
#[test]
fn an_agents_pages_are_the_results_pages() {
    use archforge_uml::effective::pages;
    use archforge_uml::methods::{EFFECTIVE_FINDINGS, EFFECTIVE_MEMBERS, EFFECTIVE_SOURCES};
    use serde_json::json;
    let (mut tc, jobs, sales) = paged_context();
    let egui = egui::Context::default();
    let history = |tc: &TestContext| {
        let s = tc.session.as_ref().unwrap();
        (s.token(), s.undo_label().map(str::to_string), s.journal().count())
    };
    let n = agent_request(&mut tc, &egui, sales)["request"].clone();
    let refused = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap_err();
    assert_eq!((refused.key.as_deref(), refused.reason), (Some("request"), None), "pending: {}", refused.message);
    jobs.run_all();
    let before = history(&tc);
    let first = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap();
    let result = published(&tc, &n);
    let expected = pages::members(&result, n.as_u64().unwrap(), None, 100).unwrap();
    assert_eq!(
        (&first["request"], &first["total"], &first["offset"], &first["page_size"], &first["complete"]),
        (&n, &json!(101), &json!(0), &json!(100), &json!(true))
    );
    let names = |page: &serde_json::Value| {
        page["members"].as_array().unwrap().iter().map(|m| m["names"][0].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(names(&first), expected.entries.iter().map(|r| r.names[0].to_string()).collect::<Vec<_>>(), "398-G's page");
    assert_eq!(names(&first), (0..100).map(|i| format!("m{i}")).collect::<Vec<_>>(), "by owning path, then source");
    assert_eq!(first["next_cursor"], json!(expected.next.unwrap().word()));
    let m0 = &first["members"][0];
    assert_eq!(
        (&m0["metatype"], &m0["path"], &m0["origins"], &m0["sources"]),
        (&json!("Property"), &json!("Shop::Order"), &json!(["local"]), &json!([ordered(1000).to_string()]))
    );
    let status = agent_status(&mut tc, &egui, &n).unwrap();
    let handle = json!({ "request": n, "cursor": status["pages"]["members"], "page_size": 100 });
    assert_eq!(agent(&mut tc, &egui, EFFECTIVE_MEMBERS, handle).unwrap(), first, "the status's handle starts the pages");
    let second = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "cursor": first["next_cursor"], "page_size": 100 })).unwrap();
    assert_eq!((&second["offset"], names(&second)), (&json!(100), vec!["m100".to_string()]));
    assert!(second.get("next_cursor").is_none(), "the last page");
    for size in [0, 101] {
        let refused = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": size })).unwrap_err();
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("page_size"), None), "{size}: {}", refused.message);
    }
    let one = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 1 })).unwrap();
    assert_eq!((names(&one), one["next_cursor"].is_string()), (vec!["m0".to_string()], true));
    let findings = agent(&mut tc, &egui, EFFECTIVE_FINDINGS, json!({ "request": n, "cursor": status["pages"]["findings"], "page_size": 2 })).unwrap();
    let expected = pages::findings(&result, n.as_u64().unwrap(), None, 2).unwrap();
    assert_eq!(findings["findings"], json!(expected.entries.iter().map(|f| f.json()).collect::<Vec<_>>()), "398-G's page");
    let paths = |page: &serde_json::Value| page["findings"].as_array().unwrap().iter().map(|f| f["paths"][0].clone()).collect::<Vec<_>>();
    assert_eq!((&findings["total"], paths(&findings)), (&json!(3), vec![json!("A"), json!("A")]));
    let rest = agent(&mut tc, &egui, EFFECTIVE_FINDINGS, json!({ "request": n, "cursor": findings["next_cursor"], "page_size": 2 })).unwrap();
    assert_eq!((&rest["offset"], paths(&rest)), (&json!(2), vec![json!("B")]));
    let sources = agent(&mut tc, &egui, EFFECTIVE_SOURCES, json!({ "request": n, "cursor": m0["pages"]["sources"], "page_size": 1 })).unwrap();
    let token = tc.session.as_ref().unwrap().token();
    let route = |route: &[u64]| {
        json!({
            "source": ordered(1000).to_string(),
            "package": ordered(2).to_string(),
            "path": "Lib::Order::m0",
            "inspected": { "history": token.history, "revision": token.revision },
            "route": route.iter().map(|r| ordered(*r).to_string()).collect::<Vec<_>>(),
        })
    };
    assert_eq!((&sources["sources"], &sources["total"], &sources["complete"]), (&json!([route(&[50])]), &json!(2), &json!(true)));
    let rest = agent(&mut tc, &egui, EFFECTIVE_SOURCES, json!({ "request": n, "cursor": sources["next_cursor"], "page_size": 1 })).unwrap();
    assert_eq!((&rest["offset"], &rest["sources"]), (&json!(1), &json!([route(&[51, 52])])), "by Mid");
    assert!(rest.get("next_cursor").is_none(), "the last route");
    let m1 = json!({ "request": n, "cursor": first["members"][1]["pages"]["sources"], "page_size": 100 });
    let m1 = agent(&mut tc, &egui, EFFECTIVE_SOURCES, m1).unwrap();
    assert_eq!((&m1["sources"], &m1["complete"]), (&json!([]), &json!(false)), "300 merges deep, past the depth cap");
    assert!(m1.get("next_cursor").is_none(), "no cursor that walks to the same cut again: {m1}");
    assert_eq!(history(&tc), before, "nothing changed");
}

/// UML's resolver gives an agent's pages the model's own ids (398-K2): Sales holds Order with
/// `total` and imports Shared, which holds Item with `sku`; each member's sources are the id its
/// attribute was added with, never one made up, and `sku`'s one route enters by the import.
#[test]
fn an_agents_pages_give_the_models_own_ids() {
    use archforge_uml::methods::{EFFECTIVE_MEMBERS, EFFECTIVE_SOURCES};
    use serde_json::json;
    let mut tc = context();
    let mut id = |cmd: &str, p: serde_json::Value| run(&mut tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let sales = id("uml.package.add", json!({ "name": "Sales" }));
    let shared = id("uml.package.add", json!({ "name": "Shared" }));
    let order = id("uml.class.add", json!({ "package": sales, "name": "Order" }));
    let total = id("uml.attribute.add", json!({ "class": order, "name": "total", "type": "Integer" }));
    let item = id("uml.class.add", json!({ "package": shared, "name": "Item" }));
    let sku = id("uml.attribute.add", json!({ "class": item, "name": "sku", "type": "String" }));
    let at = tc.session.as_ref().unwrap().token();
    let import = json!({ "importing_package": sales, "imported_package": shared, "visibility": "public", "expected_revision": { "history": at.history, "revision": at.revision } });
    let import = run(&mut tc, "uml.package-import.add", import).unwrap();
    let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let resolve = |job: &crate::effective::worker::Job, cancel: &std::sync::atomic::AtomicBool| {
        crate::effective::worker::resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)
    };
    uml_mut(&mut tc).effective = crate::effective::worker::Worker::on(resolve, jobs.clone(), refused);
    let egui = egui::Context::default();
    let n = agent_request(&mut tc, &egui, Uuid::parse(&sales).unwrap())["request"].clone();
    jobs.run_all();
    let members = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap();
    let read: Vec<_> = members["members"].as_array().unwrap().iter().map(|m| (&m["names"], &m["origins"], &m["sources"], &m["path"])).collect();
    let (local, imported) = (json!(["local"]), json!(["imported"]));
    let ([own, theirs], [order_path, item_path]) =
        ([json!([total]), json!([sku])], [json!("Commerce platform::Sales::Order"), json!("Commerce platform::Shared::Item")]);
    assert_eq!(read, [(&json!(["total"]), &local, &own, &order_path), (&json!(["sku"]), &imported, &theirs, &item_path)]);
    let routes: Vec<serde_json::Value> = members["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let sources =
                agent(&mut tc, &egui, EFFECTIVE_SOURCES, json!({ "request": n, "cursor": m["pages"]["sources"], "page_size": 100 })).unwrap();
            let routes = sources["sources"].as_array().unwrap().iter();
            json!(routes.map(|s| json!([s["source"], s["package"], s["route"]])).collect::<Vec<_>>())
        })
        .collect();
    assert_eq!(routes, [json!([[total, sales, []]]), json!([[sku, shared, [import["id"]]]])], "the own source, and the imported one by the import");
}

/// A result past its byte cap is no result (398-H): UML's resolver under a cap of one accounted byte,
/// standing in for 64 MiB, answers the agent's request failed as resourceLimit, naming the result's
/// accounted bytes, never ready.
#[test]
fn an_agents_request_past_the_result_byte_cap_fails() {
    use archforge_uml::limits::{Budget, Limits};
    let mut tc = context();
    let sales = Uuid::parse(run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Sales" })).unwrap()["id"].as_str().unwrap()).unwrap();
    let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let resolve = |job: &crate::effective::worker::Job, cancel: &std::sync::atomic::AtomicBool| {
        let limits = Limits { result_bytes: 1, ..job.limits };
        let mut budget = Budget::cancellable(&limits, cancel);
        let store = archforge_notations::NOTATIONS.store_from_frozen(&job.frozen.lock().unwrap(), &limits, &mut budget)?;
        let result = archforge_uml::effective::resolve(&store, &job.context, &limits, &mut budget)?;
        Ok(crate::effective::cache::Resolved::new(result, archforge_uml::effective::scene::Scene::Arranged(Default::default())))
    };
    uml_mut(&mut tc).effective = crate::effective::worker::Worker::on(resolve, jobs.clone(), refused);
    let egui = egui::Context::default();
    let n = agent_request(&mut tc, &egui, sales)["request"].clone();
    jobs.run_all();
    let failed = agent_status(&mut tc, &egui, &n).unwrap();
    assert_eq!((&failed["state"], &failed["reason"]), (&serde_json::json!("failed"), &serde_json::json!("resourceLimit")), "{failed}");
    assert!(failed.to_string().contains("accounted bytes of the effective result, past its cap of 1"), "{failed}");
}

/// A page of a result the project no longer keeps for what it shows is refused as expiredResult,
/// never answered from another result (398-K2): a request replaced by a later one; a cursor of
/// another package's request, and an earlier request's for the same package, asked again from the
/// cache; a request replaced whose result four more then evicted; a request resolved before an
/// edit; one whose working revision an Undo and a Redo brought back, its result dropped; and one
/// resolved for a version no longer shown. Asked again, the request pages.
#[test]
fn an_agents_page_of_a_result_the_project_no_longer_keeps_is_expired() {
    use archforge_uml::methods::EFFECTIVE_MEMBERS;
    use serde_json::{Value, json};
    let (mut tc, jobs, sales) = paged_context();
    let egui = egui::Context::default();
    let add =
        |tc: &mut TestContext, name: &str| Uuid::parse(run(tc, "uml.package.add", json!({ "name": name })).unwrap()["id"].as_str().unwrap()).unwrap();
    let others: Vec<Uuid> = ["P1", "P2", "P3", "P4", "P5"].into_iter().map(|name| add(&mut tc, name)).collect();
    let ready = |tc: &mut TestContext, package: Uuid| {
        let n = agent_request(tc, &egui, package)["request"].clone();
        jobs.run_all();
        assert_eq!(agent_status(tc, &egui, &n).unwrap()["state"], "ready");
        n
    };
    let members = |tc: &mut TestContext, n: &Value, cursor: &Value| {
        agent(tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "cursor": cursor, "page_size": 100 }))
    };
    let expired = |answer: Result<Value, archforge_engine::CommandError>, why: &str| {
        let refused = answer.unwrap_err();
        assert_eq!(refused.reason, Some(archforge_engine::Reason::ExpiredResult), "{why}: {}", refused.message);
        assert!(refused.message.starts_with("expiredResult: "), "{why}: {}", refused.message);
    };
    let first = ready(&mut tc, sales);
    let next = members(&mut tc, &first, &Value::Null).unwrap()["next_cursor"].clone();
    let (project, inspected) = tc.cx(|cx| crate::effective::shown(&cx.cx_ref())).unwrap();
    let key = crate::effective::cache::Key::new(
        archforge_uml::effective::ResultContext { project, inspected, package: sales },
        tc.session.as_ref().unwrap().doc(),
    );
    let later = ready(&mut tc, others[0]);
    expired(members(&mut tc, &first, &Value::Null), "replaced");
    expired(members(&mut tc, &later, &next), "a cursor of another package's request");
    let again = ready(&mut tc, sales);
    assert!(uml(&tc).effective.cache().holds(&key), "asked again, from the cache");
    expired(members(&mut tc, &again, &next), "an earlier request's cursor for the same package");
    others[1..].iter().for_each(|p| _ = ready(&mut tc, *p));
    assert!(!uml(&tc).effective.cache().holds(&key), "evicted");
    expired(members(&mut tc, &again, &Value::Null), "replaced, its result evicted");
    let n = ready(&mut tc, sales);
    members(&mut tc, &n, &Value::Null).unwrap();
    add(&mut tc, "Billing");
    expired(members(&mut tc, &n, &Value::Null), "an edit since");
    let n = ready(&mut tc, sales);
    let resolved = tc.session.as_ref().unwrap().token();
    tc.session.as_mut().unwrap().undo().unwrap();
    tc.session.as_mut().unwrap().redo().unwrap();
    assert_eq!(tc.session.as_ref().unwrap().token(), resolved, "the revision number it was resolved at");
    expired(members(&mut tc, &n, &Value::Null), "an undo and a redo since");
    let n = ready(&mut tc, sales);
    assert_eq!(members(&mut tc, &n, &Value::Null).unwrap()["total"], 101, "asked again, it pages");
    tc.shown_commit = Some("c0ffee".into());
    let n = ready(&mut tc, sales);
    members(&mut tc, &n, &Value::Null).unwrap();
    tc.shown_commit = None;
    expired(members(&mut tc, &n, &Value::Null), "the version no longer shown");
}

/// A page of a failed request is refused with its failure's reason; a cursor that does not read is
/// refused as expiredResult, and one of another list naming the cursor, with no reason: a findings
/// cursor given for members, a members cursor for findings and for sources.
#[test]
fn an_agents_page_of_a_failed_request_or_with_another_lists_cursor_is_refused() {
    use archforge_uml::methods::{EFFECTIVE_CANCEL, EFFECTIVE_FINDINGS, EFFECTIVE_MEMBERS, EFFECTIVE_SOURCES};
    use serde_json::json;
    let (mut tc, jobs, sales) = paged_context();
    let egui = egui::Context::default();
    let n = agent_request(&mut tc, &egui, sales)["request"].clone();
    agent(&mut tc, &egui, EFFECTIVE_CANCEL, json!({ "request": n })).unwrap();
    let refused = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap_err();
    assert_eq!((refused.key.as_deref(), refused.reason), (Some("request"), Some(archforge_engine::Reason::Cancelled)), "{}", refused.message);
    assert!(refused.message.starts_with("cancelled: "), "{}", refused.message);
    let n = agent_request(&mut tc, &egui, sales)["request"].clone();
    jobs.run_all();
    let pages = agent_status(&mut tc, &egui, &n).unwrap()["pages"].clone();
    for method in [EFFECTIVE_MEMBERS, EFFECTIVE_FINDINGS, EFFECTIVE_SOURCES] {
        let refused = agent(&mut tc, &egui, method, json!({ "request": n, "cursor": "c0ffee", "page_size": 100 })).unwrap_err();
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("cursor"), Some(archforge_engine::Reason::ExpiredResult)), "{method}");
    }
    for (method, cursor) in [(EFFECTIVE_MEMBERS, &pages["findings"]), (EFFECTIVE_FINDINGS, &pages["members"]), (EFFECTIVE_SOURCES, &pages["members"])]
    {
        let refused = agent(&mut tc, &egui, method, json!({ "request": n, "cursor": cursor, "page_size": 100 })).unwrap_err();
        assert_eq!((refused.key.as_deref(), refused.reason), (Some("cursor"), None), "{method}: {}", refused.message);
    }
}

/// Effective resolution end to end (AR-678): an agent's request (the MCP and control path) and the
/// in-process query agree. Sales imports Billing, which imports Sales back, and merges Core; the
/// agent's request is resolved by UML's own worker over its copy, and the context the agent is told
/// it is about, queried in process over the live model, gives the same result, counts and pages of
/// members. Neither changes the model, the revision or the undo history.
#[test]
fn an_agents_result_is_the_in_process_query_of_the_context_it_names() {
    use archforge_uml::effective::{Inspected, ResultContext, pages, resolve};
    use archforge_uml::limits::{Budget, Limits};
    use archforge_uml::methods::EFFECTIVE_MEMBERS;
    use serde_json::json;
    let mut tc = context();
    let id = |tc: &mut TestContext, cmd: &str, p: serde_json::Value| run(tc, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
    let [sales, billing, core] = ["Sales", "Billing", "Core"].map(|name| id(&mut tc, "uml.package.add", json!({ "name": name })));
    for (package, class, attribute) in [(&sales, "Order", "id"), (&core, "Order", "core"), (&billing, "Invoice", "total")] {
        let class = id(&mut tc, "uml.class.add", json!({ "package": package, "name": class }));
        id(&mut tc, "uml.attribute.add", json!({ "class": class, "name": attribute }));
    }
    let token = |tc: &TestContext| {
        let at = tc.session.as_ref().unwrap().token();
        json!({ "history": at.history, "revision": at.revision })
    };
    for (from, to) in [(&sales, &billing), (&billing, &sales)] {
        let p = json!({ "importing_package": from, "imported_package": to, "visibility": "public", "expected_revision": token(&tc) });
        id(&mut tc, "uml.package-import.add", p);
    }
    let p = json!({ "receiving_package": sales, "merged_package": core, "expected_revision": token(&tc) });
    id(&mut tc, "uml.package-merge.add", p);
    let jobs = std::sync::Arc::new(craft_host::ManualJobs::new());
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let resolve_frozen = |job: &crate::effective::worker::Job, cancel: &std::sync::atomic::AtomicBool| {
        crate::effective::worker::resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)
    };
    uml_mut(&mut tc).effective = crate::effective::worker::Worker::on(resolve_frozen, jobs.clone(), refused);
    let history = |tc: &TestContext| {
        let s = tc.session.as_ref().unwrap();
        (s.doc().len(), s.token(), s.undo_label().map(str::to_string), s.journal().count())
    };
    let before = history(&tc);
    let egui = egui::Context::default();
    let n = agent_request(&mut tc, &egui, Uuid::parse(&sales).unwrap())["request"].clone();
    assert_eq!(jobs.run_all(), 1);
    let ready = agent_status(&mut tc, &egui, &n).unwrap();
    assert_eq!(ready["state"], "ready", "{ready}");
    let named = &ready["context"];
    let uuid = |v: &serde_json::Value| Uuid::parse(v.as_str().unwrap()).unwrap();
    let inspected = Inspected::Working { history: named["history"].as_u64().unwrap(), revision: named["revision"].as_u64().unwrap() };
    let asked = ResultContext { project: uuid(&named["project"]), inspected, package: uuid(&named["package"]) };
    let local = resolve(tc.session.as_ref().unwrap().doc(), &asked, &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert_eq!(published(&tc, &n), local, "the agent's result is the in-process query's");
    assert_eq!(local.elements.len(), 2, "Order, merged, and Invoice, imported: {:?}", local.elements);
    let counts = json!({
        "elements": local.elements.len(), "members": local.members.len(), "relationships": local.relationships.len(),
        "findings": local.findings.len(), "sources": local.provenance.contributions.len(),
    });
    assert_eq!(ready["counts"], counts);
    let page = agent(&mut tc, &egui, EFFECTIVE_MEMBERS, json!({ "request": n, "page_size": 100 })).unwrap();
    let read: Vec<_> = page["members"].as_array().unwrap().iter().map(|m| (m["names"][0].clone(), m["path"].clone())).collect();
    let expected = pages::members(&local, n.as_u64().unwrap(), None, 100).unwrap();
    let expected: Vec<_> = expected.entries.iter().map(|r| (json!(&*r.names[0]), json!(r.path.to_string()))).collect();
    assert_eq!((read.len(), read), (3, expected), "the same members in the same order");
    assert_eq!(history(&tc), before, "nothing authored changed");
}

/// A version's result is never served for current work (AR-678): with a version's result kept and
/// current work at the revision it was at, a request for current work, from the view or an agent,
/// is pending until a job for current work answers, the agent's, which answers the view asking
/// alike too, and what is published is about the working revision.
#[test]
fn a_versions_result_is_never_served_for_current_work() {
    use crate::effective::worker::Progress;
    use archforge_uml::effective::Inspected;
    let (mut tc, jobs, sales) = cached_context();
    let egui = egui::Context::default();
    tc.shown_commit = Some("c0ffee".into());
    assert!(!ask_cached(&mut tc, &jobs, &egui, sales), "the version resolves");
    assert!(ask_cached(&mut tc, &jobs, &egui, sales), "and is kept");
    tc.shown_commit = None;
    let asked = agent_request(&mut tc, &egui, sales);
    assert_eq!((&asked["state"], asked["context"].get("version")), (&serde_json::json!("pending"), None), "{asked}");
    let n = tc.cx(|cx| crate::effective::request(cx, &egui, Requester::View, sales)).unwrap();
    assert_eq!(uml(&tc).effective.progress(n), Progress::Pending, "not the version's result");
    assert!(jobs.run_next(), "the agent's job for current work");
    tc.cx(|cx| crate::effective::poll(cx, &egui));
    let Progress::Ready(published) = uml(&tc).effective.progress(n) else { panic!("{:?}", uml(&tc).effective.progress(n)) };
    assert_eq!(published.result.header.context.inspected, Inspected::from(tc.session.as_ref().unwrap().token()));
    let ready = agent_status(&mut tc, &egui, &asked["request"]).unwrap();
    assert_eq!((&ready["state"], ready["context"].get("version")), (&serde_json::json!("ready"), None), "{ready}");
}

/// A request cancelled, or failed at its deadline, asked again is retried (AR-678): a new request
/// whose own job resolves it, published for its context.
#[test]
fn a_request_cancelled_or_past_its_deadline_asked_again_resolves() {
    use crate::effective::worker::{Failure, Progress};
    use archforge_uml::limits::Limits;
    let (mut w, jobs, session) = manual_worker(|job, _| worker_result(job.context.clone()));
    let egui = egui::Context::default();
    let inspected = worker_at(1, 1).inspected;
    let settled = (0..10).map(|i| worker_frame(&egui, f64::from(i), |_| {})).any(|d| d == std::time::Duration::MAX);
    assert!(settled, "the context settles");
    let cancelled = w.request(&egui, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN);
    assert!(w.cancel(cancelled));
    assert_eq!(w.progress(cancelled), Progress::Failed(&Failure::Cancelled));
    let mut late = 0;
    worker_frame(&egui, 100.0, |e| late = w.request(e, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN));
    worker_frame(&egui, 110.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
    assert_eq!(w.progress(late), Progress::Failed(&Failure::DeadlineExceeded));
    let mut retried = 0;
    worker_frame(&egui, 120.0, |e| retried = w.request(e, Requester::View, worker_at(1, 1), session.doc(), Limits::DESIGN));
    assert!(retried != cancelled && retried != late, "a new request");
    assert_eq!(jobs.run_all(), 1, "only the retry's job runs");
    worker_frame(&egui, 121.0, |e| w.poll(e, WORKER_PROJECT, &inspected));
    let Progress::Ready(published) = w.progress(retried) else { panic!("{:?}", w.progress(retried)) };
    assert_eq!(published.result.header.context, worker_at(1, 1));
}

/// 399-C2: the words over an Effective contents result's card that say where it comes from agree
/// with one another in every language: each result of several origins reads as the words of its
/// single origins joined by `+`, so French's Local is the "Local" of "Local + Importé", never the
/// metamodel's feminine "Locale". A result of no origin has none.
#[test]
fn the_origin_words_agree_in_every_language() {
    use archforge_uml::effective::Origins;
    let _tc = context();
    let words = |local, imported, merged| crate::effective::origin_words(Origins { local, imported, merged }).unwrap();
    for language in archforge_shell_api::i18n::LANGUAGES {
        set_language(language.code);
        let [local, imported, merged] = [words(true, false, false), words(false, true, false), words(false, false, true)];
        let joined = |parts: &[&String]| parts.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" + ");
        let combined = [
            (words(true, true, false), joined(&[&local, &imported])),
            (words(true, false, true), joined(&[&local, &merged])),
            (words(false, true, true), joined(&[&imported, &merged])),
            (words(true, true, true), joined(&[&local, &imported, &merged])),
        ];
        for (said, single) in combined {
            assert_eq!(said, single, "{}", language.code);
        }
        assert_eq!(crate::effective::origin_words(Origins::default()), None, "{}", language.code);
    }
    set_language("en");
}

/// Properties sends an attribute's default only when it was edited (AR-937): retyped with the
/// default left as shown, a String's `Don "x"` stays `Don "x"`, never the `\"` it is shown with, and
/// a String of the most characters with a quote, longer as shown, still fits; a default typed is
/// sent as typed.
#[test]
fn properties_leaves_an_unedited_default_out() {
    use crate::uml_panel::{MemberEdit, MemberKind, command_of, edit_of, modifier_refusal};
    let mut h = project_harness(Appearance::Light, egui::vec2(1200.0, 900.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
    let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
    let item = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Item" }));
    let most = format!("{}\\\"", "a".repeat(archforge_uml::values::MAX_TEXT - 1));
    let label = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "label", "type": "String", "default": "Don \\\"x\\\"" }));
    let long = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "long", "type": "String", "default": most }));
    let id = |text: &str| Uuid::parse(text).unwrap();
    let (order, label, long) = (id(&order), id(&label), id(&long));
    for (a, kept) in [(label, "Don \"x\"".to_string()), (long, most.replace("\\\"", "\""))] {
        let edit = MemberEdit { ty: item.clone(), ..edit_of(Some(s.doc()), order, MemberKind::Attribute, Some(a)) };
        assert_eq!(modifier_refusal(&[], s.doc(), &edit), None, "kept, it fits");
        let (cmd, params) = command_of(&edit);
        assert_eq!(params.get("default"), None, "left out");
        s.execute(cmd, &params).unwrap();
        assert_eq!(archforge_uml::modifiers::default_text(s.doc(), s.doc().by_uuid(a).unwrap()), kept, "its own text");
    }
    let typed = MemberEdit { default: "Don \\\"y\\\"".into(), ..edit_of(Some(s.doc()), order, MemberKind::Attribute, Some(label)) };
    assert_eq!(command_of(&typed).1["default"], "Don \\\"y\\\"", "sent as typed");
}

/// The types the shell offers for a UML structure diagram, on New diagram's type step, in the
/// Diagrams explorer and in Properties, are UML's own, in its order with its default first, so the
/// shell never offers one `diagram.add` refuses, nor leaves one out (AR-957). Each has its own
/// words in every language.
#[test]
fn a_structure_diagrams_types_are_umls_own() {
    use archforge_diagram::Notation as _;
    use archforge_shell_api::kinds::DiagramKind as _;
    let shown: Vec<&str> = crate::uml_ui::UmlKind.types().iter().map(|t| t.key).collect();
    assert_eq!(shown, archforge_uml::STRUCTURE_TYPES, "the model's types, in its order");
    assert_eq!(shown, archforge_uml::UmlNotation.types(archforge_uml::STRUCTURE_DIAGRAM), "as the notation answers");
    let _tc = context();
    for lang in archforge_shell_api::i18n::LANGUAGES {
        set_language(lang.code);
        let words: std::collections::BTreeSet<String> =
            crate::uml_ui::UmlKind.types().iter().flat_map(|t| [(t.word)(), (t.description)(), (t.new_word)()]).collect();
        assert_eq!(words.len(), 9, "{}: each type's words its own", lang.code);
    }
    set_language("en");
}

/// Each type's toolbar with its More leaves no tool of a UML structure diagram out of reach, and
/// every row More may show draws what it makes beside its word (AR-961, AR-945).
#[test]
fn every_structure_tool_is_on_each_types_toolbar_or_in_its_more() {
    use archforge_shell_api::kinds::{DiagramKind as _, more_rows};
    let kind = crate::uml_ui::UmlKind;
    let keys = |rows: Vec<Vec<&'static archforge_shell_api::kinds::ModelRow>>| rows.into_iter().flatten().map(|r| r.key).collect::<Vec<_>>();
    let ty = |key: &str| kind.types().iter().find(|t| t.key == key);
    let tools = |key: &str| kind.tools_for(ty(key)).iter().map(|t| t.key).collect::<Vec<_>>();
    assert_eq!(tools(archforge_uml::CLASS_DIAGRAM_TYPE), ["classifier", "package", "relationship"]);
    let in_menus: Vec<&str> = kind.tools_for(ty(archforge_uml::CLASS_DIAGRAM_TYPE)).iter().flat_map(|t| t.also).map(|t| t.key).collect();
    assert_eq!(in_menus, ["object", "object-link"]);
    assert!(more_rows(&kind, ty(archforge_uml::CLASS_DIAGRAM_TYPE)).is_empty(), "a class diagram needs no More");
    assert_eq!(tools(archforge_uml::PACKAGE_DIAGRAM_TYPE), ["package", "relationship"]);
    assert_eq!(
        keys(more_rows(&kind, ty(archforge_uml::PACKAGE_DIAGRAM_TYPE))),
        ["model.class", "model.interface", "model.enumeration", "model.data-type", "model.primitive-type", "model.object", "model.object-link"]
    );
    assert_eq!(tools(archforge_uml::OBJECT_DIAGRAM_TYPE), ["object", "object-link", "classifier"]);
    let every: Vec<&str> = kind.menu_rows().iter().flat_map(|s| s.iter()).map(|r| r.key).collect();
    let object = keys(more_rows(&kind, ty(archforge_uml::OBJECT_DIAGRAM_TYPE)));
    assert_eq!(object, every.iter().copied().filter(|k| k.starts_with("model.package") || k.starts_with("model.relate.")).collect::<Vec<_>>());
    let ctx = egui::Context::default();
    ctx.begin_pass(egui::RawInput::default());
    let paint = egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
    let p = crate::ux::LIGHT;
    for key in every {
        assert!(kind.row_face(&paint, &p, key, egui::Pos2::ZERO, p.text).is_some(), "{key} has a face in More");
    }
    ctx.end_pass().textures_delta.clear();
}

// Objects in Models and Properties (AR-969).

/// A context whose root package holds the package Snapshots, with the classes Person (name :
/// String, age : Integer) and Employee, Employee specializing Person in the generalization set
/// kind, then the objects don : Person, : Person, jim : Person, Employee, `:` and bare, in that
/// order; and the package Crowd with `crowd` objects p00 : Person, p01 : Person and on. The profile
/// Persistence, applied to Snapshots, puts «Entity» on Person with its table set, so the model holds
/// a stereotype application with a slot of its own. With `slots`, the project reopened with don's
/// slots name = "Don" and age = 30. Gives the context and the ids by name.
fn objects_model(crowd: usize, slots: bool) -> (TestContext, std::collections::BTreeMap<String, Uuid>) {
    let mut tc = context();
    let mut ids = std::collections::BTreeMap::new();
    {
        let s = tc.session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| {
            let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e:?}"));
            out.value["id"].as_str().map(|id| Uuid::parse(id).unwrap())
        };
        let id = |u: Option<Uuid>| u.unwrap().to_string();
        let snapshots = id(run("uml.package.add", serde_json::json!({ "name": "Snapshots" })));
        let crowd_package = id(run("uml.package.add", serde_json::json!({ "name": "Crowd" })));
        let person = id(run("uml.class.add", serde_json::json!({ "package": snapshots, "name": "Person" })));
        let employee = id(run("uml.class.add", serde_json::json!({ "package": snapshots, "name": "Employee" })));
        let name = id(run("uml.attribute.add", serde_json::json!({ "class": person, "name": "name", "type": "String" })));
        let age = id(run("uml.attribute.add", serde_json::json!({ "class": person, "name": "age", "type": "Integer" })));
        let g = id(run("uml.generalization.add", serde_json::json!({ "specific": employee, "general": person })));
        let set = id(run("uml.generalization-set.add", serde_json::json!({ "generalizations": [g], "name": "kind" })));
        let persistence = id(run("uml.profile.add", serde_json::json!({ "name": "Persistence" })));
        let entity = id(run("uml.stereotype.add", serde_json::json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] })));
        run("uml.attribute.add", serde_json::json!({ "class": entity, "name": "table", "type": "String" }));
        run("uml.profile.apply", serde_json::json!({ "package": snapshots, "profile": persistence }));
        run("uml.stereotype.apply", serde_json::json!({ "element": person, "stereotype": entity }));
        let value = serde_json::json!({ "element": person, "stereotype": entity, "property": "table", "values": ["people"] });
        run("uml.stereotype.set-value", value);
        let mut object = |key: &str, package: &str, name: &str, classifiers: &[&str]| {
            let made = id(run("uml.object.add", serde_json::json!({ "package": package, "name": name, "classifiers": classifiers })));
            ids.insert(key.to_string(), Uuid::parse(&made).unwrap());
        };
        object("don", &snapshots, "don", &[&person]);
        object("someone", &snapshots, "", &[&person]);
        object("jim", &snapshots, "jim", &[&person, &employee]);
        object("nothing", &snapshots, "", &[]);
        object("bare", &snapshots, "bare", &[]);
        for i in 0..crowd {
            object(&format!("p{i:02}"), &crowd_package, &format!("p{i:02}"), &[&person]);
        }
        for (key, value) in [("Snapshots", snapshots), ("Crowd", crowd_package), ("Person", person), ("Employee", employee)] {
            ids.insert(key.to_string(), Uuid::parse(&value).unwrap());
        }
        for (key, value) in [("name", name), ("age", age), ("kind", set), ("Persistence", persistence)] {
            ids.insert(key.to_string(), Uuid::parse(&value).unwrap());
        }
    }
    if slots {
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let mut made: u64 = 0;
        let made_ids = Box::new(move || {
            made += 1;
            let mut r = [0xee; 10];
            r[2..].copy_from_slice(&made.to_be_bytes());
            Uuid::v7(1_761_670_800_000, r)
        });
        let mut st = archforge_notations::NOTATIONS.store(made_ids).unwrap();
        let now = archforge_mof::rows::snapshot(tc.session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
        archforge_mof::rows::restore(&mut st, &now, &tables, &junctions).unwrap();
        let don = st.by_uuid(ids["don"]).unwrap();
        for (feature, value) in [("name", archforge_uml::values::Value::String("Don".into())), ("age", archforge_uml::values::Value::Integer(30))] {
            let f = st.by_uuid(ids[feature]).unwrap();
            let ty = st.get(f, archforge_uml::typed_element::TYPE).unwrap().as_ref();
            let slot = st.create(archforge_uml::SLOT).unwrap();
            st.set(slot, archforge_uml::slot::DEFINING_FEATURE, archforge_mof::Value::Ref(f)).unwrap();
            let spec = archforge_uml::values::make(&mut st, &value, ty).unwrap();
            st.push(slot, archforge_uml::slot::VALUE, archforge_mof::Value::Ref(spec)).unwrap();
            st.push(don, archforge_uml::instance_specification::SLOT, archforge_mof::Value::Ref(slot)).unwrap();
        }
        let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
        let mut n: u64 = 0;
        let fresh = Box::new(move || {
            n += 1;
            let mut r = [0xdd; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            Uuid::v7(1_761_670_900_000, r)
        });
        tc.session = Some(archforge_notations::NOTATIONS.session_from_rows(&rows, fresh).unwrap());
    }
    (tc, ids)
}

/// The rows Models gives for the package `package` with the filter `filter` and the rows `open`
/// opened.
fn package_tree(tc: &TestContext, package: Uuid, filter: &str, open: &[Uuid]) -> Vec<archforge_shell_api::notation_ui::Row> {
    let st = tc.session.as_ref().unwrap().doc();
    let expanded: std::collections::BTreeSet<Uuid> = open.iter().copied().collect();
    UmlUi.tree(st, st.by_uuid(package).unwrap(), &archforge_shell_api::notation_ui::Tree::new(st, filter, &expanded))
}

/// Folded, a package and a profile each have their own row alone, the same but for being open, whatever they
/// hold, though none of that is built then.
#[test]
fn a_folded_package_says_the_same_of_itself_as_an_open_one() {
    let (mut tc, ids) = objects_model(2, true);
    let s = tc.session.as_mut().unwrap();
    let mut add = |params| s.execute("uml.package.add", &params).unwrap().value["id"].as_str().unwrap().to_string();
    let outer = add(serde_json::json!({ "name": "Outer" }));
    let inner = add(serde_json::json!({ "name": "Inner", "parent": outer }));
    let [outer, inner] = [outer, inner].map(|id| Uuid::parse(&id).unwrap());
    let store = tc.session.as_ref().unwrap().doc();
    let root = store.uuid(archforge_uml::commands::root_package(store).unwrap()).unwrap();
    let all: Vec<Uuid> = store.alive().filter_map(|o| store.uuid(o).ok()).collect();
    let everything = package_tree(&tc, root, "", &all);
    let holds = |id: Uuid| everything.windows(2).any(|rows| rows[0].id == id && rows[1].depth > rows[0].depth);
    assert_eq!([root, outer, ids["Crowd"], inner].map(holds), [true, true, true, false]);
    assert!(everything.iter().any(|row| row.kind == "profile" && holds(row.id)));
    for open in everything.iter().filter(|row| ["package", "profile"].contains(&row.kind)) {
        let others: Vec<Uuid> = all.iter().copied().filter(|id| *id != open.id).collect();
        let rows = package_tree(&tc, root, "", &others);
        let at = rows.iter().position(|row| row.id == open.id).unwrap();
        assert_eq!(rows[at], archforge_shell_api::notation_ui::Row { expanded: false, ..open.clone() });
        assert_eq!(rows[at].expandable, holds(open.id), "{}", open.label);
        assert!(rows.get(at + 1).is_none_or(|next| next.depth <= open.depth), "{}", open.label);
    }
}

/// The labels of `rows` of `kind`, in their order.
fn labels_of(rows: &[archforge_shell_api::notation_ui::Row], kind: &str) -> Vec<String> {
    rows.iter().filter(|r| r.kind == kind).map(|r| r.label.clone()).collect()
}

/// 64 objects in a package are 64 object rows, one under the package each, though the model also
/// holds a stereotype application, an instance specification with a slot, which is never a row.
#[test]
fn sixty_four_objects_in_a_package_are_sixty_four_rows_and_a_stereotype_application_none() {
    let (tc, ids) = objects_model(64, false);
    let rows = package_tree(&tc, ids["Crowd"], "", &[ids["Crowd"]]);
    let objects = labels_of(&rows, "object");
    assert_eq!(objects.len(), 64);
    assert_eq!(objects.first().map(String::as_str), Some("p00 : Person"));
    assert_eq!(objects.last().map(String::as_str), Some("p63 : Person"));
    assert!(rows.iter().filter(|r| r.kind == "object").all(|r| r.depth == 1 && !r.expandable), "rows of the package, with no slot to open");
    let st = tc.session.as_ref().unwrap().doc();
    let instances = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::INSTANCE_SPECIFICATION)).count();
    assert_eq!(instances, 64 + 5 + 1, "the model holds the application besides the objects");
    let everywhere = package_tree(&tc, ids["Snapshots"], "", &[ids["Snapshots"], ids["Person"]]);
    assert_eq!(labels_of(&everywhere, "object").len(), 5, "Snapshots lists its own five objects and no application");
    // Folded, the package opens onto them.
    let st = tc.session.as_ref().unwrap().doc();
    assert!(UmlUi.has_children(st, st.by_uuid(ids["Crowd"]).unwrap()));
}

/// An object's row says its header: its name then its classifiers, `don : Person`, `jim : Person,
/// Employee`; anonymous, `: Person`; anonymous and unclassified, `:`; named and unclassified, its
/// name alone. Its row comes after its package's classifiers and generalization sets.
#[test]
fn an_object_row_says_its_header_after_its_packages_classifiers_and_sets() {
    let (tc, ids) = objects_model(0, false);
    let rows = package_tree(&tc, ids["Snapshots"], "", &[ids["Snapshots"]]);
    assert_eq!(labels_of(&rows, "object"), ["don : Person", ": Person", "jim : Person, Employee", ":", "bare"]);
    let kinds: Vec<&str> = rows.iter().skip(1).map(|r| r.kind).collect();
    let first_object = kinds.iter().position(|k| *k == "object").unwrap();
    assert!(kinds[..first_object].contains(&"class") && kinds[..first_object].contains(&"generalization-set"), "{kinds:?}");
    assert!(kinds[first_object..].iter().all(|k| *k == "object"), "the objects come last: {kinds:?}");
}

/// An object with slots opens onto them, one row each under it, its feature then its values as a
/// card writes them, `name = "Don"`; folded, it builds none. An object without slots does not open.
#[test]
fn an_open_object_lists_its_slots_under_it() {
    let (tc, ids) = objects_model(0, true);
    let folded = package_tree(&tc, ids["Snapshots"], "", &[ids["Snapshots"]]);
    let don = folded.iter().find(|r| r.label == "don : Person").unwrap();
    assert!(don.expandable && !don.expanded, "don opens");
    assert!(labels_of(&folded, "slot").is_empty(), "folded, no slot shows");
    assert!(folded.iter().filter(|r| r.kind == "object" && r.label != "don : Person").all(|r| !r.expandable), "the others hold no slot");
    let open = package_tree(&tc, ids["Snapshots"], "", &[ids["Snapshots"], ids["don"]]);
    let at = open.iter().position(|r| r.label == "don : Person").unwrap();
    let under: Vec<(&str, &str, u8)> = open[at + 1..at + 3].iter().map(|r| (r.kind, r.label.as_str(), r.depth)).collect();
    assert_eq!(under, [("slot", "name = \"Don\"", 2), ("slot", "age = 30", 2)]);
    assert_eq!(open[at + 3].label, ": Person", "then the next object");
    let st = tc.session.as_ref().unwrap().doc();
    let don = st.by_uuid(ids["don"]).unwrap();
    assert!(UmlUi.has_children(st, don) && UmlUi.foldable(st, st.by_uuid(ids["Snapshots"]).unwrap()).contains(&don));
    // A slot sits under its object, in its package.
    let slot = archforge_uml::objects::slots(st, don)[0];
    assert_eq!(UmlUi.parents(st, slot), vec![don, st.by_uuid(ids["Snapshots"]).unwrap(), archforge_uml::commands::root_package(st).unwrap()]);
}

/// The filter matches an object's whole row, so `p42` finds `p42 : Person` and the package path
/// above it, and nothing else; a slot's text finds its object's row too. Revealing an object opens
/// its package path, and `+` beside it adds into its package.
#[test]
fn the_filter_finds_an_object_by_its_header_and_opens_its_package_path() {
    let (tc, ids) = objects_model(60, true);
    let st = tc.session.as_ref().unwrap().doc();
    let root = archforge_uml::commands::root_package(st).unwrap();
    let root_id = st.uuid(root).unwrap();
    let rows = package_tree(&tc, root_id, "p42", &[]);
    let shown: Vec<(&str, &str)> = rows.iter().map(|r| (r.kind, r.label.as_str())).collect();
    assert_eq!(shown, [("package", "Commerce platform"), ("package", "Crowd"), ("object", "p42 : Person")]);
    assert!(rows[..2].iter().all(|r| r.expanded), "its path is open");
    let rows = package_tree(&tc, root_id, "\"Don\"", &[]);
    let shown: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(shown, ["Commerce platform", "Snapshots", "don : Person", "name = \"Don\""], "a slot's text finds it under its object");
    let p42 = st.by_uuid(ids["p42"]).unwrap();
    assert_eq!(UmlUi.parents(st, p42), vec![st.by_uuid(ids["Crowd"]).unwrap(), root], "revealed, its package path opens");
    let offers: Vec<&str> = UmlUi.offers(st, Some(p42)).iter().map(|o| o.key).collect();
    assert_eq!(offers, ["class", "interface", "enumeration", "data-type", "primitive-type", "actor", "object", "package"], "+ adds into its package");
}

/// The search lists each object by its header, as its row says it, `don : Person`, `: Person`,
/// `:` and `bare`, with the object's icon, its kind then its package, `Object · Snapshots`; a
/// stereotype application, an instance specification too, never (AR-936).
#[test]
fn the_search_lists_each_object_by_its_header_and_never_an_application() {
    let (tc, ids) = objects_model(2, false);
    let st = tc.session.as_ref().unwrap().doc();
    for (key, header, package) in [
        ("don", "don : Person", "Snapshots"),
        ("someone", ": Person", "Snapshots"),
        ("jim", "jim : Person, Employee", "Snapshots"),
        ("nothing", ":", "Snapshots"),
        ("bare", "bare", "Snapshots"),
        ("p01", "p01 : Person", "Crowd"),
    ] {
        let e = UmlUi.entry(st, st.by_uuid(ids[key]).unwrap()).unwrap_or_else(|| panic!("the search lists {header}"));
        assert_eq!((e.label.as_str(), e.detail.text().as_str()), (header, format!("Object · {package}").as_str()));
        assert!(*e.icon == crate::ux::icons::OBJECT, "{header} has the object's icon");
    }
    let instances: Vec<archforge_mof::Obj> = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::INSTANCE_SPECIFICATION)).collect();
    assert_eq!(instances.len(), 5 + 2 + 1, "the model holds the application besides the objects");
    let listed = instances.iter().filter(|o| UmlUi.entry(st, **o).is_some()).count();
    assert_eq!(listed, 5 + 2, "every object is listed, the application never");
}

/// New ▸ Object on a package, and `+` with something of the package selected, each add an
/// anonymous, unclassified object there as one undo step, its name opened for typing in Models;
/// renamed in place, it takes the name, and an empty one keeps it anonymous.
#[test]
fn new_object_adds_an_anonymous_unclassified_object_named_in_place() {
    use archforge_shell_api::cx::Request;
    let (mut tc, ids) = objects_model(0, false);
    let st = tc.session.as_ref().unwrap().doc();
    let crowd = st.by_uuid(ids["Crowd"]).unwrap();
    let inside = UmlUi.inside(st, crowd).unwrap();
    assert_eq!(inside.kinds.last().map(|(k, w, _)| (*k, w.as_str())), Some(("object", "Object")), "New ▸ offers Object last");
    let before = revision(&tc);
    let made = tc.cx(|cx| UmlUi.add_inside(cx, "object", crowd)).unwrap().unwrap();
    assert_eq!(revision(&tc), before + 1, "one step");
    let st = tc.session.as_ref().unwrap().doc();
    let o = st.by_uuid(made).unwrap();
    assert!(archforge_uml::objects::is_object(st, o) && archforge_uml::objects::header(st, o) == ":", "anonymous and unclassified");
    assert_eq!(UmlUi.rename(st, o), Some(("uml.object.rename", "object")), "renamed in place by its own command");
    assert!(tc.requests.iter().any(|r| matches!(r, Request::NameInModels(id, name) if *id == made && name.is_empty())), "{:?}", tc.requests);
    // `+` beside an object adds another into the same package.
    let added = tc.cx(|cx| UmlUi.add(cx, "object", Some(o))).unwrap().unwrap();
    let st = tc.session.as_ref().unwrap().doc();
    assert_eq!(archforge_uml::commands::package_of(st, st.by_uuid(added.id).unwrap()), Some(crowd));
    assert!(added.parents.contains(&ids["Crowd"]), "its package opens");
    run(&mut tc, "uml.object.rename", serde_json::json!({ "object": made.to_string(), "name": "kim" })).unwrap();
    assert!(tc.cx(|cx| !archforge_shell_api::panels::refuse_empty_name_cx(cx, "uml.object.rename", "")), "an empty name is an anonymous one");
}

/// An object's Properties: its kind line names its package, its title is its header, and its name
/// field holds its own name; renamed there, emptied to anonymous, given a classifier from the
/// model's and one taken away, and moved to another package, each one undo step. A slot's Properties
/// are its object's. In light and dark.
#[test]
fn an_objects_properties_rename_reclassify_and_move_it_one_undo_step_each() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (tc, ids) = objects_model(0, true);
        let mut h = properties(tc, theme, egui::vec2(900.0, 700.0));
        select(h.state_mut(), &ids["don"].to_string());
        h.run();
        let words = {
            let st = h.state().session.as_ref().unwrap().doc();
            UmlUi.words(st, st.by_uuid(ids["don"]).unwrap()).unwrap()
        };
        assert_eq!(
            (words.kind.as_str(), words.name.as_str(), words.word.as_str()),
            ("Object · in package Snapshots · model", "don : Person", "Object")
        );
        assert!(painted(&h).iter().any(|t| t == "don"), "{theme:?}: the field holds its name, not its header");
        assert!(painted(&h).iter().any(|t| t == "Classifiers · 1") && painted(&h).iter().any(|t| t == "Person · Class"), "{:?}", painted(&h));
        let header = |h: &Harness<'static, TestContext>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::objects::header(st, st.by_uuid(ids["don"]).unwrap())
        };
        let one_step = |h: &mut Harness<'static, TestContext>, before: &str, after: &str| {
            assert_eq!(header(h), after, "{theme:?}");
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.run();
            assert_eq!(header(h), before, "{theme:?}: one undo step");
            h.state_mut().session.as_mut().unwrap().redo().unwrap();
            h.run();
        };
        // Renamed, then emptied: anonymous.
        retype(&mut h, "workspace.properties.name", "donald");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        one_step(&mut h, "don : Person", "donald : Person");
        retype(&mut h, "workspace.properties.name", "");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(h.state().panels.notice, None, "{theme:?}: an empty name is no refusal");
        one_step(&mut h, "donald : Person", ": Person");
        // A classifier added from the model's, after those it has.
        let at = rect_of(&h, crate::uml_objects::CLASSIFIER_ADD_ID).center();
        click(&mut h, at);
        let choices: Vec<String> = h
            .state()
            .registry
            .entries()
            .iter()
            .filter(|e| e.id.starts_with(&format!("{}.", crate::uml_objects::CLASSIFIER_ADD_ID)))
            .map(|e| e.id.clone())
            .collect();
        // The model's classifiers it does not have, the built-in types the model uses among them,
        // never a stereotype or UML's own metaclass Class.
        let offered: Vec<String> = {
            let st = h.state().session.as_ref().unwrap().doc();
            crate::uml_objects::classifier_choices(st, st.by_uuid(ids["don"]).unwrap()).into_iter().map(|(_, l, _)| l).collect()
        };
        assert_eq!(offered, ["Employee", "Integer", "String"], "{theme:?}");
        assert_eq!(choices.len(), offered.len(), "{theme:?}: a row each");
        let at = offered.iter().position(|l| l == "Employee").unwrap();
        let employee = rect_of(&h, &format!("{}.{at}", crate::uml_objects::CLASSIFIER_ADD_ID)).center();
        click(&mut h, employee);
        one_step(&mut h, ": Person", ": Person, Employee");
        // Person taken away from its row.
        let remove = rect_of(&h, &format!("{}.{}.remove", crate::uml_objects::CLASSIFIER_ROW_ID, ids["Person"])).center();
        click(&mut h, remove);
        one_step(&mut h, ": Person, Employee", ": Employee");
        // Moved to Crowd.
        let at = rect_of(&h, crate::uml_objects::PACKAGE_ID).center();
        click(&mut h, at);
        let crowd = text_boxes(&h).into_iter().find(|(t, _)| t.ends_with("Crowd")).unwrap().1.center();
        let before = revision(h.state());
        click(&mut h, crowd);
        let st = h.state().session.as_ref().unwrap().doc();
        let don = st.by_uuid(ids["don"]).unwrap();
        assert_eq!(archforge_uml::commands::package_of(st, don), st.by_uuid(ids["Crowd"]), "{theme:?}: moved");
        assert_eq!(revision(h.state()), before + 1, "{theme:?}: in one step");
        assert_eq!(UmlUi.words(st, don).unwrap().kind, "Object · in package Crowd · model");
        // A slot shows its object's panel.
        let slot = archforge_uml::objects::slots(st, don)[0];
        let slot_id = st.uuid(slot).unwrap();
        assert_eq!(UmlUi.heading(st, slot).as_deref(), Some("Object"));
        assert_eq!(UmlUi.words(st, slot).unwrap().name, "name = \"Don\"");
        select(h.state_mut(), &slot_id.to_string());
        h.run();
        assert!(self::ids(&h).contains(&crate::uml_objects::PACKAGE_ID.to_string()), "{theme:?}: its object's panel");
        // An unclassified object says how to classify it.
        select(h.state_mut(), &ids["nothing"].to_string());
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Classifiers · 0"), "{theme:?}");
        assert!(painted(&h).iter().any(|t| t.starts_with("None yet. Add the classifiers")), "{theme:?}: {:?}", painted(&h));
    }
}

/// An object's Value (AR-926), between its Classifiers and its Slots: typed and entered it is the
/// object's specification, one undo step, read back into the field; a value none of its classifiers
/// reads is refused under the field, which keeps the text, and nothing changes; emptied, it is
/// cleared; Escape gives the typing up; and a value typed and left by moving the selection is
/// written. In light and dark.
#[test]
fn an_objects_value_is_typed_in_its_properties_and_refused_under_its_field() {
    for theme in [Appearance::Light, Appearance::Dark] {
        let (mut tc, ids) = objects_model(0, true);
        let integer = named(&tc, archforge_uml::PRIMITIVE_TYPE, "Integer");
        let snapshots = ids["Snapshots"].to_string();
        let made = run(&mut tc, "uml.object.add", serde_json::json!({ "package": snapshots, "name": "n", "classifiers": [integer.to_string()] }));
        let n = Uuid::parse(made.unwrap()["id"].as_str().unwrap()).unwrap();
        let mut h = properties(tc, theme, egui::vec2(900.0, 900.0));
        select(h.state_mut(), &n.to_string());
        h.run();
        let value = |h: &Harness<'static, TestContext>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::objects::specification(st, st.by_uuid(n).unwrap()).map(|v| archforge_uml::values::text(st, v))
        };
        let order = self::ids(&h);
        let at = |id: &str| order.iter().position(|e| e == id).unwrap_or_else(|| panic!("{theme:?}: no {id}"));
        assert!(
            at(&format!("{}.{integer}.remove", crate::uml_objects::CLASSIFIER_ROW_ID)) < at(crate::uml_objects::VALUE_ID),
            "after the classifiers"
        );
        assert!(painted(&h).iter().any(|t| t == "No value"), "{theme:?}: its hint while it has none");
        let before = revision(h.state());
        retype(&mut h, crate::uml_objects::VALUE_ID, "abc");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((value(&h), revision(h.state())), (None, before), "{theme:?}: refused, nothing changes");
        assert!(painted(&h).iter().any(|t| t == "abc is no value of Integer."), "{theme:?}: {:?}", painted(&h));
        assert!(self::ids(&h).contains(&format!("{}.refusal", crate::uml_objects::VALUE_ID)), "{theme:?}: said under the field");
        retype(&mut h, crate::uml_objects::VALUE_ID, "42");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((value(&h).as_deref(), revision(h.state())), (Some("42"), before + 1), "{theme:?}: one step");
        assert!(!self::ids(&h).contains(&format!("{}.refusal", crate::uml_objects::VALUE_ID)), "{theme:?}: the refusal goes");
        assert!(painted(&h).iter().any(|t| t == "42"), "{theme:?}: read back into the field");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(value(&h), None, "{theme:?}: undone");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        retype(&mut h, crate::uml_objects::VALUE_ID, "7");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(value(&h).as_deref(), Some("42"), "{theme:?}: Escape gives it up");
        assert!(uml(h.state()).object_value.is_none(), "{theme:?}");
        retype(&mut h, crate::uml_objects::VALUE_ID, "");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(value(&h), None, "{theme:?}: emptied, cleared");
        retype(&mut h, crate::uml_objects::VALUE_ID, "9");
        select(h.state_mut(), &ids["don"].to_string());
        h.run();
        assert_eq!(value(&h).as_deref(), Some("9"), "{theme:?}: written as the selection moved on");
    }
}

/// Deleting an object says what goes with it, its slots counted, `2 slots go with it.`; an
/// anonymous one is named by its header; a slot is not deleted on its own, and Models says why.
#[test]
fn deleting_an_object_says_its_slots_go_with_it() {
    let (mut tc, ids) = objects_model(0, true);
    let s = tc.session.as_mut().unwrap();
    assert_eq!(goes_with(s, ids["don"]), ["2 slots go with it."]);
    assert!(goes_with(s, ids["jim"]).is_empty(), "jim holds no slot");
    let st = s.doc();
    let of = |key: &str| st.by_uuid(ids[key]).unwrap();
    assert_eq!(archforge_shell_api::notation_ui::label(UIS, st, of("someone")), ": Person");
    assert_eq!(archforge_shell_api::notation_ui::label(UIS, st, of("nothing")), ":");
    let slot = archforge_uml::objects::slots(st, of("don"))[0];
    assert_eq!(UmlUi.remove_refusal(UIS, st, slot).as_deref(), Some("A slot goes with its object, or when its attribute is cleared."));
    assert_eq!(UmlUi.remove_refusal(UIS, st, of("don")), None, "an object is removed");
    let one = |n| archforge_shell_api::i18n::trn("{n} slot goes with it.", "{n} slots go with it.", n);
    assert_eq!(one(1), "1 slot goes with it.");
    set_language("de");
    assert_eq!(one(1), "1 Slot geht mit.");
    assert_eq!(one(2), "2 Slots gehen mit.");
    set_language("en");
}

/// Deleting an object says the links at it go with it, counted, a link from it to itself once, `2
/// links go with it.`; a link is no instance of its association (AR-964). Deleting a link says
/// nothing more, its slots going with it unsaid, and nothing keeps it (AR-968).
#[test]
fn deleting_an_object_says_its_links_go_with_it_and_a_link_goes_unsaid() {
    let (mut tc, ids) = links_model();
    let s = tc.session.as_mut().unwrap();
    assert_eq!(goes_with(s, ids["don"]), ["3 links go with it."], "jim's, its own and the walk");
    assert_eq!(goes_with(s, ids["jim"]), ["2 links go with it."]);
    assert!(goes_with(s, ids["bare"]).is_empty(), "bare has no link");
    assert!(goes_with(s, ids["don-jim"]).is_empty(), "a link's slots go unsaid");
    let st = s.doc();
    let of = |key: &str| st.by_uuid(ids[key]).unwrap();
    assert_eq!(UmlUi.remove_refusal(UIS, st, of("don-jim")), None, "a link is removed");
    assert!(archforge_uml::objects::instances_of(st, of("parenthood")).is_empty(), "a link is no instance an association lists");
    let one = |n| archforge_shell_api::i18n::trn("{n} link goes with it.", "{n} links go with it.", n);
    set_language("de");
    assert_eq!(one(1), "1 Link geht mit.");
    assert_eq!(one(2), "2 Links gehen mit.");
    set_language("en");
}

/// A value that names an object reads by that object in Models, where its text finds it, in its own
/// Properties and on the card: by its name, or its header when it has none, and by its new name once
/// it is renamed (AR-955).
#[test]
fn a_value_naming_an_object_reads_by_that_object_everywhere() {
    let (mut tc, ids) = objects_model(0, false);
    let s = tc.session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e:?}"));
    let id = |key: &str| ids[key].to_string();
    run("uml.attribute.add", serde_json::json!({ "class": id("Person"), "name": "boss", "type": id("Person") }));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let d =
        run("diagram.add", serde_json::json!({ "kind": kind, "element": id("Snapshots"), "name": "D" })).value["id"].as_str().unwrap().to_string();
    for (object, boss) in [("don", "jim"), ("jim", "someone")] {
        run("diagram.place", serde_json::json!({ "diagram": d, "element": id(object), "x": 0, "y": 0 }));
        run("uml.slot.set", serde_json::json!({ "object": id(object), "feature": "boss", "values": [id(boss)] }));
    }
    for (boss, rename) in [("jim", None), ("James", Some("James"))] {
        if let Some(name) = rename {
            tc.session.as_mut().unwrap().execute("uml.object.rename", &serde_json::json!({ "object": id("jim"), "name": name })).unwrap();
        }
        let st = tc.session.as_ref().unwrap().doc();
        for (object, text) in [("don", format!("boss = {boss}")), ("jim", "boss = : Person".to_string())] {
            let o = st.by_uuid(ids[object]).unwrap();
            assert_eq!(UmlUi.words(st, archforge_uml::objects::slots(st, o)[0]).unwrap().name, text);
            assert_eq!(labels_of(&package_tree(&tc, ids["Snapshots"], &text, &[]), "slot"), [text.as_str()], "found by its text");
            let card = archforge_uml::figures::card(st, o, st.by_uuid(Uuid::parse(&d).unwrap()).unwrap()).unwrap();
            let rows: Vec<String> = card.compartments.into_iter().flatten().map(|r| r.text).collect();
            assert!(rows.iter().any(|r| r.trim_start_matches('^') == text), "{rows:?}");
        }
    }
}

/// Deleting an object says the values that name it, which go with it, counted and named by their
/// slots; deleting a package says those naming the objects it takes along, and a package that hands
/// its objects up says none (AR-955).
#[test]
fn deleting_an_object_says_the_values_naming_it_go_with_it() {
    let (mut tc, ids) = objects_model(1, false);
    let s = tc.session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e:?}"));
    let id = |key: &str| ids[key].to_string();
    for (name, multiplicity) in [("boss", "1"), ("friends", "*")] {
        run("uml.attribute.add", serde_json::json!({ "class": id("Person"), "name": name, "type": id("Person"), "multiplicity": multiplicity }));
    }
    for (object, feature, values) in [("don", "boss", ["jim"]), ("someone", "friends", ["p00"]), ("don", "friends", ["p00"])] {
        run("uml.slot.set", serde_json::json!({ "object": id(object), "feature": feature, "values": values }));
    }
    assert_eq!(goes_with(s, ids["jim"]), ["1 value goes with it: don.boss."]);
    assert_eq!(goes_with(s, ids["p00"]), ["2 values go with it: : Person.friends, don.friends."]);
    assert!(goes_with(s, ids["Crowd"]).is_empty(), "a nested package hands p00 up");
    set_language("de");
    assert_eq!(goes_with(s, ids["jim"]), ["1 Wert geht mit: don.boss."]);
    assert_eq!(goes_with(s, ids["p00"]), ["2 Werte gehen mit: : Person.friends, don.friends."]);
    set_language("en");
    let st = s.doc();
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let rows = archforge_mof::rows::snapshot(st, &tables, &junctions).unwrap();
    let mut st = archforge_notations::NOTATIONS.store(Box::new(|| Uuid::v7(1_761_670_800_000, [0xee; 10]))).unwrap();
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let crowd = st.by_uuid(ids["Crowd"]).unwrap();
    let (holder, prop) = st.container(crowd).unwrap().unwrap();
    st.remove_value(holder, prop, &archforge_mof::Value::Ref(crowd)).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(crowd)).unwrap();
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    let mut beside = archforge_notations::NOTATIONS.session_from_rows(&rows, Box::new(|| Uuid::v7(1_761_670_800_000, [0xef; 10]))).unwrap();
    assert_eq!(goes_with(&mut beside, ids["Crowd"]), ["2 values go with it: : Person.friends, don.friends."]);
}

/// Two objects without a name whose slots lose a value are said by their headers, never by an id.
#[test]
fn deleting_an_object_names_the_slots_of_objects_without_a_name_by_their_headers() {
    let (mut tc, ids) = objects_model(1, false);
    let s = tc.session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e:?}")).value;
    let [person, snapshots, someone] = ["Person", "Snapshots", "someone"].map(|key| ids[key].to_string());
    run("uml.attribute.add", serde_json::json!({ "class": person, "name": "boss", "type": person }));
    let other = run("uml.object.add", serde_json::json!({ "package": snapshots, "classifiers": [person] }))["id"].as_str().unwrap().to_string();
    for object in [someone, other] {
        run("uml.slot.set", serde_json::json!({ "object": object, "feature": "boss", "values": ["jim"] }));
    }
    assert_eq!(goes_with(s, ids["jim"]), ["2 values go with it: : Person.boss, : Person.boss."]);
}

// Links in Models (AR-968).

/// [`objects_model`] with two objects in Crowd, then the class Dog and the object rex : Dog in
/// Snapshots; the association parenthood from Person, role father, to Person, role son; the 3-ary
/// association walk among Person, Person and Dog; and the links don —father/son— jim, don
/// —father/son— don and walk(don, jim, rex) in Snapshots, and p00 —father/son— p01 in Crowd. Gives
/// the context and the ids by name, each link's by its ends, `don-jim`, `don-don`, `walk` and
/// `p00-p01`.
fn links_model() -> (TestContext, std::collections::BTreeMap<String, Uuid>) {
    let (mut tc, mut ids) = objects_model(2, false);
    let s = tc.session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| {
        let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e:?}"));
        Uuid::parse(out.value["id"].as_str().unwrap()).unwrap()
    };
    let (snapshots, person) = (ids["Snapshots"].to_string(), ids["Person"].to_string());
    let dog = run("uml.class.add", serde_json::json!({ "package": snapshots, "name": "Dog" })).to_string();
    let rex = run("uml.object.add", serde_json::json!({ "package": snapshots, "name": "rex", "classifiers": [dog] }));
    let parenthood = run("uml.association.add", serde_json::json!({ "from": person, "to": person, "name": "parenthood" }));
    run("uml.association.set-end", serde_json::json!({ "association": parenthood.to_string(), "end": 0, "role": "father" }));
    run("uml.association.set-end", serde_json::json!({ "association": parenthood.to_string(), "end": 1, "role": "son" }));
    let walk = run("uml.association.add-nary", serde_json::json!({ "classes": [person, person, dog], "name": "walk" }));
    ids.insert("rex".into(), rex);
    ids.insert("parenthood".into(), parenthood);
    for (key, association, ends) in [
        ("don-jim", parenthood, ["don", "jim"].as_slice()),
        ("don-don", parenthood, &["don", "don"]),
        ("walk", walk, &["don", "jim", "rex"]),
        ("p00-p01", parenthood, &["p00", "p01"]),
    ] {
        let ends: Vec<String> = ends.iter().map(|e| ids[*e].to_string()).collect();
        let made = run("uml.link.add", serde_json::json!({ "association": association.to_string(), "ends": ends }));
        ids.insert(key.into(), made);
    }
    (tc, ids)
}

/// A package's links are rows of the package after its objects, in its order, each by its ends:
/// `don —father/son— jim`, a link to itself naming its object twice, and a 3-ary one its
/// association's name with its objects, `walk(don, jim, rex)`; each with the link's icon, opening
/// onto nothing and dragged nowhere. A link sits in its own package's rows alone, and a package
/// holding only links opens onto them. The stereotype application on Person, an instance
/// specification too, is never a row.
#[test]
fn links_are_rows_of_their_package_after_its_objects_each_by_its_ends() {
    let (mut tc, ids) = links_model();
    let rows = package_tree(&tc, ids["Snapshots"], "", &[ids["Snapshots"]]);
    assert_eq!(labels_of(&rows, "object"), ["don : Person", ": Person", "jim : Person, Employee", ":", "bare", "rex : Dog"]);
    assert_eq!(labels_of(&rows, "link"), ["don —father/son— jim", "don —father/son— don", "walk(don, jim, rex)"]);
    let kinds: Vec<&str> = rows.iter().map(|r| r.kind).collect();
    let first_link = kinds.iter().position(|k| *k == "link").unwrap();
    assert!(kinds[..first_link].contains(&"object") && kinds[first_link..].iter().all(|k| *k == "link"), "the links come last: {kinds:?}");
    let links: Vec<&archforge_shell_api::notation_ui::Row> = rows.iter().filter(|r| r.kind == "link").collect();
    assert!(links.iter().all(|r| r.depth == 1 && !r.expandable && !r.draggable && *r.icon == crate::ux::icons::LINK), "plain rows of the package");
    assert_eq!(links.iter().map(|r| r.id).collect::<Vec<_>>(), [ids["don-jim"], ids["don-don"], ids["walk"]], "in the package's order");
    let crowd = package_tree(&tc, ids["Crowd"], "", &[ids["Crowd"]]);
    assert_eq!(labels_of(&crowd, "link"), ["p00 —father/son— p01"], "Crowd lists its own link alone");
    // No row for the application: every row's element is a package, a classifier, a member, a
    // set, an object or a link.
    let st = tc.session.as_ref().unwrap().doc();
    let instances = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::INSTANCE_SPECIFICATION)).count();
    assert_eq!(instances, 6 + 2 + 4 + 1, "the model holds the application besides the objects and links");
    let root = st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap();
    let all = package_tree(&tc, root, "", &[root, ids["Snapshots"], ids["Crowd"]]);
    let instance_rows = all.iter().filter(|r| st.class_of(r.obj).ok() == Some(archforge_uml::INSTANCE_SPECIFICATION)).count();
    assert_eq!(instance_rows, 6 + 2 + 4, "a row for each object and link, none for the application");
    // A package holding only a link opens onto it.
    let only = run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Only links" })).unwrap()["id"].as_str().unwrap().to_string();
    let ends = [ids["p00"].to_string(), ids["p01"].to_string()];
    run(&mut tc, "uml.link.add", serde_json::json!({ "association": ids["parenthood"].to_string(), "ends": ends, "package": only })).unwrap();
    let only = Uuid::parse(&only).unwrap();
    let st = tc.session.as_ref().unwrap().doc();
    assert!(UmlUi.has_children(st, st.by_uuid(only).unwrap()));
    let folded = package_tree(&tc, only, "", &[]);
    assert!(folded[0].expandable && !folded[0].expanded && folded.len() == 1, "it opens, folded until opened");
    assert_eq!(labels_of(&package_tree(&tc, only, "", &[only]), "link"), ["p00 —father/son— p01"]);
}

/// The filter matches a link's whole row: a role finds every link that plays it, with the package
/// path above each, and a link's own text finds it alone. Revealing a link opens its package path,
/// and `+` beside it adds into its package.
#[test]
fn the_filter_finds_a_link_by_its_text_and_reveals_its_package_path() {
    let (tc, ids) = links_model();
    let st = tc.session.as_ref().unwrap().doc();
    let root = archforge_uml::commands::root_package(st).unwrap();
    let root_id = st.uuid(root).unwrap();
    let shown =
        |filter: &str| -> Vec<(&'static str, String)> { package_tree(&tc, root_id, filter, &[]).into_iter().map(|r| (r.kind, r.label)).collect() };
    let row = |kind: &'static str, label: &str| (kind, label.to_string());
    assert_eq!(
        shown("father"),
        [
            row("package", "Commerce platform"),
            row("package", "Snapshots"),
            row("link", "don —father/son— jim"),
            row("link", "don —father/son— don"),
            row("package", "Crowd"),
            row("link", "p00 —father/son— p01"),
        ]
    );
    assert_eq!(shown("son— don"), [row("package", "Commerce platform"), row("package", "Snapshots"), row("link", "don —father/son— don")]);
    assert_eq!(
        shown("WALK("),
        [row("package", "Commerce platform"), row("package", "Snapshots"), row("link", "walk(don, jim, rex)")],
        "whatever the case"
    );
    let link = st.by_uuid(ids["p00-p01"]).unwrap();
    assert_eq!(UmlUi.parents(st, link), vec![st.by_uuid(ids["Crowd"]).unwrap(), root], "revealed, its package path opens");
    let offers: Vec<&str> = UmlUi.offers(st, Some(link)).iter().map(|o| o.key).collect();
    assert_eq!(offers, ["class", "interface", "enumeration", "data-type", "primitive-type", "actor", "object", "package"], "+ adds into its package");
}

/// A link selected is named by its ends, under its kind line, `Link of parenthood · in package
/// Snapshots · model`, and a sentence that asks about it says the same; it has no name, so it never
/// renames in place.
#[test]
fn a_link_selected_is_named_by_its_ends_and_never_renames() {
    let (tc, ids) = links_model();
    let st = tc.session.as_ref().unwrap().doc();
    for (key, package, text) in [("don-jim", "Snapshots", "don —father/son— jim"), ("p00-p01", "Crowd", "p00 —father/son— p01")] {
        let link = st.by_uuid(ids[key]).unwrap();
        let words = UmlUi.words(st, link).unwrap();
        let kind = format!("Link of parenthood · in package {package} · model");
        assert_eq!((words.kind.as_str(), words.word.as_str(), words.name.as_str()), (kind.as_str(), "Link", text));
        assert_eq!((words.this.as_str(), words.on_this.as_str()), ("This link", "On this link · {n}"));
        assert_eq!(archforge_shell_api::notation_ui::label(UIS, st, link), text, "the delete dialog names it so");
        assert_eq!(UmlUi.rename(st, link), None, "no name to rename");
    }
    set_language("de");
    let words = UmlUi.words(st, st.by_uuid(ids["walk"]).unwrap()).unwrap();
    assert_eq!((words.kind.as_str(), words.name.as_str()), ("Link von walk · im Paket Snapshots · Modell", "walk(don, jim, rex)"));
    set_language("en");
}

/// Adding a link adds its row, as one undo step: undone, the row goes, and redone, it comes back.
#[test]
fn undoing_a_link_add_takes_its_row_away_and_redo_brings_it_back() {
    let (mut tc, ids) = links_model();
    let links = |tc: &TestContext| labels_of(&package_tree(tc, ids["Snapshots"], "", &[ids["Snapshots"]]), "link");
    let ends = [ids["jim"].to_string(), ids["don"].to_string()];
    run(&mut tc, "uml.link.add", serde_json::json!({ "association": ids["parenthood"].to_string(), "ends": ends })).unwrap();
    let all = ["don —father/son— jim", "don —father/son— don", "walk(don, jim, rex)", "jim —father/son— don"];
    assert_eq!(links(&tc), all);
    tc.session.as_mut().unwrap().undo().unwrap();
    assert_eq!(links(&tc), all[..3]);
    tc.session.as_mut().unwrap().redo().unwrap();
    assert_eq!(links(&tc), all);
}

/// The search lists each link by its ends, as its row says it, `don —father/son— jim` and
/// `walk(don, jim, rex)`, with the link's icon, its kind then its package, `Link · Snapshots`; the
/// stereotype application never. Chosen, a link brings into view the object its first end names,
/// on a diagram that shows that object (AR-934).
#[test]
fn the_search_lists_each_link_by_its_ends_and_shows_its_first_object() {
    let (tc, ids) = links_model();
    let st = tc.session.as_ref().unwrap().doc();
    let of = |key: &str| st.by_uuid(ids[key]).unwrap();
    for (key, text, package, first) in [
        ("don-jim", "don —father/son— jim", "Snapshots", "don"),
        ("don-don", "don —father/son— don", "Snapshots", "don"),
        ("walk", "walk(don, jim, rex)", "Snapshots", "don"),
        ("p00-p01", "p00 —father/son— p01", "Crowd", "p00"),
    ] {
        let e = UmlUi.entry(st, of(key)).unwrap_or_else(|| panic!("the search lists {text}"));
        assert_eq!((e.label.as_str(), e.detail.text().as_str()), (text, format!("Link · {package}").as_str()));
        assert!(*e.icon == crate::ux::icons::LINK, "{text} has the link's icon");
        assert_eq!(UmlUi.shown(st, of(key)), Some(of(first)), "{text} shows {first}");
    }
    let instances: Vec<archforge_mof::Obj> = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::INSTANCE_SPECIFICATION)).collect();
    assert_eq!(instances.len(), 6 + 2 + 4 + 1, "the model holds the application besides the objects and links");
    let listed = instances.iter().filter(|o| UmlUi.entry(st, **o).is_some()).count();
    assert_eq!(listed, 6 + 2 + 4, "every object and link is listed, the application never");
}

/// A link whose first end a merge emptied, chosen in the search, brings into view the object the
/// next end names, so that it is still found on a diagram (AR-946).
#[test]
fn a_link_whose_first_end_names_no_object_shows_its_next_ends_object() {
    let (mut tc, ids) = links_model();
    let link = ids["don-jim"];
    slots::filed(&mut tc, 7, |st| {
        let first = archforge_uml::links::end_slots(st, st.by_uuid(link).unwrap())[0].unwrap();
        for v in st.list(first, archforge_uml::slot::VALUE).unwrap() {
            st.destroy(v.as_ref().unwrap()).unwrap();
        }
    });
    let st = tc.session.as_ref().unwrap().doc();
    assert_eq!(UmlUi.shown(st, st.by_uuid(link).unwrap()), st.by_uuid(ids["jim"]), "jim, at its second end");
}

// A classifier's instances in its Properties (AR-970).

/// The Instances section of the selected classifier alone, drawn as its Properties draw it, at the
/// window's right from the top: a class's whole panel says Models ▸ New inside, which the harness's
/// faces cannot draw. The offscreen screens draw the whole panel.
fn instances_alone(tc: TestContext, theme: Appearance, size: egui::Vec2) -> Harness<'static, TestContext> {
    let mut h = testing::harness(tc, "en", theme == Appearance::Dark, size, |cx, ui, p| {
        let full = ui.max_rect();
        let r = egui::Rect::from_min_max(egui::pos2(full.right() - PANEL_WIDTH, full.top()), full.max);
        let selected = cx.session.as_ref().and_then(|s| s.view().selection.first().copied().filter(|o| s.doc().is_alive(*o)));
        let classifier = selected.filter(|o| cx.session.as_ref().is_some_and(|s| s.doc().class_of(*o).is_ok_and(archforge_uml::is_classifier)));
        if let Some(c) = classifier {
            crate::uml_objects::instances_section(cx, ui, p, r, 0.0, c);
        }
    })
    .unwrap();
    h.run();
    h
}

/// The rows of a classifier's Instances the last frame drew, by the objects' ids, top to bottom.
fn instance_rows(h: &Harness<'static, TestContext>) -> Vec<Uuid> {
    let stem = format!("{}.", crate::uml_objects::INSTANCE_ROW_ID);
    let mut rows: Vec<(f32, Uuid)> =
        h.state().registry.entries().iter().filter_map(|e| Some((e.rect[1], Uuid::parse(e.id.strip_prefix(&stem)?)?))).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, id)| id).collect()
}

/// Person's Instances read `Instances · 5`: the objects it classifies itself, jim among them as a
/// Person and an Employee, by package in Models' order, then in each package's order, each row its
/// header; those of Crowd, another package than Person's, say `Crowd` after it on their row. A
/// click on a row selects the object and opens its package's rows in Models. In light and dark.
#[test]
fn a_classifiers_instances_list_its_objects_and_a_click_selects_one() {
    use archforge_shell_api::cx::Request;
    for theme in [Appearance::Light, Appearance::Dark] {
        let (tc, ids) = objects_model(2, false);
        let mut h = instances_alone(tc, theme, egui::vec2(900.0, 1200.0));
        select(h.state_mut(), &ids["Person"].to_string());
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Instances · 5"), "{theme:?}: {:?}", painted(&h));
        let expected: Vec<Uuid> = ["don", "someone", "jim", "p00", "p01"].iter().map(|k| ids[*k]).collect();
        assert_eq!(instance_rows(&h), expected, "{theme:?}");
        let boxes = text_boxes(&h);
        let at = |text: &str| boxes.iter().filter(|(t, _)| t == text).map(|(_, r)| *r).collect::<Vec<_>>();
        for header in ["don : Person", ": Person", "jim : Person, Employee", "p00 : Person", "p01 : Person"] {
            assert_eq!(at(header).len(), 1, "{theme:?}: {header}");
        }
        let crowd = at("Crowd");
        assert_eq!(crowd.len(), 2, "{theme:?}: Crowd after each of its two objects alone");
        let p00 = at("p00 : Person")[0];
        assert!(crowd[0].left() > p00.right() && (crowd[0].center().y - p00.center().y).abs() < 1.0, "{theme:?}: on p00's row, after it");
        let jim = rect_of(&h, &format!("{}.{}", crate::uml_objects::INSTANCE_ROW_ID, ids["jim"])).center();
        h.state_mut().requests.clear();
        click(&mut h, jim);
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(h.state().session.as_ref().unwrap().view().selection, vec![st.by_uuid(ids["jim"]).unwrap()], "{theme:?}");
        let opened = h.state().requests.iter().any(|r| matches!(r, Request::ExpandRows(rows) if rows.contains(&ids["Snapshots"])));
        assert!(opened, "{theme:?}: its package opens in Models: {:?}", h.state().requests);
    }
}

/// An object of another package whose header is wider than most of the row, but fits beside its
/// short package's name, shows whole, never cut short, `Crowd` after it on its row: the header is
/// cut only where the path needs the room.
#[test]
fn a_long_header_beside_a_short_package_shows_whole() {
    /// The galleys painted whose text starts with `stem`: their box and whether they were cut.
    fn cut(h: &Harness<'static, TestContext>, stem: &str) -> Vec<(egui::Rect, bool)> {
        fn walk(s: &egui::Shape, stem: &str, out: &mut Vec<(egui::Rect, bool)>) {
            match s {
                egui::Shape::Text(t) if t.galley.text().starts_with(stem) => {
                    out.push((egui::Rect::from_min_size(t.pos, t.galley.size()), t.galley.elided));
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, stem, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        h.output().shapes.iter().for_each(|c| walk(&c.shape, stem, &mut out));
        out
    }
    let name = "loyalbuyer24";
    let (mut tc, ids) = objects_model(1, false);
    {
        let s = tc.session.as_mut().unwrap();
        let p00 = ids["p00"].to_string();
        s.execute("uml.object.rename", &serde_json::json!({ "object": p00, "name": name })).unwrap();
    }
    let mut h = instances_alone(tc, Appearance::Light, egui::vec2(900.0, 1200.0));
    select(h.state_mut(), &ids["Person"].to_string());
    h.run();
    let shown = cut(&h, name);
    let [(at, elided)] = shown.as_slice() else { panic!("one header row: {shown:?}") };
    assert!(!elided, "the header shows whole beside Crowd: {at:?}");
    let room = PANEL_WIDTH - 2.0 * 16.0 - 44.0;
    assert!(at.width() > room * 0.6, "wider than the 60 % it once kept: {at:?}");
    let crowd = text_boxes(&h).into_iter().find(|(t, r)| t == "Crowd" && (r.center().y - at.center().y).abs() < 1.0);
    assert!(crowd.is_some_and(|(_, r)| r.left() > at.right()), "Crowd after it on its row");
}

/// A classifier's Instances follow its objects: Employee's lists jim; jim reclassified as Person
/// alone, it lists none and says so; undone, jim again; an object of Employee added in Crowd, two.
/// An association class and a nested class list theirs as any classifier does.
#[test]
fn a_classifiers_instances_grow_and_shrink_with_its_objects_and_undo() {
    let (tc, ids) = objects_model(0, false);
    let mut h = instances_alone(tc, Appearance::Light, egui::vec2(900.0, 1200.0));
    select(h.state_mut(), &ids["Employee"].to_string());
    h.run();
    let shows = |h: &Harness<'static, TestContext>, text: &str| painted(h).iter().any(|t| t == text);
    assert!(shows(&h, "Instances · 1") && instance_rows(&h) == [ids["jim"]], "{:?}", painted(&h));
    let execute = |h: &mut Harness<'static, TestContext>, cmd: &str, p: serde_json::Value| {
        let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd}: {e:?}"));
        h.run();
        out.value["id"].as_str().and_then(Uuid::parse)
    };
    let (person, employee) = (ids["Person"].to_string(), ids["Employee"].to_string());
    execute(&mut h, "uml.object.set", serde_json::json!({ "object": ids["jim"].to_string(), "classifiers": [person] }));
    assert!(shows(&h, "Instances · 0") && !painted(&h).iter().any(|t| t.starts_with("jim")), "{:?}", painted(&h));
    assert!(shows(&h, "No object is an instance of Employee."), "{:?}", painted(&h));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert!(shows(&h, "Instances · 1") && instance_rows(&h) == [ids["jim"]]);
    let crowd = ids["Crowd"].to_string();
    let kim = execute(&mut h, "uml.object.add", serde_json::json!({ "package": crowd, "name": "kim", "classifiers": [employee] })).unwrap();
    select(h.state_mut(), &ids["Employee"].to_string());
    h.run();
    assert!(shows(&h, "Instances · 2") && instance_rows(&h) == [ids["jim"], kim], "{:?}", painted(&h));
    // An association class and a nested class, each with an object.
    let snapshots = ids["Snapshots"].to_string();
    let line = execute(&mut h, "uml.association-class.add", serde_json::json!({ "from": person, "to": employee, "name": "Line" })).unwrap();
    let nested = execute(&mut h, "uml.nested.add", serde_json::json!({ "owner": person, "name": "Address" })).unwrap();
    for (classifier, object) in [(line, "l1"), (nested, "home")] {
        let made =
            execute(&mut h, "uml.object.add", serde_json::json!({ "package": snapshots, "name": object, "classifiers": [classifier.to_string()] }));
        select(h.state_mut(), &classifier.to_string());
        h.run();
        assert!(shows(&h, "Instances · 1") && instance_rows(&h) == [made.unwrap()], "{object}: {:?}", painted(&h));
    }
}

/// A classifier no object instantiates says so on a muted line under `Instances · 0`, and the body
/// reaches that line, though it holds no control, so Properties scrolls down to it.
#[test]
fn no_instance_is_said_on_a_line_the_body_reaches() {
    let (mut tc, ids) = objects_model(0, false);
    let order = run(&mut tc, "uml.class.add", serde_json::json!({ "package": ids["Snapshots"].to_string(), "name": "Order" })).unwrap();
    select(&mut tc, order["id"].as_str().unwrap());
    let h = instances_alone(tc, Appearance::Light, egui::vec2(900.0, 700.0));
    let said = text_boxes(&h).into_iter().find(|(t, _)| t == "No object is an instance of Order.").map(|(_, r)| r);
    let said = said.unwrap_or_else(|| panic!("{:?}", painted(&h)));
    assert!(h.state().registry.reach() >= said.bottom(), "the body reaches {said:?}: {}", h.state().registry.reach());
}

/// An association class's Properties end with its Instances, as a class's do.
#[test]
fn an_association_classs_properties_end_with_its_instances() {
    let (mut tc, ids) = objects_model(0, false);
    let (person, employee, snapshots) = (ids["Person"].to_string(), ids["Employee"].to_string(), ids["Snapshots"].to_string());
    let line = run(&mut tc, "uml.association-class.add", serde_json::json!({ "from": person, "to": employee, "name": "Line" })).unwrap();
    let line = line["id"].as_str().unwrap().to_string();
    let l1 = run(&mut tc, "uml.object.add", serde_json::json!({ "package": snapshots, "name": "l1", "classifiers": [line] })).unwrap();
    select(&mut tc, &line);
    let h = properties(tc, Appearance::Light, egui::vec2(900.0, 2000.0));
    assert!(painted(&h).iter().any(|t| t == "Instances · 1") && painted(&h).iter().any(|t| t == "l1 : Line"), "{:?}", painted(&h));
    assert_eq!(instance_rows(&h), [Uuid::parse(l1["id"].as_str().unwrap()).unwrap()]);
    let operations = painted(&h).iter().position(|t| t.starts_with("Operations")).unwrap();
    let instances = painted(&h).iter().position(|t| t == "Instances · 1").unwrap();
    assert!(instances > operations, "after its members");
}

/// Sixty of Person's objects are sixty rows under `Instances · 60`, each a row's height below the
/// last, every one drawn so Properties scrolls to the last as it does for any long section.
#[test]
fn sixty_instances_are_sixty_rows_one_under_another() {
    let (tc, ids) = objects_model(57, false);
    let mut h = instances_alone(tc, Appearance::Light, egui::vec2(900.0, 3200.0));
    select(h.state_mut(), &ids["Person"].to_string());
    h.run();
    assert!(painted(&h).iter().any(|t| t == "Instances · 60"), "{:?}", painted(&h));
    let rows = instance_rows(&h);
    assert_eq!(rows.len(), 60);
    assert_eq!(rows.last(), Some(&ids["p56"]));
    let tops: Vec<f32> = rows.iter().map(|id| rect_of(&h, &format!("{}.{id}", crate::uml_objects::INSTANCE_ROW_ID)).top()).collect();
    assert!(tops.windows(2).all(|w| (w[1] - w[0] - archforge_shell_api::panels::ROW).abs() < 0.5), "{tops:?}");
}

/// Release only (AR-969): how long Models takes to build the rows of one open package holding 500
/// objects, each `pNNN : Person`, against one holding 500 classes, in the same model. Each is timed
/// 9 times, alternating, and given as its median and range; the objects' rows take at most twice
/// the classes'. Run with `cargo test -p archforge-uml-ui --release --lib -- --ignored --nocapture
/// models_rows_of_500`.
#[test]
#[ignore = "run with --release for the numbers"]
fn models_rows_of_500_objects_against_500_classes() {
    let (mut tc, ids) = objects_model(500, false);
    let classes = run(&mut tc, "uml.package.add", serde_json::json!({ "name": "Classes" })).unwrap();
    let classes_id = classes["id"].as_str().unwrap().to_string();
    for i in 0..500 {
        run(&mut tc, "uml.class.add", serde_json::json!({ "package": classes_id, "name": format!("C{i:03}") })).unwrap();
    }
    let classes = Uuid::parse(&classes_id).unwrap();
    let millis = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    let (mut objects, mut kinds) = (Vec::new(), Vec::new());
    for _ in 0..9 {
        for (package, kind, times) in [(ids["Crowd"], "object", &mut objects), (classes, "class", &mut kinds)] {
            let started = std::time::Instant::now();
            let rows = package_tree(&tc, package, "", &[package]);
            times.push(millis(started.elapsed()));
            assert_eq!(rows.iter().filter(|r| r.kind == kind).count(), 500, "{kind}");
        }
    }
    let median = |times: &mut Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[times.len() / 2], times[0], times[times.len() - 1])
    };
    let (o, olow, ohigh) = median(&mut objects);
    let (c, clow, chigh) = median(&mut kinds);
    println!("500 objects: median {o:.3} ms, range {olow:.3} to {ohigh:.3} ms");
    println!("500 classes: median {c:.3} ms, range {clow:.3} to {chigh:.3} ms");
    assert!(o <= 2.0 * c, "500 objects' rows take {o:.3} ms, more than twice 500 classes' {c:.3} ms");
}

/// Release only (AR-968): how long Models takes to build the rows of one open package holding 1,000
/// links, each `pNN —father/son— pMM` between Crowd's 50 objects, against one holding 1,000
/// classes, in the same model. Each is timed 9 times, alternating, and given as its median and
/// range; the links' rows take at most twice the classes'. Run with `cargo test -p
/// archforge-uml-ui --release --lib -- --ignored --nocapture models_rows_of_1000`.
#[test]
#[ignore = "run with --release for the numbers"]
fn models_rows_of_1000_links_against_1000_classes() {
    let (mut tc, ids) = objects_model(50, false);
    let person = ids["Person"].to_string();
    let parenthood = run(&mut tc, "uml.association.add", serde_json::json!({ "from": person, "to": person, "name": "parenthood" })).unwrap();
    let parenthood = parenthood["id"].as_str().unwrap().to_string();
    for (end, role) in [(0, "father"), (1, "son")] {
        run(&mut tc, "uml.association.set-end", serde_json::json!({ "association": parenthood, "end": end, "role": role })).unwrap();
    }
    let package = |tc: &mut TestContext, name: &str| {
        let made = run(tc, "uml.package.add", serde_json::json!({ "name": name })).unwrap();
        made["id"].as_str().unwrap().to_string()
    };
    let (links, classes) = (package(&mut tc, "Links"), package(&mut tc, "Classes"));
    for i in 0..1000 {
        let ends = [ids[&format!("p{:02}", i % 50)].to_string(), ids[&format!("p{:02}", (i / 50 + i + 1) % 50)].to_string()];
        run(&mut tc, "uml.link.add", serde_json::json!({ "association": parenthood, "ends": ends, "package": links })).unwrap();
        run(&mut tc, "uml.class.add", serde_json::json!({ "package": classes, "name": format!("C{i:04}") })).unwrap();
    }
    let (links, classes) = (Uuid::parse(&links).unwrap(), Uuid::parse(&classes).unwrap());
    let millis = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    let (mut link_times, mut class_times) = (Vec::new(), Vec::new());
    for _ in 0..9 {
        for (package, kind, times) in [(links, "link", &mut link_times), (classes, "class", &mut class_times)] {
            let started = std::time::Instant::now();
            let rows = package_tree(&tc, package, "", &[package]);
            times.push(millis(started.elapsed()));
            assert_eq!(rows.iter().filter(|r| r.kind == kind).count(), 1000, "{kind}");
        }
    }
    let median = |times: &mut Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[times.len() / 2], times[0], times[times.len() - 1])
    };
    let (l, llow, lhigh) = median(&mut link_times);
    let (c, clow, chigh) = median(&mut class_times);
    println!("1000 links: median {l:.3} ms, range {llow:.3} to {lhigh:.3} ms");
    println!("1000 classes: median {c:.3} ms, range {clow:.3} to {chigh:.3} ms");
    assert!(l <= 2.0 * c, "1,000 links' rows take {l:.3} ms, more than twice 1,000 classes' {c:.3} ms");
}
