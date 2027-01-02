use super::*;

#[test]
fn deleting_a_nameless_association_class_from_models_names_it_by_its_ends() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = templates_sample(theme);
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let ac = run("uml.association-class.add", serde_json::json!({ "from": made["Order"], "to": made["Entity"] }));
        for (element, x) in [(&made["Order"], 200), (&made["Entity"], 700)] {
            run("diagram.place", serde_json::json!({ "diagram": made["diagram"], "element": element, "x": x, "y": 500 }));
        }
        run("diagram.connect-all", serde_json::json!({ "diagram": made["diagram"] }));
        run("view.select", serde_json::json!({ "ids": [] }));
        let all: Vec<archforge_mof::Uuid> = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.alive().filter_map(|o| st.uuid(o).ok()).collect()
        };
        h.state_mut().explorer.expanded.extend(all);
        h.run();
        let rows = archforge_ui_egui::testing::models_rows(
            archforge_ui_egui::testing::notation_uis(h.state()),
            h.state().session.as_ref().unwrap().doc(),
            &h.state().explorer,
        );
        let row = rows.iter().find(|r| r.id.to_string() == ac).expect("its row in Models");
        assert_eq!(row.label, "", "{theme:?}: a nameless row");
        let id = format!("workspace.explorer.row.{}", row.id);
        let said = archforge_ui_egui::testing::said(&h, &id).map(|(name, ..)| name);
        assert_eq!(said.as_deref(), Some("Order → Entity"), "{theme:?}: said as the dialog calls it (AR-899)");
        let at = rect_of(&h, &id).center();
        click(&mut h, at);
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        h.run();
        let asked = h.state().explorer.delete.clone().expect("the dialog asks: a diagram shows it");
        assert_eq!(asked.name, "Order → Entity", "{theme:?}");
        assert_eq!(delete_title(&h), "Delete Order → Entity from the model?", "{theme:?}");
        let at = rect_of(&h, "workspace.explorer.delete.cancel").center();
        click(&mut h, at);
        assert!(h.state().explorer.delete.is_none());
    }
}

#[test]
fn the_explorer_s_refusals_are_read_out_as_a_status() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        select_named(&mut h, archforge_uml::PACKAGE, "Types");
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let said = "Types keeps the built-in types, so it stays while it holds them";
        read_out(&h, said, "workspace.explorer.notice");
        select_named(&mut h, archforge_uml::CLASS, "Customer");
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        assert_eq!(h.state().explorer.notice, None, "{theme:?}: gone with the next Delete");
        assert!(h.query_by_label(said).is_none(), "{theme:?}: and no longer read out");
        h.state_mut().explorer.delete = None;
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
        h.state_mut().explorer.rename.as_mut().expect("F2 opens the name").text = String::new();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let refused = h.state().explorer.rename.as_ref().and_then(|r| r.refused.clone()).expect("an empty name is refused");
        assert_eq!(refused, archforge_ui_egui::i18n::tr("A name can't be empty."), "{theme:?}: in Properties' words (AR-427)");
        read_out(&h, &refused, "workspace.explorer.rename.notice");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().explorer.rename.is_none(), "{theme:?}: Escape closes the name");
        assert!(h.query_by_label(&refused).is_none(), "{theme:?}: and its refusal is no longer read out");
    }
}

#[test]
fn a_package_whose_diagrams_cannot_move_up_stays_and_models_says_why() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let s = h.state_mut().session.as_mut().unwrap();
        let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
        let vertrieb = id("uml.package.add", serde_json::json!({ "name": "Vertrieb" }));
        let archiv = id("uml.package.add", serde_json::json!({ "name": "Archiv", "parent": vertrieb }));
        id("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": archiv, "name": "Archiv" }));
        select_named(&mut h, archforge_uml::PACKAGE, "Archiv");
        let before = h.state().session.as_ref().unwrap().token();
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let said = h.state().explorer.notice.clone().unwrap_or_default();
        assert!(said.starts_with("Vertrieb hat noch kein UML-Strukturdiagramm"), "{theme:?}: {said}");
        read_out(&h, &said, "workspace.explorer.notice");
        assert_eq!(h.state().session.as_ref().unwrap().token(), before, "{theme:?}: nothing changed");
        assert!(h.state().canvas.toast.is_none(), "{theme:?}: no Undo offered");
    }
    archforge_ui_egui::i18n::set_language("en");
}

pub(super) fn painted_whole(h: &Harness<'static, Shell>, words: &str) -> Option<egui::Rect> {
    fn walk(s: &egui::Shape, words: &str) -> Option<egui::Rect> {
        match s {
            egui::Shape::Text(t) => (t.galley.text() == words && !t.galley.elided).then(|| t.visual_bounding_rect()),
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, words)),
            _ => None,
        }
    }
    h.output().shapes.iter().find_map(|c| walk(&c.shape, words))
}

#[test]
fn a_refusal_in_models_reads_whole_and_covers_no_row() {
    in_both_appearances(|theme| {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 520.0));
        let s = h.state_mut().session.as_mut().unwrap();
        let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
        let parent = id("uml.package.add", serde_json::json!({ "name": "Parent" }));
        let child = id("uml.package.add", serde_json::json!({ "name": "Child", "parent": parent }));
        id("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": child, "name": "Child" }));
        for n in 0..12 {
            id("uml.package.add", serde_json::json!({ "name": format!("Zone {n:02}") }));
        }
        let last = id("uml.package.add", serde_json::json!({ "name": "Zoo" }));
        let spare = id("uml.package.add", serde_json::json!({ "name": "Spare" }));
        h.run();
        let child = archforge_mof::Uuid::parse(&child).unwrap();
        delete_in_models(&mut h, child);
        h.run();
        let said = "Parent has no UML structure diagram yet to take this package's diagrams. Create a UML structure diagram for it first. Nothing was changed.";
        read_out(&h, said, "workspace.explorer.notice");
        assert!(painted_whole(&h, said).is_some(), "{theme:?}: not cut");
        let foot = rect_of(&h, "workspace.explorer.notice");
        assert!(foot.height() > 20.0, "{theme:?}: on more than one line, {foot:?}");
        let row = format!("workspace.explorer.row.{last}");
        assert!(!ids(&h).contains(&row), "{theme:?}: the last row is below what shows");
        h.event(egui::Event::PointerMoved(egui::pos2(foot.center().x, foot.top() - 60.0)));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -5000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
        let foot = rect_of(&h, "workspace.explorer.notice");
        assert!(rect_of(&h, &row).bottom() <= foot.top(), "{theme:?}: {:?} above {foot:?}", rect_of(&h, &row));

        h.state_mut().explorer.notice = None;
        h.state_mut().state.explorer_collapsed = true;
        let canvas = h.state().canvas.active.unwrap().to_string();
        for (n, package) in [child.to_string(), spare.clone()].iter().enumerate() {
            let at = serde_json::json!({ "diagram": canvas, "element": package, "x": 900.0, "y": 100.0 + 200.0 * n as f64 });
            archforge_ui_egui::testing::run(h.state_mut(), "diagram.place", at).unwrap();
        }
        let delete_card = |h: &mut Harness<'static, Shell>, package: &str| {
            archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [package] })).unwrap();
            h.state_mut().canvas.focused = true;
            h.run();
            key(h, egui::Key::Delete, egui::Modifiers::SHIFT);
            h.run();
        };
        delete_card(&mut h, &child.to_string());
        assert_eq!(h.state().explorer.delete, None, "{theme:?}: nothing to ask of a package that stays");
        assert_eq!(h.state().explorer.notice, None, "{theme:?}: nobody would read it there");
        read_out(&h, said, "workspace.canvas.notice");
        assert!(painted_whole(&h, said).is_some(), "{theme:?}: whole over the canvas");
        delete_card(&mut h, &spare);
        let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
        click(&mut h, at);
        assert_eq!(h.state().canvas.notice, None, "{theme:?}: gone with the next delete, which went through");
    });
}

#[test]
fn the_row_a_delete_is_refused_for_stays_in_view() {
    in_both_appearances(|theme| {
        for height in [520.0, 400.0] {
            let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, height));
            let s = h.state_mut().session.as_mut().unwrap();
            let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
            for n in 0..12 {
                id("uml.package.add", serde_json::json!({ "name": format!("Area {n:02}") }));
            }
            let parent = id("uml.package.add", serde_json::json!({ "name": "Parent" }));
            let child = id("uml.package.add", serde_json::json!({ "name": "Child", "parent": parent }));
            id("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": child, "name": "Child" }));
            let row = format!("workspace.explorer.row.{child}");
            archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [child] })).unwrap();
            h.run();
            h.state_mut().explorer.scroll.offset -= 16.0;
            h.run();
            let before = rect_of(&h, &row);
            h.state_mut().explorer.focused = true;
            key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
            h.run();
            let said = "Parent has no UML structure diagram yet to take this package's diagrams. Create a UML structure diagram for it first. Nothing was changed.";
            assert!(painted_whole(&h, said).is_some(), "{theme:?} {height}: not cut");
            let (foot, after) = (rect_of(&h, "workspace.explorer.notice"), rect_of(&h, &row));
            assert!(before.bottom() > foot.top(), "{theme:?} {height}: the row was where the refusal is now, {before:?}");
            assert!(after.bottom() <= foot.top(), "{theme:?} {height}: {after:?} above {foot:?}");
        }
    });
}

