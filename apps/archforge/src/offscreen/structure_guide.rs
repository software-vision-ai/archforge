use archforge_mof::Uuid;
use serde_json::{Value, json};

use super::Screen;
use archforge_shell_api::kinds::DiagramKind;
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};
use archforge_ui_egui::testing;
use archforge_uml_ui::snapshot::uml_package_nav;
use archforge_uml_ui::snapshot::uml_state::{menus, uml, uml_mut};
use archforge_uml_ui::snapshot::uml_ui::members_height;
use archforge_uml_ui::snapshot::{uml_convert, uml_imports, uml_nesting, uml_relate, uml_ui};

pub(super) const SCREENS: [Screen; 10] = [
    Screen::GuideStructureOverview,
    Screen::GuideStructureOwner,
    Screen::GuideDefaultReplacement,
    Screen::GuideDefaultMissing,
    Screen::GuideDependencySupplier,
    Screen::GuideConversionReview,
    Screen::GuideImportVisibility,
    Screen::GuideMergeFindings,
    Screen::GuideEffectiveSources,
    Screen::GuideEffectiveStale,
];

const PRICING: &str = "Pricing lookup";

#[derive(Debug, Clone, Copy)]
pub(super) struct Package {
    pub(super) id: Uuid,
    pub(super) diagram: Uuid,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code, reason = "the walkthrough's later sections stage their screens on these ids")]
pub(super) struct Commerce {
    pub(super) root: Uuid,
    pub(super) overview: Uuid,
    pub(super) sales: Package,
    pub(super) shared: Package,
    pub(super) operations: Package,
    pub(super) payments: Package,
    pub(super) customer: Uuid,
    pub(super) order: Uuid,
    pub(super) money: Uuid,
    pub(super) converter: Uuid,
    pub(super) payment: Uuid,
    pub(super) shipment: Uuid,
    pub(super) warehouse: Uuid,
    pub(super) places: Uuid,
}

const ENLARGED: (f64, f64) = (300.0, 220.0);
const COLUMN: f64 = 400.0;
const ROW: f64 = 320.0;

fn run(shell: &mut Shell, command: &str, params: Value) -> Result<Value, String> {
    let session = shell.session.as_mut().ok_or("the guide needs a session")?;
    session.execute(command, &params).map(|out| out.value).map_err(|e| format!("{command}: {e:?}"))
}

fn made(shell: &mut Shell, command: &str, params: Value) -> Result<Uuid, String> {
    let answer = run(shell, command, params)?;
    answer.get("id").and_then(Value::as_str).and_then(Uuid::parse).ok_or_else(|| format!("{command} answered no id"))
}

fn revision(shell: &Shell) -> Result<Value, String> {
    let at = shell.session.as_ref().ok_or("the guide needs a session")?.token();
    Ok(json!({ "history": at.history, "revision": at.revision }))
}

fn card(shell: &Shell, diagram: Uuid, element: Uuid) -> Result<Uuid, String> {
    let store = shell.session.as_ref().ok_or("the guide needs a session")?.doc();
    let (d, e) = (store.by_uuid(diagram).ok_or("the diagram is gone")?, store.by_uuid(element).ok_or("the element is gone")?);
    let n = archforge_diagram::views_of(store, e).2.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d));
    n.and_then(|n| store.uuid(n).ok()).ok_or_else(|| "the element has no card on the diagram".into())
}

