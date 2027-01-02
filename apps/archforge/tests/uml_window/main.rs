#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use egui_kittest::Harness;

use archforge_ui_egui::testing::{a_while_later, click, ids};
use archforge_ui_egui::theme::ThemeKind;
use archforge_ui_egui::{Picked, Services, Shell};
use archforge_uml_ui::snapshot::{
    uml_bindings, uml_classifier, uml_constraints, uml_inline, uml_nary, uml_nav_route, uml_nesting, uml_package, uml_package_nav, uml_panel,
    uml_profiles, uml_relate, uml_sets, uml_state, uml_stereotypes, uml_system, uml_ui,
};

static SCREENS: archforge_shell_api::screens::ScreensRegistry =
    archforge_shell_api::screens::ScreensRegistry::new(&[archforge_er_ui::ER, archforge_uml_ui::UML]);

mod actor_figures;
mod actor_properties;
mod actors;
mod actors_at_random;
mod beside_an_agent;
mod boundary_figures;
mod boundary_includes;
mod boundary_lines;
mod canvas;
mod chat;
mod choose_system;
mod choose_system_paths;
mod choose_target;
mod components;
mod context_removed;
mod diagrams_list;
mod double_clicks;
mod edit_menu;
mod edits_in_properties;
mod effective;
mod escape;
mod include_drawing;
mod include_lines;
mod include_properties;
mod inclusions;
mod keys_of_the_selection;
mod large_snapshot;
mod line_ends;
mod links;
mod lists_behind_the_search;
mod model_menu;
mod models;
mod move_use_case;
mod move_use_case_beside_an_agent;
mod names_in_sight;
mod new_actor;
mod new_actor_beside_an_agent;
mod new_diagram;
mod new_system;
mod new_use_case;
mod new_use_case_subject;
mod objects;
mod panels;
mod participation_lines;
mod participation_properties;
mod participations;
mod profiles;
mod properties;
mod properties_keys;
mod read_only;
mod removals;
mod spoken;
mod subjects;
mod system_tool;
mod toolbars;
mod typing_ends;
mod undo_in_names;
mod unkept;
mod use_case_contexts;
mod use_case_diagrams;
mod use_case_figures;
mod use_case_properties;
mod use_cases;
mod version_chip;
mod version_details;
mod words;

fn uml_of(shell: &Shell) -> &uml_state::UmlState {
    uml_state::uml(archforge_ui_egui::testing::notation_states_of(shell)).expect("the shell's notations hold UML")
}

fn uml_of_mut(shell: &mut Shell) -> &mut uml_state::UmlState {
    uml_state::uml_mut(archforge_ui_egui::testing::notation_states(shell)).expect("the shell's notations hold UML")
}

fn rows_now(h: &Harness<'static, Shell>) -> std::sync::Arc<archforge_mof::rows::Rows> {
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    std::sync::Arc::new(archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap())
}

fn workspace_harness(theme: ThemeKind, size: egui::Vec2) -> Harness<'static, Shell> {
    workspace_of(None, theme, size)
}

fn workspace_of(model: Option<std::sync::Arc<archforge_mof::rows::Rows>>, theme: ThemeKind, size: egui::Vec2) -> Harness<'static, Shell> {
    archforge_ui_egui::i18n::set_language("en");
    let ids = if model.is_some() { test_ids_after(1 << 40) } else { test_ids() };
    let mut shell = Shell::new(Services { ids: Some(ids), ..Services::default() }, &archforge_notations::NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/tmp/Commerce platform.archforge".into(),
        model,
        ..Default::default()
    });
    let mut h = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).with_max_steps(32).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h
}

fn test_ids() -> std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync> {
    test_ids_after(0)
}

fn test_ids_after(n: u64) -> std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync> {
    let n = std::sync::atomic::AtomicU64::new(n);
    std::sync::Arc::new(move || {
        let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&i.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    })
}

fn rect_of(h: &Harness<'static, Shell>, id: &str) -> egui::Rect {
    let w = h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("no control {id}"));
    egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3]))
}

fn owner_rows(h: &Harness<'static, Shell>) -> Vec<(String, String)> {
    use egui_kittest::kittest::NodeT as _;
    let nodes = h.root().children_recursive().filter(|n| n.accesskit_node().role() == egui::accesskit::Role::MenuItem);
    let said = nodes.map(|n| n.accesskit_node().label().unwrap_or_default());
    let place = |id: &String| id.strip_prefix("workspace.new-diagram.schema.").and_then(|n| n.parse::<usize>().ok());
    let mut rows: Vec<(usize, String)> = ids(h).into_iter().filter_map(|id| Some((place(&id)?, id))).collect();
    rows.sort();
    rows.into_iter().map(|(_, id)| id).zip(said).collect()
}

fn key(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_down_modifiers(modifiers, key);
    h.key_up_modifiers(modifiers, key);
    h.run();
}

fn delete_title(h: &Harness<'static, Shell>) -> String {
    let titles: Vec<String> = painted(h).into_iter().filter(|t| t.starts_with("Delete ") && t.ends_with(" from the model?")).collect();
    assert_eq!(titles.len(), 1, "one title: {titles:?}");
    assert_ne!(titles[0], "Delete  from the model?", "the title names the element");
    titles[0].clone()
}

fn delete_in_models(h: &mut Harness<'static, Shell>, package: archforge_mof::Uuid) {
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [package.to_string()] })).unwrap();
    h.state_mut().explorer.focused = true;
    key(h, egui::Key::Delete, egui::Modifiers::NONE);
}

fn drag(h: &mut Harness<'static, Shell>, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

fn rest(h: &mut Harness<'static, Shell>) {
    for _ in 0..45 {
        h.step();
    }
    h.run();
}

fn own_diagram(s: &mut archforge_notations::Session, package: archforge_mof::Uuid) -> archforge_mof::Uuid {
    let st = s.doc();
    let name = archforge_core::name_of(st, st.by_uuid(package).unwrap());
    let kept: Vec<String> = s.view().selection.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect();
    let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package.to_string(), "name": name });
    let d = archforge_mof::Uuid::parse(s.execute("diagram.add", &p).unwrap().value["id"].as_str().unwrap()).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": kept })).unwrap();
    d
}

fn default_of(st: &archforge_mof::Store, p: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
    match archforge_uml::defaults::resolve(st, p) {
        Ok(archforge_uml::defaults::DefaultDiagram::Bound(d)) => Some(d),
        _ => None,
    }
}

fn packages_diagrams_bindings(h: &Harness<'static, Shell>) -> [usize; 3] {
    let st = h.state().session.as_ref().unwrap().doc();
    let of = |class| st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count();
    [of(archforge_uml::PACKAGE), of(archforge_diagram::DIAGRAM), archforge_diagram::defaults::bindings(st).len()]
}

fn package_preview_harness(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid, [archforge_mof::Uuid; 2]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let ids = {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |c: &str, p: serde_json::Value| id(s.execute(c, &p).unwrap().value);
        let root = run("uml.model.root", serde_json::json!({}));
        let top = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" }));
        let sales = run("uml.package.add", serde_json::json!({ "name": "Sales" }));
        let card = run(
            "diagram.place",
            serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 200, "y": 160, "width": 240, "height": 148 }),
        );
        let own = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales" }));
        let order = run("uml.class.add", serde_json::json!({ "package": sales.to_string(), "name": "Order" }));
        let line = run("uml.class.add", serde_json::json!({ "package": sales.to_string(), "name": "OrderLine" }));
        run("uml.association.add", serde_json::json!({ "from": order.to_string(), "to": line.to_string() }));
        let a = run("diagram.place", serde_json::json!({ "diagram": own.to_string(), "element": order.to_string(), "x": 0, "y": 0 }));
        let b = run("diagram.place", serde_json::json!({ "diagram": own.to_string(), "element": line.to_string(), "x": 400, "y": 0 }));
        (top, sales, card, own, [a, b])
    };
    let (top, sales, card, own, classes) = ids;
    if let Some(s) = h.state_mut().session.as_mut() {
        let _ = s.execute("diagram.connect-all", &serde_json::json!({ "diagram": own.to_string() }));
    }
    archforge_ui_egui::canvas::open(h.state_mut(), top);
    h.state_mut().canvas.fit_pending = false;
    h.state_mut().canvas.zoom = 1.0;
    h.state_mut().canvas.pan = egui::Vec2::ZERO;
    h.run();
    (h, top, sales, card, own, classes)
}