#[test]
fn a_refusal_in_diagrams_reads_whole_above_the_footer() {
    in_both_appearances(|theme| {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let said = "Billing has another element's diagram as its default, so that diagram stays. \
                    Create a UML structure diagram for Billing first, then choose it as its default diagram.";
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        h.state_mut().diagrams.notice = Some(said.into());
        h.run();
        read_out(&h, said, "workspace.diagrams.notice");
        assert!(painted_whole(&h, said).is_some(), "{theme:?}: not cut");
        let foot = rect_of(&h, "workspace.diagrams.notice");
        let title = painted_whole(&h, &"Model behind this diagram".to_uppercase()).expect("the footer shows");
        assert!(foot.bottom() < title.top(), "{theme:?}: {foot:?} above the footer at {title:?}");
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 400.0));
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        h.state_mut().diagrams.notice = Some(said.into());
        h.run();
        assert!(painted_whole(&h, said).is_some(), "{theme:?}: not cut in a low window");
        let foot = rect_of(&h, "workspace.diagrams.notice");
        let above = ids(&h).iter().any(|id| id.starts_with("workspace.diagrams.row.") && rect_of(&h, id).bottom() <= foot.top());
        assert!(above, "{theme:?}: a diagram's row shows whole above {foot:?}");
        let long = format!("{}{said}", "Billing and settlement of every partner contract ".repeat(8));
        let footer = "Model behind this diagram".to_uppercase();
        for (words, shows) in [(long.as_str(), false), ("Billing stays.", true)] {
            let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 620.0));
            h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
            h.state_mut().state.explorer_width = 240.0;
            h.state_mut().diagrams.notice = Some(words.into());
            h.run();
            assert!(painted_whole(&h, words).is_some(), "{theme:?}: {words} not cut");
            assert_eq!(painted_whole(&h, &footer).is_some(), shows, "{theme:?}: the footer beside {words}");
        }
    });
}

#[test]
fn a_hand_up_that_would_clash_by_name_is_refused_in_models_and_changes_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let (orders, orders_d) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
            let orders = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Orders", "parent": sales.to_string() })).unwrap().value);
            own_diagram(s, sales);
            let orders_d = own_diagram(s, orders);
            for (package, name) in [(sales, "Customer"), (orders, "customer")] {
                s.execute("uml.class.add", &serde_json::json!({ "package": package.to_string(), "name": name })).unwrap();
            }
            (orders, orders_d)
        };
        archforge_ui_egui::canvas::open(h.state_mut(), orders_d);
        h.run();
        let state = |h: &Harness<'static, Shell>| {
            let s = h.state().session.as_ref().unwrap();
            (s.token(), s.can_undo(), s.can_redo(), s.is_dirty(), h.state().canvas.tabs.clone())
        };
        let before = state(&h);
        delete_in_models(&mut h, orders);
        let said = h.state().explorer.notice.clone().unwrap_or_default();
        assert!(said.contains("named Customer already"), "{theme:?}: {said}");
        read_out(&h, &said, "workspace.explorer.notice");
        assert_eq!(state(&h), before, "{theme:?}: nothing changed");
        assert_eq!(h.state().canvas.active, Some(orders_d), "{theme:?}: still shown");
        assert!(h.state().canvas.toast.is_none(), "{theme:?}: no Undo offered");
    }
}

#[test]
fn the_diagrams_panel_s_notice_is_read_out_as_a_status() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        let said = "The diagram could not be opened";
        h.state_mut().diagrams.notice = Some(said.into());
        h.run();
        read_out(&h, said, "workspace.diagrams.notice");
        let row = ids(&h).into_iter().find(|i| i.starts_with("workspace.diagrams.row.")).expect("a diagram is listed");
        let at = rect_of(&h, &row).center();
        click(&mut h, at);
        assert_eq!(h.state().diagrams.notice, None, "{theme:?}: gone once a diagram is opened");
        assert!(h.query_by_label(said).is_none(), "{theme:?}: and no longer read out");
    }
}

#[test]
fn a_package_added_with_nothing_selected_takes_a_name_free_in_the_root_package() {
    use archforge_shell_api::notation_ui::NotationUi;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let names = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        let root = archforge_uml::commands::root_package(st).expect("the root package");
        archforge_uml::commands::subpackages(st, root).into_iter().map(|p| archforge_core::name_of(st, p)).collect::<Vec<_>>()
    };
    for _ in 0..2 {
        let added = archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::UmlUi.add(cx, "package", None)).expect("a package offer");
        assert!(added.as_ref().err().is_none(), "{:?}", added.err());
        h.run();
    }
    assert_eq!(names(&h), ["Package 1", "Package 2"], "the second package is named apart from the first, both in the root");
}

#[test]
fn a_nested_package_deleted_through_the_dialog_says_where_its_contents_went_and_then_the_rule() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let payment = named(&h, archforge_uml::CLASS, "Payment").to_string();
        let (pkg, outer) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&payment).unwrap()).unwrap()).unwrap();
            (st.uuid(p).unwrap().to_string(), archforge_core::name_of(st, p))
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let profile = id(s.execute("uml.profile.add", &serde_json::json!({ "name": "Layers" })).unwrap().value);
        let module = serde_json::json!({ "profile": profile, "name": "Module", "extends": ["Package"] });
        let module = id(s.execute("uml.stereotype.add", &module).unwrap().value);
        s.execute("uml.profile.apply", &serde_json::json!({ "package": pkg, "profile": profile })).unwrap();
        let inner = id(s.execute("uml.package.add", &serde_json::json!({ "parent": pkg, "name": "Inner" })).unwrap().value);
        s.execute("uml.class.add", &serde_json::json!({ "package": inner, "name": "Held" })).unwrap();
        s.execute("uml.stereotype.apply", &serde_json::json!({ "element": inner, "stereotype": module })).unwrap();
        let rule = serde_json::json!({ "context": payment, "name": "kept", "expression": "x", "constrained": [inner, payment] });
        s.execute("uml.constraint.add", &rule).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [inner] })).unwrap();
        h.run();
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: its stereotype application makes Models ask"));
        let moved = asked.hands_to.iter().map(|h| (h.to.clone(), h.held)).collect::<Vec<_>>();
        assert_eq!(moved, [(outer.clone(), true)], "{theme:?}: what it holds moves to its parent");
        let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
        click(&mut h, at);
        let toast = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
        let want = format!("Inner removed; what it held moved to {outer} · kept now constrains Payment only");
        assert_eq!(toast, Some(want), "{theme:?}");
    }
}

#[test]
fn a_nested_package_s_delete_dialog_counts_only_what_goes_with_the_package() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let payment = named(&h, archforge_uml::CLASS, "Payment").to_string();
        let (pkg, d) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&payment).unwrap()).unwrap()).unwrap();
            (st.uuid(p).unwrap().to_string(), h.state().canvas.active.unwrap().to_string())
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let billing = run("uml.package.add", serde_json::json!({ "parent": pkg, "name": "Billing" }));
        let invoice = run("uml.class.add", serde_json::json!({ "package": billing, "name": "Invoice" }));
        let audit = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Audit" }));
        let associations = [&payment, &audit].map(|to| run("uml.association.add", serde_json::json!({ "from": invoice, "to": to })));
        let node = run("diagram.place", serde_json::json!({ "diagram": d, "element": billing, "x": 900, "y": 640 }));
        let ask = |h: &mut Harness<'static, Shell>| {
            archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [node] })).unwrap();
            h.state_mut().canvas.focused = true;
            h.run();
            key(h, egui::Key::Delete, egui::Modifiers::SHIFT);
            h.run();
            h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: the dialog asks"))
        };
        let said = |h: &Harness<'static, Shell>| painted(h).into_iter().filter(|t| t.contains("relationship")).collect::<Vec<_>>();
        assert_eq!(ask(&mut h).consequences, Vec::<String>::new(), "{theme:?}: Invoice's associations stay, handed up with it");
        assert_eq!(said(&h), Vec::<String>::new(), "{theme:?}: no relationship line");
        h.state_mut().explorer.delete = None;
        let s = h.state_mut().session.as_mut().unwrap();
        let p = serde_json::json!({ "client": payment, "supplier": billing });
        let dependency = s.execute("uml.dependency.add", &p).unwrap().value["id"].as_str().unwrap().to_string();
        assert_eq!(ask(&mut h).consequences, ["1 relationship goes with it."], "{theme:?}: the dependency on Billing goes with it");
        assert!(said(&h).iter().any(|t| t.contains("1 relationship goes with it.")), "{theme:?}: {:?}", said(&h));
        let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
        click(&mut h, at);
        let alive = |h: &Harness<'static, Shell>, id: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o))
        };
        assert!(!alive(&h, &billing) && !alive(&h, &dependency), "{theme:?}: Billing went with its dependency");
        assert!(associations.iter().all(|a| alive(&h, a)), "{theme:?}: the associations stayed, as the dialog said");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let profile = run("uml.profile.add", serde_json::json!({ "name": "Layers" }));
        let module = run("uml.stereotype.add", serde_json::json!({ "profile": profile, "name": "Module", "extends": ["Package"] }));
        run("uml.profile.apply", serde_json::json!({ "package": pkg, "profile": profile }));
        run("uml.stereotype.apply", serde_json::json!({ "element": billing, "stereotype": module }));
        run("view.select", serde_json::json!({ "ids": [billing] }));
        h.run();
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: its stereotype application makes Models ask"));
        assert_eq!(
            asked.consequences,
            ["1 relationship goes with it.", "1 stereotype application goes with it: «Module» on Billing."],
            "{theme:?}: the dependency alone"
        );
        assert!(said(&h).iter().any(|t| t.contains("1 relationship goes with it.")), "{theme:?}: {:?}", said(&h));
    }
}