fn package(shell: &mut Shell, name: &str, parent: Uuid, on: Uuid, at: (f64, f64, f64, f64)) -> Result<Package, String> {
    let id = made(shell, "uml.package.add", json!({ "name": name, "parent": parent.to_string() }))?;
    let (x, y, width, height) = at;
    run(shell, "diagram.place", json!({ "diagram": on.to_string(), "element": id.to_string(), "x": x, "y": y, "width": width, "height": height }))?;
    let diagram = made(shell, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": id.to_string(), "name": name }))?;
    Ok(Package { id, diagram })
}

fn classifier(
    shell: &mut Shell,
    command: &str,
    package: Uuid,
    name: &str,
    members: &[(&str, &str)],
    on: Uuid,
    at: (f64, f64),
) -> Result<Uuid, String> {
    let id = made(shell, command, json!({ "package": package.to_string(), "name": name }))?;
    let (mut attributes, mut operations) = (0, 0);
    for (member, ty) in members {
        if let Some(op) = member.strip_suffix("()") {
            run(shell, "uml.operation.add", json!({ "class": id.to_string(), "name": op, "returns": ty }))?;
            operations += 1;
        } else {
            run(shell, "uml.attribute.add", json!({ "class": id.to_string(), "name": member, "type": ty }))?;
            attributes += 1;
        }
    }
    let height = members_height(attributes, operations);
    let width = archforge_uml::CLASS_SIZE.0;
    run(
        shell,
        "diagram.place",
        json!({ "diagram": on.to_string(), "element": id.to_string(), "x": at.0, "y": at.1, "width": width, "height": height }),
    )?;
    Ok(id)
}

pub(super) fn base(shell: &mut Shell) -> Result<Commerce, String> {
    testing::adopt_project(shell);
    let root = made(shell, "uml.model.root", json!({}))?;
    let store = shell.session.as_ref().ok_or("the guide needs a session")?.doc();
    let named = store.by_uuid(root).map(|r| archforge_core::name_of(store, r));
    if named.as_deref() != Some("Commerce platform") {
        return Err(format!("the guide's root package is {named:?}, not Commerce platform"));
    }
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Commerce platform" });
    let overview = made(shell, "diagram.add", p)?;
    let (w, h) = ENLARGED;
    let sales = package(shell, "Sales", root, overview, (0.0, 0.0, w, h))?;
    let shared = package(shell, "Shared", root, overview, (COLUMN, 0.0, w, h))?;
    let operations = package(shell, "Operations", root, overview, (2.0 * COLUMN, 0.0, w, h))?;
    let money =
        classifier(shell, "uml.data-type.add", shared.id, "Money", &[("amount", "Real"), ("currency", "String")], shared.diagram, (0.0, 0.0))?;
    let money_type = money.to_string();
    let converter = classifier(shell, "uml.class.add", shared.id, "CurrencyConverter", &[("convert()", &money_type)], shared.diagram, (COLUMN, 0.0))?;
    let customer = classifier(shell, "uml.class.add", sales.id, "Customer", &[("name", "String")], sales.diagram, (0.0, 0.0))?;
    let order_members = [("number", "Integer"), ("total", money_type.as_str())];
    let order = classifier(shell, "uml.class.add", sales.id, "Order", &order_members, sales.diagram, (COLUMN, 0.0))?;
    let places = made(shell, "uml.association.add", json!({ "from": customer.to_string(), "to": order.to_string(), "name": "places" }))?;
    run(shell, "uml.association.set-end", json!({ "association": places.to_string(), "end": 0, "multiplicity": "1" }))?;
    let far = json!({ "association": places.to_string(), "end": 1, "role": "orders", "multiplicity": "*", "navigable": true });
    run(shell, "uml.association.set-end", far)?;
    run(shell, "diagram.connect-all", json!({ "diagram": sales.diagram.to_string() }))?;
    let edge = {
        let store = shell.session.as_ref().ok_or("the guide needs a session")?.doc();
        let line = store.by_uuid(places).and_then(|l| archforge_diagram::views_of(store, l).1.first().copied());
        line.and_then(|e| store.uuid(e).ok()).ok_or("places has no line on Sales's diagram")?
    };
    run(shell, "diagram.label", json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
    let (pw, ph) = archforge_uml::PACKAGE_SIZE;
    let payments = package(shell, "Payments", sales.id, sales.diagram, (2.0 * COLUMN, 0.0, pw, ph))?;
    let payment = classifier(shell, "uml.class.add", payments.id, "Payment", &[("amount", &money_type)], payments.diagram, (0.0, 0.0))?;
    let shipment = classifier(shell, "uml.class.add", operations.id, "Shipment", &[("trackingCode", "String")], operations.diagram, (0.0, 0.0))?;
    let warehouse = classifier(shell, "uml.class.add", operations.id, "Warehouse", &[("name", "String")], operations.diagram, (COLUMN, 0.0))?;
    let (order_height, customer_height) = (members_height(2, 0), members_height(1, 0));
    let place = |e: Uuid, x: f64, y: f64, (width, height): (f64, f64)| json!({ "diagram": overview.to_string(), "element": e.to_string(), "x": x, "y": y, "width": width, "height": height });
    let class_width = archforge_uml::CLASS_SIZE.0;
    run(shell, "diagram.place", place(payments.id, 0.0, ROW, ENLARGED))?;
    run(shell, "diagram.place", place(order, COLUMN, ROW, (class_width, order_height)))?;
    let customer_y = ROW + ((order_height - customer_height) / 2.0).round();
    run(shell, "diagram.place", place(customer, 2.0 * COLUMN, customer_y, (class_width, customer_height)))?;
    run(shell, "diagram.connect-all", json!({ "diagram": overview.to_string() }))?;
    run(shell, "uml.classifier.set-owner", json!({ "classifier": customer.to_string(), "owner": shared.id.to_string() }))?;
    run(shell, "view.select", json!({ "ids": [] }))?;
    archforge_ui_egui::canvas::open(shell, overview);
    Ok(Commerce { root, overview, sales, shared, operations, payments, customer, order, money, converter, payment, shipment, warehouse, places })
}

fn gone_in(shell: &mut Shell, c: &Commerce) -> Result<Uuid, String> {
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": c.sales.id.to_string(), "name": "Sales overview" });
    let second = made(shell, "diagram.add", p)?;
    let place = |e: Uuid, x: f64, (width, height): (f64, f64)| json!({ "diagram": second.to_string(), "element": e.to_string(), "x": x, "y": 0.0, "width": width, "height": height });
    run(shell, "diagram.place", place(c.order, 0.0, (archforge_uml::CLASS_SIZE.0, members_height(2, 0))))?;
    run(shell, "diagram.place", place(c.payments.id, COLUMN, archforge_uml::PACKAGE_SIZE))?;
    let p = json!({ "package": c.sales.id.to_string(), "diagram": second.to_string(), "expected_revision": revision(shell)? });
    run(shell, "uml.package.default.set", p)?;
    super::guide_view(shell, &[c.sales.id, c.operations.id, c.payments.id, c.customer], 0.6)?;
    testing::cx(shell, |cx| uml_package_nav::enter(cx, c.sales.id, 0.0));
    testing::cx(shell, |cx| uml_package_nav::enter(cx, c.payments.id, 0.0));
    Ok(second)
}

fn pricing(shell: &mut Shell, c: &Commerce) -> Result<Uuid, String> {
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.relation = uml_relate::Relate::Dependency;
    }
    let (from, to) = (card(shell, c.overview, c.order)?, card(shell, c.overview, c.shared.id)?);
    let d = shell.session.as_ref().and_then(|s| s.doc().by_uuid(c.overview)).ok_or("the overview is gone")?;
    let kind: &dyn DiagramKind = &uml_ui::UmlKind;
    testing::cx(shell, |cx| kind.connect(cx, "relationship", d, from, to));
    let session = shell.session.as_ref().ok_or("the guide needs a session")?;
    let selected = session.view().selection.first().and_then(|o| session.doc().uuid(*o).ok());
    let dependency = selected.ok_or_else(|| format!("no dependency was drawn: {:?}", shell.canvas.notice))?;
    run(shell, "uml.relationship.rename", json!({ "relationship": dependency.to_string(), "name": PRICING }))?;
    shell.state.show_panel(Panel::Properties);
    Ok(dependency)
}

fn onto_sales(shell: &mut Shell, c: &Commerce) -> Result<Uuid, String> {
    let dependency = pricing(shell, c)?;
    let to = card(shell, c.overview, c.sales.id)?;
    let at = shell.session.as_ref().ok_or("the guide needs a session")?.token();
    testing::cx(shell, |cx| uml_relate::reconnect(cx, dependency, true, to, at));
    match shell.canvas.notice.clone() {
        Some(refused) => Err(format!("the end did not move to Sales: {refused}")),
        None => Ok(dependency),
    }
}

fn imported(shell: &mut Shell, c: &Commerce) -> Result<Uuid, String> {
    let dependency = onto_sales(shell, c)?;
    let mut p = json!({ "relationship": dependency.to_string(), "target_kind": "package_import", "visibility": "public" });
    p["token"] = run(shell, "uml.relationship.convert.preview", p.clone())?["token"].clone();
    let import = made(shell, "uml.relationship.convert.apply", p)?;
    let session = shell.session.as_mut().ok_or("the guide needs a session")?;
    session.undo().and_then(|_| session.redo()).map_err(|e| format!("Undo and Redo: {e:?}"))?;
    session.doc().by_uuid(import).filter(|i| session.doc().is_alive(*i)).ok_or("Redo did not make the import again")?;
    let p = json!({ "classifier": c.converter.to_string(), "visibility": "private", "expected_revision": revision(shell)? });
    run(shell, "uml.classifier.set", p)?;
    Ok(import)
}

fn merged(shell: &mut Shell, c: &Commerce) -> Result<(), String> {
    let import = imported(shell, c)?;
    let p = json!({ "relationship": import.to_string(), "visibility": "private", "expected_revision": revision(shell)? });
    run(shell, "uml.package-import.set", p)?;
    let members = [("address", "String"), ("name", "")];
    classifier(shell, "uml.class.add", c.operations.id, "Customer", &members, c.operations.diagram, (0.0, ROW))?;
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.relation = uml_relate::Relate::PackageMerge;
    }
    let (from, to) = (card(shell, c.overview, c.operations.id)?, card(shell, c.overview, c.shared.id)?);
    let d = shell.session.as_ref().and_then(|s| s.doc().by_uuid(c.overview)).ok_or("the overview is gone")?;
    let kind: &dyn DiagramKind = &uml_ui::UmlKind;
    testing::cx(shell, |cx| kind.connect(cx, "relationship", d, from, to));
    match shell.canvas.notice.clone() {
        Some(refused) => Err(format!("no merge was drawn: {refused}")),
        None => Ok(()),
    }
}

pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let c = base(shell)?;
    match screen {
        Screen::GuideStructureOverview => {
            shell.explorer.expanded.extend([c.root, c.sales.id, c.shared.id, c.operations.id]);
            shell.state.panel_collapsed = true;
            shell.canvas.fit_pending = true;
        }
        Screen::GuideStructureOwner => {
            run(shell, "uml.classifier.set-owner", json!({ "classifier": c.customer.to_string(), "owner": c.sales.id.to_string() }))?;
            let node = card(shell, c.overview, c.customer)?;
            let store = shell.session.as_ref().ok_or("the guide needs a session")?.doc();
            let at = archforge_diagram::grid::bounds_of(store, store.by_uuid(node).ok_or("Customer's card is gone")?);
            let (dx, dy) = (COLUMN + 30.0 - at.x, 40.0 - at.y);
            run(shell, "diagram.move", json!({ "nodes": [node.to_string()], "dx": dx, "dy": dy }))?;
            run(shell, "view.select", json!({ "ids": [c.customer.to_string()] }))?;
            shell.explorer.expanded.extend([c.root, c.sales.id, c.shared.id]);
            shell.state.show_panel(Panel::Properties);
            super::open_list(shell, menus::CLASS_OWNER);
            let store = shell.session.as_ref().ok_or("the guide needs a session")?.doc();
            let customer = store.by_uuid(c.customer).ok_or("Customer is gone")?;
            let shared = uml_nesting::owner_rows(store, customer).iter().position(|r| r.id == c.shared.id).ok_or("Shared is no owner to choose")?;
            shell.panels.menu_reached = Some((uml_nesting::OWNER_ID.to_string(), shared));
            super::guide_view(shell, &[c.sales.id, c.shared.id, c.order], 0.8)?;
        }
        Screen::GuideDefaultReplacement => {
            let second = gone_in(shell, &c)?;
            shell.state.show_explorer(Explorer::Diagrams);
            archforge_ui_egui::diagram_delete::open(shell, second);
            shell.diagrams.delete.as_mut().ok_or("the default-deletion dialog did not open")?.replacement = Some(c.sales.diagram);
        }
        Screen::GuideDefaultMissing => {
            let second = gone_in(shell, &c)?;
            shell.state.show_explorer(Explorer::Diagrams);
            let replacement = c.sales.diagram.to_string();
            let p = json!({ "diagram": second.to_string(), "replacement_diagram": replacement, "expected_revision": revision(shell)? });
            run(shell, "diagram.remove", p)?;
        }
        Screen::GuideDependencySupplier => {
            pricing(shell, &c)?;
            let from = card(shell, c.overview, c.payments.id)?;
            let d = shell.session.as_ref().and_then(|s| s.doc().by_uuid(c.overview)).ok_or("the overview is gone")?;
            let kind: &dyn DiagramKind = &uml_ui::UmlKind;
            let (x, y) = (ENLARGED.0 / 2.0, ROW + ENLARGED.1 + 60.0);
            testing::cx(shell, |cx| kind.connect_to_new(cx, "relationship", d, from, x, y));
            let open = uml(testing::notation_states_of(shell)).is_some_and(|u| u.supplier.is_some());
            open.then_some(()).ok_or_else(|| format!("no supplier is asked for: {:?}", shell.canvas.notice))?;
            shell.canvas.fit_pending = false;
            shell.canvas.zoom = 0.62;
            shell.canvas.pan = egui::vec2(14.0, 90.0);
        }
        Screen::GuideConversionReview => {
            onto_sales(shell, &c)?;
            super::guide_view(shell, &[c.sales.id, c.shared.id, c.operations.id, c.payments.id, c.customer], 0.6)?;
        }
        Screen::GuideImportVisibility => {
            let import = imported(shell, &c)?;
            run(shell, "view.select", json!({ "ids": [import.to_string()] }))?;
            shell.explorer.expanded.extend([c.root, c.sales.id, c.shared.id]);
            shell.state.show_panel(Panel::Properties);
            shell.panels.menu = Some(menus::IMPORT_VISIBILITY);
            shell.panels.menu_reached = Some((format!("{}.visibility", uml_imports::ID), 1));
            super::guide_view(shell, &[c.sales.id, c.shared.id], 0.85)?;
        }
        Screen::GuideMergeFindings => {
            merged(shell, &c)?;
            shell.explorer.expanded.extend([c.root, c.shared.id, c.operations.id]);
            shell.state.show_panel(Panel::Properties);
            super::guide_view(shell, &[c.shared.id, c.operations.id], 0.8)?;
        }
        Screen::GuideEffectiveSources | Screen::GuideEffectiveStale => {
            merged(shell, &c)?;
            run(shell, "view.select", json!({ "ids": [] }))?;
            testing::cx(shell, |cx| uml_package_nav::enter(cx, c.operations.id, 0.0));
            shell.explorer.expanded.extend([c.root, c.shared.id, c.operations.id]);
            shell.state.explorer_collapsed = screen == Screen::GuideEffectiveSources;
            shell.state.show_panel(Panel::Properties);
        }
        _ => return Err(format!("{screen:?} is no screen of the structure guide")),
    }
    Ok(())
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    if matches!(screen, Screen::GuideEffectiveSources | Screen::GuideEffectiveStale) {
        return sources_followed(h, screen == Screen::GuideEffectiveStale);
    }
    if screen == Screen::GuideConversionReview {
        super::versions::click(h, uml_convert::OPEN_ID)?;
        let review = uml_mut(testing::notation_states(h.state_mut())).and_then(|u| u.convert.as_mut()).ok_or("Change kind opened no review")?;
        (review.target, review.visibility) = (Some(1), Some(0));
        h.event(egui::Event::PointerGone);
        h.run();
        return Ok(());
    }
    if screen != Screen::GuideDefaultMissing {
        return Ok(());
    }
    for _ in 0..45 {
        h.step();
    }
    let canvas = h.state().widgets().iter().find(|w| w.id == "workspace.canvas").map(|w| w.rect).ok_or("no canvas was drawn")?;
    h.event(egui::Event::PointerMoved(egui::pos2((canvas[0] + canvas[2]) / 2.0, (canvas[1] + canvas[3]) / 2.0)));
    let inside = h.state().canvas.active;
    for _ in 0..40 {
        h.event(egui::Event::Zoom(0.8));
        h.step();
        if h.state().canvas.active != inside {
            break;
        }
    }
    h.event(egui::Event::PointerGone);
    h.run();
    if h.state().canvas.active == inside { Err("zooming out did not leave Payments".into()) } else { Ok(()) }
}