fn owning_path_harness(theme: ThemeKind) -> (Harness<'static, Shell>, String, String) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let root = owning_path_made(&mut h, "uml.model.root", serde_json::json!({}));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let top = owning_path_made(&mut h, "diagram.add", serde_json::json!({ "kind": kind, "element": root, "name": "Commerce platform" }));
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&top).unwrap());
    h.state_mut().canvas.fit_pending = false;
    h.state_mut().canvas.zoom = 1.0;
    h.state_mut().canvas.pan = egui::Vec2::ZERO;
    h.run();
    (h, root, top)
}

fn owning_path_made(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) -> String {
    let value = h.state_mut().session.as_mut().unwrap().execute(command, &params).unwrap().value;
    value["id"].as_str().unwrap().to_string()
}

fn package_ends(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, (String, String)>) {
    let (mut h, root, top) = owning_path_harness(theme);
    let sales = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales", "parent": root }));
    let operations = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": "Operations", "parent": root }));
    let archive = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": "Archive", "parent": operations }));
    let order = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": root, "name": "Order" }));
    let customer = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": root, "name": "Customer" }));
    let mut made = std::collections::BTreeMap::new();
    for (name, element, x, y, width, height) in [
        ("Archive", archive, 40, 80, 240, 148),
        ("Sales", sales, 480, 80, 240, 148),
        ("Order", order, 40, 420, 160, 96),
        ("Customer", customer, 480, 420, 160, 96),
    ] {
        let place = serde_json::json!({ "diagram": top, "element": element, "x": x, "y": y, "width": width, "height": height });
        let node = owning_path_made(&mut h, "diagram.place", place);
        made.insert(name, (element, node));
    }
    h.run();
    (h, made)
}

fn relate_from(h: &mut Harness<'static, Shell>, kind: uml_relate::Relate, from: egui::Pos2, to: egui::Pos2) {
    uml_of_mut(h.state_mut()).relation = kind;
    h.state_mut().canvas.notice = None;
    let at = rect_of(h, "workspace.tools.relationship").center();
    click(h, at);
    drag(h, from, to);
}

fn dependency_ends(h: &Harness<'static, Shell>) -> Vec<(archforge_mof::Obj, String, String)> {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive()
        .filter(|o| st.class_of(*o).ok() == Some(archforge_uml::DEPENDENCY))
        .filter_map(|d| {
            let (client, supplier) = archforge_uml::figures::ends(st, d)?;
            Some((d, archforge_core::name_of(st, client), archforge_core::name_of(st, supplier)))
        })
        .collect()
}

fn filled_at(h: &Harness<'static, Shell>, r: egui::Rect) -> Option<usize> {
    fn walk<'a>(s: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            s => out.push(s),
        }
    }
    let mut flat = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut flat));
    flat.iter()
        .position(|s| matches!(s, egui::Shape::Rect(f) if f.fill.a() > 0 && f.rect.min.distance(r.min) < 0.5 && f.rect.max.distance(r.max) < 0.5))
}

fn zoom_out_gesture(h: &mut Harness<'static, Shell>, ticks: usize, stop: bool) -> Vec<archforge_mof::Uuid> {
    h.event(egui::Event::PointerMoved(rect_of(h, "workspace.canvas").center()));
    let mut shown: Vec<_> = h.state().canvas.active.into_iter().collect();
    for _ in 0..ticks {
        h.event(egui::Event::Zoom(0.8));
        h.step();
        if let Some(now) = h.state().canvas.active.filter(|now| shown.last() != Some(now)) {
            shown.push(now);
            if stop {
                break;
            }
        }
    }
    h.run();
    shown
}

fn route_of(h: &Harness<'static, Shell>, tab: archforge_mof::Uuid) -> Vec<(archforge_mof::Uuid, archforge_mof::Uuid)> {
    uml_of(h.state()).nav.routes.get(&tab).map(|r| r.steps().map(|s| (s.source, s.destination)).collect()).unwrap_or_default()
}

fn first_and_sales(h: &mut Harness<'static, Shell>) -> (String, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid) {
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let s = h.state_mut().session.as_mut().unwrap();
    let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value).to_string();
    let first = id(s
        .execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "First" }))
        .unwrap()
        .value);
    let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
    let p = serde_json::json!({ "diagram": first.to_string(), "element": sales.to_string(), "x": 200, "y": 160, "width": 240, "height": 148 });
    s.execute("diagram.place", &p).unwrap();
    let sales_d = own_diagram(s, sales);
    (root, first, sales, sales_d)
}

fn zoom_out_to(h: &mut Harness<'static, Shell>, to: archforge_mof::Uuid) {
    h.event(egui::Event::PointerMoved(rect_of(h, "workspace.canvas").center()));
    for _ in 0..40 {
        if h.state().canvas.active == Some(to) {
            break;
        }
        h.event(egui::Event::Zoom(0.8));
        h.step();
    }
    assert_eq!(h.state().canvas.active, Some(to), "zoomed out to the diagram entered from");
    assert!(uml_of(h.state()).nav.reveal.is_some(), "not drawn yet: the landing still pending");
}

fn node_ids(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).cloned().collect()
}

fn node_bounds(h: &Harness<'static, Shell>, node: &str) -> archforge_diagram::Rect {
    let st = h.state().session.as_ref().unwrap().doc();
    let n = st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap();
    archforge_diagram::grid::bounds_of(st, n)
}

fn right_click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
}

fn double_click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
    }
    h.run();
}

fn texts_in(h: &Harness<'static, Shell>, r: egui::Rect) -> Vec<(String, usize)> {
    fn walk(s: &egui::Shape, r: egui::Rect, out: &mut Vec<(String, usize)>) {
        match s {
            egui::Shape::Text(t) if r.contains(t.pos) => {
                out.push((t.galley.text().to_string(), t.galley.rows.iter().map(|row| row.glyphs.len()).sum()))
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, r, &mut out));
    out
}

fn painted<S>(h: &Harness<'_, S>) -> Vec<String> {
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

fn class_diagram_shown(h: &Harness<'static, Shell>) -> (String, Vec<String>) {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.expect("a diagram is open")).unwrap();
    let kind = st.get(d, archforge_diagram::diagram::KIND).unwrap().as_str().unwrap().to_string();
    let classes = st
        .list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter_map(|n| st.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref())
        .map(|e| archforge_core::name_of(st, e))
        .collect();
    (kind, classes)
}

fn read_class_diagram(name: &str) -> (Harness<'static, Shell>, archforge_mof::Obj, archforge_mof::Obj) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap()).unwrap();
    let a = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION) && archforge_core::name_of(st, *o) == name).unwrap();
    let e = archforge_diagram::views_of(st, a).1[0];
    (h, d, e)
}

fn painted_accent(h: &Harness<'static, Shell>) -> bool {
    let accent = archforge_ui_egui::ux::palette(false).accent;
    fn walk(s: &egui::Shape, accent: archforge_ui_egui::ux::Colour) -> bool {
        match s {
            egui::Shape::Path(p) => matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == egui::Color32::from(accent)),
            egui::Shape::Vec(v) => v.iter().any(|s| walk(s, accent)),
            _ => false,
        }
    }
    h.output().shapes.iter().any(|c| walk(&c.shape, accent))
}

fn member_rows(h: &Harness<'static, Shell>, class: archforge_mof::Uuid, operations: bool) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    let c = st.by_uuid(class).unwrap();
    if operations {
        archforge_uml::members::operations(st, c).into_iter().map(|o| archforge_uml::figures::operation_text(st, o)).collect()
    } else {
        archforge_uml::members::attributes(st, c).into_iter().map(|a| archforge_uml::figures::attribute_text(st, a)).collect()
    }
}

fn pick_type(h: &mut Harness<'static, Shell>, id: &str, label: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    let i = uml_panel::type_choices(h.state().session.as_ref().unwrap().doc(), None).iter().position(|(l, _)| l == label).expect(label);
    let at = rect_of(h, &format!("{id}.{i}")).center();
    click(h, at);
}

fn type_into(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Text(text.into()));
    h.run();
}