#[test]
fn a_nested_package_s_removal_counts_the_diagrams_it_hands_up_and_the_relationships_that_go() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let [payment, order] = ["Payment", "Order"].map(|n| named(&h, archforge_uml::CLASS, n).to_string());
        let (pkg, outer) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&payment).unwrap()).unwrap()).unwrap();
            (st.uuid(p).unwrap().to_string(), archforge_core::name_of(st, p))
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let billing = run("uml.package.add", serde_json::json!({ "parent": pkg, "name": "Billing" }));
        let invoice = run("uml.class.add", serde_json::json!({ "package": billing, "name": "Invoice" }));
        let diagram = |name: &str| serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": billing, "name": name });
        let mut diagrams = vec![run("diagram.add", diagram("Billing"))];
        let remove = |h: &mut Harness<'static, Shell>| {
            archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [billing] })).unwrap();
            h.run();
            archforge_ui_egui::explorer::remove_selection(h.state_mut());
            a_while_later(h);
            h.run();
        };
        let toast = |h: &Harness<'static, Shell>| h.state().canvas.toast.as_ref().map(|t| (t.text.clone(), t.undo_label.is_some()));
        let back = |h: &mut Harness<'static, Shell>, diagrams: &[String], language: &str| {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.state_mut().canvas.toast = None;
            h.run();
            let st = h.state().session.as_ref().unwrap().doc();
            let o = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
            assert_eq!(archforge_uml::commands::package_of(st, o(&invoice)), Some(o(&billing)), "{theme:?}, {language}: Invoice back in Billing");
            let held: Vec<_> = diagrams.iter().map(|d| o(d)).collect();
            assert_eq!(archforge_diagram::views_of(st, o(&billing)).0, held, "{theme:?}, {language}: its diagrams back with it");
        };
        for (language, one, two) in [("en", "1 diagram moved to", "2 diagrams moved to"), ("de", "1 Diagramm nach", "2 Diagramme nach")] {
            h.state_mut().state.language = language.into();
            h.run();
            let lead = archforge_ui_egui::i18n::fmt(
                &archforge_ui_egui::i18n::tr("{name} removed; what it held moved to {parent}"),
                &[("name", "Billing"), ("parent", &outer)],
            );
            let moved = |count: &str| if language == "de" { format!("{count} {outer} verschoben") } else { format!("{count} {outer}") };
            for count in [one, two] {
                if count == two {
                    let s = h.state_mut().session.as_mut().unwrap();
                    diagrams.push(s.execute("diagram.add", &diagram("Billing detail")).unwrap().value["id"].as_str().unwrap().to_string());
                }
                remove(&mut h);
                assert!(h.state().explorer.delete.is_none(), "{theme:?}, {language}: nothing goes with it, so nothing is asked");
                let want = format!("{lead} · {}", moved(count));
                assert_eq!(toast(&h), Some((want.clone(), true)), "{theme:?}, {language}");
                assert!(painted_has(&h, &want), "{theme:?}, {language}: {:?}", painted(&h));
                back(&mut h, &diagrams, language);
                if count == two {
                    h.state_mut().session.as_mut().unwrap().undo().unwrap();
                    diagrams.pop();
                }
            }
        }
        let s = h.state_mut().session.as_mut().unwrap();
        diagrams.push(s.execute("diagram.add", &diagram("Billing detail")).unwrap().value["id"].as_str().unwrap().to_string());
        let dependencies = [&payment, &order].map(|client| {
            let p = serde_json::json!({ "client": client, "supplier": billing });
            s.execute("uml.dependency.add", &p).unwrap().value["id"].as_str().unwrap().to_string()
        });
        for (language, preview, counts) in [
            ("en", format!("2 diagrams move to {outer}."), format!("2 diagrams moved to {outer} · 2 relationships removed")),
            ("de", format!("2 Diagramme werden nach {outer} verschoben."), format!("2 Diagramme nach {outer} verschoben · 2 Beziehungen entfernt")),
        ] {
            h.state_mut().state.language = language.into();
            h.run();
            remove(&mut h);
            let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}, {language}: the dependencies make Models ask"));
            assert_eq!(asked.removal.handed_up, [preview.as_str()], "{theme:?}, {language}");
            assert!(painted_has(&h, &preview), "{theme:?}, {language}: {:?}", painted(&h));
            let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
            click(&mut h, at);
            let lead = archforge_ui_egui::i18n::fmt(
                &archforge_ui_egui::i18n::tr("{name} removed; what it held moved to {parent}"),
                &[("name", "Billing"), ("parent", &outer)],
            );
            assert_eq!(toast(&h), Some((format!("{lead} · {counts}"), true)), "{theme:?}, {language}");
            back(&mut h, &diagrams, language);
            let st = h.state().session.as_ref().unwrap().doc();
            let alive = |id: &String| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o));
            assert!(dependencies.iter().all(alive), "{theme:?}, {language}: both dependencies back");
        }
        h.state_mut().state.language = "en".into();
        h.run();
    }
}

#[test]
fn a_nested_package_with_a_dependency_on_it_asks_from_models() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let payment = named(&h, archforge_uml::CLASS, "Payment").to_string();
        let (pkg, outer) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&payment).unwrap()).unwrap()).unwrap();
            (st.uuid(p).unwrap().to_string(), archforge_core::name_of(st, p))
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let billing = run("uml.package.add", serde_json::json!({ "parent": pkg, "name": "Billing" }));
        run("uml.class.add", serde_json::json!({ "package": billing, "name": "Invoice" }));
        let calm = run("uml.package.add", serde_json::json!({ "parent": pkg, "name": "Calm" }));
        run("uml.dependency.add", serde_json::json!({ "client": payment, "supplier": billing }));
        let remove = |h: &mut Harness<'static, Shell>, id: &str| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            h.run();
            archforge_ui_egui::explorer::remove_selection(h.state_mut());
            h.run();
        };
        let alive = |h: &Harness<'static, Shell>, id: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o))
        };
        remove(&mut h, &billing);
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: the dependency on Billing makes Models ask"));
        assert_eq!(asked.consequences, ["1 relationship goes with it."], "{theme:?}");
        assert!(alive(&h, &billing), "{theme:?}: nothing removed unasked");
        assert!(painted_has(&h, "1 relationship goes with it."), "{theme:?}: {:?}", painted(&h));
        assert!(painted_has(&h, &format!("What it holds moves to {outer}.")), "{theme:?}: {:?}", painted(&h));
        let at = rect_of(&h, "workspace.explorer.delete.cancel").center();
        click(&mut h, at);
        assert!(h.state().explorer.delete.is_none() && alive(&h, &billing), "{theme:?}: cancelled, Billing stays");
        remove(&mut h, &calm);
        assert!(h.state().explorer.delete.is_none(), "{theme:?}: nothing goes with Calm, so nothing is asked");
        assert!(!alive(&h, &calm), "{theme:?}: Calm went at once");
        let toast = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
        assert_eq!(toast.as_deref(), Some("Calm removed"), "{theme:?}");
    }
}

#[test]
fn a_second_click_and_f2_open_the_name_of_a_class_an_interface_and_a_package_in_models() {
    let (mut h, _) = related_sample();
    let commerce = named(&h, archforge_uml::PACKAGE, "Commerce");
    let payable = {
        let s = h.state_mut().session.as_mut().unwrap();
        let out = s.execute("uml.interface.add", &serde_json::json!({ "package": commerce.to_string(), "name": "Payable" })).unwrap();
        archforge_mof::Uuid::parse(out.value["id"].as_str().unwrap()).unwrap()
    };
    let order = named(&h, archforge_uml::CLASS, "Order");
    for (id, name) in [(order, "Order"), (payable, "Payable"), (commerce, "Commerce")] {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
        h.state_mut().explorer.focused = true;
        h.run();
        let row = rect_of(&h, &format!("workspace.explorer.row.{id}")).center();
        click(&mut h, row);
        let rename = h.state().explorer.rename.clone().unwrap_or_else(|| panic!("a second click opens {name}'s name"));
        assert_eq!((rename.target, rename.text.as_str()), (id, name));
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().explorer.rename.is_none(), "Escape closes it");
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
        let rename = h.state().explorer.rename.clone().unwrap_or_else(|| panic!("F2 opens {name}'s name"));
        assert_eq!((rename.target, rename.text.as_str()), (id, name));
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
}