fn sources_followed(h: &mut egui_kittest::Harness<'static, Shell>, held: bool) -> Result<(), String> {
    super::versions::click(h, "workspace.canvas.effective.toggle")?;
    super::effective_drawn(h)?;
    super::effective_selected(h, "Customer")?;
    let theirs = super::class_in(h.state(), "Shared", "Customer")?;
    super::versions::click(h, &format!("workspace.canvas.effective.source.{theirs}.open"))?;
    for _ in 0..3 {
        h.run();
    }
    let overview = h.state().session.as_ref().ok_or("the guide needs a session")?.view().selection.clone();
    let shared = h.state().session.as_ref().and_then(|s| s.doc().by_uuid(theirs));
    if overview != shared.into_iter().collect::<Vec<_>>() {
        return Err("Open editable source did not select Shared's Customer".into());
    }
    if held {
        super::effective_held(h.state_mut())?;
    }
    testing::run(h.state_mut(), "uml.attribute.add", json!({ "class": theirs.to_string(), "name": "phone" }))?;
    h.run();
    super::versions::click(h, "workspace.canvas.effective.return")?;
    h.event(egui::Event::PointerGone);
    h.run();
    if held {
        return super::effective_refreshing(h);
    }
    super::effective_answered(h)?;
    for _ in 0..3 {
        h.run();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use archforge_shell_api::effective::Showing;
    use archforge_ui_egui::theme::ThemeKind;
    use archforge_uml::effective::{EffectiveResult, ResultContext};
    use archforge_uml::merge::types::ResultType;
    use egui_kittest::kittest::Queryable;

    fn painted(h: &egui_kittest::Harness<'static, Shell>) -> Vec<String> {
        fn walk(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
        out
    }

    #[test]
    fn every_structure_guide_screen_shows_what_it_is_for_in_both_appearances() {
        for screen in SCREENS {
            for theme in [ThemeKind::Light, ThemeKind::Dark] {
                let mut h = super::super::drawn(1440.0, 900.0, 1.0, theme, screen).unwrap_or_else(|e| panic!("{screen:?} in {theme:?}: {e}"));
                let s = h.state();
                let store = s.session.as_ref().expect("a session").doc();
                let named = |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).expect(name);
                let diagram = |name: &str| {
                    let named = |o: &archforge_mof::Obj| {
                        store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM) && archforge_core::name_of(store, *o) == name
                    };
                    store.alive().find(named).and_then(|d| store.uuid(d).ok())
                };
                let ends_of = |r: archforge_mof::Obj| {
                    let (from, to) = archforge_uml::figures::ends(store, r)?;
                    Some((archforge_core::name_of(store, from), archforge_core::name_of(store, to)))
                };
                let ends = |name: &str| ends_of(named(name));
                let selected = s.session.as_ref().map(|session| session.view().selection.clone()).unwrap_or_default();
                let package = |name: &str| {
                    let named = |o: &archforge_mof::Obj| {
                        store.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(store, *o) == name
                    };
                    store.alive().find(named).expect(name)
                };
                let members = |name: &str| {
                    let m = archforge_uml::imports::members(store, package(name), &mut archforge_uml::limits::Budget::new()).expect(name);
                    let names = |c: &archforge_uml::imports::Candidate| c.names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
                    (m.admitted.iter().flat_map(names).collect::<Vec<_>>(), m.visible_members().flat_map(names).collect::<Vec<_>>())
                };
                let effective = |name: &str| {
                    let session = s.session.as_ref().expect("a session");
                    let project = archforge_uml::commands::model(store).ok().and_then(|m| store.uuid(m).ok()).expect("the model's root");
                    let package = store.uuid(package(name)).expect(name);
                    let ctx = ResultContext { project, inspected: session.token().into(), package };
                    let mut budget = archforge_uml::limits::Budget::new();
                    archforge_uml::effective::resolve(store, &ctx, &archforge_uml::limits::Limits::DESIGN, &mut budget).expect(name)
                };
                let the_import = || {
                    let mut imports = store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_uml::PACKAGE_IMPORT));
                    let import = imports.next().expect("an import");
                    assert!(imports.next().is_none(), "{screen:?} in {theme:?}: one import");
                    import
                };
                let visibility = |o| archforge_uml::package_relationships::visibility_of(store, o);
                let private = Some(archforge_uml::VisibilityKind::Private);
                let customer = named("Customer");
                let owner = archforge_uml::nesting::home_package(store, customer).map(|p| archforge_core::name_of(store, p));
                let said = |label: &str| h.query_all_by_label(label).next().is_some();
                let painted = painted(&h);
                let shows = |text: &str| painted.iter().any(|p| p.lines().any(|line| line == text));
                let preview = |package: &str| said(&format!("Diagram preview of {package}, owned by Commerce platform › {package}"));
                let payments = said("Diagram preview of Payments, owned by Commerce platform › Sales › Payments");
                let elsewhere =
                    [Screen::GuideDefaultReplacement, Screen::GuideMergeFindings, Screen::GuideEffectiveSources, Screen::GuideEffectiveStale];
                if !elsewhere.contains(&screen) {
                    assert!(said("Owner: Commerce platform › Sales"), "{screen:?} in {theme:?}: Payments's card names its owner, Sales");
                    assert!(preview("Sales"), "{screen:?} in {theme:?}: Sales's card shows its default, Sales");
                }
                match screen {
                    Screen::GuideStructureOverview => {
                        assert_eq!(owner.as_deref(), Some("Shared"), "{theme:?}: Customer is Shared's");
                        assert!(preview("Shared") && preview("Operations") && payments, "{theme:?}: every card shows its preview");
                        assert!(s.state.panel_collapsed, "{theme:?}: Properties folded away");
                    }
                    Screen::GuideDefaultReplacement => {
                        assert_eq!(s.canvas.active, diagram("Payments"), "{theme:?}: inside Payments");
                        assert!(said("Delete Sales overview?") && said("Replacement: Sales"), "{theme:?}: the dialog, Sales chosen");
                        let line = "Sales becomes the default diagram of Sales. Sales overview will be deleted.";
                        assert!(said(line), "{theme:?}: Sales chosen to take Sales overview's place");
                    }
                    Screen::GuideDefaultMissing => {
                        assert_eq!(diagram("Sales overview"), None, "{theme:?}: Sales overview deleted");
                        assert_eq!(s.canvas.active, diagram("Commerce platform"), "{theme:?}: back on the overview, past it");
                    }
                    Screen::GuideDependencySupplier => {
                        assert_eq!(ends(PRICING).as_ref().map(|(a, b)| (a.as_str(), b.as_str())), Some(("Order", "Shared")), "{theme:?}");
                        let selected = s.session.as_ref().map(|session| session.view().selection.clone());
                        assert_eq!(selected, Some(vec![named(PRICING)]), "{theme:?}: Pricing lookup selected");
                        let (client, supplier) =
                            ("Client: Class · Commerce platform › Sales › Order", "Supplier: Package · Commerce platform › Shared");
                        assert!(said(client) && said(supplier), "{theme:?}: Properties names its client and supplier by kind and path");
                        assert!(uml(testing::notation_states_of(s)).is_some_and(|u| u.supplier.is_some()), "{theme:?}: the chooser is open");
                        assert!(said("In Commerce platform"), "{theme:?}: the chooser reads where the supplier goes");
                        let rows = ["Create supplier", "In Commerce platform", "Class", "Package"];
                        assert!(rows.into_iter().all(shows), "{theme:?}: it asks where and what, {rows:?}");
                    }
                    Screen::GuideConversionReview => {
                        assert_eq!(ends(PRICING).as_ref().map(|(a, b)| (a.as_str(), b.as_str())), Some(("Sales", "Shared")), "{theme:?}");
                        assert!(uml(testing::notation_states_of(s)).is_some_and(|u| u.convert.is_some()), "{theme:?}: the review is open");
                        let review = [
                            "Dependency → Package import",
                            "Public",
                            "The members of Shared become available in Sales.",
                            "Name: Pricing lookup",
                            "The original's line is kept with its layout.",
                            "Label removed: Pricing lookup",
                        ];
                        for line in review {
                            assert!(shows(line), "{theme:?}: the review says {line:?}");
                        }
                    }
                    Screen::GuideImportVisibility => {
                        let import = the_import();
                        assert_eq!(selected, vec![import], "{theme:?}: the import selected");
                        assert_eq!(ends_of(import).as_ref().map(|(a, b)| (a.as_str(), b.as_str())), Some(("Sales", "Shared")), "{theme:?}");
                        assert_eq!(visibility(import), Some(archforge_uml::VisibilityKind::Public), "{theme:?}: a public import");
                        assert_eq!(archforge_uml::commands::packaged_visibility(store, named("CurrencyConverter")), private, "{theme:?}");
                        let (admitted, passed) = members("Sales");
                        for (name, is) in [("Money", true), ("Customer", true), ("CurrencyConverter", false)] {
                            assert_eq!(admitted.iter().any(|m| m == name), is, "{theme:?}: {name} in Sales: {admitted:?}");
                            assert_eq!(passed.iter().any(|m| m == name), is, "{theme:?}: {name} passed on by Sales: {passed:?}");
                        }
                        assert!(shows("«import»"), "{theme:?}: the line says «import»");
                        assert_eq!(s.panels.menu, Some(menus::IMPORT_VISIBILITY), "{theme:?}: the Visibility menu is open");
                        assert!(["Visibility", "Public", "Private"].into_iter().all(shows), "{theme:?}: it offers Public and Private");
                        let ends = ["Importing package", "Package · Sales", "Imported package", "Package · Shared"];
                        assert!(ends.into_iter().all(shows), "{theme:?}: Properties names the two packages");
                    }
                    Screen::GuideMergeFindings => {
                        let import = the_import();
                        assert_eq!(visibility(import), private, "{theme:?}: a package access");
                        let (admitted, passed) = members("Sales");
                        assert!(["Money", "Customer"].iter().all(|m| admitted.iter().any(|a| a == m)), "{theme:?}: {admitted:?}");
                        assert!(["Money", "Customer"].iter().all(|m| !passed.iter().any(|a| a == m)), "{theme:?}: {passed:?}");
                        assert!(shows("«access»") && shows("«merge»"), "{theme:?}: the lines say «access» and «merge»");
                        let merge = *selected.first().expect("a selection");
                        assert_eq!(store.class_of(merge).ok(), Some(archforge_uml::PACKAGE_MERGE), "{theme:?}: the merge selected");
                        assert_eq!(ends_of(merge).as_ref().map(|(a, b)| (a.as_str(), b.as_str())), Some(("Operations", "Shared")), "{theme:?}");
                        let (admitted, _) = members("Operations");
                        let customers = admitted.iter().filter(|m| *m == "Customer").count();
                        assert!(admitted.iter().any(|m| m == "Money"), "{theme:?}: Money in Operations: {admitted:?}");
                        assert_eq!(customers, 1, "{theme:?}: one Customer in Operations: {admitted:?}");
                        let said_lines = ["Receiving package", "Package · Operations", "Merged package", "Package · Shared", "Validation"];
                        assert!(said_lines.into_iter().all(shows), "{theme:?}: Properties names the two packages");
                        assert!(shows("Not fully verified: 2 merge rule findings."), "{theme:?}: {painted:?}");
                        let found = |rule: &str| painted.iter().any(|p| p.contains(&format!("{rule} could not be checked")));
                        assert!(found("C5") && found("C6"), "{theme:?}: the two findings listed: {painted:?}");
                    }
                    Screen::GuideEffectiveSources | Screen::GuideEffectiveStale => {
                        let stale = screen == Screen::GuideEffectiveStale;
                        let tab = s.canvas.active;
                        assert_eq!(tab, diagram("Operations"), "{screen:?} in {theme:?}: Operations's tab");
                        assert!(s.canvas.inspecting_effective(), "{screen:?} in {theme:?}: its Effective contents show");
                        assert!(shows(" · Effective"), "{screen:?} in {theme:?}: its tab says so after its name");
                        let band = [
                            "Effective contents · Whole package · Read only",
                            "Commerce platform › Operations",
                            "Includes available elements not placed on Operations",
                        ];
                        assert!(band.into_iter().all(shows), "{screen:?} in {theme:?}: the band, {band:?}");
                        assert!(["Local", "Local + Merged", "Merged"].into_iter().all(shows), "{screen:?} in {theme:?}: the origins");
                        assert!(shows("+ address : String") && shows("+ name : Type unresolved"), "{screen:?} in {theme:?}: Customer's rows");
                        assert_eq!(shows("+ phone"), !stale, "{screen:?} in {theme:?}: {painted:?}");
                        let lines = if stale {
                            super::super::effective_refreshing(&h).unwrap_or_else(|e| panic!("{theme:?}: {e}"));
                            [
                                "Refreshing effective contents…",
                                "Updating the whole package. You can continue navigating or leave this view.",
                                "Refreshing · Findings pending",
                                "Select a result to see its sources.",
                                "phone",
                            ]
                            .as_slice()
                        } else {
                            let (scene, key) = match s.canvas.effective.get(&tab.expect("a tab")).map(|v| &v.showing) {
                                Some(Showing::Effective { reading, .. }) => (reading.scene().cloned(), reading.selected().cloned()),
                                _ => (None, None),
                            };
                            let card = scene.zip(key).and_then(|(scene, key)| scene.cards().into_iter().find(|c| c.key == key));
                            assert_eq!(
                                card.map(|c| c.card.title.text().into_owned()),
                                Some("Customer".to_string()),
                                "{theme:?}: the merged Customer selected"
                            );
                            [
                                "Not fully verified · 1 unresolved check",
                                "Effective result · Read only",
                                "Sources · 2",
                                "Commerce platform › Operations › Customer",
                                "This source gives no type",
                                "Commerce platform › Shared › Customer",
                                "This source gives Commerce platform › Types › String",
                                "Unresolved checks · 1",
                            ]
                            .as_slice()
                        };
                        for line in lines {
                            assert!(shows(line), "{screen:?} in {theme:?}: it says {line:?}: {painted:?}");
                        }
                        if !stale {
                            let unsettled = "Type unresolved for Commerce platform › Operations › Customer › name: none in Commerce platform › Operations › Customer; Commerce platform › Types › String in Commerce platform › Shared › Customer";
                            assert!(painted.iter().any(|p| p.replace('\n', " ") == unsettled), "{theme:?}: the band names name's type: {painted:?}");
                            let operations = effective("Operations");
                            let ty =
                                |name: &str| operations.members.iter().find(|m| m.names.first().is_some_and(|n| &**n == name) && m.origins.merged);
                            assert!(matches!(ty("name").and_then(|m| m.ty.as_ref()), Some(ResultType::Unresolved(_))), "{theme:?}: name unresolved");
                            assert!(matches!(ty("phone").and_then(|m| m.ty.as_ref()), Some(ResultType::Absent)), "{theme:?}: phone absent");
                            let origin = |result: &EffectiveResult, name: &str| {
                                result.elements.iter().find(|e| e.names.first().is_some_and(|n| &**n == name)).map(|e| e.origins)
                            };
                            let merged = origin(&operations, "CurrencyConverter").is_some_and(|o| o.merged && !o.local);
                            assert!(merged, "{theme:?}: Operations takes in CurrencyConverter");
                            let sales = effective("Sales");
                            for (name, imported) in [("Order", false), ("Money", true), ("Customer", true)] {
                                assert_eq!(origin(&sales, name).map(|o| o.imported), Some(imported), "{theme:?}: {name} in Sales");
                            }
                            assert_eq!(origin(&sales, "CurrencyConverter"), None, "{theme:?}: Sales has no CurrencyConverter");
                        }
                    }
                    _ => {
                        assert_eq!(owner.as_deref(), Some("Sales"), "{theme:?}: Customer is still Sales's");
                        assert!(!preview("Shared"), "{theme:?}: Shared's preview gives way to its name");
                        assert_eq!(s.panels.menu, Some(menus::CLASS_OWNER), "{theme:?}: Customer's Owner menu is open");
                        let selected = s.session.as_ref().map(|session| session.view().selection.clone());
                        assert_eq!(selected, Some(vec![customer]), "{theme:?}: Customer selected");
                    }
                }
                assert_eq!(s.project.as_ref().map(|p| p.name.as_str()), Some("Commerce platform"), "{screen:?} in {theme:?}");
                let notice = (screen == Screen::GuideDefaultMissing).then_some("Sales overview was deleted. Returned to Commerce platform.");
                assert_eq!(s.canvas.notice.as_deref(), notice, "{screen:?} in {theme:?}: the notice under the path bar");
                assert!(notice.is_none_or(said), "{screen:?} in {theme:?}: a screen reader reads the notice");
                if screen == Screen::GuideMergeFindings {
                    settled_then_refused(&mut h, theme);
                }
                if screen == Screen::GuideEffectiveSources {
                    followed_then_left(&mut h, theme);
                }
            }
        }
    }

    fn followed_then_left(h: &mut egui_kittest::Harness<'static, Shell>, theme: ThemeKind) {
        let customer = |h: &egui_kittest::Harness<'static, Shell>, package| super::super::class_in(h.state(), package, "Customer").expect("Customer");
        let (theirs, ours) = (customer(h, "Shared"), customer(h, "Operations"));
        let selected = |h: &egui_kittest::Harness<'static, Shell>| {
            let session = h.state().session.as_ref().expect("a session");
            session.view().selection.iter().filter_map(|o| session.doc().uuid(*o).ok()).collect::<Vec<_>>()
        };
        let changes = |h: &egui_kittest::Harness<'static, Shell>| h.state().session.as_ref().map(|s| s.doc().changes());
        let press = |h: &mut egui_kittest::Harness<'static, Shell>, id: &str| {
            let w = h.state().widgets().iter().find(|w| w.id == id).cloned().unwrap_or_else(|| panic!("{theme:?}: no control {id}"));
            let at = egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0);
            h.event(egui::Event::PointerMoved(at));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
            for _ in 0..8 {
                h.step();
            }
        };
        let open =
            |h: &mut egui_kittest::Harness<'static, Shell>, source: Uuid| press(h, &format!("workspace.canvas.effective.source.{source}.open"));
        let (tab, before) = (h.state().canvas.active, changes(h));
        let overview = h.state().canvas.tabs.iter().copied().find(|t| Some(*t) != tab).expect("the overview's tab");
        open(h, theirs);
        assert_eq!((h.state().canvas.active, selected(h)), (Some(overview), vec![theirs]), "{theme:?}: Shared's Customer on the overview");
        let said = painted(h);
        let retained = [
            "Editing the authored source. Operations remains open in Effective contents.",
            "Changes here update the authored model. Return to Operations to inspect the refreshed effective contents.",
        ];
        assert!(retained.iter().all(|line| said.iter().any(|p| p.replace('\n', " ") == *line)), "{theme:?}: {said:?}");
        assert!(h.query_all_by_label("Return to Effective contents · Operations").next().is_some(), "{theme:?}: the way back, named");
        let node = super::card(h.state(), overview, theirs).expect("Shared's Customer on the overview");
        let w = h.state().widgets().iter().find(|w| w.id == format!("workspace.canvas.node.{node}")).cloned().expect("Customer's card drawn");
        let header = egui::pos2((w.rect[0] + w.rect[2]) / 2.0, w.rect[1] + 20.0);
        h.event(egui::Event::PointerMoved(header));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: header, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        for _ in 0..4 {
            h.step();
        }
        assert_eq!(selected(h), vec![theirs], "{theme:?}: Shared's Customer still selected");
        let drafting = |h: &egui_kittest::Harness<'static, Shell>| h.state().widgets().iter().any(|w| w.id == "workspace.canvas.member.name");
        for (key, modifiers, open) in [(egui::Key::Enter, egui::Modifiers::COMMAND, true), (egui::Key::Escape, egui::Modifiers::NONE, false)] {
            h.key_down_modifiers(modifiers, key);
            h.key_up_modifiers(modifiers, key);
            for _ in 0..4 {
                h.step();
            }
            assert_eq!(drafting(h), open, "{theme:?}: a draft row on Shared's Customer after {modifiers:?} {key:?}");
        }
        press(h, "workspace.canvas.effective.return");
        assert_eq!(h.state().canvas.active, tab, "{theme:?}: back on Operations's tab");
        assert!(painted(h).iter().any(|p| p == "Sources · 2"), "{theme:?}: Customer still selected, its sources listed");
        open(h, ours);
        assert_eq!((h.state().canvas.active, selected(h)), (tab, vec![ours]), "{theme:?}: Operations's own Customer, on no other diagram");
        let said = painted(h);
        let offer = "Only this diagram shows this source, so it is shown in Models and Properties.";
        assert!(said.iter().any(|p| p.replace('\n', " ") == offer) && said.iter().any(|p| p == "Leave Effective contents"), "{theme:?}: {said:?}");
        press(h, "workspace.canvas.effective.leave");
        assert!(!h.state().canvas.inspecting_effective(), "{theme:?}: Operations's authored diagram");
        assert_eq!((h.state().canvas.active, selected(h)), (tab, vec![ours]), "{theme:?}: Operations's own Customer selected there");
        assert_eq!(changes(h), before, "{theme:?}: nothing changed in the model");
    }

    fn settled_then_refused(h: &mut egui_kittest::Harness<'static, Shell>, theme: ThemeKind) {
        let named = |shell: &Shell, name: &str, class| {
            let store = shell.session.as_ref().expect("a session").doc();
            let found = |o: &archforge_mof::Obj| store.class_of(*o).ok() == Some(class) && archforge_core::name_of(store, *o) == name;
            store.alive().filter(found).collect::<Vec<_>>()
        };
        let uuid = |shell: &Shell, o| shell.session.as_ref().and_then(|s| s.doc().uuid(o).ok()).expect("an id");
        let shell = h.state_mut();
        let merge = *shell.session.as_ref().expect("a session").view().selection.first().expect("the merge selected");
        let merge = uuid(shell, merge);
        let overview = uuid(shell, named(shell, "Commerce platform", archforge_diagram::DIAGRAM)[0]);
        let [sales, shared, operations, payments] =
            ["Sales", "Shared", "Operations", "Payments"].map(|p| uuid(shell, named(shell, p, archforge_uml::PACKAGE)[0]));
        let kind: &dyn DiagramKind = &uml_ui::UmlKind;
        let merges = |shell: &Shell| named(shell, "", archforge_uml::PACKAGE_MERGE).len();
        let refusals = [
            (
                shared,
                operations,
                "This merge would close a cycle of merges: Commerce platform::Shared → Commerce platform::Operations → Commerce platform::Shared. A package never merges itself, directly or through others. Nothing was changed.",
            ),
            (
                sales,
                payments,
                "Commerce platform::Sales holds Commerce platform::Sales::Payments, and a package cannot merge a package it holds. Choose a package outside Commerce platform::Sales. Nothing was changed.",
            ),
        ];
        for (from, to, said) in refusals {
            let (from, to) = (card(shell, overview, from).expect("a card"), card(shell, overview, to).expect("a card"));
            let d = shell.session.as_ref().and_then(|s| s.doc().by_uuid(overview)).expect("the overview");
            testing::cx(shell, |cx| kind.connect(cx, "relationship", d, from, to));
            assert_eq!(shell.canvas.notice.as_deref(), Some(said), "{theme:?}: the refusal at the canvas's top");
            assert_eq!(merges(shell), 1, "{theme:?}: nothing changed");
            shell.canvas.notice = None;
        }
        let store = shell.session.as_ref().expect("a session").doc();
        let operations = store.by_uuid(operations).expect("Operations");
        let owner = |o| store.container(o).ok().flatten().map(|(owner, _)| owner);
        let customer = named(shell, "Customer", archforge_uml::CLASS).into_iter().find(|c| owner(*c) == Some(operations));
        let name = named(shell, "name", archforge_uml::PROPERTY).into_iter().find(|a| customer.is_some() && owner(*a) == customer).expect("its name");
        let name = uuid(shell, name);
        let session = shell.session.as_mut().expect("a session");
        session.execute("uml.attribute.set", &json!({ "attribute": name.to_string(), "type": "String" })).expect("name typed String");
        let read = session.execute("uml.package-merge.findings", &json!({ "relationship": merge.to_string(), "page_size": 100 })).expect("read");
        assert_eq!((read.value["status"].clone(), read.value["total"].clone()), (json!("noViolations"), json!(0)), "{theme:?}: {}", read.value);
    }
}