fn nested_orders(theme: ThemeKind) -> (Harness<'static, Shell>, archforge_mof::Uuid, archforge_mof::Uuid) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let run = |h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value| {
        let out = h.state_mut().session.as_mut().unwrap().execute(command, &params).unwrap_or_else(|e| panic!("{command}: {e}"));
        out.value["id"].as_str().map(|i| archforge_mof::Uuid::parse(i).unwrap())
    };
    let fulfilment = run(&mut h, "uml.package.add", serde_json::json!({ "name": "Fulfilment" })).unwrap();
    let orders = run(&mut h, "uml.package.add", serde_json::json!({ "name": "Orders", "parent": fulfilment.to_string() })).unwrap();
    let d =
        run(&mut h, "diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": orders.to_string(), "name": "Orders" }))
            .unwrap();
    let money = run(&mut h, "uml.data-type.add", serde_json::json!({ "package": orders.to_string(), "name": "Money" })).unwrap();
    let order = run(&mut h, "uml.class.add", serde_json::json!({ "package": orders.to_string(), "name": "Order" })).unwrap();
    run(&mut h, "uml.attribute.add", serde_json::json!({ "class": order.to_string(), "name": "number", "type": "Integer" }));
    run(&mut h, "uml.attribute.add", serde_json::json!({ "class": order.to_string(), "name": "total", "type": money.to_string() }));
    run(&mut h, "uml.operation.add", serde_json::json!({ "class": order.to_string(), "name": "pay", "returns": "Boolean" }));
    let status = run(&mut h, "uml.enumeration.add", serde_json::json!({ "package": orders.to_string(), "name": "OrderStatus" })).unwrap();
    for (element, x, height) in [(order, 80, uml_ui::members_height(2, 1)), (status, 480, uml_ui::literals_height(3))] {
        let place = serde_json::json!({ "diagram": d.to_string(), "element": element.to_string(), "x": x, "y": 80, "width": 280, "height": height });
        run(&mut h, "diagram.place", place);
    }
    archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::put_literals(cx, status, &["Placed", "Paid", "Shipped"])).unwrap();
    archforge_ui_egui::canvas::open(h.state_mut(), d);
    h.run();
    let shell = h.state_mut();
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::Vec2::ZERO;
    h.run();
    (h, order, status)
}

fn text_boxes(h: &Harness<'static, Shell>) -> Vec<(String, egui::Rect)> {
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

fn rect_shapes(h: &Harness<'static, Shell>) -> Vec<(egui::Rect, egui::Color32, egui::Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32, egui::Color32)>) {
        match s {
            egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke.color)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn level_lines(h: &Harness<'static, Shell>) -> Vec<(f32, f32, f32, f32, egui::Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(f32, f32, f32, f32, egui::Color32)>) {
        match s {
            egui::Shape::LineSegment { points: [a, b], stroke } if (a.y - b.y).abs() < 0.01 => {
                out.push((a.x.min(b.x), a.x.max(b.x), a.y, stroke.width, stroke.color));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn node_size(h: &Harness<'static, Shell>, n: archforge_mof::Uuid) -> (f64, f64) {
    let st = h.state().session.as_ref().unwrap().doc();
    let b = archforge_diagram::grid::bounds_of(st, st.by_uuid(n).unwrap());
    (b.width, b.height)
}

fn related_sample() -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>) {
    related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0))
}

fn related_sample_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>) {
    let mut h = workspace_harness(theme, size);
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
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

fn related(h: &mut Harness<'static, Shell>, name: &str) -> Vec<serde_json::Value> {
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let c = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == name).unwrap();
    let id = st.uuid(c).unwrap().to_string();
    s.execute("uml.relationship.list", &serde_json::json!({ "class": id })).unwrap().value["relationships"].as_array().unwrap().clone()
}

fn edge_count(h: &Harness<'static, Shell>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.list(st.by_uuid(h.state().canvas.active.unwrap()).unwrap(), archforge_diagram::diagram::EDGE).unwrap().len()
}

fn icon_boxes(h: &Harness<'static, Shell>, color: archforge_ui_egui::ux::Colour) -> Vec<egui::Rect> {
    fn walk(s: &egui::Shape, color: archforge_ui_egui::ux::Colour, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices.iter().all(|v| v.color == egui::Color32::from(color)) => {
                out.push(egui::Rect::from_points(&m.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, color, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, color, &mut out));
    out
}

fn classifier_hint(h: &Harness<'static, Shell>) -> String {
    use archforge_shell_api::kinds::DiagramKind;
    uml_ui::UmlKind.tool_hint(&archforge_ui_egui::testing::cx_ref(h.state()), uml_classifier::TOOL).expect("the classifier tool names its kind")
}

fn named(h: &Harness<'static, Shell>, class: archforge_mof::ClassId, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).expect(name);
    st.uuid(o).unwrap()
}

fn empty_spot(h: &Harness<'static, Shell>, nodes: &std::collections::BTreeMap<String, String>) -> egui::Pos2 {
    let x = rect_of(h, &format!("workspace.canvas.node.{}", nodes["OrderLine"])).center().x;
    let y = rect_of(h, &format!("workspace.canvas.node.{}", nodes["Catalog"])).center().y;
    egui::pos2(x, y)
}

fn point_on_edge(h: &Harness<'static, Shell>, edge: archforge_mof::Uuid) -> egui::Pos2 {
    let s = h.state();
    let st = s.session.as_ref().unwrap().doc();
    let d = st.by_uuid(s.canvas.active.unwrap()).unwrap();
    let e = st.by_uuid(edge).unwrap();
    let grid = archforge_diagram::Grid::build(st, d);
    let origin = rect_of(h, "workspace.canvas").min;
    let bounds = rect_of(h, &format!("workspace.canvas.edge.{edge}"));
    let (pan, zoom) = (s.canvas.pan, s.canvas.zoom);
    for i in 0..=40 {
        for j in 0..=40 {
            let at = bounds.min + egui::vec2(bounds.width() * i as f32 / 40.0, bounds.height() * j as f32 / 40.0);
            let c = (at - origin - pan) / zoom;
            if grid.hit(f64::from(c.x), f64::from(c.y)) == Some(archforge_diagram::Hit::Edge(e)) {
                return at;
            }
        }
    }
    panic!("no point of the line {edge} on screen")
}

fn sample_with_a_set_and_a_rule(theme: ThemeKind) -> (Harness<'static, Shell>, [String; 3], String) {
    let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let (gens, payment) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.generalization-set.add", &serde_json::json!({ "generalizations": [gens[1]], "name": "Kinds" })).unwrap();
    let rule = serde_json::json!({ "context": payment, "name": "settled", "expression": "x", "constrained": [gens[1], payment] });
    s.execute("uml.constraint.add", &rule).unwrap();
    h.run();
    (h, gens, payment)
}

fn realization_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, [String; 2]) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state().canvas.active.unwrap().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let commerce =
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
    let commerce = st.uuid(commerce).unwrap().to_string();
    let mut place = |name: &str, x: i32| {
        let id = s.execute("uml.interface.add", &serde_json::json!({ "package": commerce, "name": name })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        let n =
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": x, "y": 1000, "width": 290, "height": 136 })).unwrap();
        n.value["id"].as_str().unwrap().to_string()
    };
    let interfaces = [place("Payable", 560), place("Refundable", 1040)];
    h.state_mut().canvas.fit_pending = true;
    h.run();
    (h, nodes, interfaces)
}

fn node_of(h: &Harness<'static, Shell>, element: archforge_mof::Uuid) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let n = archforge_diagram::views_of(st, st.by_uuid(element).unwrap()).2[0];
    st.uuid(n).unwrap().to_string()
}

fn literal_names(h: &Harness<'static, Shell>, enumeration: archforge_mof::Uuid) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::commands::literals(st, st.by_uuid(enumeration).unwrap()).into_iter().map(|l| archforge_core::name_of(st, l)).collect()
}

fn literal_named(h: &Harness<'static, Shell>, enumeration: archforge_mof::Uuid, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let l = archforge_uml::commands::literals(st, st.by_uuid(enumeration).unwrap()).into_iter().find(|l| archforge_core::name_of(st, *l) == name);
    st.uuid(l.expect(name)).unwrap()
}

fn literal_sample(
    theme: ThemeKind,
    literals: &[&str],
) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, archforge_mof::Uuid, String) {
    let (mut h, nodes, [status_node, _]) = enumeration_sample(theme);
    let status = named(&h, archforge_uml::ENUMERATION, "OrderStatus");
    if !literals.is_empty() {
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::put_literals(cx, status, literals)).unwrap();
    }
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [status.to_string()] })).unwrap();
    h.run();
    assert!(h.state().canvas.zoom >= archforge_shell_api::canvas::DETAIL_ZOOM, "the cards show their rows");
    (h, nodes, status, status_node)
}