#[test]
fn an_objects_row_says_its_header_and_renames_by_its_own_name_in_models() {
    let (mut h, _) = related_sample();
    let commerce = named(&h, archforge_uml::PACKAGE, "Commerce");
    let order = named(&h, archforge_uml::CLASS, "Order");
    let made = |h: &mut Harness<'static, Shell>, name: &str| {
        let s = h.state_mut().session.as_mut().unwrap();
        let params = serde_json::json!({ "package": commerce.to_string(), "name": name, "classifiers": [order.to_string()] });
        let out = s.execute("uml.object.add", &params).unwrap();
        archforge_mof::Uuid::parse(out.value["id"].as_str().unwrap()).unwrap()
    };
    let don = made(&mut h, "don");
    let someone = made(&mut h, "");
    h.state_mut().explorer.expanded.insert(commerce);
    h.run();
    for (id, header, name) in [(don, "don : Order", "don"), (someone, ": Order", "")] {
        assert!(painted(&h).iter().any(|t| t == header), "its row says {header}");
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
        h.state_mut().explorer.focused = true;
        h.run();
        let row = rect_of(&h, &format!("workspace.explorer.row.{id}")).center();
        click(&mut h, row);
        let rename = h.state().explorer.rename.clone().unwrap_or_else(|| panic!("a second click opens {header}'s name"));
        assert_eq!((rename.target, rename.text.as_str()), (id, name));
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
        let rename = h.state().explorer.rename.clone().unwrap_or_else(|| panic!("F2 opens {header}'s name"));
        assert_eq!((rename.target, rename.text.as_str()), (id, name));
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    h.state_mut().explorer.focused = true;
    key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
    h.event(egui::Event::Text("eve".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(archforge_uml::objects::header(st, st.by_uuid(someone).unwrap()), "eve : Order");
    let before = h.state().session.as_ref().unwrap().revision();
    let row = rect_of(&h, &format!("workspace.explorer.row.{commerce}")).center();
    right_click(&mut h, row);
    let at = rect_of(&h, "workspace.explorer.contextMenu.newInside").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.explorer.contextMenu.newInside.object").center();
    click(&mut h, at);
    assert_eq!(h.state().session.as_ref().unwrap().revision(), before + 1, "one step");
    let rename = h.state().explorer.rename.clone().expect("its name opens in place");
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(archforge_uml::objects::header(st, st.by_uuid(rename.target).unwrap()), ":", "anonymous and unclassified");
    assert_eq!(rename.text, "");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [don.to_string()] })).unwrap();
    let before = h.state().session.as_ref().unwrap().revision();
    archforge_ui_egui::explorer::remove_selection(h.state_mut());
    h.run();
    assert!(h.state().explorer.delete.is_none(), "nothing goes with it to ask about");
    let st = h.state().session.as_ref().unwrap().doc();
    assert!(st.by_uuid(don).is_none_or(|o| !st.is_alive(o)), "removed");
    assert_eq!(h.state().session.as_ref().unwrap().revision(), before + 1, "in one step");
}

#[test]
fn a_links_row_says_its_ends_selects_it_and_never_opens_a_name() {
    let (mut h, _) = related_sample();
    let commerce = named(&h, archforge_uml::PACKAGE, "Commerce");
    let (order, customer) = (named(&h, archforge_uml::CLASS, "Order"), named(&h, archforge_uml::CLASS, "Customer"));
    let (don, link) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let package = commerce.to_string();
        let don = run("uml.object.add", serde_json::json!({ "package": package, "name": "don", "classifiers": [order.to_string()] }));
        let jim = run("uml.object.add", serde_json::json!({ "package": package, "name": "jim", "classifiers": [customer.to_string()] }));
        let a = run("uml.association.add", serde_json::json!({ "from": order.to_string(), "to": customer.to_string(), "name": "placedBy" }));
        run("uml.association.set-end", serde_json::json!({ "association": a, "end": 1, "role": "buyer" }));
        let link = run("uml.link.add", serde_json::json!({ "association": a, "ends": [&don, &jim] }));
        (archforge_mof::Uuid::parse(&don).unwrap(), archforge_mof::Uuid::parse(&link).unwrap())
    };
    h.state_mut().explorer.expanded.insert(commerce);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    let said = |h: &Harness<'static, Shell>, text: &str| painted(h).iter().filter(|t| *t == text).count();
    assert_eq!(said(&h, "don —/buyer— jim"), 1, "its row says its ends");
    let row = rect_of(&h, &format!("workspace.explorer.row.{link}")).center();
    click(&mut h, row);
    let selected = h.state().session.as_ref().unwrap().view().selection.clone();
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(selected, vec![st.by_uuid(link).unwrap()], "a click selects it");
    assert_eq!(said(&h, "don —/buyer— jim"), 2, "Properties title it by its ends too");
    assert_eq!(said(&h, "Link of placedBy · in package Commerce · model"), 1);
    for (id, opens) in [(don, true), (link, false)] {
        let at = rect_of(&h, &format!("workspace.explorer.row.{id}")).center();
        click(&mut h, at);
        click(&mut h, at);
        assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.target), opens.then_some(id), "a second click on {id}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
        assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.target), opens.then_some(id), "F2 on {id}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    let before = h.state().session.as_ref().unwrap().revision();
    archforge_ui_egui::explorer::remove_selection(h.state_mut());
    h.run();
    assert!(h.state().explorer.delete.is_none(), "nothing goes with it to ask about");
    assert_eq!(h.state().session.as_ref().unwrap().revision(), before + 1, "in one step");
    assert_eq!(said(&h, "don —/buyer— jim"), 0, "its row is gone");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(said(&h, "don —/buyer— jim"), 1, "undone, its row is back");
}

fn person_snapshots(h: &mut Harness<'static, Shell>) -> [archforge_mof::Uuid; 3] {
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let snapshots = run("uml.package.add", serde_json::json!({ "name": "Snapshots" }));
    let person = run("uml.class.add", serde_json::json!({ "package": snapshots, "name": "Person" }));
    run("uml.object.add", serde_json::json!({ "package": snapshots, "name": "", "classifiers": [person] }));
    run("uml.object.add", serde_json::json!({ "package": snapshots, "name": "Person", "classifiers": [] }));
    let don = run("uml.object.add", serde_json::json!({ "package": snapshots, "name": "don", "classifiers": [person] }));
    h.run();
    [snapshots, person, don].map(|id| archforge_mof::Uuid::parse(&id).unwrap())
}

pub(super) fn search_found(h: &Harness<'static, Shell>, query: &str) -> Vec<(String, String)> {
    let index = archforge_ui_egui::testing::search_index(
        archforge_ui_egui::testing::kinds(h.state()),
        archforge_ui_egui::testing::notation_uis(h.state()),
        h.state().session.as_ref().unwrap().doc(),
    );
    archforge_ui_egui::testing::search_hits(&index, query).1.into_iter().map(|e| (e.label.clone(), e.detail.text())).collect()
}

fn drawn(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.state().widgets().iter().any(|w| w.id == id)
}

#[test]
fn the_search_finds_an_object_by_its_header_and_goes_to_its_row_in_models() {
    let (mut h, _) = related_sample();
    let [snapshots, _, don] = person_snapshots(&mut h);
    let found = |label: &str, detail: &str| (label.to_string(), detail.to_string());
    assert_eq!(
        search_found(&h, "Person"),
        [
            found("Person", "Class · Snapshots"),
            found("Person", "Object · Snapshots"),
            found(": Person", "Object · Snapshots"),
            found("don : Person", "Object · Snapshots"),
        ],
        "the class first, then its objects"
    );
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    h.state_mut().explorer.expanded.remove(&snapshots);
    h.run();
    let row = format!("workspace.explorer.row.{don}");
    assert!(!drawn(&h, &row), "Snapshots is folded");
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "don");
    h.run();
    assert!(painted(&h).iter().any(|t| t == "don : Person") && painted(&h).iter().any(|t| t == "Object · Snapshots"), "the list says it");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "Enter went to it");
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(selection(&h), vec![st.by_uuid(don).unwrap()], "selected");
    assert!(drawn(&h, &row), "its row shows in Models, its package opened");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "don");
    h.run();
    assert!(painted(&h).iter().any(|t| t == "No matches"), "undone, nothing is found: {:?}", painted(&h));
}

#[test]
fn the_search_finds_a_link_by_its_ends_and_goes_to_its_row_in_models() {
    let (mut h, _) = related_sample();
    let [snapshots, person, don] = person_snapshots(&mut h);
    let link = {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let (snapshots, person) = (snapshots.to_string(), person.to_string());
        let jim = run("uml.object.add", serde_json::json!({ "package": snapshots, "name": "jim", "classifiers": [person] }));
        let a = run("uml.association.add", serde_json::json!({ "from": person, "to": person, "name": "parenthood" }));
        run("uml.association.set-end", serde_json::json!({ "association": a, "end": 0, "role": "father" }));
        run("uml.association.set-end", serde_json::json!({ "association": a, "end": 1, "role": "son" }));
        archforge_mof::Uuid::parse(&run("uml.link.add", serde_json::json!({ "association": a, "ends": [don.to_string(), jim] }))).unwrap()
    };
    let found = |label: &str, detail: &str| (label.to_string(), detail.to_string());
    assert_eq!(search_found(&h, "father"), [found("don —father/son— jim", "Link · Snapshots")], "a role finds its link");
    assert_eq!(
        search_found(&h, "don"),
        [found("don : Person", "Object · Snapshots"), found("don —father/son— jim", "Link · Snapshots")],
        "the object first, then its link"
    );
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    h.state_mut().explorer.expanded.remove(&snapshots);
    h.run();
    let row = format!("workspace.explorer.row.{link}");
    assert!(!drawn(&h, &row), "Snapshots is folded");
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "father");
    h.run();
    assert!(painted(&h).iter().any(|t| t == "Link · Snapshots"), "the list says what it is and where");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "Enter went to it");
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(selection(&h), vec![st.by_uuid(link).unwrap()], "selected");
    assert!(drawn(&h, &row), "its row shows in Models, its package opened");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "father");
    h.run();
    assert!(painted(&h).iter().any(|t| t == "No matches"), "undone, nothing is found: {:?}", painted(&h));
}