fn card_row(h: &Harness<'static, Shell>, node: &str, i: usize) -> egui::Pos2 {
    let card = rect_of(h, &format!("workspace.canvas.node.{node}"));
    let z = h.state().canvas.zoom;
    let y =
        archforge_shell_api::canvas::CARD_FIRST_ROW + i as f32 * archforge_shell_api::canvas::CARD_ROW + archforge_shell_api::canvas::CARD_ROW / 2.0;
    egui::pos2(card.left() + 60.0 * z, card.top() + y * z)
}

fn constraint_rows(h: &Harness<'static, Shell>, name: &str) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    let c = st.by_uuid(named(h, archforge_uml::CLASS, name)).unwrap();
    archforge_uml::constraints::constraints_of(st, c).into_iter().map(|k| uml_constraints::row_text(st, k)).collect()
}

fn enumeration_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, [String; 2]) {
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
    h.state_mut().canvas.fit_pending = true;
    h.run();
    (h, nodes, enumerations)
}

fn data_type_sample(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, [archforge_mof::Uuid; 2], [String; 2]) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state().canvas.active.unwrap().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let commerce =
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
    let commerce = st.uuid(commerce).unwrap().to_string();
    let mut place = |name: &str, x: i32| {
        let id = s.execute("uml.data-type.add", &serde_json::json!({ "package": commerce, "name": name })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        let n =
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": x, "y": 1000, "width": 290, "height": 136 })).unwrap();
        (archforge_mof::Uuid::parse(&id).unwrap(), n.value["id"].as_str().unwrap().to_string())
    };
    let (money, money_node) = place("Amount", 560);
    let (price, price_node) = place("Price", 1040);
    h.state_mut().canvas.fit_pending = true;
    h.run();
    (h, nodes, [money, price], [money_node, price_node])
}

fn primitive_type_sample(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, [archforge_mof::Uuid; 2], [String; 2]) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state().canvas.active.unwrap().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let commerce =
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
    let commerce = st.uuid(commerce).unwrap().to_string();
    let (w, height) = archforge_uml::PRIMITIVE_TYPE_SIZE;
    let mut place = |name: &str, x: i32| {
        let id = s.execute("uml.primitive-type.add", &serde_json::json!({ "package": commerce, "name": name })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        let n =
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": x, "y": 1000, "width": w, "height": height })).unwrap();
        (archforge_mof::Uuid::parse(&id).unwrap(), n.value["id"].as_str().unwrap().to_string())
    };
    let (sku, sku_node) = place("Sku", 560);
    let (code, code_node) = place("Code", 1040);
    h.state_mut().canvas.fit_pending = true;
    h.run();
    (h, nodes, [sku, code], [sku_node, code_node])
}

fn node_height(h: &Harness<'static, Shell>, node: &str) -> f64 {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap()).height
}

struct Reviews {
    h: Harness<'static, Shell>,
    package: String,
    diagram: String,
    ids: std::collections::BTreeMap<&'static str, String>,
    nodes: std::collections::BTreeMap<&'static str, String>,
}

fn reviews(theme: ThemeKind) -> Reviews {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let package = run("uml.package.add", serde_json::json!({ "name": "Reviews" }));
    let diagram = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Reviews" }));
    let (mut ids, mut nodes) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    for (name, cmd, x, y) in [
        ("Customer", "uml.class.add", 80, 520),
        ("Product", "uml.class.add", 760, 520),
        ("Store", "uml.class.add", 80, 860),
        ("Rated", "uml.interface.add", 760, 860),
    ] {
        let id = run(cmd, serde_json::json!({ "package": package, "name": name }));
        let node = run("diagram.place", serde_json::json!({ "diagram": diagram, "element": id, "x": x, "y": y, "width": 240, "height": 136 }));
        ids.insert(name, id);
        nodes.insert(name, node);
    }
    let d = archforge_mof::Uuid::parse(&diagram).unwrap();
    archforge_ui_egui::canvas::open(h.state_mut(), d);
    h.state_mut().canvas.fit_pending = true;
    h.run();
    Reviews { h, package, diagram, ids, nodes }
}

impl Reviews {
    fn at(&self, name: &str) -> egui::Pos2 {
        rect_of(&self.h, &format!("workspace.canvas.node.{}", self.nodes[name])).center()
    }

    fn shown(&self) -> (usize, usize) {
        let st = self.h.state().session.as_ref().unwrap().doc();
        let d = st.by_uuid(archforge_mof::Uuid::parse(&self.diagram).unwrap()).unwrap();
        (st.list(d, archforge_diagram::diagram::NODE).unwrap().len(), st.list(d, archforge_diagram::diagram::EDGE).unwrap().len())
    }

    fn association_classes(&self) -> Vec<String> {
        let st = self.h.state().session.as_ref().unwrap().doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION_CLASS)).map(|o| archforge_core::name_of(st, o)).collect()
    }

    fn review(&mut self) -> (String, String, String) {
        let (customer, product) = (self.ids["Customer"].clone(), self.ids["Product"].clone());
        let (from, to, d) = (self.nodes["Customer"].clone(), self.nodes["Product"].clone(), self.diagram.clone());
        let s = self.h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let ac = run("uml.association-class.add", serde_json::json!({ "from": customer, "to": product, "name": "Review" }));
        run("uml.attribute.add", serde_json::json!({ "class": ac, "name": "stars", "type": "Integer" }));
        let edge = run("diagram.connect", serde_json::json!({ "diagram": d, "element": ac, "source": from, "target": to }));
        let card = run("diagram.place", serde_json::json!({ "diagram": d, "element": ac, "x": 420, "y": 200, "width": 240, "height": 136 }));
        self.h.run();
        (ac, edge, card)
    }

    fn line_middle(&self) -> egui::Pos2 {
        let (a, b) = (
            rect_of(&self.h, &format!("workspace.canvas.node.{}", self.nodes["Customer"])),
            rect_of(&self.h, &format!("workspace.canvas.node.{}", self.nodes["Product"])),
        );
        egui::pos2((a.right() + b.left()) / 2.0, a.center().y)
    }

    fn selection(&self) -> Vec<String> {
        let s = self.h.state().session.as_ref().unwrap();
        s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).map(|u| u.to_string()).collect()
    }
}

fn asked_diagrams(h: &mut Harness<'static, Shell>) -> (usize, Vec<String>) {
    h.run();
    let asked = h.state().explorer.delete.clone().expect("the dialog asks");
    let said = painted(h).into_iter().filter(|t| t.starts_with("It disappears from")).collect();
    let at = rect_of(h, "workspace.explorer.delete.cancel").center();
    click(h, at);
    assert!(h.state().explorer.delete.is_none());
    (asked.diagrams, said)
}

fn revision(h: &Harness<'static, Shell>) -> u64 {
    h.state().session.as_ref().unwrap().revision()
}

fn tree_labels(h: &Harness<'static, Shell>) -> Vec<String> {
    archforge_ui_egui::testing::models_rows(
        archforge_ui_egui::testing::notation_uis(h.state()),
        h.state().session.as_ref().unwrap().doc(),
        &h.state().explorer,
    )
    .into_iter()
    .map(|r| format!("{}{}{}", "  ".repeat(r.depth as usize), r.label, r.detail.map(|d| format!(" : {d}")).unwrap_or_default()))
    .collect()
}

fn diagram_rows(h: &Harness<'static, Shell>) -> Vec<(u8, String, usize)> {
    archforge_ui_egui::testing::diagram_rows(h.state(), archforge_ui_egui::testing::kinds(h.state()), None).0
}

fn select_named(h: &mut Harness<'static, Shell>, class: archforge_mof::ClassId, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).unwrap();
    let id = st.uuid(o).unwrap();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
    h.run();
    id
}