#[test]
#[ignore = "a measurement, in release"]
fn the_search_draws_500_objects_and_1000_links_within_one_screen_refresh() {
    let run = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| {
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd}: {e:?}")).value["id"].as_str().unwrap_or_default().to_string()
    };
    let (mut instances, _) = related_sample();
    let h = &mut instances;
    let world = run(h, "uml.package.add", serde_json::json!({ "name": "World" }));
    let person = run(h, "uml.class.add", serde_json::json!({ "package": world, "name": "Person" }));
    let parenthood = run(h, "uml.association.add", serde_json::json!({ "from": person, "to": person, "name": "parenthood" }));
    for (end, role) in [(0, "father"), (1, "son")] {
        run(h, "uml.association.set-end", serde_json::json!({ "association": parenthood, "end": end, "role": role }));
    }
    let objects: Vec<String> = (0..500)
        .map(|i| run(h, "uml.object.add", serde_json::json!({ "package": world, "name": format!("p{i:03}"), "classifiers": [person] })))
        .collect();
    for i in 0..1000 {
        let ends = [&objects[i % 500], &objects[(i / 500 + i + 1) % 500]];
        run(h, "uml.link.add", serde_json::json!({ "association": parenthood, "ends": ends, "package": world }));
    }
    let (mut classes, _) = related_sample();
    let h = &mut classes;
    let class_world = run(h, "uml.package.add", serde_json::json!({ "name": "World" }));
    for i in 0..1500 {
        run(h, "uml.class.add", serde_json::json!({ "package": class_world, "name": format!("C{i:04}") }));
    }
    let mut models = [
        (
            "500 objects and 1,000 links",
            instances,
            world,
            &[("Object · World", 500), ("Link · World", 1000)][..],
            [("p", "p000 : Person"), ("1", "p100 : Person")],
        ),
        ("1,500 classes", classes, class_world, &[("Class · World", 1500)][..], [("c", "C0000"), ("1", "C1000")]),
    ];
    for (what, h, world, rows, [(first, _), (second, shows)]) in &mut models {
        let index = archforge_ui_egui::testing::search_index(
            archforge_ui_egui::testing::kinds(h.state()),
            archforge_ui_egui::testing::notation_uis(h.state()),
            h.state().session.as_ref().unwrap().doc(),
        );
        for &(kind, n) in rows.iter() {
            assert_eq!(index.iter().filter(|e| e.detail.text() == kind).count(), n, "{what}: {n} rows {kind}");
        }
        assert!(search_found(h, &format!("{first}{second}")).iter().any(|(label, _)| label == shows), "{what}: {shows} is found");
        run(h, "view.select", serde_json::json!({ "ids": [] }));
        h.state_mut().explorer.expanded.remove(&archforge_mof::Uuid::parse(world).unwrap());
        h.run();
    }
    let slowest = |h: &mut Harness<'static, Shell>| {
        let frames = [(); 3].map(|()| {
            let started = std::time::Instant::now();
            h.step();
            started.elapsed().as_secs_f64() * 1000.0
        });
        frames.into_iter().fold(0.0, f64::max)
    };
    let mut times: [[Vec<f64>; 4]; 2] = Default::default();
    for k in 0..9 {
        for ((what, h, world, _, typed), [edited, opened, first, second]) in models.iter_mut().zip(&mut times) {
            let renamed = format!("World{k}");
            let lists = |h: &Harness<'static, Shell>| painted(h).contains(&renamed);
            run(h, "uml.package.rename", serde_json::json!({ "package": world, "name": renamed }));
            edited.push(slowest(h));
            assert!(archforge_ui_egui::testing::search_holds(h.state(), &renamed), "{what}: the timed edit made the index again");
            assert!(!lists(h), "{what}: {renamed} shows only in the open search");
            let modifiers = egui::Modifiers::COMMAND;
            h.event(egui::Event::Key { key: egui::Key::K, physical_key: None, pressed: true, repeat: false, modifiers });
            opened.push(slowest(h));
            assert!(lists(h), "{what}: the keys opened it, {renamed} listed");
            for ((letter, shows), t) in typed.iter().zip([first, second]) {
                let before = painted(h).iter().any(|p| p == shows);
                assert!(*letter != "1" || !before, "{what}: {shows} shows only once the second letter is typed");
                h.event(egui::Event::Text(letter.to_string()));
                t.push(slowest(h));
                assert!(!lists(h), "{what}: {letter} typed takes {renamed} off the list");
                assert!(
                    painted(h).iter().any(|p| p == shows),
                    "{what}: {letter} typed shows {shows}: {:?}",
                    painted(h).iter().rev().take(30).collect::<Vec<_>>()
                );
            }
            key(h, egui::Key::Escape, egui::Modifiers::NONE);
            h.run();
            assert!(!h.state().home_search.open, "Escape closed it");
        }
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("SEARCH FRAMES ({build}), 9 runs each, alternating; the bar is 16 ms:");
    let mut over = Vec::new();
    for ((what, ..), frames) in models.iter().zip(&mut times) {
        for (when, t) in ["edited", "opened", "first letter", "second letter"].iter().zip(frames) {
            t.sort_by(f64::total_cmp);
            let median = t[t.len() / 2];
            println!("{what}, {when}: median {median:.3} ms, range {:.3} to {:.3} ms", t[0], t[t.len() - 1]);
            if t[t.len() - 1] > 16.0 {
                over.push(format!("{what}, {when}: {:.3} ms", t[t.len() - 1]));
            }
        }
    }
    assert!(over.is_empty(), "longer than one screen refresh: {over:?}");
}

#[test]
fn models_says_why_the_package_types_stays_and_counts_only_what_it_shows() {
    use archforge_shell_api::notation_ui::NotationUi;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let types = select_named(&mut h, archforge_uml::PACKAGE, "Types");
        let revision = h.state().session.as_ref().unwrap().revision();
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let said = "Types keeps the built-in types, so it stays while it holds them";
        assert_eq!(h.state().explorer.notice.as_deref(), Some(said));
        assert!(painted(&h).iter().any(|t| t == said), "said under the tree");
        assert!(h.state().explorer.delete.is_none(), "no dialog is asked");
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "nothing changed");
        let st = h.state().session.as_ref().unwrap().doc();
        assert!(uml_ui::UmlUi.has_children(st, st.by_uuid(types).unwrap()));
        let own: Vec<String> = ["Date", "Money"].iter().map(|n| named(&h, archforge_uml::PRIMITIVE_TYPE, n).to_string()).collect();
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": own })).unwrap();
        h.run();
        let st = h.state().session.as_ref().unwrap().doc();
        let t = st.by_uuid(types).unwrap();
        assert!(!uml_ui::UmlUi.has_children(st, t), "the built-in types are not shown, so not counted");
        assert!(!archforge_uml::commands::primitive_types(st, t).is_empty(), "though they are there");
    }
}

#[test]
fn a_deletion_refused_in_models_leaves_the_card_on_the_diagram() {
    use egui::{Key, Modifiers};
    let held = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND, Modifiers::MAC_CMD | Modifiers::COMMAND];
    for (pressed, held) in held.into_iter().flat_map(|held| [(Key::Delete, held), (Key::Backspace, held)]) {
        let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
        let types = select_named(&mut h, archforge_uml::PACKAGE, "Types").to_string();
        let diagram = h.state().canvas.active.unwrap().to_string();
        let place = serde_json::json!({ "diagram": diagram, "element": types, "x": 40, "y": 700 });
        archforge_ui_egui::testing::run(h.state_mut(), "diagram.place", place).unwrap();
        h.run();
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, canvas.right_bottom() - egui::vec2(20.0, 260.0));
        let row = rect_of(&h, &format!("workspace.explorer.row.{types}")).center();
        click(&mut h, row);
        assert!(h.state().canvas.focused && h.state().explorer.focused);
        let revision = h.state().session.as_ref().unwrap().revision();
        key(&mut h, pressed, held);
        assert!(h.state().explorer.notice.as_deref().is_some_and(|n| n.starts_with("Types keeps the built-in types")), "{pressed:?} {held:?}");
        assert!(h.state().explorer.delete.is_none(), "{pressed:?} {held:?}: nothing is asked");
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{pressed:?} {held:?}: the card stays");
    }
}

#[test]
fn shift_delete_on_an_association_class_line_without_its_card_asks_and_deletes_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut r = reviews(theme);
        let (ac, _, card) = r.review();
        let d = r.diagram.clone();
        archforge_ui_egui::testing::run(r.h.state_mut(), "diagram.unplace", serde_json::json!({ "nodes": [card] })).unwrap();
        archforge_ui_egui::testing::run(r.h.state_mut(), "diagram.connect-all", serde_json::json!({ "diagram": d })).unwrap();
        r.h.run();
        let before = r.shown();
        let at = r.line_middle() + egui::vec2(-60.0, 0.0);
        click(&mut r.h, at);
        assert_eq!(r.selection(), [ac.as_str()]);
        key(&mut r.h, egui::Key::Delete, egui::Modifiers::SHIFT);
        let asked = r.h.state().explorer.delete.clone().expect("the dialog asks");
        assert_eq!((asked.ids, asked.name.as_str(), asked.nodes), (vec![archforge_mof::Uuid::parse(&ac).unwrap()], "Review", vec![]));
        assert_eq!(r.association_classes(), ["Review"], "nothing goes before the confirm");
        let at = rect_of(&r.h, "workspace.explorer.delete.confirm").center();
        click(&mut r.h, at);
        assert!(r.association_classes().is_empty(), "deleted from the model");
        assert_eq!(r.shown(), (before.0, before.1 - 1), "with its line");
    }
}

#[test]
fn deleting_an_association_class_shown_by_its_line_alone_on_two_diagrams_from_models_says_two() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut r = reviews(theme);
        let (ac, _, card) = r.review();
        let (package, customer, product) = (r.package.clone(), r.ids["Customer"].clone(), r.ids["Product"].clone());
        let s = r.h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        run("diagram.unplace", serde_json::json!({ "nodes": [card] }));
        run("diagram.connect-all", serde_json::json!({ "diagram": r.diagram }));
        let d2 = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Reviews 2" }));
        for (class, x) in [(&customer, 80), (&product, 760)] {
            run("diagram.place", serde_json::json!({ "diagram": d2, "element": class, "x": x, "y": 520, "width": 240, "height": 136 }));
        }
        run("diagram.connect-all", serde_json::json!({ "diagram": d2 }));
        r.h.run();
        {
            let st = r.h.state().session.as_ref().unwrap().doc();
            let (_, edges, nodes) = archforge_diagram::views_of(st, st.by_uuid(archforge_mof::Uuid::parse(&ac).unwrap()).unwrap());
            assert_eq!((edges.len(), nodes.len()), (2, 0), "a line on each diagram and no card");
        }
        select_named(&mut r.h, archforge_uml::ASSOCIATION_CLASS, "Review");
        archforge_ui_egui::explorer::remove_selection(r.h.state_mut());
        assert_eq!(asked_diagrams(&mut r.h), (2, vec!["It disappears from 2 diagrams.".to_string()]));
        assert_eq!(r.association_classes(), ["Review"], "cancelled, the model keeps it");
    }
}

#[test]
fn the_delete_dialog_counts_what_goes_with_an_association_class_too() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut r = reviews(theme);
        let (ac, _, _) = r.review();
        let store = r.ids["Store"].clone();
        archforge_ui_egui::testing::run(r.h.state_mut(), "uml.dependency.add", serde_json::json!({ "client": store, "supplier": ac })).unwrap();
        r.h.run();
        let at = r.at("Product");
        click(&mut r.h, at);
        key(&mut r.h, egui::Key::Delete, egui::Modifiers::SHIFT);
        let asked = r.h.state().explorer.delete.clone().expect("the dialog asks");
        assert_eq!(asked.consequences, ["2 relationships go with it."], "Review and the dependency on it");
        let at = rect_of(&r.h, "workspace.explorer.delete.confirm").center();
        click(&mut r.h, at);
        let st = r.h.state().session.as_ref().unwrap().doc();
        let gone = st.alive().filter(|o| st.class_of(*o).is_ok_and(archforge_uml::is_relationship)).count();
        assert_eq!(gone, 0, "both went, as the dialog said");
    }
}

#[test]
fn an_association_class_dragged_from_models_places_its_card_with_its_line() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut r = reviews(theme);
        let (ac, _, card) = r.review();
        archforge_ui_egui::testing::run(r.h.state_mut(), "diagram.unplace", serde_json::json!({ "nodes": [card] })).unwrap();
        r.h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        for id in [&r.package, &ac] {
            r.h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(id).unwrap());
        }
        if let Some(root) =
            r.h.state().session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|o| s.doc().uuid(o).ok()))
        {
            r.h.state_mut().explorer.expanded.insert(root);
        }
        r.h.run();
        let before = r.shown();
        let row = rect_of(&r.h, &format!("workspace.explorer.row.{ac}")).center();
        let to = egui::pos2(r.line_middle().x, r.at("Customer").y - 260.0);
        drag(&mut r.h, row, to);
        assert_eq!(r.shown(), (before.0 + 1, before.1 + 1), "its card and its line; notice {:?}", r.h.state().canvas.notice);
        assert_eq!(r.h.state().session.as_ref().unwrap().undo_label(), Some("Place association class"));
        assert_eq!(r.selection(), [ac.as_str()]);
        r.h.state_mut().session.as_mut().unwrap().undo().unwrap();
        r.h.run();
        assert_eq!(r.shown(), before, "one step");
        r.h.state_mut().session.as_mut().unwrap().redo().unwrap();
        r.h.run();
        let row = rect_of(&r.h, &format!("workspace.explorer.row.{ac}")).center();
        drag(&mut r.h, row, to);
        assert_eq!(r.h.state().canvas.notice.as_deref(), Some("Already on this diagram"));
        assert_eq!(r.shown(), (before.0 + 1, before.1 + 1));
    }
}

#[test]
fn a_project_from_before_the_root_package_opens_with_its_packages_in_the_root_as_one_undoable_step() {
    let ids = |at: u64| -> Box<dyn FnMut() -> archforge_mof::Uuid + Send> {
        let mut n: u64 = 0;
        Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(at, r)
        })
    };
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let fresh = archforge_notations::NOTATIONS.new_project_session("Commerce platform", ids(1_761_670_800_000)).unwrap();
    let rows = archforge_mof::rows::snapshot(fresh.doc(), &tables, &junctions).unwrap();
    let older = archforge_notations::NOTATIONS
        .session_from_rows_repaired(&rows, ids(1_761_670_810_000), |st| {
            let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
            for name in ["Commerce", "Billing"] {
                let p = st.create(archforge_uml::PACKAGE).unwrap();
                st.set(p, archforge_uml::named_element::NAME, archforge_mof::Value::str(name)).unwrap();
                st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(p)).unwrap();
            }
        })
        .unwrap();
    let rows = archforge_mof::rows::snapshot(older.doc(), &tables, &junctions).unwrap();
    assert_eq!(archforge_uml::commands::packages(older.doc()).len(), 2, "the older shape");
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    h.state_mut().open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Older.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let root = archforge_uml::commands::root_package(st).expect("the root is made on opening");
    assert_eq!(archforge_core::name_of(st, root), "Commerce platform");
    assert_eq!(archforge_uml::commands::packages(st), vec![root]);
    let held: Vec<String> = archforge_uml::commands::subpackages(st, root).into_iter().map(|p| archforge_core::name_of(st, p)).collect();
    assert_eq!(held, ["Commerce", "Billing"], "nothing lost, in their order");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    let st = h.state().session.as_ref().unwrap().doc();
    assert!(archforge_uml::commands::root_package(st).is_none());
    assert_eq!(archforge_uml::commands::packages(st).len(), 2);
}

fn merge_projects() -> ([std::sync::Arc<archforge_mof::rows::Rows>; 3], String) {
    let notations = &archforge_notations::NOTATIONS;
    let (tables, junctions) = notations.storage();
    let rows = |st: &archforge_mof::Store| std::sync::Arc::new(archforge_mof::rows::snapshot(st, &tables, &junctions).unwrap());
    let ids = test_ids();
    let mut s = notations.new_project_session("Commerce platform", Box::new(move || ids())).unwrap();
    let run =
        |s: &mut archforge_notations::Session, cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", serde_json::json!({ "name": n })));
    for (package, is_static) in [(&sales, false), (&shared, true)] {
        let order = run(&mut s, "uml.class.add", serde_json::json!({ "package": package, "name": "Order" }));
        run(&mut s, "uml.attribute.add", serde_json::json!({ "class": order, "name": "id", "type": "Integer", "static": is_static }));
    }
    let valid = rows(s.doc());
    let at = s.token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let merge = run(
        &mut s,
        "uml.package-merge.add",
        serde_json::json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": revision }),
    );
    let content = rows(s.doc());
    let mut st = notations.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_900_000, [9; 10]))).unwrap();
    archforge_mof::rows::restore(&mut st, &content, &tables, &junctions).unwrap();
    let obj = |st: &archforge_mof::Store, id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let back = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
    st.set(back, archforge_uml::package_merge::MERGED_PACKAGE, archforge_mof::Value::Ref(obj(&st, &sales))).unwrap();
    st.push(obj(&st, &shared), archforge_uml::package::PACKAGE_MERGE, archforge_mof::Value::Ref(back)).unwrap();
    ([rows(&st), content, valid], merge)
}