fn modifiers_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1400.0));
    let mut ids = std::collections::BTreeMap::new();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
        let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Shop" }));
        let item = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Item" }));
        let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
        run("uml.generalization.add", serde_json::json!({ "specific": order, "general": item }));
        let status = run("uml.enumeration.add", serde_json::json!({ "package": pkg, "name": "Status" }));
        for l in ["Placed", "Paid"] {
            run("uml.literal.add", serde_json::json!({ "enumeration": status, "name": l }));
        }
        let parts = run("uml.attribute.add", serde_json::json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
        let lines = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "lines", "type": item, "multiplicity": "*" }));
        let st = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "status", "type": status }));
        let holds = run("uml.association.add", serde_json::json!({ "from": order, "to": item }));
        run("uml.association.set-end", serde_json::json!({ "association": holds, "end": 1, "role": "items", "multiplicity": "*" }));
        for (element, x, y) in [(&item, 80, 80), (&order, 80, 420), (&status, 520, 80)] {
            run("diagram.place", serde_json::json!({ "diagram": d, "element": element, "x": x, "y": y, "width": 260, "height": 160 }));
        }
        run("diagram.connect-all", serde_json::json!({ "diagram": d }));
        for (k, v) in [
            ("Item", item),
            ("Order", order.clone()),
            ("Status", status),
            ("parts", parts),
            ("lines", lines),
            ("status", st),
            ("holds", holds),
            ("diagram", d),
        ] {
            ids.insert(k, v);
        }
    }
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [ids["Order"]] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, ids)
}

fn painted_has(h: &Harness<'static, Shell>, text: &str) -> bool {
    painted(h).iter().any(|t| t.contains(text))
}

fn qualifiers_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1500.0));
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
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [ids["contains"]] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, ids)
}

fn qualifier_rows(h: &Harness<'static, Shell>, a: &str) -> [Vec<String>; 2] {
    let st = h.state().session.as_ref().unwrap().doc();
    let l = archforge_uml::figures::line(st, st.by_uuid(archforge_mof::Uuid::parse(a).unwrap()).unwrap()).unwrap();
    [l.ends[0].qualifiers.clone(), l.ends[1].qualifiers.clone()]
}

fn edge_on(h: &Harness<'static, Shell>, element: &str, d: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(archforge_mof::Uuid::parse(d).unwrap()).unwrap();
    let e = archforge_diagram::views_of(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap())
        .1
        .into_iter()
        .find(|e| archforge_diagram::diagram_of(st, *e) == Some(d))
        .unwrap();
    st.uuid(e).unwrap().to_string()
}

fn accent_path_in(h: &Harness<'static, Shell>, theme: ThemeKind, within: egui::Rect) -> bool {
    let accent = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent;
    fn walk(s: &egui::Shape, accent: archforge_ui_egui::ux::Colour, within: egui::Rect) -> bool {
        match s {
            egui::Shape::Path(p) => {
                matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == egui::Color32::from(accent))
                    && !p.points.is_empty()
                    && p.points.iter().all(|at| within.contains(*at))
            }
            egui::Shape::Vec(v) => v.iter().any(|s| walk(s, accent, within)),
            _ => false,
        }
    }
    h.output().shapes.iter().any(|c| walk(&c.shape, accent, within))
}

fn templates_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1500.0));
    let mut made = std::collections::BTreeMap::new();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
        let repo = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Repository" }));
        let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
        let entity = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Entity" }));
        run("uml.generalization.add", serde_json::json!({ "specific": order, "general": entity }));
        let mut diagrams = Vec::new();
        for (name, x) in [("Shop", 200), ("Overview", 500)] {
            let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": name }));
            run("diagram.place", serde_json::json!({ "diagram": d, "element": repo, "x": x, "y": 200 }));
            diagrams.push(d);
        }
        for (k, v) in [("Repository", repo), ("Order", order), ("Entity", entity), ("diagram", diagrams[0].clone()), ("second", diagrams[1].clone())]
        {
            made.insert(k, v);
        }
    }
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&made["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made["Repository"]] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, made)
}

fn signature_of(h: &Harness<'static, Shell>, c: &str) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::templates::signature_rows(st, st.by_uuid(archforge_mof::Uuid::parse(c).unwrap()).unwrap())
}

fn node_on(h: &Harness<'static, Shell>, element: &str, d: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(archforge_mof::Uuid::parse(d).unwrap()).unwrap();
    let n = archforge_diagram::views_of(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap())
        .2
        .into_iter()
        .find(|n| archforge_diagram::diagram_of(st, *n) == Some(d))
        .unwrap();
    st.uuid(n).unwrap().to_string()
}

fn pick_entry(h: &mut Harness<'static, Shell>, id: &str, entry: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    let at = rect_of(h, &format!("{id}.{entry}")).center();
    click(h, at);
}

fn binding_sample(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>, (archforge_mof::Uuid, archforge_mof::Uuid)) {
    let (mut h, mut made) = templates_sample(theme);
    let repo = made["Repository"].clone();
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.template-parameter.add", &serde_json::json!({ "classifier": repo, "name": "T" })).unwrap();
    s.execute("uml.template-parameter.add", &serde_json::json!({ "classifier": repo, "name": "Key", "kind": "data-type", "default": "Integer" }))
        .unwrap();
    let st = s.doc();
    let pkg = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&repo).unwrap()).unwrap()).unwrap();
    let pkg = st.uuid(pkg).unwrap().to_string();
    let bound = s.execute("uml.class.add", &serde_json::json!({ "package": pkg, "name": "OrderRepository" })).unwrap().value["id"]
        .as_str()
        .unwrap()
        .to_string();
    s.execute("diagram.place", &serde_json::json!({ "diagram": made["diagram"], "element": bound, "x": 200, "y": 600 })).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    made.insert("OrderRepository", bound.clone());
    h.run();
    let nodes = (
        archforge_mof::Uuid::parse(&node_on(&h, &bound, &made["diagram"])).unwrap(),
        archforge_mof::Uuid::parse(&node_on(&h, &repo, &made["diagram"])).unwrap(),
    );
    (h, made, nodes)
}

fn bindings_in(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Obj> {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| archforge_uml::bindings::is_binding(st, *o)).collect()
}

fn nary_sample(theme: ThemeKind, drawn: bool) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    nary_sample_in(theme, drawn, egui::vec2(1600.0, 1200.0))
}

fn nary_sample_in(theme: ThemeKind, drawn: bool, size: egui::Vec2) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, size);
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    h.run();
    let ids = archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_nary::put_recommends(cx, drawn)).unwrap();
    h.state_mut().canvas.fit_pending = false;
    h.state_mut().canvas.zoom = 1.0;
    h.state_mut().canvas.pan = egui::vec2(20.0, 30.0);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, ids)
}

fn card(h: &Harness<'static, Shell>, node: &str) -> egui::Pos2 {
    rect_of(h, &format!("workspace.canvas.node.{node}")).center()
}

fn arm_nary(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, "workspace.tools.relationship-kinds").center();
    click(h, at);
    let at = rect_of(h, "workspace.relate.n-ary").center();
    click(h, at);
}

fn naries(h: &Harness<'static, Shell>) -> Vec<(archforge_mof::Obj, Vec<String>)> {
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

fn legs_on(h: &Harness<'static, Shell>, d: Option<&str>) -> usize {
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

fn diamonds_here(h: &Harness<'static, Shell>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap()).unwrap();
    st.list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|n| st.get(*n, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()).is_some_and(|e| archforge_uml::nary::is_nary(st, e)))
        .count()
}

fn selection(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Obj> {
    h.state().session.as_ref().unwrap().view().selection.clone()
}

fn accent_segments(h: &Harness<'static, Shell>) -> Vec<[egui::Pos2; 2]> {
    fn walk(s: &egui::Shape, accent: egui::Color32, out: &mut Vec<[egui::Pos2; 2]>) {
        match s {
            egui::Shape::LineSegment { points, stroke } if stroke.color == accent => out.push(*points),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, accent, out)),
            _ => {}
        }
    }
    let accent: egui::Color32 = archforge_ui_egui::ux::palette(h.state().state.theme == ThemeKind::Dark).accent.into();
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, accent, &mut out));
    out
}

fn ids_of(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h)
}

fn top_with_sales(
    h: &mut Harness<'static, Shell>,
    size: (u32, u32),
    far: &[i64],
) -> (archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid) {
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let s = h.state_mut().session.as_mut().unwrap();
    let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value).to_string();
    let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "Top" });
    let top = id(s.execute("diagram.add", &p).unwrap().value);
    let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
    let p = serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 200, "y": 160, "width": size.0, "height": size.1 });
    let card = id(s.execute("diagram.place", &p).unwrap().value);
    for (i, x) in far.iter().enumerate() {
        let c = id(s.execute("uml.class.add", &serde_json::json!({ "package": root, "name": format!("Far{i}") })).unwrap().value);
        let p = serde_json::json!({ "diagram": top.to_string(), "element": c.to_string(), "x": x, "y": 0, "width": 200, "height": 120 });
        s.execute("diagram.place", &p).unwrap();
    }
    let sales_d = own_diagram(s, sales);
    (top, sales, card, sales_d)
}