#[test]
fn a_stored_cycle_of_merges_marks_the_session_opened_looked_at_or_loaded() {
    use serde_json::{Value, json};
    let ([cycle, content, valid], merge) = merge_projects();
    let inspected = |h: &mut Harness<'static, Shell>| {
        archforge_ui_egui::control::answer(h.state_mut(), "document.inspect", &json!({})).unwrap()["invalid_stored_model"].clone()
    };
    let opened = |rows: &std::sync::Arc<archforge_mof::rows::Rows>| {
        saving_harness(Some(archforge_ui_egui::Opened { model: Some(rows.clone()), ..commerce() }), None)
    };
    let c1 = |route: [&str; 3]| json!({ "rule": "merge.general.C1", "route": route.map(|p| format!("Commerce platform::{p}")), "omitted": 0 });
    let marked = json!({ "total": 2, "violations": [c1(["Sales", "Shared", "Sales"]), c1(["Shared", "Sales", "Shared"])] });
    let (mut h, _) = opened(&cycle);
    assert_eq!((inspected(&mut h), rows_now(&h)), (marked.clone(), cycle.clone()), "opened, the rows as they were read");
    let (mut h, host) = opened(&valid);
    assert_eq!(inspected(&mut h), Value::Null, "packages that merge nothing");
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(cycle.clone()));
    assert_eq!((inspected(&mut h), rows_now(&h)), (marked.clone(), cycle.clone()), "looked at as a version");
    assert!(h.state_mut().back_to_current_work());
    h.run_steps(4);
    assert_eq!(inspected(&mut h), Value::Null, "the work it was looked at from");
    let read = start_replacing(&mut h, None);
    read.send(Ok(cycle.clone())).unwrap();
    h.steps(4);
    assert_eq!((inspected(&mut h), rows_now(&h)), (marked, cycle), "loaded in the work's place");
    let (mut h, _) = opened(&content);
    assert_eq!(inspected(&mut h), Value::Null, "a rule about what the packages hold broken");
    let params = json!({ "command": "uml.package-merge.findings", "params": { "relationship": merge } });
    let page = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &params).unwrap();
    let rules: Vec<&Value> = page["result"]["findings"].as_array().unwrap_or_else(|| panic!("{page}")).iter().map(|f| &f["rule"]).collect();
    assert!(rules.contains(&&json!("merge.property.C1")), "{page}");
}

#[test]
fn a_stored_cycle_of_merges_shows_the_invalid_model_banner_until_a_merge_is_removed() {
    let ([cycle, content, _], merge) = merge_projects();
    let banner = "workspace.invalid-model.banner";
    let finding = |n: usize| format!("workspace.invalid-model.finding.{n}");
    let focused = |h: &Harness<'static, Shell>| {
        let id = h.ctx.memory(|m| m.focused())?;
        h.state().widgets().iter().find(|w| archforge_ui_egui::widgets::egui_id(&w.id) == id).map(|w| w.id.clone())
    };
    let selected = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok().map(|u| u.to_string())).collect::<Vec<_>>()
    };
    let route = |a: &str, b: &str| format!("Commerce platform::{a} → Commerce platform::{b} → Commerce platform::{a}");
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(content.clone()), ..commerce() }), None);
        h.state_mut().state.theme = theme;
        h.run();
        assert!(!ids(&h).iter().any(|i| i == banner), "{theme:?}: a rule about what the packages hold raises no banner");
        let (mut h, _) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(cycle.clone()), ..commerce() }), None);
        h.state_mut().state.theme = theme;
        h.run();
        assert!(ids(&h).iter().any(|i| i == banner), "{theme:?}: {:?}", ids(&h));
        assert!(painted_has(&h, "Invalid model · Merge cycle found. Authored contents remain available."), "{theme:?}: {:?}", painted(&h));
        for (a, b) in [("Sales", "Shared"), ("Shared", "Sales")] {
            let said = format!("Merge cycle: {}. Remove one merge to resolve this finding.", route(a, b));
            assert!(painted_has(&h, &said), "{theme:?}: {said} in {:?}", painted(&h));
        }
        let back = {
            let st = h.state().session.as_ref().unwrap().doc();
            let merges = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE_MERGE));
            merges.filter_map(|o| st.uuid(o).ok().map(|u| u.to_string())).find(|u| *u != merge).unwrap()
        };
        let at = rect_of(&h, &finding(1)).center();
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(&back), "{theme:?}: the second finding goes to the merge back");
        let mut tabs = 0;
        while focused(&h).as_deref() != Some(finding(0).as_str()) && tabs < 120 {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
        }
        assert_eq!(focused(&h), Some(finding(0)), "{theme:?}: Tab reaches the first finding");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(selected(&h), std::slice::from_ref(&merge), "{theme:?}: Enter goes to Sales's merge");
        archforge_ui_egui::i18n::set_language("de");
        h.state_mut().state.language = "de".into();
        h.run();
        let german = "Ungültiges Modell · Kreis von Verschmelzungen gefunden. Die erstellten Inhalte bleiben verfügbar.";
        assert!(painted_has(&h, german), "{theme:?}: {:?}", painted(&h));
        let said = format!("Kreis von Verschmelzungen: {}. Entfernen Sie eine Verschmelzung, um diesen Befund zu beheben.", route("Sales", "Shared"));
        assert!(painted_has(&h, &said), "{theme:?}: {:?}", painted(&h));
        archforge_ui_egui::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [back] })).unwrap();
        h.run();
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.invalid-model.")), "{theme:?}: the cycle is gone, and the banner with it");
    }
}

#[test]
fn a_stored_cycle_of_merges_refuses_effective_requests_until_a_merge_is_removed() {
    use serde_json::{Value, json};
    let ([cycle, _, _], merge) = merge_projects();
    let (mut h, _) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(cycle), ..commerce() }), None);
    h.run();
    let call = |h: &mut Harness<'static, Shell>, method: &str, params: Value| {
        archforge_ui_egui::control::answer(h.state_mut(), method, &params).unwrap_or_else(|e| panic!("{method}: {e}"))
    };
    let (sales, back) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let id = |o: archforge_mof::Obj| st.uuid(o).unwrap().to_string();
        let of = |class| st.alive().filter(move |o| st.class_of(*o).ok() == Some(class));
        let sales = of(archforge_uml::PACKAGE).find(|p| archforge_core::name_of(st, *p) == "Sales").map(id).unwrap();
        (sales, of(archforge_uml::PACKAGE_MERGE).map(id).find(|m| *m != merge).unwrap())
    };
    let refused = call(&mut h, "uml.package.effective.request", json!({ "package": sales }));
    assert_eq!((&refused["state"], &refused["reason"]), (&json!("failed"), &json!("invalidStoredModel")), "{refused}");
    call(&mut h, "engine.execute", json!({ "command": "element.remove", "params": { "ids": [back] } }));
    let mut status = call(&mut h, "uml.package.effective.request", json!({ "package": sales }));
    let request = status["request"].clone();
    for _ in 0..2000 {
        if status["state"] != "pending" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        status = call(&mut h, "uml.package.effective.status", json!({ "request": request }));
    }
    assert_eq!(status["state"], "ready", "{status}");
}

#[test]
fn a_version_whose_merge_names_a_missing_package_is_refused_keeping_the_open_project() {
    let ([_, content, _], merge) = merge_projects();
    let (tables, _) = archforge_notations::NOTATIONS.storage();
    let row = tables.iter().position(|t| t.class == archforge_uml::PACKAGE_MERGE).unwrap();
    let missing = archforge_mof::Uuid::v7(1_761_670_999_000, [5; 10]);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(content.clone()), ..commerce() }), None);
        h.state_mut().state.theme = theme;
        h.run();
        let st = h.state().session.as_ref().unwrap().doc();
        let shared = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Shared");
        let shared = archforge_mof::rows::Cell::Id(st.uuid(shared.unwrap()).unwrap());
        let mut damaged = (*content).clone();
        damaged.tables[row].iter_mut().flatten().filter(|c| **c == shared).for_each(|c| *c = archforge_mof::rows::Cell::Id(missing));
        assert_ne!(&damaged, content.as_ref(), "{theme:?}: the merged package's reference changed");
        let before = (rows_now(&h), revision(&h));
        let read = start_replacing(&mut h, None);
        read.send(Ok(std::sync::Arc::new(damaged))).unwrap();
        h.steps(4);
        let said = h.state().save_error.clone().unwrap_or_default();
        assert!(said.contains(&missing.to_string()) && said.contains("not in the project"), "{theme:?}: {said}");
        assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?}: the open project as it was");
        assert!(alive_in(&h, archforge_mof::Uuid::parse(&merge).unwrap()), "{theme:?}: its merge still there");
    }
}