fn centred_at_landing(h: &Harness<'static, Shell>, card: archforge_mof::Uuid) -> bool {
    let st = h.state().session.as_ref().unwrap().doc();
    let b = archforge_diagram::grid::bounds_of(st, st.by_uuid(card).unwrap());
    let c = &h.state().canvas;
    let centre = egui::vec2((b.x + b.width / 2.0) as f32, (b.y + b.height / 2.0) as f32);
    c.zoom == 1.0 && (c.pan + centre - c.size / 2.0).length() < 1.0
}

#[derive(Default)]
struct FakeHost {
    pending: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>>>>,
    asked: std::sync::Mutex<Vec<(std::path::PathBuf, String)>>,
}

impl archforge_ui_egui::ProjectHost for FakeHost {
    fn create(
        &self,
        folder: &std::path::Path,
        name: &str,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending.lock().unwrap().push(tx);
        self.asked.lock().unwrap().push((folder.to_path_buf(), name.to_string()));
        rx
    }
}

struct SaveAnswer(std::sync::mpsc::Sender<Result<archforge_ui_egui::Saved, archforge_ui_egui::SaveError>>);

#[derive(Default)]
struct SavingHost {
    version_limits: std::sync::Mutex<Vec<usize>>,
    written: std::sync::Mutex<Vec<(std::path::PathBuf, archforge_mof::rows::Rows)>>,
    saves: std::sync::Mutex<Vec<SaveAnswer>>,
    write_error: std::sync::Mutex<Option<String>>,
    descriptions: std::sync::Mutex<Vec<Option<String>>>,
    saved_by: std::sync::Mutex<Vec<archforge_ui_egui::SavedBy>>,
    opens: std::sync::Mutex<Vec<(std::path::PathBuf, std::sync::mpsc::Sender<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>>)>>,
    opened_on: std::sync::Mutex<Vec<Option<String>>>,
    closed: std::sync::Mutex<Vec<std::path::PathBuf>>,
    closings: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<(), String>>>>,
    discarded: std::sync::Mutex<Vec<std::path::PathBuf>>,
    unwritten: std::sync::Mutex<Vec<std::path::PathBuf>>,
    branch_deletes: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<Vec<archforge_mof::Uuid>, archforge_ui_egui::BranchNotDeleted>>>>,
    branch_makes: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<(), archforge_ui_egui::BranchRefused>>)>>,
    branch_starts: std::sync::Mutex<Vec<Option<String>>>,
    branch_renames: std::sync::Mutex<Vec<(String, String, std::sync::mpsc::Sender<Result<(), archforge_ui_egui::BranchRefused>>)>>,
    branch_counts: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<archforge_ui_egui::BranchCounts, String>>)>>,
    reads: std::sync::Mutex<Vec<(String, ReadAnswer)>>,
    branch_version_reads: std::sync::Mutex<Vec<(String, String)>>,
    version_reads: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<archforge_ui_egui::VersionsPage, String>>>>,
    version_asks: std::sync::Mutex<Vec<Option<String>>>,
    branch_now: std::sync::Mutex<Option<String>>,
    branch_list: std::sync::Mutex<Option<Result<Vec<archforge_ui_egui::BranchEntry>, String>>>,
    branch_cut: std::sync::Mutex<bool>,
    branch_held: std::sync::Mutex<Option<Vec<std::sync::mpsc::Sender<Result<(Vec<archforge_ui_egui::BranchEntry>, bool), String>>>>>,
    branch_reads: std::sync::Mutex<usize>,
    restores: std::sync::Mutex<Vec<RestoreEnds>>,
    restore_dates: std::sync::Mutex<Vec<(String, String)>>,
    switches: std::sync::Mutex<Vec<SwitchEnds>>,
    switch_refused: std::sync::Mutex<Option<String>>,
}

#[expect(dead_code, reason = "the host keeps each branch switch's ends; the tests answer its check and move, not its unsaved mark")]
struct SwitchEnds {
    branch: String,
    check: ReadAnswer,
    unsaved: std::sync::Arc<std::sync::atomic::AtomicBool>,
    moved: RestoreEnds,
}

type RestoreEnds = (std::sync::mpsc::Sender<Result<(), archforge_ui_egui::replace::JobFailure>>, std::sync::mpsc::Sender<Result<bool, String>>);

type ReadAnswer = std::sync::mpsc::Sender<archforge_ui_egui::VersionRead>;

impl archforge_ui_egui::ProjectHost for SavingHost {
    fn restore_job(
        &self,
        _project: &std::path::Path,
        _commit: String,
        (saved_at, before_at): (String, String),
        _by: archforge_ui_egui::SavedBy,
        _repair: archforge_ui_egui::Repair,
    ) -> archforge_ui_egui::replace::Job {
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.restore_dates.lock().unwrap().push((saved_at, before_at));
        self.restores.lock().unwrap().push((answer, reading));
        archforge_ui_egui::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) }
    }

    fn current_branch(&self, _project: &std::path::Path) -> Option<String> {
        self.branch_now.lock().unwrap().clone()
    }

    fn branches(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(Vec<archforge_ui_egui::BranchEntry>, bool), String>> {
        *self.branch_reads.lock().unwrap() += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(held) = self.branch_held.lock().unwrap().as_mut() {
            held.push(tx);
            return rx;
        }
        let listed = self.branch_list.lock().unwrap().clone().unwrap_or(Ok(Vec::new()));
        let _ = tx.send(listed.map(|l| (l, *self.branch_cut.lock().unwrap())));
        rx
    }

    fn begin_branch_switch(&self, _project: &std::path::Path, branch: String) -> Result<archforge_ui_egui::BranchSwitch, String> {
        if let Some(why) = self.switch_refused.lock().unwrap().take() {
            return Err(why);
        }
        let (check, read) = std::sync::mpsc::channel();
        let unsaved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.switches.lock().unwrap().push(SwitchEnds { branch, check, unsaved: unsaved.clone(), moved: (answer, reading) });
        Ok(archforge_ui_egui::BranchSwitch {
            read,
            unsaved,
            job: archforge_ui_egui::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) },
        })
    }

    fn read_version(&self, _project: &std::path::Path, commit: String) -> std::sync::mpsc::Receiver<archforge_ui_egui::VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.reads.lock().unwrap().push((commit, tx));
        rx
    }

    fn read_branch_version(
        &self,
        project: &std::path::Path,
        branch: &str,
        commit: String,
    ) -> std::sync::mpsc::Receiver<archforge_ui_egui::VersionRead> {
        self.branch_version_reads.lock().unwrap().push((branch.to_string(), commit.clone()));
        self.read_version(project, commit)
    }

    fn create(
        &self,
        _folder: &std::path::Path,
        _name: &str,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn versions(
        &self,
        _project: &std::path::Path,
        after: Option<String>,
        limit: usize,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::VersionsPage, String>> {
        self.version_asks.lock().unwrap().push(after);
        let (tx, rx) = std::sync::mpsc::channel();
        self.version_limits.lock().unwrap().push(limit);
        self.version_reads.lock().unwrap().push(tx);
        rx
    }

    fn delete_branch(
        &self,
        _path: &std::path::Path,
        _branch: &str,
    ) -> std::sync::mpsc::Receiver<Result<Vec<archforge_mof::Uuid>, archforge_ui_egui::BranchNotDeleted>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_deletes.lock().unwrap().push(tx);
        rx
    }

    fn branch_name(&self, typed: &str) -> Result<String, String> {
        Some(typed.trim().to_lowercase().replace(' ', "-")).filter(|s| !s.is_empty()).ok_or_else(|| archforge_ui_egui::i18n::tr("Enter a name."))
    }

    fn create_branch(
        &self,
        _path: &std::path::Path,
        name: &str,
        start: Option<&str>,
    ) -> std::sync::mpsc::Receiver<Result<(), archforge_ui_egui::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_starts.lock().unwrap().push(start.map(str::to_string));
        self.branch_makes.lock().unwrap().push((name.to_string(), tx));
        rx
    }

    fn branch_counts(&self, _path: &std::path::Path, branch: &str) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::BranchCounts, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_counts.lock().unwrap().push((branch.to_string(), tx));
        rx
    }

    fn rename_branch(
        &self,
        _path: &std::path::Path,
        from: &str,
        to: &str,
    ) -> std::sync::mpsc::Receiver<Result<(), archforge_ui_egui::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_renames.lock().unwrap().push((from.to_string(), to.to_string(), tx));
        rx
    }

    fn open(&self, path: &std::path::Path) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.opens.lock().unwrap().push((path.to_path_buf(), tx));
        rx
    }

    fn open_on(
        &self,
        path: &std::path::Path,
        branch: Option<&str>,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        self.opened_on.lock().unwrap().push(branch.map(str::to_string));
        self.open(path)
    }

    fn write(&self, project: &std::path::Path, rows: archforge_mof::rows::Rows) {
        self.written.lock().unwrap().push((project.to_path_buf(), rows));
    }

    fn write_model(&self, project: &std::path::Path, model: archforge_mof::Frozen, notations: &'static archforge_notations::Notations) {
        let (tables, junctions) = notations.storage();
        let rows = std::thread::spawn(move || model.rows(&tables, &junctions)).join().unwrap().unwrap();
        self.write(project, rows);
    }

    fn writing(&self, _project: &std::path::Path) -> archforge_ui_egui::Writing {
        archforge_ui_egui::Writing { pending: false, error: self.write_error.lock().unwrap().clone().map(archforge_ui_egui::WriteError::Failed) }
    }

    fn close(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.closed.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn discard_and_close(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.discarded.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn close_without_writing(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.unwritten.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn save(
        &self,
        project: &std::path::Path,
        description: Option<String>,
        by: archforge_ui_egui::SavedBy,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Saved, archforge_ui_egui::SaveError>> {
        assert_eq!(project, std::path::Path::new("/tmp/Commerce platform.archforge"), "the save names the open project");
        self.descriptions.lock().unwrap().push(description);
        self.saved_by.lock().unwrap().push(by);
        let (tx, rx) = std::sync::mpsc::channel();
        self.saves.lock().unwrap().push(SaveAnswer(tx));
        rx
    }
}

fn saving_harness(opened: Option<archforge_ui_egui::Opened>, picked: Option<&str>) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    archforge_ui_egui::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let picked = picked.map(std::path::PathBuf::from);
    let services = Services {
        projects: Some(host.clone()),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(move |_| Picked::at_once(picked.clone()))),
        ..Services::default()
    };
    let mut shell = Shell::new(services, &archforge_notations::NOTATIONS, &SCREENS);
    if let Some(opened) = opened {
        shell.open_project(opened);
    }
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run_steps(4);
    (h, host)
}

fn commerce() -> archforge_ui_egui::Opened {
    archforge_ui_egui::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() }
}

fn start_replacing(
    h: &mut Harness<'static, Shell>,
    job: Option<archforge_ui_egui::replace::Job>,
) -> std::sync::mpsc::Sender<archforge_ui_egui::VersionRead> {
    let (read, answer) = std::sync::mpsc::channel();
    h.state_mut().begin_replacement(answer, job).unwrap();
    h.run_steps(4);
    read
}

trait Steps {
    fn steps(&mut self, n: usize);
}

impl Steps for Harness<'static, Shell> {
    fn steps(&mut self, n: usize) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut left = n;
        while left > 0 {
            assert!(std::time::Instant::now() < until, "still comparing");
            let waiting = archforge_ui_egui::testing::replacement_comparing(self.state_mut());
            self.run_steps(1);
            left -= usize::from(!waiting);
        }
    }
}

fn start_viewing(h: &mut Harness<'static, Shell>, commit: &str) {
    h.state_mut().view_version(commit).unwrap();
    h.run_steps(3);
}

fn answer_read(h: &mut Harness<'static, Shell>, host: &SavingHost, answer: archforge_ui_egui::VersionRead) {
    host.reads.lock().unwrap().remove(0).1.send(answer).unwrap();
    h.run_steps(4);
}

fn chat_and_a_version(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, archforge_ui_egui::chat_fixture::Rig, std::sync::Arc<SavingHost>, std::sync::Arc<archforge_mof::rows::Rows>) {
    let (mut h, rig) = chat_harness(theme, true);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let earlier = rows_now(&h);
    (h, rig, host, earlier)
}

fn chat_turns<'a>(h: &'a Harness<'static, Shell>) -> &'a [archforge_ui_egui::chat_panel::Turn] {
    &h.state().chat_panel.chat.as_ref().unwrap().turns
}

fn in_both<A, B>(fixture: impl Fn() -> (Harness<'static, Shell>, A, B), test: impl Fn(Harness<'static, Shell>, A, B)) {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, a, b) = fixture();
        h.state_mut().state.theme = theme;
        test(h, a, b);
    }
}

fn click_menu(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

fn open_file_with(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers, pointer: bool) {
    let (at, primary, none) = (rect_of(h, "strip.menu.file").center(), egui::PointerButton::Primary, egui::Modifiers::NONE);
    let click = if pointer {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.step();
        egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none }
    } else {
        let (action, target_tree) = (egui::accesskit::Action::Click, egui::accesskit::TreeId::ROOT);
        let target_node = archforge_ui_egui::widgets::egui_id("strip.menu.file").accesskit_id();
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_tree, target_node, data: None })
    };
    let press = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    h.input_mut().events.extend([click, press(true), press(false)]);
    h.step();
    assert_eq!(archforge_ui_egui::testing::open_menu(h.state()), Some("file"), "the click opened the bar's File menu");
}

const NOT_ALONE: [egui::Modifiers; 5] = [
    egui::Modifiers::SHIFT,
    egui::Modifiers::ALT,
    egui::Modifiers::CTRL,
    egui::Modifiers::MAC_CMD.plus(egui::Modifiers::COMMAND),
    egui::Modifiers::CTRL.plus(egui::Modifiers::COMMAND),
];

fn reached_in_properties(h: &mut Harness<'static, Shell>, id: &str) -> egui::Pos2 {
    let mut down = true;
    for _ in 0..120 {
        let body = h.state().panels.body.expect("the Properties body");
        let at = h.state().widgets().iter().find(|w| w.id == id).map(|w| egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0));
        if let Some(at) = at.filter(|at| body.contains(*at)) {
            return at;
        }
        let before = h.state().panels.scroll;
        h.event(egui::Event::PointerMoved(body.center()));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, if down { -120.0 } else { 120.0 }),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
        if (h.state().panels.scroll - before).abs() < 0.5 {
            assert!(down, "no control {id} in reach of the wheel in Properties");
            down = false;
        }
    }
    panic!("no control {id} in reach of the wheel in Properties");
}

const CONSTRAINT_APPLY: &str = "workspace.properties.constraint.apply";

const CONSTRAINT_CANCEL: &str = "workspace.properties.constraint.cancel";

fn order_properties(theme: ThemeKind) -> (Harness<'static, Shell>, String, String) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let order = named(&h, archforge_uml::CLASS, "Order").to_string();
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [order] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, order, nodes["Order"].clone())
}

fn in_view(h: &Harness<'static, Shell>, id: &str) -> Option<egui::Pos2> {
    let body = h.state().panels.body?;
    let w = h.state().widgets().iter().find(|w| w.id == id)?;
    Some(egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0)).filter(|at| body.contains(*at))
}

fn said_in_view(h: &Harness<'static, Shell>, said: &str) -> bool {
    fn walk(s: &egui::Shape, said: &str, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == said => out.push(t.galley.rect.translate(t.pos.to_vec2())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, said, out)),
            _ => {}
        }
    }
    let Some(body) = h.state().panels.body else { return false };
    let mut rects = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, said, &mut rects));
    rects.iter().any(|r| body.contains_rect(*r))
}

fn wheel_properties(h: &mut Harness<'static, Shell>, dy: f32) {
    let body = h.state().panels.body.expect("the Properties body");
    h.event(egui::Event::PointerMoved(body.center()));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
}