#[test]
fn nested_classifiers_are_made_from_models_owned_in_properties_and_named_on_the_canvas() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let order = select_named(&mut h, archforge_uml::CLASS, "Order");
        let row = rect_of(&h, &format!("workspace.explorer.row.{order}"));
        right_click(&mut h, row.center());
        assert!(h.state().explorer.row_menu().is_some(), "{theme:?}: the menu opened");
        for id in [
            "workspace.explorer.contextMenu.newInside",
            "workspace.explorer.contextMenu.rename",
            "workspace.explorer.contextMenu.show",
            "workspace.explorer.contextMenu.delete",
        ] {
            assert!(ids(&h).iter().any(|i| i == id), "{theme:?}: {id}");
        }
        assert!(painted(&h).iter().any(|t| t == "New inside Order"));
        let at = rect_of(&h, "workspace.explorer.contextMenu.newInside").center();
        click(&mut h, at);
        assert!(painted(&h).iter().any(|t| t == "NEW INSIDE ORDER"), "{:?}", painted(&h));
        for kind in ["class", "interface", "enumeration", "data-type", "package"] {
            assert!(ids(&h).iter().any(|i| *i == format!("workspace.explorer.contextMenu.newInside.{kind}")), "{kind}");
        }
        assert!(painted(&h).iter().any(|t| t == "not inside a class"), "Package disabled with its reason");
        let at = rect_of(&h, "workspace.explorer.contextMenu.newInside.enumeration").center();
        h.state_mut().explorer.notice = Some("Nothing was changed.".into());
        click(&mut h, at);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add nested classifier"));
        assert_eq!(h.state().explorer.notice, None, "{theme:?}: an old refusal goes with the add (AR-1013)");
        let made = {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = st.by_uuid(order).unwrap();
            let nested = archforge_uml::nesting::nested(st, o);
            assert_eq!(nested.len(), 1, "{theme:?}: one nested classifier");
            assert_eq!(st.class_of(nested[0]).ok(), Some(archforge_uml::ENUMERATION));
            st.uuid(nested[0]).unwrap()
        };
        let rename = h.state().explorer.rename.clone().expect("named in place");
        assert_eq!((rename.target, rename.text.as_str()), (made, "Enumeration 1"));
        h.state_mut().explorer.rename = None;
        h.run();
        assert!(painted(&h).iter().any(|t| t == "nested"), "{theme:?}: `nested` after its row");
        select_named(&mut h, archforge_uml::CLASS, "Order");
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Nested classifiers · 1"), "{theme:?}: {:?}", painted(&h));
        assert!(ids(&h).contains(&format!("{}.{made}", uml_nesting::NESTED_ROW_ID)));
        let at = rect_of(&h, uml_nesting::NESTED_ADD_ID).center();
        click(&mut h, at);
        let at = rect_of(&h, &format!("{}.1", uml_nesting::NESTED_ADD_ID)).center();
        click(&mut h, at);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add nested classifier"));
        assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.as_str()), Some("Interface 1"), "named in place in Models");
        h.state_mut().explorer.rename = None;
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        select_named(&mut h, archforge_uml::CLASS, "Order");
        select_named(&mut h, archforge_uml::CLASS, "Order");
        h.state_mut().explorer.focused = true;
        key(&mut h, egui::Key::F10, egui::Modifiers::SHIFT);
        assert!(h.state().explorer.row_menu().is_some(), "the keys open the menu");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(h.state().explorer.menu, None, "Escape closes it");
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made.to_string()] })).unwrap();
        h.run();
        let row = rect_of(&h, &format!("workspace.explorer.row.{made}"));
        right_click(&mut h, row.center());
        assert!(painted(&h).iter().any(|t| t == "New inside Enumeration 1"));
        let before = (h.state().session.as_ref().unwrap().revision(), h.state().session.as_ref().unwrap().doc().alive().count());
        let at = rect_of(&h, "workspace.explorer.contextMenu.newInside").center();
        click(&mut h, at);
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!((h.state().session.as_ref().unwrap().revision(), st.alive().count()), before, "{theme:?}: the model unchanged");
        assert!(archforge_uml::nesting::nested(st, st.by_uuid(made).unwrap()).is_empty(), "nothing nested in the enumeration");
        assert!(h.state().explorer.rename.is_none(), "no name opened for typing");
        h.state_mut().explorer.menu = None;
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        assert!(painted(&h).iter().any(|t| t.starts_with("Enumeration · nested in Order")), "{:?}", painted(&h));
        assert!(h.query_by_label("Owner: Order").is_some(), "the Owner select's accessible name");
        let customer = select_named(&mut h, archforge_uml::CLASS, "Customer");
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.nested.add", &serde_json::json!({ "owner": customer.to_string(), "kind": "class", "name": "Enumeration 1" }))
            .unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made.to_string()] })).unwrap();
        h.run();
        let field = rect_of(&h, uml_nesting::OWNER_ID);
        click(&mut h, field.center());
        assert_eq!(h.state().panels.menu, Some(uml_state::menus::CLASS_OWNER));
        assert!(painted(&h).iter().any(|t| t == "OWNER"));
        assert!(painted(&h).iter().any(|t| t == "itself"), "{theme:?}: {:?}", painted(&h));
        assert!(painted(&h).iter().any(|t| t == "class Enumeration 1 already holds that name"), "Customer owns one of its name");
        let rows = {
            let st = h.state().session.as_ref().unwrap().doc();
            uml_nesting::owner_rows(st, st.by_uuid(made).unwrap())
        };
        assert!(rows.iter().any(|r| r.current && r.parts == ["Order"]), "Order ticked");
        let to = rows.iter().position(|r| r.parts == ["Product"] && r.why.is_none()).expect("Product may own it");
        let at = rect_of(&h, &format!("{}.{to}", uml_nesting::OWNER_ID)).center();
        click(&mut h, at);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Change owner"));
        let owner_name = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::nesting::owner_of(st, st.by_uuid(made).unwrap()).map(|o| archforge_core::name_of(st, o))
        };
        assert_eq!(owner_name(&h).as_deref(), Some("Product"), "the same id, under Product");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(owner_name(&h).as_deref(), Some("Order"));
        let root = h.state_mut().session.as_mut().unwrap().execute("uml.package.add", &serde_json::json!({ "name": "Elsewhere" })).unwrap();
        let root = root.value["id"].as_str().unwrap().to_string();
        let other = h
            .state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "name": "Alone", "element": root }))
            .unwrap();
        let other = archforge_mof::Uuid::parse(other.value["id"].as_str().unwrap()).unwrap();
        archforge_ui_egui::canvas::open(h.state_mut(), other);
        h.run();
        let d = h.state().session.as_ref().unwrap().doc().by_uuid(other).unwrap();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| {
            archforge_shell_api::kinds::DiagramKind::drop(&uml_ui::UmlKind, cx, d, made, (200.0, 200.0))
        });
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Place enumeration"), "notice {:?}", h.state().canvas.notice);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Order::Enumeration 1"), "{theme:?}: the qualified name, {:?}", painted(&h));
        select_named(&mut h, archforge_uml::CLASS, "Order");
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
        let asked = h.state().explorer.delete.clone().expect("a dialog");
        assert_eq!(asked.consequences, ["4 relationships go with it.", "1 nested classifier goes with it: Order::Enumeration 1."]);
        assert!(painted(&h).iter().any(|t| t == "1 nested classifier goes with it: Order::Enumeration 1."), "{:?}", painted(&h));
        let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
        click(&mut h, at);
        let gone = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(made).is_none_or(|o| !st.is_alive(o))
        };
        assert!(gone(&h), "the nested classifier went with Order");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert!(!gone(&h), "one step brings both back");
    }
}

#[test]
fn a_nested_classifier_dropped_within_its_package_stays_and_onto_a_package_row_moves() {
    use archforge_shell_api::notation_ui::NotationUi;
    let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let (priority, order) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_nested_priority).unwrap();
    let other = h.state_mut().session.as_mut().unwrap().execute("uml.package.add", &serde_json::json!({ "name": "Billing" })).unwrap();
    let other = other.value["id"].as_str().unwrap().to_string();
    let invoice =
        h.state_mut().session.as_mut().unwrap().execute("uml.class.add", &serde_json::json!({ "package": other, "name": "Invoice" })).unwrap();
    let invoice = invoice.value["id"].as_str().unwrap().to_string();
    let st = h.state().session.as_ref().unwrap().doc();
    let obj = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let (p, o) = (obj(&priority), obj(&order));
    let customer = st.alive().find(|c| st.class_of(*c).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *c) == "Customer").unwrap();
    let ui = uml_ui::UmlUi;
    assert_eq!(ui.drop_on(st, p, o), None, "onto its owner's row it stays");
    assert_eq!(ui.drop_on(st, p, customer), None, "onto a classifier of its own package it stays");
    let home = archforge_uml::nesting::home_package(st, p).unwrap();
    let (cmd, params) = ui.drop_on(st, p, home).expect("onto its package's row it moves out");
    assert_eq!((cmd, params["package"].as_str()), ("uml.enumeration.move", Some(st.uuid(home).unwrap().to_string().as_str())));
    let (cmd, params) = ui.drop_on(st, p, obj(&invoice)).expect("onto a classifier of another package it moves there");
    assert_eq!((cmd, params["package"].as_str()), ("uml.enumeration.move", Some(other.as_str())));
    assert_eq!(ui.drop_on(st, customer, o), None, "a package member onto another of its package stays, as before");
}

#[test]
fn a_new_nested_classifier_is_named_in_models_once_the_call_returns() {
    use archforge_shell_api::cx::Request;
    use archforge_shell_api::state::Explorer;
    let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let order = select_named(&mut h, archforge_uml::CLASS, "Order");
    let shell = h.state_mut();
    shell.explorer.expanded.clear();
    (shell.explorer.filter, shell.explorer.rename, shell.explorer.focused) = ("zzz".into(), None, false);
    (shell.state.explorer, shell.state.explorer_collapsed) = (Explorer::Diagrams, true);
    let (made, asked) = archforge_ui_egui::testing::cx(shell, |cx| {
        let made = uml_nesting::add_nested(cx, order, uml_classifier::Classifier::Enumeration).expect("made");
        (made, cx.requests.clone())
    });
    let [Request::ExpandRows(rows), Request::NameInModels(named, name), Request::ShowExplorer(Explorer::Models)] = &asked[..] else {
        panic!("the rows, the name, then Models: {asked:?}")
    };
    assert!(rows.contains(&order) && *named == made && name == "Enumeration 1", "{asked:?}");
    assert!(rows.iter().all(|row| shell.explorer.expanded.contains(row)), "the rows above it open");
    assert_eq!(shell.explorer.rename, Some(archforge_ui_egui::testing::fresh_rename(made, "Enumeration 1".into())), "its name open for typing");
    assert!(shell.explorer.filter.is_empty() && shell.explorer.focused, "listed, with the keyboard");
    assert_eq!((shell.state.explorer, shell.state.explorer_collapsed), (Explorer::Models, false), "Models shows, unfolded");
}