fn constraint_refused(theme: ThemeKind) -> Harness<'static, Shell> {
    let (mut h, _, node) = order_properties(theme);
    archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", serde_json::json!({ "nodes": [node] })).unwrap();
    h.run();
    let at = reached_in_properties(&mut h, "workspace.properties.constraints.add");
    click(&mut h, at);
    let edit = uml_of_mut(h.state_mut()).constraint.as_mut().expect("the editor");
    (edit.expression, edit.form, edit.form_chosen) = ("total > 0".into(), archforge_uml::constraints::Form::Braces, true);
    h.run();
    let before = in_view(&h, CONSTRAINT_APPLY).expect("the editor opened in view");
    click(&mut h, before);
    let edit = uml_of(h.state()).constraint.clone().expect("the editor stays open");
    assert_eq!(edit.refused_at, Some("show"), "{theme:?}: refused above the buttons");
    h
}

fn read_out(h: &Harness<'static, Shell>, words: &str, id: &str) {
    use egui_kittest::kittest::{NodeT, Queryable};
    let status = h.get_by_label(words).accesskit_node();
    assert_eq!((status.role(), status.live()), (egui::accesskit::Role::Status, egui::accesskit::Live::Polite), "{words}: read out");
    assert!(ids(h).iter().any(|i| i == id), "{words}: recorded as {id}");
}

fn alive_in(h: &Harness<'static, Shell>, id: archforge_mof::Uuid) -> bool {
    let st = h.state().session.as_ref().unwrap().doc();
    st.by_uuid(id).is_some_and(|o| st.is_alive(o))
}

fn in_both_appearances(check: impl Fn(ThemeKind)) {
    [ThemeKind::Light, ThemeKind::Dark].into_iter().for_each(check);
}

fn versions_panel(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().state.theme = theme;
    h.state_mut().services.projects = None;
    h.state_mut().versions = Default::default();
    host.version_reads.lock().unwrap().clear();
    let at = rect_of(&h, "workspace.explorers.source-control").center();
    click(&mut h, at);
    h.state_mut().services.projects = Some(host.clone());
    h.run_steps(2);
    (h, host)
}

fn versions_answer(h: &mut Harness<'static, Shell>, host: &SavingHost, answer: Result<archforge_ui_egui::VersionsPage, String>) {
    h.run_steps(2);
    let reply = host.version_reads.lock().unwrap().pop().expect("a read was asked for");
    reply.send(answer).unwrap();
    h.run_steps(2);
}

fn has_id(h: &Harness<'static, Shell>, id: &str) -> bool {
    ids(h).iter().any(|i| i == id)
}

fn version_row(hash: &str, description: Option<&str>, by: (Option<&str>, bool), date: &str) -> archforge_ui_egui::VersionEntry {
    let (description, author) = (description.map(str::to_string), by.0.map(str::to_string));
    archforge_ui_egui::VersionEntry { hash: hash.into(), description, author, by_agent: by.1, date: date.into(), previous: None, shared: false }
}

fn compared(h: &mut Harness<'static, Shell>) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    h.run_steps(2);
    while archforge_ui_egui::testing::comparing(h.state()) {
        assert!(std::time::Instant::now() < until, "the comparison answered");
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn found(n: u8) -> archforge_notations::differences::Difference {
    use archforge_notations::differences::{Area, ChangeKind, Difference};
    Difference {
        id: archforge_mof::Uuid([n; 16]),
        class: archforge_core::SKILL,
        area: Area::Model,
        kind: ChangeKind::Changed,
        name: None,
        path: vec![],
        converted: None,
        retyped: None,
        value_types: None,
    }
}

fn class_properties(class: &str) -> (Harness<'static, Shell>, archforge_mof::Uuid) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    let st = h.state().session.as_ref().unwrap().doc();
    let c = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == class).unwrap();
    let id = st.uuid(c).unwrap();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, id)
}

fn st_index(st: &archforge_mof::Store, package: archforge_mof::Obj) -> usize {
    archforge_uml::commands::all_packages(st).iter().position(|p| *p == package).unwrap()
}

fn chat_harness(theme: ThemeKind, ready: bool) -> (Harness<'static, Shell>, archforge_ui_egui::chat_fixture::Rig) {
    archforge_ui_egui::i18n::set_language("en");
    let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, &archforge_notations::NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/tmp/Commerce platform.archforge".into(),
        ..Default::default()
    });
    let rig =
        archforge_ui_egui::chat_fixture::sample(&mut shell, ready, archforge_uml_ui::snapshot::uml_ui::open_sample, (archforge_uml::CLASS, "Order"))
            .unwrap();
    let h = harness_over(shell);
    (h, rig)
}

fn ask_in_chat(h: &mut Harness<'static, Shell>, text: &str) {
    let at = rect_of(h, "workspace.chat.composer").center();
    click(h, at);
    h.event(egui::Event::Text(text.into()));
    h.run();
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
    h.ctx.memory_mut(|m| m.surrender_focus(archforge_ui_egui::widgets::egui_id("workspace.chat.composer")));
    h.run();
}

fn chat_event(h: &mut Harness<'static, Shell>, rig: &archforge_ui_egui::chat_fixture::Rig, event: archforge_ui_egui::chat::ChatEvent) {
    let key = archforge_ui_egui::chat_fixture::key(h.state());
    assert!(rig.agents.emit(&key, event), "the shell takes the conversation's events");
    h.run();
}

fn painted_times(h: &Harness<'static, Shell>, text: &str) -> usize {
    painted(h).iter().filter(|t| t.as_str() == text).count()
}

fn kept_chat(h: &Harness<'static, Shell>, rig: &archforge_ui_egui::chat_fixture::Rig) -> archforge_ui_egui::chat_store::fake::Kept {
    let id = h.state().chat_panel.chat.as_ref().map(|c| c.id).unwrap();
    rig.store.kept(id).unwrap()
}

fn chat_calls(rig: &archforge_ui_egui::chat_fixture::Rig) -> (usize, usize, usize, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let c = &rig.agents.calls;
    (c.start.load(Relaxed), c.send.load(Relaxed), c.stop.load(Relaxed), c.end.load(Relaxed))
}

fn failed_turn(kind: archforge_ui_egui::chat::FailureKind) -> archforge_ui_egui::chat::ChatEvent {
    archforge_ui_egui::chat::ChatEvent::TurnEnded(archforge_ui_egui::chat::TurnEnd::Failed(archforge_ui_egui::chat::ChatFailure {
        kind,
        detail: "x".into(),
        reset: None,
    }))
}

fn sent_texts(rig: &archforge_ui_egui::chat_fixture::Rig) -> Vec<String> {
    rig.agents.sent.lock().unwrap().iter().map(|(_, t)| t.clone()).collect()
}

fn harness_over(shell: Shell) -> Harness<'static, Shell> {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h
}

fn paid_by(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, archforge_mof::Uuid) {
    let (mut h, _) = related_sample_in(theme, size);
    let paid = {
        let st = h.state().session.as_ref().unwrap().doc();
        let a =
            st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION) && archforge_core::name_of(st, *o) == "paid by").unwrap();
        st.uuid(a).unwrap()
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [paid.to_string()] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, paid)
}

fn typed_multiplicity(h: &Harness<'static, Shell>, i: usize) -> String {
    uml_of(h.state()).ends.as_ref().unwrap().multiplicity[i].clone()
}

fn retype(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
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

fn opened_links(h: &Harness<'static, Shell>) -> Vec<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(u) => Some(u.url.clone()),
            _ => None,
        })
        .collect()
}

fn attribute_row(h: &Harness<'static, Shell>, id: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::figures::attribute_text(st, st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap())
}

fn edit_attribute(h: &mut Harness<'static, Shell>, id: &str) {
    let row = rect_of(h, &format!("workspace.properties.attribute.{id}")).left_center() + egui::vec2(20.0, 0.0);
    h.event(egui::Event::PointerMoved(row));
    h.run();
    let at = rect_of(h, &format!("workspace.properties.attribute.{id}.edit")).center();
    click(h, at);
    assert_eq!(uml_of(h.state()).member.as_ref().and_then(|e| e.target).map(|t| t.to_string()).as_deref(), Some(id));
}

fn both_modifiers_open(theme: ThemeKind, changed: &[usize]) -> Harness<'static, Shell> {
    let (mut h, made) = modifiers_sample(theme);
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made["holds"]] })).unwrap();
    h.run();
    for i in [0, 1] {
        let at = rect_of(&h, &format!("workspace.properties.end.{i}.modifiers")).center();
        click(&mut h, at);
    }
    for i in changed {
        let at = rect_of(&h, &format!("workspace.properties.end.{i}.read-only")).center();
        click(&mut h, at);
    }
    h
}
