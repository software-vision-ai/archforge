//! Properties through the window: UML's bodies and editors for a class, its members, an
//! enumeration, a data type, a package, an association's ends and templates, typed, checked and
//! written as one undo step, their refusals in place, kept in view as the body scrolls, and their
//! menus where the window has room.

use super::*;

/// A constraint's Apply refused above its buttons, then under them: each time the refusal and both
/// buttons are in view, and Apply and Cancel are pressed where they show, with no wheel.
#[test]
fn a_refused_constraint_keeps_its_buttons_in_view() {
    in_both_appearances(|theme| {
        let mut h = constraint_refused(theme);
        let braces = uml_of(h.state()).constraint.as_ref().and_then(|e| e.refused.clone()).unwrap_or_default();
        assert!(said_in_view(&h, &braces), "{theme:?}: the refusal is in view");
        let at = in_view(&h, CONSTRAINT_APPLY).expect("Apply in view after the refusal");
        assert!(in_view(&h, CONSTRAINT_CANCEL).is_some(), "{theme:?}: Cancel in view after the refusal");
        // The diagram as the element: refused under the buttons, which stay in view with it.
        let shown = h.state().canvas.active.unwrap();
        uml_of_mut(h.state_mut()).constraint.as_mut().expect("the editor").elements = vec![shown];
        click(&mut h, at);
        let edit = uml_of(h.state()).constraint.clone().expect("the editor stays open");
        let outside = archforge_ui_egui::i18n::tr("A constraint names only elements of this model.");
        assert_eq!((edit.refused.as_deref(), edit.refused_at), (Some(outside.as_str()), None), "{theme:?}");
        assert!(said_in_view(&h, &outside), "{theme:?}: the refusal under the buttons is in view");
        assert!(in_view(&h, CONSTRAINT_APPLY).is_some(), "{theme:?}: Apply in view after the second refusal");
        let at = in_view(&h, CONSTRAINT_CANCEL).expect("Cancel in view after the second refusal");
        click(&mut h, at);
        assert!(uml_of(h.state()).constraint.is_none(), "{theme:?}: Cancel closes the editor");
    });
}

/// The body scrolled away from a refused editor stays where it was put: the refusal brought the
/// editor into view once, not on every frame, and its going brings nothing into view either.
#[test]
fn a_body_scrolled_away_from_a_refusal_stays_put() {
    in_both_appearances(|theme| {
        let mut h = constraint_refused(theme);
        wheel_properties(&mut h, 240.0);
        let put = h.state().panels.scroll;
        assert!(in_view(&h, CONSTRAINT_APPLY).is_none(), "{theme:?}: Apply scrolled out of view");
        h.run_steps(3);
        assert_eq!(h.state().panels.scroll, put, "{theme:?}: nothing pulls the body back");
        // A linked note picked instead: the refusal goes, the card shrinks, and the body stays.
        let at = in_view(&h, "workspace.properties.constraint.show.note").expect("Linked note in view");
        click(&mut h, at);
        assert_eq!(uml_of(h.state()).constraint.as_ref().and_then(|e| e.refused.clone()), None, "{theme:?}: the refusal went");
        assert!(in_view(&h, CONSTRAINT_APPLY).is_none(), "{theme:?}: Apply is still out of view");
        assert_eq!(h.state().panels.scroll, put, "{theme:?}: the refusal's going moved nothing");
    });
}

/// Two editors open at once, an attribute's drawn above a constraint's: a refusal in the
/// constraint's alone brings the constraint's card into view, not the attribute's, which changed
/// nothing.
#[test]
fn a_refusal_brings_its_own_editor_into_view_when_two_are_open() {
    in_both_appearances(|theme| {
        let (mut h, order, _) = order_properties(theme);
        for i in 0..16 {
            archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.add", serde_json::json!({ "class": order, "name": format!("note{i}") }))
                .unwrap();
        }
        h.run();
        let at = reached_in_properties(&mut h, "workspace.properties.constraints.add");
        click(&mut h, at);
        let at = reached_in_properties(&mut h, "workspace.properties.attributes.add");
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_some() && uml_of(h.state()).constraint.is_some(), "{theme:?}: both editors open");
        assert!(in_view(&h, "workspace.properties.member.apply").is_some(), "{theme:?}: the attribute's editor in view");
        assert!(in_view(&h, CONSTRAINT_APPLY).is_none(), "{theme:?}: the constraint's editor under the fold");
        let why = archforge_ui_egui::i18n::tr("A constraint names only elements of this model.");
        uml_of_mut(h.state_mut()).constraint.as_mut().expect("the editor").refused = Some(why.clone());
        h.run();
        assert!(said_in_view(&h, &why), "{theme:?}: the constraint's refusal is in view");
        assert!(in_view(&h, CONSTRAINT_APPLY).is_some() && in_view(&h, CONSTRAINT_CANCEL).is_some(), "{theme:?}: its buttons too");
    });
}

/// An n-ary association's end editor moved to another end, with no refusal, is a new place: the
/// body was wheeled up from the last end's editor until the end above it sits at the fold, and that
/// end's editor, opened there, comes into view with its Apply.
#[test]
fn an_end_editor_moved_to_another_end_comes_into_view() {
    in_both_appearances(|theme| {
        let (mut h, ids) = nary_sample_in(theme, true, egui::vec2(1600.0, 1000.0));
        let a = ids["recommends"].clone();
        for _ in 0..24 {
            archforge_ui_egui::testing::run(
                h.state_mut(),
                "uml.association.add-end",
                serde_json::json!({ "association": a, "class": ids["Customer"] }),
            )
            .unwrap();
        }
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [a] })).unwrap();
        h.run();
        let st = h.state().session.as_ref().unwrap().doc();
        let last = archforge_uml::nary::ends(st, st.by_uuid(archforge_mof::Uuid::parse(&a).unwrap()).unwrap()).len() - 1;
        let at = reached_in_properties(&mut h, &format!("workspace.properties.end.{last}.edit"));
        click(&mut h, at);
        let above = format!("workspace.properties.end.{}.edit", last - 1);
        let row = rect_of(&h, &above).center().y;
        let body = h.state().panels.body.expect("the Properties body");
        wheel_properties(&mut h, body.bottom() - 20.0 - row);
        let at = in_view(&h, &above).expect("the end above at the fold");
        let apply = format!("workspace.properties.end.{}.apply", last - 1);
        click(&mut h, at);
        assert_eq!(uml_of(h.state()).nary_end.as_ref().map(|e| e.end), Some(last - 1), "{theme:?}: the editor moved");
        assert!(in_view(&h, &apply).is_some(), "{theme:?}: its Apply in view");
    });
}

/// A member's editor moved from a new attribute to a new operation is a new place, though neither
/// has an item yet: the operation's editor, opened under a long list of operations, comes into
/// view with its Apply.
#[test]
fn a_member_editor_moved_to_another_list_comes_into_view() {
    in_both_appearances(|theme| {
        let (mut h, order, _) = order_properties(theme);
        for i in 0..16 {
            archforge_ui_egui::testing::run(h.state_mut(), "uml.operation.add", serde_json::json!({ "class": order, "name": format!("run{i}") }))
                .unwrap();
        }
        h.run();
        let at = reached_in_properties(&mut h, "workspace.properties.attributes.add");
        click(&mut h, at);
        let at = reached_in_properties(&mut h, "workspace.properties.operations.add");
        click(&mut h, at);
        let kind = uml_of(h.state()).member.as_ref().map(|e| (e.kind, e.target));
        assert_eq!(kind, Some((uml_panel::MemberKind::Operation, None)), "{theme:?}: a new operation's editor");
        assert!(in_view(&h, "workspace.properties.member.apply").is_some(), "{theme:?}: its Apply in view");
    });
}

/// An operation of 30 parameters has a card taller than the body: opened, it shows its top;
/// refused at its foot, two parameters named alike, it shows its foot with the refusal, Apply and
/// Cancel, not its top.
#[test]
fn a_refused_card_taller_than_the_body_shows_its_foot() {
    in_both_appearances(|theme| {
        let (mut h, order, _) = order_properties(theme);
        let params: Vec<_> = (0..30).map(|i| serde_json::json!({ "name": format!("p{i}"), "type": "" })).collect();
        let op = archforge_ui_egui::testing::run(
            h.state_mut(),
            "uml.operation.add",
            serde_json::json!({ "class": order, "name": "plan", "parameters": params }),
        );
        let op = op.unwrap()["id"].as_str().unwrap().to_string();
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [order] })).unwrap();
        h.run();
        let at = reached_in_properties(&mut h, &format!("workspace.properties.operation.{op}.edit"));
        click(&mut h, at);
        let top = in_view(&h, "workspace.properties.member.name").is_some();
        assert!(top && in_view(&h, "workspace.properties.member.apply").is_none(), "{theme:?}: opened, the card shows its top");
        uml_of_mut(h.state_mut()).member.as_mut().expect("the editor").params[1].name = "p0".into();
        h.run();
        let at = reached_in_properties(&mut h, "workspace.properties.member.apply");
        click(&mut h, at);
        let why = uml_of(h.state()).member.as_ref().and_then(|e| e.refused.clone().filter(|_| e.refused_at.is_none())).expect("refused");
        assert!(said_in_view(&h, &why), "{theme:?}: the refusal is in view: {why}");
        assert!(in_view(&h, "workspace.properties.member.apply").is_some(), "{theme:?}: Apply in view");
        assert!(in_view(&h, "workspace.properties.member.cancel").is_some(), "{theme:?}: Cancel in view");
    });
}

/// A member's editor shares the card: an attribute added at the foot of a long list, refused for a
/// name another attribute has, keeps its refusal and buttons in view.
#[test]
fn a_refused_attribute_keeps_its_buttons_in_view() {
    in_both_appearances(|theme| {
        let (mut h, order, _) = order_properties(theme);
        for i in 0..16 {
            archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.add", serde_json::json!({ "class": order, "name": format!("note{i}") }))
                .unwrap();
        }
        h.run();
        let at = reached_in_properties(&mut h, "workspace.properties.attributes.add");
        click(&mut h, at);
        uml_of_mut(h.state_mut()).member.as_mut().expect("the editor").name = "note0".into();
        h.run();
        let at = in_view(&h, "workspace.properties.member.apply").expect("the editor opened in view");
        click(&mut h, at);
        let why = uml_of(h.state()).member.as_ref().and_then(|e| e.refused.clone()).expect("the name is refused");
        assert!(why.contains("note0"), "{theme:?}: {why}");
        assert!(said_in_view(&h, &why), "{theme:?}: the refusal is in view");
        assert!(in_view(&h, "workspace.properties.member.apply").is_some(), "{theme:?}: Apply in view");
        let at = in_view(&h, "workspace.properties.member.cancel").expect("Cancel in view");
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_none(), "{theme:?}: Cancel closes the editor");
    });
}

/// A type menu's choices and a property's targets are kept for one session only: another session of
/// the same model at the same revision, as a replacement or a version shown installs, builds them
/// again rather than offering what the last session held (AR-787).
#[test]
fn kept_type_and_target_choices_are_built_again_for_another_session_of_the_same_model() {
    use serde_json::json;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let id = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| {
        archforge_ui_egui::testing::run(h.state_mut(), cmd, p).unwrap()["id"].as_str().unwrap().to_string()
    };
    let sales = id(&mut h, "uml.package.add", json!({ "name": "Sales" }));
    let status = id(&mut h, "uml.enumeration.add", json!({ "package": sales, "name": "Status" }));
    id(&mut h, "uml.literal.add", json!({ "enumeration": status, "name": "open" }));
    let status = archforge_mof::Uuid::parse(&status).unwrap();
    let read = |h: &mut Harness<'static, Shell>| {
        let s = h.state_mut();
        let choices = archforge_ui_egui::testing::cx(s, |cx| uml_panel::choices_for_menu(cx, None));
        let invoice = choices.labels.iter().any(|l| l == "Invoice");
        archforge_ui_egui::testing::cx(s, |cx| uml_panel::keep_choices(cx, choices));
        let targets = archforge_ui_egui::testing::cx(s, |cx| uml_panel::take_targets(cx, "status", |_| None, |st| st.by_uuid(status)));
        let literals = targets.literals.clone().unwrap_or_default();
        archforge_ui_egui::testing::cx(s, |cx| uml_panel::keep_targets(cx, targets));
        (invoice, literals)
    };
    let first = archforge_ui_egui::testing::build_session(h.state(), &rows_now(&h)).unwrap();
    let revision = first.revision();
    archforge_ui_egui::testing::install_session(h.state_mut(), first, false);
    assert_eq!(read(&mut h), (false, vec!["open".to_string()]));
    assert_eq!(read(&mut h), (false, vec!["open".to_string()]), "kept for the same session and revision");
    // The model moves on, and another session of it is built at the revision the first was kept at.
    id(&mut h, "uml.class.add", json!({ "package": sales, "name": "Invoice" }));
    id(&mut h, "uml.literal.add", json!({ "enumeration": status.to_string(), "name": "shut" }));
    let second = archforge_ui_egui::testing::build_session(h.state(), &rows_now(&h)).unwrap();
    assert_eq!(second.revision(), revision, "the same revision, in a history of its own");
    archforge_ui_egui::testing::install_session(h.state_mut(), second, false);
    assert_eq!(read(&mut h), (true, vec!["open".to_string(), "shut".to_string()]), "built again for the new session");
}

/// A class's attributes in Properties: + opens the editor, a built-in type goes into Types in the root
/// package, and Apply adds the attribute as one undo step; a row selects it with the class's panel kept, its
/// edit refuses a multiplicity that does not read under its field, and it is made private and static, moved
/// up and removed, undo bringing it back.
#[test]
fn a_class_takes_attributes_in_properties_typed_checked_moved_and_removed_each_one_undo_step() {
    let (mut h, customer) = class_properties("Customer");
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t == "Attributes · 2") && texts.iter().any(|t| t == "Operations · 1"), "{texts:?}");
    assert_eq!(member_rows(&h, customer, false), ["+ id : Integer", "- email : String"]);
    // + opens the editor with the name taking the keyboard; a built-in type makes the Types package.
    let at = rect_of(&h, "workspace.properties.attributes.add").center();
    click(&mut h, at);
    assert!(uml_of(h.state()).member.as_ref().is_some_and(|e| e.target.is_none()), "the editor is open for a new attribute");
    h.event(egui::Event::Text("rating".into()));
    h.run();
    pick_type(&mut h, "workspace.properties.member.type", "Real");
    type_into(&mut h, "workspace.properties.member.multiplicity", "0..1");
    let at = rect_of(&h, "workspace.properties.member.apply").center();
    click(&mut h, at);
    assert!(uml_of(h.state()).member.is_none(), "{:?}", uml_of(h.state()).member);
    assert_eq!(member_rows(&h, customer, false), ["+ id : Integer", "- email : String", "+ rating : Real [0..1]"]);
    let st = h.state().session.as_ref().unwrap().doc();
    assert!(
        archforge_uml::commands::all_packages(st).iter().any(|p| archforge_core::name_of(st, *p) == archforge_uml::members::TYPES),
        "Real is kept in Types"
    );
    let root = archforge_uml::commands::root_package(st).expect("the root package");
    assert!(
        archforge_uml::commands::subpackages(st, root).iter().any(|p| archforge_core::name_of(st, *p) == archforge_uml::members::TYPES),
        "Types sits in the root package"
    );
    h.run();
    assert!(painted(&h).iter().any(|t| t == "+ rating : Real [0..1]"), "the card and the row show it");
    // One undo step takes it back, redo brings it again.
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    assert_eq!(member_rows(&h, customer, false).len(), 2);
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
    assert_eq!(member_rows(&h, customer, false).len(), 3);
    // A click on a row selects the attribute; Properties stays the class's, the row marked.
    let st = h.state().session.as_ref().unwrap().doc();
    let rating = st.uuid(archforge_uml::members::attributes(st, st.by_uuid(customer).unwrap())[2]).unwrap();
    let row = format!("workspace.properties.attribute.{rating}");
    let at = rect_of(&h, &row).left_center() + egui::vec2(20.0, 0.0);
    click(&mut h, at);
    assert_eq!(archforge_shell_api::panels::selected_id_cx(&archforge_ui_egui::testing::cx_ref(h.state())), Some(rating));
    assert!(painted(&h).iter().any(|t| t == "Attributes · 3"), "the class's panel shows for its attribute");
    // Its edit button opens the editor in its place; a multiplicity that does not read is refused.
    let at = rect_of(&h, &format!("{row}.edit")).center();
    click(&mut h, at);
    assert_eq!(uml_of(h.state()).member.as_ref().and_then(|e| e.target), Some(rating));
    assert_eq!(uml_of(h.state()).member.as_ref().unwrap().multiplicity, "0..1");
    uml_of_mut(h.state_mut()).member.as_mut().unwrap().multiplicity = "3..1".into();
    let at = rect_of(&h, "workspace.properties.member.apply").center();
    click(&mut h, at);
    let refused = uml_of(h.state()).member.as_ref().and_then(|e| e.refused.clone()).expect("refused");
    assert_eq!(refused, "The upper bound must be at least 3.", "said in the user's words");
    assert_eq!(uml_of(h.state()).member.as_ref().and_then(|e| e.refused_at), Some("multiplicity"), "under its field");
    assert_eq!(member_rows(&h, customer, false)[2], "+ rating : Real [0..1]", "nothing changed");
    // Private and static, applied.
    uml_of_mut(h.state_mut()).member.as_mut().unwrap().multiplicity = "1..*".into();
    let at = rect_of(&h, "workspace.properties.member.visibility").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.visibility.1").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.static").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.apply").center();
    click(&mut h, at);
    assert_eq!(member_rows(&h, customer, false)[2], "- rating : Real [1..*]");
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(st.get(st.by_uuid(rating).unwrap(), archforge_uml::feature::IS_STATIC).unwrap().as_bool(), Some(true));
    // Moved up past email, then removed; undo brings it back where it was.
    let at = rect_of(&h, &format!("{row}.edit")).center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.up").center();
    click(&mut h, at);
    assert_eq!(member_rows(&h, customer, false), ["+ id : Integer", "- rating : Real [1..*]", "- email : String"]);
    let at = rect_of(&h, "workspace.properties.member.remove").center();
    click(&mut h, at);
    assert_eq!(member_rows(&h, customer, false), ["+ id : Integer", "- email : String"]);
    assert!(uml_of(h.state()).member.is_none());
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    assert_eq!(member_rows(&h, customer, false), ["+ id : Integer", "- rating : Real [1..*]", "- email : String"]);
}

/// A class turns abstract in Properties, and takes an operation with a return type and parameters typed by
/// the model's classes, made abstract; the editor grown past the body's foot is scrolled to.
#[test]
fn a_class_takes_operations_with_parameters_and_turns_abstract_in_properties() {
    let (mut h, payment) = class_properties("CardPayment");
    // The class turns abstract: its name slants on its card.
    let at = rect_of(&h, "workspace.properties.class.abstract").center();
    click(&mut h, at);
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(st.get(st.by_uuid(payment).unwrap(), archforge_uml::class::IS_ABSTRACT).unwrap().as_bool(), Some(true));
    // An operation with a parameter typed by a class of the model and a return type.
    let at = rect_of(&h, "workspace.properties.operations.add").center();
    click(&mut h, at);
    h.event(egui::Event::Text("refund".into()));
    h.run();
    pick_type(&mut h, "workspace.properties.member.type", "Boolean");
    let at = rect_of(&h, "workspace.properties.member.parameter.add").center();
    click(&mut h, at);
    type_into(&mut h, "workspace.properties.member.parameter.0.name", "to");
    pick_type(&mut h, "workspace.properties.member.parameter.0.type", "Customer");
    let at = rect_of(&h, "workspace.properties.member.abstract").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.parameter.add").center();
    click(&mut h, at);
    type_into(&mut h, "workspace.properties.member.parameter.1.name", "times");
    // The editor grew with its parameters past the body's foot: the body scrolls to the rest.
    let scroll = |h: &mut Harness<'static, Shell>| {
        let body = h.state().panels.body.unwrap();
        h.event(egui::Event::PointerMoved(body.center()));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(30);
    };
    scroll(&mut h);
    type_into(&mut h, "workspace.properties.member.parameter.1.multiplicity", "0..*");
    scroll(&mut h);
    let at = rect_of(&h, "workspace.properties.member.apply").center();
    click(&mut h, at);
    assert!(uml_of(h.state()).member.is_none(), "{:?}", uml_of(h.state()).member);
    assert_eq!(member_rows(&h, payment, true), ["+ refund(to : Customer, times) : Boolean"]);
    let st = h.state().session.as_ref().unwrap().doc();
    let op = archforge_uml::members::operations(st, st.by_uuid(payment).unwrap())[0];
    assert_eq!(st.get(op, archforge_uml::behavioral_feature::IS_ABSTRACT).unwrap().as_bool(), Some(true));
    assert_eq!(archforge_uml::figures::multiplicity(st, archforge_uml::members::parameters(st, op).0[1]), "*");
    // Opened again it holds what it was given; a parameter's ✕ drops it.
    let op_id = st.uuid(op).unwrap();
    let at = rect_of(&h, &format!("workspace.properties.operation.{op_id}.edit")).center();
    click(&mut h, at);
    let edit = uml_of(h.state()).member.clone().unwrap();
    assert_eq!((edit.name.as_str(), edit.params.len(), edit.is_abstract), ("refund", 2, true));
    // The built-in Boolean, by its name, which the commands resolve to the one in Types.
    assert_eq!(edit.ty, "Boolean");
    let at = rect_of(&h, "workspace.properties.member.parameter.1.remove").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.properties.member.apply").center();
    click(&mut h, at);
    assert_eq!(member_rows(&h, payment, true), ["+ refund(to : Customer) : Boolean"]);
}

/// Properties' Package select of a classifier in a nested package shows the package's own name:
/// a path too long for the field is cut from its front (`… › Orders`), never from its end, and the
/// whole path is its accessible name and its tooltip (AR-191); in light and dark.
#[test]
fn a_package_select_cuts_a_long_path_from_its_front_so_the_package_name_shows() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, order, _) = nested_orders(theme);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [order.to_string()] })).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let path = {
            let st = h.state().session.as_ref().unwrap().doc();
            let root = archforge_core::name_of(st, archforge_uml::commands::root_package(st).unwrap());
            format!("{root} › Fulfilment › Orders")
        };
        let field = rect_of(&h, "workspace.properties.class.owner");
        let shown: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| field.contains(r.center())).map(|(t, _)| t).collect();
        assert_eq!(shown, ["… › Orders"], "{theme:?}: the package's own name, its path's front folded");
        {
            use egui_kittest::kittest::Queryable;
            assert!(h.query_by_label(&format!("Owner: {path}")).is_some(), "the whole path is its accessible name");
        }
        // Hovered long enough, its tooltip says the whole path.
        h.event(egui::Event::PointerMoved(field.center()));
        for _ in 0..90 {
            h.step();
        }
        assert!(painted(&h).contains(&path), "{theme:?}: the tooltip says {path:?} in {:?}", painted(&h));
        // A package whose own name holds the separator is one part: the fold never splits it.
        let orders = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(archforge_uml::commands::package_of(st, st.by_uuid(order).unwrap()).unwrap()).unwrap()
        };
        let renamed = serde_json::json!({ "package": orders.to_string(), "name": "Orders › EU" });
        h.state_mut().session.as_mut().unwrap().execute("uml.package.rename", &renamed).unwrap();
        h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
        h.run();
        let shown: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| field.contains(r.center())).map(|(t, _)| t).collect();
        assert_eq!(shown, ["Orders › EU"], "{theme:?}: the name kept whole, never folded at its own › into `… › EU`");
    }
    // The cut keeps the last part: whole, else its front parts folded, else the last part alone,
    // which the field cuts at its end as it cuts any name. The parts are given, so a name holding
    // the separator stays one part.
    let fits = |room: usize| move |t: &str| t.chars().count() <= room;
    let cut = |parts: &[&str], room: usize| archforge_ui_egui::ux::cut_front(parts, " › ", fits(room));
    assert_eq!(cut(&["Commerce", "Orders"], 40), ("Commerce › Orders".to_string(), false));
    assert_eq!(cut(&["Commerce", "Fulfilment", "Orders"], 23), ("… › Fulfilment › Orders".to_string(), true));
    assert_eq!(cut(&["Commerce", "Fulfilment", "Orders"], 12), ("… › Orders".to_string(), true));
    assert_eq!(cut(&["Commerce", "Orders"], 4), ("Orders".to_string(), true));
    assert_eq!(cut(&["Commerce platform"], 4), ("Commerce platform".to_string(), true));
    assert_eq!(cut(&["Commerce", "Orders › EU"], 15), ("… › Orders › EU".to_string(), true), "one part, though it holds the separator");
    assert_eq!(cut(&["Commerce", "Orders › EU"], 8), ("Orders › EU".to_string(), true), "never folded inside a name");
}

/// A package's path names every ancestor up to the root, however deep (here 40 packages, past
/// any fixed cap and wider than the window): the Package field and its menu's row fold it from the
/// front, its last packages showing, and say it whole on hover. A walk that comes back on itself,
/// as a damaged file's could, ends with each element named once (AR-191).
#[test]
fn a_package_path_names_every_ancestor_and_a_cycle_ends() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let mut parent: Option<String> = None;
    for i in 1..=40 {
        let mut params = serde_json::json!({ "name": format!("Package {i}") });
        if let Some(p) = &parent {
            params["parent"] = serde_json::json!(p);
        }
        let out = h.state_mut().session.as_mut().unwrap().execute("uml.package.add", &params).unwrap();
        parent = out.value["id"].as_str().map(String::from);
    }
    let deepest_id = parent.unwrap();
    let st = h.state().session.as_ref().unwrap().doc();
    let deepest = st.by_uuid(archforge_mof::Uuid::parse(&deepest_id).unwrap()).unwrap();
    let parts = uml_panel::package_parts(st, deepest);
    let root = archforge_core::name_of(st, archforge_uml::commands::root_package(st).unwrap());
    assert_eq!(parts.len(), 41, "the root and all 40: {parts:?}");
    assert_eq!((parts[0].as_str(), parts[1].as_str(), parts[40].as_str()), (root.as_str(), "Package 1", "Package 40"));
    let whole = parts.join(" › ");
    let row_of = st_index(st, deepest);
    // A class in the deepest package: Properties' Package field and its menu's row both fold the
    // path from its front, the last packages showing, and say it whole on hover.
    let class =
        h.state_mut().session.as_mut().unwrap().execute("uml.class.add", &serde_json::json!({ "package": deepest_id, "name": "Deep" })).unwrap();
    let class = class.value["id"].as_str().unwrap().to_string();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [class] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    let field = rect_of(&h, "workspace.properties.class.owner");
    let shown: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| field.contains(r.center())).map(|(t, _)| t).collect();
    let [shown] = shown.as_slice() else { panic!("one text in the field: {shown:?}") };
    assert!(shown.ends_with("Package 40") && !shown.starts_with(root.as_str()), "the field keeps the package's own name: {shown:?}");
    click(&mut h, field.center());
    assert_eq!(h.state().panels.menu, Some(uml_state::menus::CLASS_OWNER));
    for _ in 0..=row_of {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    let row = rect_of(&h, &format!("workspace.properties.class.owner.{row_of}"));
    // The row's text, over what the window shows under the menu.
    let drawn: Vec<String> = text_boxes(&h).into_iter().filter(|(t, r)| row.contains(r.center()) && t.contains("Package")).map(|(t, _)| t).collect();
    let [drawn] = drawn.as_slice() else { panic!("one path in the row: {drawn:?}") };
    assert!(
        drawn.starts_with("… › ") && drawn.ends_with(" › Package 38 › Package 39 › Package 40") && !drawn.contains(root.as_str()),
        "the row's end shows: {drawn:?}"
    );
    assert!(!drawn.ends_with('…'), "never cut at its end: {drawn:?}");
    h.event(egui::Event::PointerMoved(row.center()));
    for _ in 0..90 {
        h.step();
    }
    assert!(painted(&h).contains(&whole), "the row's tooltip says the whole path");
    // A cycle, which the model refuses to make but a damaged file could hold, and a loop on itself.
    let name = |n: u32| n.to_string();
    assert_eq!(uml_panel::path_parts(0_u32, |n| Some((n + 1) % 3), name), ["2", "1", "0"]);
    assert_eq!(uml_panel::path_parts(7_u32, Some, name), ["7"]);
    assert_eq!(uml_panel::path_parts(5_u32, |n| n.checked_sub(1), name), ["0", "1", "2", "3", "4", "5"]);
}

/// No redefinition (leaf) in Properties (AR-138), in light and dark: on a classifier after No
/// subclasses (final), described by its explanation, ticked it makes the classifier leaf in one undo
/// step and its card says `{leaf}`, `{final, leaf}` beside final; in the operation editor, applied,
/// the row says `{leaf}`, one step undone and redone; in the attribute editor of a property something
/// redefines, it stays clear and a refusal names the redefining property, nothing written; and
/// Redefines lists a leaf property marked `{leaf}`, its pick refused under the field, until leaf is
/// cleared, when it is picked and applied.
#[test]
fn no_redefinition_makes_elements_leaf_and_redefining_them_is_refused() {
    use egui_kittest::kittest::{NodeT, Queryable};
    use uml_panel::{LEAF_ID, MEMBER_LEAF_ID, MemberKind};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1400.0));
        let class = |h: &Harness<'static, Shell>, name: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == name).unwrap()
        };
        let uuid = |h: &Harness<'static, Shell>, o: archforge_mof::Obj| h.state().session.as_ref().unwrap().doc().uuid(o).unwrap();
        let member = |h: &Harness<'static, Shell>, c: &str, name: &str, operation: bool| {
            let st = h.state().session.as_ref().unwrap().doc();
            let c = class(h, c);
            let all = if operation { archforge_uml::members::operations(st, c) } else { archforge_uml::members::attributes(st, c) };
            all.into_iter().find(|m| archforge_core::name_of(st, *m) == name).unwrap()
        };
        let select = |h: &mut Harness<'static, Shell>, id: archforge_mof::Uuid| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
            h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
            h.run();
        };
        let is_leaf =
            |h: &Harness<'static, Shell>, o: archforge_mof::Obj| archforge_uml::relations::is_leaf(h.state().session.as_ref().unwrap().doc(), o);
        let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
        // On a classifier: its accessible name and the explanation that describes it.
        let pricing = class(&h, "PricingService");
        let pricing_id = uuid(&h, pricing);
        select(&mut h, pricing_id);
        let node = h.get_by_label("No redefinition (leaf)").accesskit_node().data().clone();
        let explained = "A subclass could not redefine PricingService where it is inherited. Shown as {leaf}.";
        assert_eq!(node.description(), Some(explained));
        assert_eq!(node.toggled(), Some(egui::accesskit::Toggled::False));
        assert!(painted(&h).iter().any(|t| t == explained));
        let at = rect_of(&h, LEAF_ID).center();
        click(&mut h, at);
        assert!(is_leaf(&h, pricing));
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set classifier"));
        h.run();
        assert!(painted(&h).iter().any(|t| t == "{leaf}"), "the card says {{leaf}}");
        assert_eq!(h.get_by_label("No redefinition (leaf)").accesskit_node().data().toggled(), Some(egui::accesskit::Toggled::True));
        let at = rect_of(&h, uml_panel::FINAL_ID).center();
        click(&mut h, at);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "{final, leaf}"), "final and leaf in one pair of braces");
        // An operation made leaf in its editor: applied, one step, its row says `{leaf}`.
        let payment = class(&h, "Payment");
        let payment_id = uuid(&h, payment);
        let authorise = member(&h, "Payment", "authorise", true);
        select(&mut h, payment_id);
        let authorise_id = uuid(&h, authorise);
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_panel::open(cx, payment_id, MemberKind::Operation, Some(authorise_id)));
        h.run();
        // The editor's own box, beside the classifier's: the one its explanation describes.
        let member_node = |h: &Harness<'static, Shell>| {
            h.get_all_by_label("No redefinition (leaf)")
                .map(|n| n.accesskit_node().data().clone())
                .find(|n| n.description().is_some_and(|d| d.starts_with("A subclass could not redefine this member.")))
                .unwrap()
        };
        assert_eq!(member_node(&h).description(), Some("A subclass could not redefine this member. Shown as {leaf} after it."));
        let at = rect_of(&h, MEMBER_LEAF_ID).center();
        click(&mut h, at);
        assert!(uml_of(h.state()).member.as_ref().unwrap().is_leaf);
        assert!(!is_leaf(&h, authorise), "nothing written before Apply");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_none(), "{:?}", uml_of(h.state()).member);
        assert!(is_leaf(&h, authorise));
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set operation"));
        h.run();
        assert!(painted(&h).iter().any(|t| t == "+ authorise() : Boolean {leaf}"), "{:?}", painted(&h));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert!(!is_leaf(&h, authorise));
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        assert!(is_leaf(&h, authorise));
        // CardPayment's amount redefines Payment's: leaf on Payment's amount is refused, naming it.
        let amount = member(&h, "Payment", "amount", false);
        let amount_id = uuid(&h, amount);
        let card = class(&h, "CardPayment");
        let card_id = uuid(&h, card);
        let money = h.state().session.as_ref().unwrap().doc().get(amount, archforge_uml::typed_element::TYPE).unwrap().as_ref().unwrap();
        let money = uuid(&h, money).to_string();
        let params = serde_json::json!({ "class": card_id.to_string(), "name": "amount", "type": money, "redefines": [amount_id.to_string()] });
        let card_amount =
            h.state_mut().session.as_mut().unwrap().execute("uml.attribute.add", &params).unwrap().value["id"].as_str().unwrap().to_string();
        let card_amount = archforge_mof::Uuid::parse(&card_amount).unwrap();
        select(&mut h, payment_id);
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_panel::open(cx, payment_id, MemberKind::Attribute, Some(amount_id)));
        h.run();
        let before = revision(&h);
        let at = rect_of(&h, MEMBER_LEAF_ID).center();
        click(&mut h, at);
        h.run();
        let said = "CardPayment::amount redefines it. Remove that redefinition first.";
        assert!(!uml_of(h.state()).member.as_ref().unwrap().is_leaf, "the box stays clear");
        assert!(painted(&h).iter().any(|t| t == said), "{:?}", painted(&h));
        assert!(ids(&h).contains(&format!("{MEMBER_LEAF_ID}.refusal")));
        let node = member_node(&h);
        assert!(node.description().is_some_and(|d| d.ends_with(said)), "{:?}", node.description());
        assert_eq!(revision(&h), before, "nothing entered the model or its history");
        uml_of_mut(h.state_mut()).member = None;
        // With that redefinition gone, Payment's amount made leaf; CardPayment's Redefines lists it
        // marked `{leaf}`, and its pick is refused under the field.
        let clear = serde_json::json!({ "attribute": card_amount.to_string(), "redefines": [] });
        h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &clear).unwrap();
        let leaf = serde_json::json!({ "attribute": amount_id.to_string(), "leaf": true });
        h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &leaf).unwrap();
        select(&mut h, card_id);
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_panel::open(cx, card_id, MemberKind::Attribute, Some(card_amount)));
        h.run();
        let at = rect_of(&h, "workspace.properties.member.redefines").center();
        click(&mut h, at);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "{leaf}"), "the leaf property is marked");
        let at = rect_of(&h, "workspace.properties.member.redefines.1").center();
        click(&mut h, at);
        h.run();
        let edit = uml_of(h.state()).member.clone().unwrap();
        assert!(edit.redefines.is_empty());
        let refusal = "amount is leaf: nothing may redefine it. Clear \"No redefinition\" on it first.";
        assert_eq!((edit.refused.as_deref(), edit.refused_at), (Some(refusal), Some("redefines")));
        assert!(painted(&h).iter().any(|t| t == refusal), "{:?}", painted(&h));
        // Leaf cleared on Payment's amount: Redefines offers it, and it is picked and applied.
        uml_of_mut(h.state_mut()).member = None;
        let clear = serde_json::json!({ "attribute": amount_id.to_string(), "leaf": false });
        h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &clear).unwrap();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_panel::open(cx, card_id, MemberKind::Attribute, Some(card_amount)));
        h.run();
        let at = rect_of(&h, "workspace.properties.member.redefines").center();
        click(&mut h, at);
        h.run();
        let at = rect_of(&h, "workspace.properties.member.redefines.1").center();
        click(&mut h, at);
        h.run();
        assert_eq!(uml_of(h.state()).member.as_ref().unwrap().redefines, [amount_id]);
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        let st = h.state().session.as_ref().unwrap().doc();
        let o = st.by_uuid(card_amount).unwrap();
        assert_eq!(archforge_uml::modifiers::redefines(st, o), [amount]);
    }
}

/// An enumeration in Properties: its kind line, name and package, and its literals with their `+`,
/// no attribute or operation; with none, it says so. It is offered as a type.
#[test]
fn an_enumeration_in_properties_shows_its_literals_and_is_offered_as_a_type() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let d = h.state().canvas.active.unwrap().to_string();
        let priority = {
            let s = h.state_mut().session.as_mut().unwrap();
            let st = s.doc();
            let commerce =
                st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
            let commerce = st.uuid(commerce).unwrap().to_string();
            let out = s.execute("uml.enumeration.add", &serde_json::json!({ "package": commerce, "name": "Priority" })).unwrap();
            let id = out.value["id"].as_str().unwrap().to_string();
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": 560, "y": 1000, "width": 290, "height": 136 }))
                .unwrap();
            s.execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            archforge_mof::Uuid::parse(&id).unwrap()
        };
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let texts = painted(&h);
        for want in ["Enumeration · model, in every diagram", "Enumeration", "Literals · 0", "No literals yet"] {
            assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
        }
        let found = ids(&h);
        assert!(found.iter().any(|i| i == "workspace.properties.class.owner"), "its package");
        for none in ["workspace.properties.class.abstract", "workspace.properties.attributes.add", "workspace.properties.operations.add"] {
            assert!(!found.iter().any(|i| i == none), "{none} for an enumeration");
        }
        assert!(found.iter().any(|i| i == "workspace.properties.literals.add"), "a + for literals: {found:?}");
        // With literals: each a row in their order; a click selects it and the panel stays.
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::put_literals(cx, priority, &["Low", "Normal", "High"])).unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [priority.to_string()] })).unwrap();
        h.run();
        let literals = {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::commands::literals(st, st.by_uuid(priority).unwrap()).into_iter().map(|l| st.uuid(l).unwrap()).collect::<Vec<_>>()
        };
        let tops: Vec<f32> = literals.iter().map(|l| rect_of(&h, &format!("workspace.properties.literal.{l}")).top()).collect();
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "in their order: {tops:?}");
        assert!(painted(&h).iter().any(|t| t == "Literals · 3"));
        let at = rect_of(&h, &format!("workspace.properties.literal.{}", literals[2])).center();
        click(&mut h, at);
        assert_eq!(h.state().session.as_ref().unwrap().view().selection.len(), 1);
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(st.uuid(h.state().session.as_ref().unwrap().view().selection[0]).ok(), Some(literals[2]));
        assert!(painted(&h).iter().any(|t| t == "Literals · 3"), "its enumeration's panel stays");
        // It is offered as a type: Customer's new attribute takes it.
        assert!(
            uml_panel::type_choices(h.state().session.as_ref().unwrap().doc(), None)
                .iter()
                .any(|(l, id)| l == "Priority" && *id == priority.to_string())
        );
        let customer = select_named(&mut h, archforge_uml::CLASS, "Customer");
        let at = rect_of(&h, "workspace.properties.attributes.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("priority".into()));
        h.run();
        pick_type(&mut h, "workspace.properties.member.type", "Priority");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(member_rows(&h, customer, false).iter().any(|r| r == "+ priority : Priority"), "{:?}", member_rows(&h, customer, false));
    }
}

/// A data type in Properties: its kind line, name, package and description, no Abstract, and its
/// Attributes and Operations with their `+` and editors, any visibility offered. It is offered as
/// a type once, beside the built-in types and the model's own. Its Skills name every data type. In
/// light and dark.
#[test]
fn a_data_type_in_properties_takes_attributes_and_operations_and_is_offered_as_a_type_once() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, [money, _], _) = data_type_sample(theme);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [money.to_string()] })).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let texts = painted(&h);
        for want in ["Data type · model, in every diagram", "Data type", "Attributes · 0", "Operations · 0"] {
            assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
        }
        let found = ids(&h);
        for id in [
            "workspace.properties.name",
            "workspace.properties.description",
            "workspace.properties.class.owner",
            "workspace.properties.attributes.add",
            "workspace.properties.operations.add",
        ] {
            assert!(found.iter().any(|i| i == id), "{id} in {found:?}");
        }
        for none in ["workspace.properties.class.abstract", "workspace.properties.literals.add"] {
            assert!(!found.iter().any(|i| i == none), "{none} for a data type");
        }
        // An attribute through the editor, typed by a built-in type: one step; any visibility.
        let at = rect_of(&h, "workspace.properties.attributes.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("amount".into()));
        h.run();
        pick_type(&mut h, "workspace.properties.member.type", "Real");
        let at = rect_of(&h, "workspace.properties.member.visibility").center();
        click(&mut h, at);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.properties.member.visibility.")).collect();
        assert_eq!(offered.len(), 4, "every visibility, as a class's member has: {offered:?}");
        let at = rect_of(&h, "workspace.properties.member.visibility.1").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_none(), "{:?}", uml_of(h.state()).member);
        assert_eq!(member_rows(&h, money, false), ["- amount : Real"]);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add attribute"));
        // An operation returning the data type itself.
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [money.to_string()] })).unwrap();
        h.run();
        let at = rect_of(&h, "workspace.properties.operations.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("negate".into()));
        h.run();
        pick_type(&mut h, "workspace.properties.member.type", "Amount");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert_eq!(member_rows(&h, money, true), ["+ negate() : Amount"]);
        let texts = painted(&h);
        for want in ["Attributes · 1", "Operations · 1"] {
            assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
        }
        // Offered as a type once, beside the built-in types, each once too: no type is listed twice.
        let choices = uml_panel::type_choices(h.state().session.as_ref().unwrap().doc(), None);
        assert_eq!(choices.iter().filter(|(l, id)| *id == money.to_string() && l == "Amount").count(), 1, "{choices:?}");
        let mut values: Vec<&str> = choices.iter().map(|(_, v)| v.as_str()).collect();
        let all = values.len();
        values.sort_unstable();
        values.dedup();
        assert_eq!(values.len(), all, "no type is listed twice: {choices:?}");
        for built_in in archforge_uml::members::BUILT_IN {
            assert_eq!(choices.iter().filter(|(l, _)| l == built_in).count(), 1, "{built_in} once: {choices:?}");
        }
        // Customer's new attribute takes it.
        let customer = select_named(&mut h, archforge_uml::CLASS, "Customer");
        let at = rect_of(&h, "workspace.properties.attributes.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("balance".into()));
        h.run();
        pick_type(&mut h, "workspace.properties.member.type", "Amount");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(member_rows(&h, customer, false).iter().any(|r| r == "+ balance : Amount"), "{:?}", member_rows(&h, customer, false));
        // A package skill for every data type is said so, and the data type carries its own.
        let commerce = named(&h, archforge_uml::PACKAGE, "Commerce");
        let skill = {
            let s = h.state_mut().session.as_mut().unwrap();
            let out =
                s.execute("skill.add", &serde_json::json!({ "subject": commerce.to_string(), "name": "Values", "applies_to": "data type" })).unwrap();
            archforge_mof::Uuid::parse(out.value["id"].as_str().unwrap()).unwrap()
        };
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(
            archforge_ui_egui::testing::skill_target_word(
                h.state().session.as_ref().unwrap().view(),
                archforge_ui_egui::testing::notation_uis(h.state()),
                st,
                st.by_uuid(skill).unwrap()
            ),
            "every data type"
        );
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [money.to_string()] })).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Skills);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "On this data type · 0"));
        assert!(ids(&h).iter().any(|i| i == "workspace.skills.add"), "a data type carries skills");
    }
}

/// Every type can be chosen from a type menu however many the model holds: the menu once listed
/// sixteen of the model's types and dropped the rest. Now it lays out only the rows in sight, and the
/// arrow keys reach a type far down the list, which Enter picks. In light and dark.
#[test]
fn a_type_far_down_the_type_menu_can_be_chosen_and_only_the_rows_in_sight_are_laid_out() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        // Forty data types in Commerce, named so that the last sorts after every other type.
        {
            let s = h.state_mut().session.as_mut().unwrap();
            let st = s.doc();
            let commerce =
                st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
            let commerce = st.uuid(commerce).unwrap().to_string();
            for i in 0..40 {
                s.execute("uml.data-type.add", &serde_json::json!({ "package": commerce, "name": format!("Zone{i:02}") })).unwrap();
            }
        }
        let customer = select_named(&mut h, archforge_uml::CLASS, "Customer");
        let at = rect_of(&h, "workspace.properties.attributes.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("zone".into()));
        h.run();
        let choices = uml_panel::type_choices(h.state().session.as_ref().unwrap().doc(), None);
        let wanted = choices.iter().position(|(l, _)| l == "Zone39").expect("every type is offered");
        assert!(wanted > 16 + archforge_uml::members::BUILT_IN.len(), "far past the sixteen the menu once listed: {wanted}");
        let at = rect_of(&h, "workspace.properties.member.type").center();
        click(&mut h, at);
        let laid = |h: &Harness<'static, Shell>| {
            ids(h).into_iter().filter(|i| i.strip_prefix("workspace.properties.member.type.").is_some_and(|n| n.parse::<usize>().is_ok())).count()
        };
        let shown = laid(&h);
        assert!(shown > 0 && shown < choices.len(), "only the rows in sight: {shown} of {}", choices.len());
        // The arrows walk down to it, the menu scrolling with them, and Enter picks it.
        for _ in 0..=wanted {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        assert!(ids(&h).iter().any(|i| *i == format!("workspace.properties.member.type.{wanted}")), "scrolled into sight");
        assert!(laid(&h) <= shown + 1, "still only the rows in sight");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(member_rows(&h, customer, false).iter().any(|r| r == "+ zone : Zone39"), "{:?}", member_rows(&h, customer, false));
    }
}

/// A type menu's labels follow the interface language: switched while the model stays as it is,
/// the kept choices are built again, so None reads in the new language; with nothing changed, the
/// kept choices are reused. In light and dark.
#[test]
fn a_type_menu_s_labels_follow_the_interface_language_and_are_reused_while_nothing_changes() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        select_named(&mut h, archforge_uml::CLASS, "Customer");
        let at = rect_of(&h, "workspace.properties.attributes.add").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.member.type").center();
        click(&mut h, at);
        let kept = |h: &Harness<'static, Shell>| uml_of(h.state()).type_choices.clone().expect("the open menu keeps its choices");
        let english = kept(&h);
        assert_eq!((english.language, english.labels.first().map(String::as_str)), ("en", Some("None")));
        assert!(painted(&h).iter().any(|t| t == "None"), "the menu shows None");
        // Nothing changed: the next frame reuses them as they are.
        h.run();
        assert_eq!(kept(&h), english, "reused while nothing changed");
        // The language switched, as Appearance switches it, the model unchanged: built again, in German.
        h.state_mut().state.language = "de".into();
        h.run();
        let german = kept(&h);
        assert_eq!((german.language, german.revision), ("de", english.revision), "the same state, another language");
        assert_eq!(german.labels.first().map(String::as_str), Some("Keine"));
        assert_eq!(german.values, english.values, "the same types");
        assert!(painted(&h).iter().any(|t| t == "Keine"), "the menu shows None in German");
        h.state_mut().state.language = "en".into();
        h.run();
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// The Description field in Properties describes a UML element (AR-186): typed and committed with
/// Enter, or by leaving the field, it is kept as a comment the element owns, one undo step, and it
/// stays when the element is selected again; a package and a member take one too. In light and
/// dark.
#[test]
fn a_description_typed_in_properties_stays_on_a_uml_element_after_reselecting_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        let described = |h: &Harness<'static, Shell>, id: archforge_mof::Uuid| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::descriptions::description_of(st, st.by_uuid(id).unwrap())
        };
        let attribute = {
            let st = h.state().session.as_ref().unwrap().doc();
            let customer = st.by_uuid(named(&h, archforge_uml::CLASS, "Customer")).unwrap();
            st.uuid(archforge_uml::members::attributes(st, customer)[0]).unwrap()
        };
        for (i, (class, name)) in
            [(archforge_uml::CLASS, "Customer"), (archforge_uml::PACKAGE, "Commerce"), (archforge_uml::PROPERTY, "")].into_iter().enumerate()
        {
            let element = if name.is_empty() {
                h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [attribute.to_string()] })).unwrap();
                h.run();
                attribute
            } else {
                select_named(&mut h, class, name)
            };
            assert!(ids(&h).iter().any(|i| i == "workspace.properties.description"), "{:?}", ids(&h));
            let text = format!("Described {i}.");
            let at = rect_of(&h, "workspace.properties.description").center();
            click(&mut h, at);
            h.event(egui::Event::Text(text.clone()));
            h.run();
            if i == 1 {
                // Leaving the field commits it too.
                key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            } else {
                key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
            }
            assert_eq!(h.state().panels.notice, None, "no refusal");
            assert_eq!(described(&h, element), text, "kept on {name:?}");
            assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Describe"));
            // Another element selected, then this one again: the field shows its description.
            select_named(&mut h, archforge_uml::CLASS, "Order");
            assert!(!painted(&h).contains(&text), "Order shows its own, none");
            if name.is_empty() {
                h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [attribute.to_string()] })).unwrap();
                h.run();
            } else {
                select_named(&mut h, class, name);
            }
            assert!(painted(&h).contains(&text), "{text} in {:?}", painted(&h));
            assert_eq!(described(&h, element), text);
        }
        // Emptied, the description goes with its comment.
        let customer = select_named(&mut h, archforge_uml::CLASS, "Customer");
        let at = rect_of(&h, "workspace.properties.description").center();
        click(&mut h, at);
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(described(&h, customer), "");
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(archforge_uml::descriptions::description_comment(st, st.by_uuid(customer).unwrap()), None);
    }
}

/// Alt+Down opens an end's multiplicity menu only as itself: with Shift more, a Mac's Control or
/// the command key of either shape it opens nothing and the typing stays as it was. The open menu's
/// arrows and Escape act alone: with a modifier they move and close nothing.
#[test]
fn alt_down_opens_a_multiplicity_menu_only_with_alt_alone() {
    use egui::Modifiers as M;
    in_both_appearances(|theme| {
        let (mut h, _) = paid_by(theme, egui::vec2(1600.0, 1000.0));
        // With the window's own bar and its Alt letters, as on Windows and Linux (AR-538).
        h.state_mut().in_window_menu = true;
        let open = |h: &Harness<'static, Shell>| h.state().panels.menu == Some(uml_state::menus::END_MULTIPLICITY.at(1));
        let at = rect_of(&h, "workspace.properties.end.1.multiplicity").center();
        click(&mut h, at);
        for more in [M::SHIFT, M::CTRL, M::MAC_CMD | M::COMMAND, M::CTRL | M::COMMAND] {
            key(&mut h, egui::Key::ArrowDown, M::ALT | more);
            assert!(!open(&h), "{theme:?}: {more:?} more opens nothing");
            assert_eq!(typed_multiplicity(&h, 1), "0..1", "{theme:?}: {more:?} more changes no typing");
        }
        key(&mut h, egui::Key::ArrowDown, M::ALT);
        assert_eq!((open(&h), h.state().panels.highlight), (true, Some(0)), "{theme:?}: Alt+Down opens it at the current one");
        for (k, more) in [egui::Key::ArrowDown, egui::Key::Escape].into_iter().flat_map(|k| NOT_ALONE.map(|m| (k, m))) {
            key(&mut h, k, more);
            assert_eq!((open(&h), h.state().panels.highlight), (true, Some(0)), "{theme:?}: {k:?} with {more:?}");
        }
        key(&mut h, egui::Key::ArrowDown, M::NONE);
        assert_eq!(h.state().panels.highlight, Some(1), "{theme:?}: the arrow alone");
        key(&mut h, egui::Key::Escape, M::NONE);
        assert!(!open(&h), "{theme:?}: Escape alone");
    });
}

/// An association end's multiplicity menu opens below its field, or above it where the window has no room
/// below, and shows whole either way.
#[test]
fn an_end_multiplicity_menu_opens_above_its_field_when_the_window_has_no_room_below() {
    // Tall enough to show end 1's field under end 0's Qualifiers section (AR-127), its menu then
    // having no room below.
    let (mut h, _) = paid_by(ThemeKind::Light, egui::vec2(1600.0, 880.0));
    for (i, above) in [(0, false), (1, true)] {
        let at = rect_of(&h, &format!("workspace.properties.end.{i}.multiplicity.menu")).center();
        click(&mut h, at);
        let field = rect_of(&h, &format!("workspace.properties.end.{i}.multiplicity"));
        let (first, clear) = (
            rect_of(&h, &format!("workspace.properties.end.{i}.multiplicity.menu.0")),
            rect_of(&h, &format!("workspace.properties.end.{i}.multiplicity.menu.clear")),
        );
        if above {
            assert!(clear.bottom() < field.top(), "end {i}: {clear:?} over {field:?}");
        } else {
            assert!(first.top() > field.bottom(), "end {i}: {first:?} under {field:?}");
        }
        assert!(clear.bottom() <= 880.0 && first.top() >= 0.0, "end {i}: the whole menu shows");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
}

/// The attribute editor shows the modifiers in the design's layout: Default value, Static, Derived,
/// Read only, Ordered and Unique, Subsets and Redefines listing only the valid properties; one
/// Apply writes them all as one undo step and the card says them; Cancel and Escape leave the
/// model untouched. In light and dark.
#[test]
fn the_attribute_editor_writes_its_modifiers_in_one_apply_and_cancel_or_escape_leaves_the_model() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = modifiers_sample(theme);
        let lines = made["lines"].clone();
        edit_attribute(&mut h, &lines);
        let found = ids(&h);
        for id in [
            "workspace.properties.member.default",
            "workspace.properties.member.static",
            "workspace.properties.member.derived",
            "workspace.properties.member.read-only",
            "workspace.properties.member.ordered",
            "workspace.properties.member.unique",
            "workspace.properties.member.subsets",
            "workspace.properties.member.redefines",
        ] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        let shown = painted(&h);
        for label in ["Default value", "Derived", "Read only", "Ordered", "Unique", "Subsets", "Redefines"] {
            assert!(shown.iter().any(|t| t == label), "{label} in {shown:?}");
        }
        // The choices are built once for this state of the project and kept while frames go by.
        let kept = uml_of(h.state()).targets.clone();
        assert_eq!(kept.len(), 1, "one list for the open editor");
        for _ in 0..3 {
            h.step();
        }
        assert_eq!(uml_of(h.state()).targets, kept, "the same list, not built again every frame");
        // Subsets lists Item's parts, which Order specializes, and nothing else.
        let at = rect_of(&h, "workspace.properties.member.subsets").center();
        click(&mut h, at);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.properties.member.subsets.")).collect();
        assert_eq!(offered.len(), 3, "None, Order's end items and Item's parts: {offered:?}");
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "items · Order") && shown.iter().any(|t| t == "parts · Item"), "{shown:?}");
        let at = rect_of(&h, "workspace.properties.member.subsets.2").center();
        click(&mut h, at);
        // A default, Derived and Ordered.
        type_into(&mut h, "workspace.properties.member.default", "none");
        for check in ["derived", "ordered"] {
            let at = rect_of(&h, &format!("workspace.properties.member.{check}")).center();
            click(&mut h, at);
        }
        let before = attribute_row(&h, &lines);
        assert_eq!(before, "+ lines : Item [*]", "nothing is written before Apply");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_none(), "{:?}", uml_of(h.state()).member);
        assert_eq!(attribute_row(&h, &lines), "+ / lines : Item [*] = none {ordered, subsets parts}");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set attribute"));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(attribute_row(&h, &lines), before, "one undo step takes it all back");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert!(painted(&h).iter().any(|t| t == "+ / lines : Item [*] = none {ordered, subsets parts}"), "the card and the row say it");
        // Cancel, then Escape: edits made and dropped, the model as it was.
        let written = attribute_row(&h, &lines);
        for way in ["cancel", "escape"] {
            edit_attribute(&mut h, &lines);
            let at = rect_of(&h, "workspace.properties.member.read-only").center();
            click(&mut h, at);
            assert!(uml_of(h.state()).member.as_ref().is_some_and(|e| e.read_only));
            if way == "cancel" {
                let at = rect_of(&h, "workspace.properties.member.cancel").center();
                click(&mut h, at);
            } else {
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            }
            assert!(uml_of(h.state()).member.is_none(), "{way} closes the editor");
            assert_eq!(attribute_row(&h, &lines), written, "{way} leaves the model");
        }
    }
}

/// What a form refuses under none of its fields shows whole at its foot, under its buttons, in every
/// language and with Properties at its least width: the attribute's form and the constraint's.
#[test]
fn a_form_says_a_long_refusal_whole_at_its_foot() {
    use archforge_ui_egui::i18n::{LANGUAGES, fmt, set_language, tr};
    for lang in LANGUAGES {
        set_language(lang.code);
        let long = tr("There is {what} named {name} where Archforge would make a package of its own. Rename {name} first.");
        let why = fmt(&long, &[("what", &tr("a class")), ("name", "PrimitiveTypes")]);
        for constraint in [false, true] {
            let (mut h, made) = modifiers_sample(ThemeKind::Light);
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.state_mut().state.panel_width = 240.0;
            if constraint {
                h.run();
                let at = reached_in_properties(&mut h, "workspace.properties.constraints.add");
                click(&mut h, at);
                uml_of_mut(h.state_mut()).constraint.as_mut().expect("the form").refused = Some(why.clone());
            } else {
                edit_attribute(&mut h, &made["lines"]);
                uml_of_mut(h.state_mut()).member.as_mut().expect("the form").refused = Some(why.clone());
            }
            h.run();
            let apply = if constraint { CONSTRAINT_APPLY } else { "workspace.properties.member.apply" };
            reached_in_properties(&mut h, apply);
            let (at, buttons) = (format!("{}, constraint: {constraint}", lang.code), rect_of(&h, apply));
            assert!(!super::effective::cut_short(&h).contains(&why), "{at}: cut short: {why}");
            let said = text_boxes(&h).into_iter().find(|(t, _)| *t == why).map(|(_, r)| r).unwrap_or_else(|| panic!("{at}: {why} is not shown"));
            assert!(said.top() >= buttons.bottom() && said.right() <= buttons.right() + 1.0, "{at}: {said:?} under {buttons:?}");
        }
    }
    set_language("en");
}

/// Where a form is the last thing in Properties, the panel scrolls down to the end of what it refuses:
/// a new property of a stereotype, whose type needs a package of the name another has, at Properties'
/// usual and least width, in a high and a low window; and in every language, that and the constraint
/// of a package.
#[test]
fn the_panel_scrolls_to_the_end_of_a_refusal_under_the_last_form() {
    use archforge_ui_egui::i18n::{LANGUAGES, fmt, set_language, tr};
    /// Nothing of `why` is under the panel's foot, scrolled as far as it goes, and no control under it.
    fn reached(h: &mut Harness<'static, Shell>, why: &str, at: &str) {
        h.state_mut().panels.scroll = f32::MAX;
        h.run();
        let said = text_boxes(h).into_iter().find(|(t, _)| t == why).map(|(_, r)| r).unwrap_or_else(|| panic!("{at}: {why} is not shown"));
        let lowest = h.state().widgets().iter().filter(|w| w.id.starts_with("workspace.properties.")).map(|w| w.rect[3]).fold(0.0, f32::max);
        assert!(lowest <= said.top(), "{at}: the form is the last: a control ends at {lowest}, {said:?}");
        let foot = h.state().panels.body.expect("the panel's body").bottom();
        assert!(said.bottom() <= foot, "{at}: {said:?} ends under the panel's foot at {foot}");
    }
    let sample = |tall: f32| {
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1400.0, tall));
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        let mut made = |cmd: &str, params: serde_json::Value| {
            archforge_ui_egui::testing::run(h.state_mut(), cmd, params).unwrap()["id"].as_str().unwrap().to_string()
        };
        let types = made("uml.package.add", serde_json::json!({ "name": "types" }));
        let profile = made("uml.profile.add", serde_json::json!({ "name": "Marks" }));
        let stereotype = made("uml.stereotype.add", serde_json::json!({ "profile": profile, "name": "Mark", "extends": ["Class"] }));
        (h, types, stereotype)
    };
    let open = |h: &mut Harness<'static, Shell>, of: &str, add: &str| {
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [of] })).unwrap();
        h.run();
        let add = reached_in_properties(h, add);
        click(h, add);
    };
    for (tall, width) in [(900.0, 280.0), (900.0, 240.0), (640.0, 280.0), (640.0, 240.0)] {
        let (mut h, _, stereotype) = sample(tall);
        h.state_mut().state.panel_width = width;
        open(&mut h, &stereotype, "workspace.properties.attributes.add");
        type_into(&mut h, "workspace.properties.member.name", "count");
        reached_in_properties(&mut h, "workspace.properties.member.type");
        pick_type(&mut h, "workspace.properties.member.type", "Integer");
        let apply = reached_in_properties(&mut h, "workspace.properties.member.apply");
        click(&mut h, apply);
        let why = uml_of(h.state()).member.as_ref().and_then(|m| m.refused.clone()).expect("refused: types is a package of the person's own");
        assert!(why.contains("types"), "{why}");
        reached(&mut h, &why, &format!("{width} wide, {tall} high"));
    }
    for lang in LANGUAGES {
        set_language(lang.code);
        let long = tr("There is {what} named {name} where Archforge would make a package of its own. Rename {name} first.");
        let why = fmt(&long, &[("what", &tr("a class")), ("name", "PrimitiveTypes")]);
        for constraint in [false, true] {
            let (mut h, types, stereotype) = sample(720.0);
            h.state_mut().state.language = lang.code.into();
            h.state_mut().state.panel_width = 240.0;
            if constraint {
                open(&mut h, &types, "workspace.properties.constraints.add");
                uml_of_mut(h.state_mut()).constraint.as_mut().expect("the form").refused = Some(why.clone());
            } else {
                open(&mut h, &stereotype, "workspace.properties.attributes.add");
                uml_of_mut(h.state_mut()).member.as_mut().expect("the form").refused = Some(why.clone());
            }
            h.run();
            reached(&mut h, &why, &format!("{}, constraint: {constraint}", lang.code));
        }
    }
    set_language("en");
}

/// Whatever is selected, and whichever form a + of Properties opens there, the panel scrolls down to
/// the end of all it says, also where words that are no control come last: every element of models that
/// hold what UML knows, in a low window at Properties' least width, in the two languages that say it
/// longest.
#[test]
fn the_panel_scrolls_to_the_end_of_its_words_for_every_element_and_form() {
    use archforge_ui_egui::i18n::set_language;
    /// The words that end under the panel's foot, scrolled as far as it goes.
    fn out_of_reach(h: &mut Harness<'static, Shell>) -> Vec<String> {
        h.state_mut().panels.scroll = f32::MAX;
        h.run();
        let body = h.state().panels.body.expect("Properties shows");
        let cut = |drawn: &egui::epaint::ClippedShape| {
            let egui::Shape::Text(text) = &drawn.shape else { return None };
            let foot = text.pos.y + text.galley.size().y;
            let within = drawn.clip_rect.x_range() == body.x_range() && drawn.clip_rect.bottom() == body.bottom();
            (within && foot > body.bottom()).then(|| format!("{:?} ends {} under the foot", text.galley.text(), foot - body.bottom()))
        };
        h.output().shapes.iter().filter_map(cut).collect()
    }
    /// The + of Properties, from its top to its end.
    fn adds(h: &mut Harness<'static, Shell>) -> std::collections::BTreeSet<String> {
        let (mut found, mut at) = (std::collections::BTreeSet::new(), 0.0);
        loop {
            h.state_mut().panels.scroll = at;
            h.run();
            found.extend(
                h.state().widgets().iter().filter(|w| w.id.starts_with("workspace.properties.") && w.id.ends_with(".add")).map(|w| w.id.clone()),
            );
            if h.state().panels.scroll < at {
                return found;
            }
            at += 100.0;
        }
    }
    /// Whether a + of the element `id` has done its work: a form or a menu is open, the page of what it
    /// made at once shows, or an association's new end waits for its class on the canvas.
    fn opened_something(h: &Harness<'static, Shell>, id: &str) -> bool {
        let (panels, session) = (&h.state().panels, h.state().session.as_ref().unwrap());
        let made = session.view().selection.first().is_some_and(|o| session.doc().uuid(*o).is_ok_and(|shown| shown.to_string() != id));
        panels.open_editors.iter().any(|(_, open)| open.is_some()) || panels.menu.is_some() || made || uml_of(h.state()).nary.is_some()
    }
    let samples: [fn() -> Harness<'static, Shell>; 9] = [
        || {
            let mut h = realization_sample(ThemeKind::Light).0;
            let store = h.state().session.as_ref().unwrap().doc();
            let one = |kind| store.alive().find(|o| store.class_of(*o).ok() == Some(kind)).and_then(|o| store.uuid(o).ok()).unwrap().to_string();
            let ends = serde_json::json!({ "class": one(archforge_uml::CLASS), "interface": one(archforge_uml::INTERFACE) });
            archforge_ui_egui::testing::run(h.state_mut(), "uml.realization.add", ends).unwrap();
            h
        },
        || {
            let mut h = related_sample().0;
            archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_profiles::put_profiles(cx, true)).unwrap();
            h
        },
        || nary_sample(ThemeKind::Light, true).0,
        || templates_sample(ThemeKind::Light).0,
        || dependency_sample(ThemeKind::Light, 240.0).0,
        || sample_with_a_set_and_a_rule(ThemeKind::Light).0,
        || qualifiers_sample(ThemeKind::Light).0,
        || import_sample(ThemeKind::Light, 240.0, "en").0,
        || merge_sample(ThemeKind::Light, 240.0, "en", "Order").0,
    ];
    let (mut kinds, mut wrong) = (std::collections::BTreeSet::new(), Vec::new());
    for (sample, lang) in samples.iter().flat_map(|sample| [(sample, "de"), (sample, "fr")]) {
        let mut h = sample();
        set_language(lang);
        h.state_mut().state.language = lang.into();
        h.state_mut().state.panel_width = 240.0;
        h.set_size(egui::vec2(1400.0, 420.0));
        h.run();
        let elements: Vec<(archforge_mof::Uuid, Option<archforge_mof::ClassId>)> = {
            let store = h.state().session.as_ref().unwrap().doc();
            store.alive().filter_map(|o| Some((store.uuid(o).ok()?, store.class_of(o).ok()))).collect()
        };
        let select = |h: &mut Harness<'static, Shell>, ids: &[&str]| {
            let selected = archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": ids })).is_ok();
            h.run();
            selected
        };
        let mut opened = std::collections::BTreeSet::new();
        for (id, kind) in elements {
            let id = id.to_string();
            if !select(&mut h, &[&id]) {
                continue;
            }
            kinds.insert(kind);
            wrong.extend(out_of_reach(&mut h).into_iter().map(|cut| format!("{lang}, {kind:?}: {cut}")));
            for add in adds(&mut h) {
                if !opened.insert((kind, add.clone())) {
                    continue;
                }
                // Selected anew, so that nothing the + before it opened is left.
                select(&mut h, &[]);
                select(&mut h, &[&id]);
                let at = reached_in_properties(&mut h, &add);
                let before = opened_something(&h, &id);
                click(&mut h, at);
                if before || !opened_something(&h, &id) {
                    wrong.push(format!("{lang}, {kind:?}, {add}: opens nothing, or something was open before: {before}"));
                }
                wrong.extend(out_of_reach(&mut h).into_iter().map(|cut| format!("{lang}, {kind:?}, {add}: {cut}")));
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            }
        }
        assert!(!opened.is_empty(), "{lang}: no form of Properties opened");
    }
    set_language("en");
    let relationships = [archforge_uml::GENERALIZATION, archforge_uml::DEPENDENCY, archforge_uml::INTERFACE_REALIZATION, archforge_uml::ASSOCIATION];
    assert!(relationships.iter().chain(&[archforge_uml::STEREOTYPE]).all(|kind| kinds.contains(&Some(*kind))), "{kinds:?}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A property's flags stand in two columns where each label fits its half, else one below the other,
/// so that no label runs into the box beside it: an attribute's and an association end's, in every
/// language and at Properties' least and usual width.
#[test]
fn a_property_s_flags_never_run_into_one_another() {
    use archforge_ui_egui::i18n::{LANGUAGES, set_language};
    let (mut attribute, made) = modifiers_sample(ThemeKind::Light);
    edit_attribute(&mut attribute, &made["lines"]);
    let mut stacked = Vec::new();
    for (mut h, form) in [(attribute, "member"), (both_modifiers_open(ThemeKind::Light, &[]), "end.0")] {
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        for (lang, width) in LANGUAGES.iter().flat_map(|l| [(l.code, 240.0), (l.code, 280.0)]) {
            h.state_mut().state.language = lang.into();
            h.state_mut().state.panel_width = width;
            h.run();
            let field = rect_of(&h, &format!("workspace.properties.{form}.default"));
            let flags = ["static", "derived", "read-only", "ordered", "unique"].map(|f| rect_of(&h, &format!("workspace.properties.{form}.{f}")));
            for (i, flag) in flags.iter().enumerate() {
                assert!(field.left() <= flag.left() && flag.right() <= field.right(), "{form}, {lang}, {width}: {flag:?} under {field:?}");
                assert!(flags[i + 1..].iter().all(|f| !f.expand(2.0).intersects(*flag)), "{form}, {lang}, {width}: {flags:?}");
            }
            let one_column = flags.iter().all(|f| f.left() == flags[0].left());
            assert_eq!(flags[0].top() != flags[1].top(), one_column, "{form}, {lang}, {width}: {flags:?}");
            if one_column {
                stacked.push((form, lang, width as i32));
            }
        }
    }
    assert!(stacked.contains(&("member", "de", 280)), "German's Schreibgeschützt needs more than its half: {stacked:?}");
    assert!(!stacked.iter().any(|(_, lang, width)| *lang == "en" && *width == 280), "English's labels fit their halves: {stacked:?}");
    set_language("en");
}

/// An enumeration-typed attribute picks its default among its literals; a default its type does
/// not read is refused under the field in the user's words, the editor kept open and nothing
/// written; a type the kept default does not fit is refused under the type, naming it; a property
/// with nothing to subset says so in a muted line. In light and dark.
#[test]
fn a_modifier_refusal_sits_under_its_field_and_an_enumeration_s_default_is_a_literal() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = modifiers_sample(theme);
        let status = made["status"].clone();
        edit_attribute(&mut h, &status);
        // Status's literals, in a select.
        let at = rect_of(&h, "workspace.properties.member.default").center();
        click(&mut h, at);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.properties.member.default.")).collect();
        assert_eq!(offered.len(), 3, "None, Placed and Paid: {offered:?}");
        let at = rect_of(&h, "workspace.properties.member.default.2").center();
        click(&mut h, at);
        // Nothing to subset or redefine for an attribute typed by an enumeration here.
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "No property to subset") && shown.iter().any(|t| t == "No property to redefine"), "{shown:?}");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert_eq!(attribute_row(&h, &status), "+ status : Status = Paid");
        // A type the default does not fit: refused under the type, naming the default.
        edit_attribute(&mut h, &status);
        pick_type(&mut h, "workspace.properties.member.type", "Integer");
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        let edit = uml_of(h.state()).member.clone().expect("the editor stays open");
        assert_eq!(edit.refused_at, Some("type"));
        assert_eq!(edit.refused.as_deref(), Some("The default value Paid does not fit Integer; change or clear it first."));
        assert!(painted(&h).iter().any(|t| t.contains("does not fit Integer")), "said under the field");
        assert_eq!(attribute_row(&h, &status), "+ status : Status = Paid", "nothing written");
        // A default that does not read: refused under the default.
        uml_of_mut(h.state_mut()).member.as_mut().unwrap().default = "many".into();
        h.run();
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        let edit = uml_of(h.state()).member.clone().expect("the editor stays open");
        assert_eq!(edit.refused_at, Some("default"));
        assert_eq!(edit.refused.as_deref(), Some("many is not a whole number, which an Integer's default is, such as 42."));
        assert_eq!(attribute_row(&h, &status), "+ status : Status = Paid", "nothing written");
        // Corrected, it is written.
        uml_of_mut(h.state_mut()).member.as_mut().unwrap().default = "7".into();
        h.run();
        let at = rect_of(&h, "workspace.properties.member.apply").center();
        click(&mut h, at);
        assert!(uml_of(h.state()).member.is_none());
        assert_eq!(attribute_row(&h, &status), "+ status : Integer = 7");
    }
}

/// An association's end shows its Modifiers summed up under a disclosure; opened, they are
/// written by their own Apply as one undo step, the line saying them beside the end; Cancel and
/// Escape bring the model's back; a refusal sits under its field in the user's words. Its role
/// written at once keeps the modifiers. In light and dark.
#[test]
fn an_association_end_s_modifiers_are_written_by_their_apply_and_its_line_says_them() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = modifiers_sample(theme);
        let holds = made["holds"].clone();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [holds] })).unwrap();
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Modifiers"), "{:?}", painted(&h));
        let at = rect_of(&h, "workspace.properties.end.1.modifiers").center();
        click(&mut h, at);
        for id in ["default", "static", "derived", "read-only", "ordered", "unique", "subsets", "redefines", "cancel", "apply"] {
            assert!(ids(&h).iter().any(|i| *i == format!("workspace.properties.end.1.{id}")), "{theme:?}: {id}");
        }
        // Order's lines is offered to subset: the end's context is Order.
        let at = rect_of(&h, "workspace.properties.end.1.subsets").center();
        click(&mut h, at);
        assert!(painted(&h).iter().any(|t| t == "lines · Order"), "{:?}", painted(&h));
        let lines_row = ids(&h).into_iter().find(|i| i == "workspace.properties.end.1.subsets.1").expect("lines");
        let at = rect_of(&h, &lines_row).center();
        click(&mut h, at);
        type_into(&mut h, "workspace.properties.end.1.default", "none");
        for check in ["derived", "ordered"] {
            let at = rect_of(&h, &format!("workspace.properties.end.1.{check}")).center();
            click(&mut h, at);
        }
        let line = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            let l = archforge_uml::figures::line(st, st.by_uuid(archforge_mof::Uuid::parse(&holds).unwrap()).unwrap()).unwrap();
            (l.ends[1].role.clone(), l.ends[1].text.clone())
        };
        assert_eq!(line(&h), (Some("items".into()), Some("*".into())), "nothing before Apply");
        let at = rect_of(&h, "workspace.properties.end.1.apply").center();
        click(&mut h, at);
        assert_eq!(line(&h), (Some("/items".into()), Some("* = none {ordered, subsets lines}".into())));
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set association end"));
        assert!(uml_of(h.state()).ends.as_ref().is_some_and(|e| !e.modifiers_open[1]), "written, the Modifiers close");
        assert!(!ids(&h).iter().any(|i| i == "workspace.properties.end.1.apply"));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(line(&h), (Some("items".into()), Some("*".into())), "one step");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "/items") && shown.iter().any(|t| t == "* = none {ordered, subsets lines}"), "the line says it: {shown:?}");
        let at = rect_of(&h, "workspace.properties.end.1.modifiers").center();
        click(&mut h, at);
        // Cancel and Escape bring the model's back.
        for way in ["cancel", "escape"] {
            let at = rect_of(&h, "workspace.properties.end.1.read-only").center();
            click(&mut h, at);
            assert!(uml_of(h.state()).ends.as_ref().is_some_and(|e| e.modifiers[1].read_only));
            if way == "cancel" {
                let at = rect_of(&h, "workspace.properties.end.1.cancel").center();
                click(&mut h, at);
            } else {
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            }
            assert!(uml_of(h.state()).ends.as_ref().is_some_and(|e| !e.modifiers[1].read_only), "{way}");
            assert_eq!(line(&h).1.as_deref(), Some("* = none {ordered, subsets lines}"), "{way} leaves the model");
        }
        // A property the rules refuse, said under Redefines: Item's parts is no general's for Order's end.
        let parts = archforge_mof::Uuid::parse(&made["lines"]).unwrap();
        uml_of_mut(h.state_mut()).ends.as_mut().unwrap().modifiers[1].redefines = vec![parts];
        h.run();
        let at = rect_of(&h, "workspace.properties.end.1.apply").center();
        click(&mut h, at);
        let refused = uml_of(h.state()).ends.as_ref().and_then(|e| e.modifier_refused[1].clone());
        assert_eq!(refused, Some(("redefines", "lines is not a property this one can redefine.".to_string())));
        assert!(painted(&h).iter().any(|t| t == "lines is not a property this one can redefine."), "under its field");
        assert_eq!(line(&h).1.as_deref(), Some("* = none {ordered, subsets lines}"), "nothing written");
        assert!(uml_of(h.state()).ends.as_ref().is_some_and(|e| e.modifiers_open[1]), "refused, the Modifiers stay open");
        // Enter in the Default field applies, as Apply does, and closes the Modifiers.
        uml_of_mut(h.state_mut()).ends.as_mut().unwrap().modifiers[1].redefines.clear();
        let at = rect_of(&h, "workspace.properties.end.1.default").center();
        click(&mut h, at);
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        h.event(egui::Event::Text("few".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(line(&h).1.as_deref(), Some("* = few {ordered, subsets lines}"), "Enter applied");
        assert!(uml_of(h.state()).ends.as_ref().is_some_and(|e| !e.modifiers_open[1] && e.modifier_refused[1].is_none()));
        // The role written at once keeps the modifiers.
        uml_of_mut(h.state_mut()).ends.as_mut().unwrap().modifiers[1].redefines.clear();
        let at = rect_of(&h, "workspace.properties.end.1.role").center();
        click(&mut h, at);
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        h.event(egui::Event::Text("goods".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(line(&h), (Some("/goods".into()), Some("* = few {ordered, subsets lines}".into())));
    }
}

/// Escape in one end's Role gives up that role alone, and the other end's Modifiers keep their
/// change. In light and dark (AR-417).
#[test]
fn escape_in_an_end_s_role_leaves_the_other_end_s_modifiers() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = both_modifiers_open(theme, &[0]);
        let (ends, before) = (|h: &Harness<'static, Shell>| uml_of(h.state()).ends.clone().unwrap(), revision(&h));
        retype(&mut h, "workspace.properties.end.1.role", "goods");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(ends(&h).role[1], "items", "{theme:?}: the role is given up");
        assert!(ends(&h).modifiers[0].read_only && ends(&h).modifiers_open[0], "{theme:?}: end 0's Modifiers keep their change");
        assert_eq!(revision(&h), before, "{theme:?}: nothing written");
    }
}

/// Escape in one end's Default field, which the toolkit lets go of as the frame begins, goes to
/// that end's Modifiers, not to the other end's changed last. In light and dark (AR-417).
#[test]
fn escape_in_an_end_s_default_goes_to_its_own_modifiers() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = both_modifiers_open(theme, &[1]);
        let changed = |h: &Harness<'static, Shell>| uml_of(h.state()).ends.as_ref().unwrap().modifiers.clone().map(|m| m.read_only);
        let at = rect_of(&h, "workspace.properties.end.0.default").center();
        click(&mut h, at);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(changed(&h), [false, true], "{theme:?}: end 1's change stays");
        let at = rect_of(&h, "workspace.properties.end.1.default").center();
        click(&mut h, at);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(changed(&h), [false, false], "{theme:?}: its own Default gives it up");
    }
}

/// With no field holding the keyboard, Escape goes to the Modifiers changed last (end 1); once
/// they are given up, cancelled or applied, the next goes on to end 0's. In light and dark (AR-417).
#[test]
fn escape_with_no_field_goes_on_to_the_other_end_once_the_last_is_resolved() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let pending = |h: &Harness<'static, Shell>| uml_of(h.state()).ends.clone().map(|e| [0, 1].map(|i| e.modifiers[i] != e.written_modifiers[i]));
        for way in ["escape", "cancel", "apply"] {
            let mut h = both_modifiers_open(theme, &[0, 1]);
            h.state_mut().panels.scroll = 10_000.0;
            h.run();
            match rect_of(&h, &format!("workspace.properties.end.1.{way}").replace(".escape", ".cancel")).center() {
                _ if way == "escape" => key(&mut h, egui::Key::Escape, egui::Modifiers::NONE),
                at => click(&mut h, at),
            }
            assert_eq!(pending(&h), Some([true, false]), "{theme:?} {way}: end 1 resolved, end 0 kept");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!(pending(&h), Some([false, false]), "{theme:?} {way}: Escape reached end 0");
        }
    }
}

/// A nested classifier's default name is free among everything its owner holds (AR-132): with an
/// attribute named like the next default, New inside picks the following free name and is made.
#[test]
fn a_new_nested_classifier_takes_a_name_free_of_its_owners_members() {
    let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let order = select_named(&mut h, archforge_uml::CLASS, "Order");
    h.state_mut()
        .session
        .as_mut()
        .unwrap()
        .execute("uml.attribute.add", &serde_json::json!({ "class": order.to_string(), "name": "enumeration 1" }))
        .unwrap();
    let made = archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_nesting::add_nested(cx, order, uml_classifier::Classifier::Enumeration))
        .expect("made");
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(archforge_core::name_of(st, st.by_uuid(made).unwrap()), "Enumeration 2", "the next name the owner leaves free");
    assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.as_str()), Some("Enumeration 2"));
}

/// A name another parameter has, whatever the case, and a default that does not fit are refused in
/// place, nothing written; removing a parameter a binding uses is refused under the rows naming the
/// binding (C5), and Show the binding selects the binding itself (AR-131). In light and dark.
#[test]
fn template_parameter_refusals_are_said_in_place_and_nothing_is_written() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = templates_sample(theme);
        let repo = made["Repository"].clone();
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.template-parameter.add", &serde_json::json!({ "classifier": repo, "name": "T", "constraint": made["Entity"] }))
            .unwrap();
        h.run();
        let before = (signature_of(&h, &repo), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
        let at = rect_of(&h, "workspace.properties.class.templateParameters.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("t".into()));
        h.run();
        let at = rect_of(&h, "workspace.properties.class.templateParameter.1.apply").center();
        click(&mut h, at);
        let edit = uml_of(h.state()).template.clone().expect("the editor stays open");
        assert_eq!(edit.refused_at, Some("name"));
        let said = "Repository already has a template parameter named T. Pick another name.";
        assert!(painted(&h).iter().any(|t| t == said), "{theme:?}: said in place, {:?}", painted(&h));
        assert_eq!((signature_of(&h, &repo), h.state().session.as_ref().unwrap().undo_label().map(str::to_string)), before, "nothing written");
        uml_of_mut(h.state_mut()).template = None;
        h.run();
        // T's default offers only what fits Entity: Order, Entity; Repository is left out.
        let at = rect_of(&h, "workspace.properties.class.templateParameter.0.edit").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.class.templateParameter.0.default").center();
        click(&mut h, at);
        let shown = painted(&h);
        assert!(
            shown.iter().any(|t| t == "Order") && !ids(&h).iter().any(|i| i == "workspace.properties.class.templateParameter.0.default.3"),
            "{shown:?}"
        );
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        // Typed in by hand, a default that does not fit is refused under Default.
        if let Some(e) = uml_of_mut(h.state_mut()).template.as_mut() {
            e.default = repo.clone();
        }
        h.run();
        let at = rect_of(&h, "workspace.properties.class.templateParameter.0.apply").center();
        click(&mut h, at);
        let edit = uml_of(h.state()).template.clone().expect("the editor stays open");
        assert_eq!(edit.refused_at, Some("default"), "{:?}", edit.refused);
        assert_eq!(signature_of(&h, &repo), ["T : Class > Entity"], "nothing written");
        uml_of_mut(h.state_mut()).template = None;
        h.run();
        // In the sample model OrderRepository binds Repository: Key's removal is refused, naming
        // the binding (C5).
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1500.0));
        archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
        h.run();
        let (sample_id, _) = archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::put_repository(cx, true)).unwrap_or_else(|e| panic!("{e}"));
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let rows_before = signature_of(&h, &sample_id.to_string());
        let at = rect_of(&h, "workspace.properties.class.templateParameter.1.edit").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.properties.class.templateParameter.1.remove").center();
        click(&mut h, at);
        h.run();
        assert_eq!(signature_of(&h, &sample_id.to_string()), rows_before, "nothing removed");
        let said = "OrderRepository binds Key -> Integer. Change or remove that binding first, then remove Key.";
        assert!(painted(&h).iter().any(|t| t == said), "{theme:?}: {:?}", painted(&h));
        assert!(ids(&h).iter().any(|i| i == "workspace.properties.class.templateParameter.refusal"));
        let at = rect_of(&h, "workspace.properties.class.templateParameter.showBinding").center();
        click(&mut h, at);
        let s = h.state().session.as_ref().unwrap();
        let chosen = s.view().selection.first().copied().unwrap();
        assert_eq!(s.doc().class_of(chosen).unwrap(), archforge_uml::TEMPLATE_BINDING, "the binding itself is selected");
        assert_eq!(
            archforge_uml::templates::bound_element(s.doc(), chosen).map(|b| archforge_core::name_of(s.doc(), b)).as_deref(),
            Some("OrderRepository")
        );
        h.run();
        assert!(ids(&h).iter().any(|i| i == "workspace.properties.templateBinding.substitution.0.argument"), "its Properties show");
    }
}

/// A binding's substitutions are edited in its Properties (C2), each pick one undo step: Key given
/// String, then back to its default; another template opens the draft over the binding until
/// Apply; a draft is dropped when the selection moves on. Models writes binds Repository after the
/// bound class. In light and dark.
#[test]
fn a_template_binding_s_substitutions_are_edited_in_properties() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made, _) = binding_sample(theme);
        let s = h.state_mut().session.as_mut().unwrap();
        let b = s
            .execute(
                "uml.template-binding.add",
                &serde_json::json!({ "bound": made["OrderRepository"], "template": made["Repository"], "arguments": { "T": made["Order"] } }),
            )
            .unwrap()
            .value["id"]
            .as_str()
            .unwrap()
            .to_string();
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Template binding"), "{theme:?}: its heading");
        let label = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_uml::bindings::label(st, st.by_uuid(archforge_mof::Uuid::parse(&b).unwrap()).unwrap())
        };
        // Key's menu: Default (Integer), then the built-in types and data types; String is one.
        let at = rect_of(&h, "workspace.properties.templateBinding.substitution.1.argument").center();
        click(&mut h, at);
        assert!(painted(&h).iter().any(|t| t == "Default (Integer)"), "{:?}", painted(&h));
        let entries: Vec<String> =
            ids(&h).into_iter().filter(|i| i.starts_with("workspace.properties.templateBinding.substitution.1.argument.")).collect();
        assert!(!entries.is_empty());
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        // Default (Integer) first, then the built-in types in their order: Integer, String, ….
        let string_at = (archforge_uml::members::BUILT_IN.iter().position(|b| *b == "String").unwrap() + 1).to_string();
        pick_entry(&mut h, "workspace.properties.templateBinding.substitution.1.argument", &string_at);
        assert_eq!(label(&h), "«bind» <T -> Order, Key -> String>");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Set template binding"));
        pick_entry(&mut h, "workspace.properties.templateBinding.substitution.1.argument", "0");
        assert_eq!(label(&h), "«bind» <T -> Order, Key -> Integer>", "back to the default");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(label(&h), "«bind» <T -> Order, Key -> String>", "undone");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        // Models names the template after the bound class.
        let all: Vec<archforge_mof::Uuid> = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.alive().filter_map(|o| st.uuid(o).ok()).collect()
        };
        h.state_mut().explorer.expanded.extend(all);
        h.run();
        assert!(painted(&h).iter().any(|t| t == "binds Repository"), "{:?}", painted(&h));
        // Another template opens the draft over the binding; selecting something else drops it.
        let s = h.state_mut().session.as_mut().unwrap();
        let pair = s
            .execute("uml.class.add", &serde_json::json!({ "package": archforge_uml::commands::package_of(s.doc(), s.doc().by_uuid(archforge_mof::Uuid::parse(&made["Repository"]).unwrap()).unwrap()).and_then(|p| s.doc().uuid(p).ok()).unwrap().to_string(), "name": "Pair" }))
            .unwrap()
            .value["id"]
            .as_str()
            .unwrap()
            .to_string();
        s.execute("uml.template-parameter.add", &serde_json::json!({ "classifier": pair, "name": "A" })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [b] })).unwrap();
        h.run();
        let before = label(&h);
        // Pair is the first template by name, Repository the second.
        pick_entry(&mut h, "workspace.properties.templateBinding.template", "0");
        assert!(uml_of(h.state()).binding.as_ref().is_some_and(|d| d.binding.is_some()), "the draft over the binding");
        assert!(ids(&h).iter().any(|i| i == "workspace.properties.templateBinding.apply"));
        assert_eq!(label(&h), before, "nothing written yet");
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made["Order"]] })).unwrap();
        h.run();
        assert!(uml_of(h.state()).binding.is_none(), "{theme:?}: the draft goes with the selection");
        assert_eq!(label(&h), before);
    }
}

/// A package's Default diagram changed in Properties neither opens the diagram chosen nor closes a
/// tab: the root's diagram stays shown and Sales's first diagram stays open in its tab. The menu
/// keeps within a narrow window, the explorer folded away, and the field and its accessible name say it in the chosen
/// language (AR-584). In light and dark, in English and German.
#[test]
fn changing_a_package_s_default_diagram_neither_navigates_nor_closes_a_tab() {
    use egui_kittest::kittest::Queryable;
    use serde_json::json;
    let field = uml_panel::DEFAULT_DIAGRAM_ID;
    for (theme, size, language, label, said) in [
        (ThemeKind::Light, egui::vec2(1600.0, 1000.0), "en", "Default diagram", "Default diagram of Sales: Sales overview"),
        (ThemeKind::Dark, egui::vec2(1600.0, 1000.0), "de", "Standarddiagramm", "Standarddiagramm von Sales: Sales overview"),
        (ThemeKind::Light, egui::vec2(760.0, 560.0), "en", "Default diagram", "Default diagram of Sales: Sales overview"),
    ] {
        let mut h = workspace_harness(theme, size);
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let (top, sales, first, second) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let root = id(s.execute("uml.model.root", &json!({})).unwrap().value);
            let top = own_diagram(s, root);
            let sales = id(s.execute("uml.package.add", &json!({ "name": "Sales" })).unwrap().value);
            let first = own_diagram(s, sales);
            let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales overview" });
            let second = id(s.execute("diagram.add", &p).unwrap().value);
            let at = json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 120, "y": 160, "width": 240, "height": 148 });
            s.execute("diagram.place", &at).unwrap();
            (top, sales, first, second)
        };
        // Sales's first diagram open in a tab, the root's shown, Sales selected in Properties.
        archforge_ui_egui::canvas::open(h.state_mut(), first);
        archforge_ui_egui::canvas::open(h.state_mut(), top);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [sales.to_string()] })).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.state_mut().state.language = language.into();
        // A narrow window has room for Properties beside the canvas once the explorer is folded away.
        h.state_mut().state.explorer_collapsed = size.x < 1000.0;
        h.run();
        let tabs = h.state().canvas.tabs.clone();
        assert!(tabs.contains(&first) && tabs.contains(&top), "{theme:?} {size:?}: {tabs:?}");
        assert!(painted(&h).iter().any(|t| t == label), "{theme:?} {language}: {label}");
        let at = rect_of(&h, field).center();
        click(&mut h, at);
        let row = rect_of(&h, &format!("{field}.1"));
        assert!(h.ctx.content_rect().contains_rect(row), "{theme:?} {size:?}: the menu keeps within the window");
        click(&mut h, row.center());
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(default_of(st, st.by_uuid(sales).unwrap()).and_then(|d| st.uuid(d).ok()), Some(second), "{theme:?}: chosen");
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(top), &tabs), "{theme:?}: nothing opened or closed");
        assert!(h.query_by_label(said).is_some(), "{theme:?} {language}: {said}");
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// A package whose default names another package's diagram, with no UML structure diagram of its
/// own, has nothing to choose (AR-584). Going in opens nothing, and its note points to New diagram
/// in Properties, not to an empty menu. Its Default diagram opens no menu and offers New diagram,
/// its one fix, under it; chosen, it makes the package's own diagram its default in one undo step
/// and the card's problem badge goes (396-K). In light English and dark German.
#[test]
fn a_package_with_no_diagram_of_its_own_to_choose_is_mended_by_new_diagram() {
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    use serde_json::json;
    let field = uml_panel::DEFAULT_DIAGRAM_ID;
    for (theme, language, said, under) in [
        (
            ThemeKind::Light,
            "en",
            "The package has no valid default diagram. Create a UML structure diagram for it, then choose it as its default diagram. Select the package and choose New diagram in Properties, under Default diagram.",
            "New diagram",
        ),
        (
            ThemeKind::Dark,
            "de",
            "Das Paket hat kein gültiges Standarddiagramm. Erstellen Sie ein UML-Strukturdiagramm dafür und wählen Sie es dann als Standarddiagramm. Wählen Sie das Paket aus und wählen Sie in den Eigenschaften unter Standarddiagramm Neues Diagramm.",
            "Neues Diagramm",
        ),
    ] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let (top, lost, stray, card) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let root = id(s.execute("uml.model.root", &json!({})).unwrap().value);
            let top = own_diagram(s, root);
            let lost = id(s.execute("uml.package.add", &json!({ "name": "Lost" })).unwrap().value);
            own_diagram(s, lost);
            let stray = id(s.execute("uml.package.add", &json!({ "name": "Stray" })).unwrap().value);
            let at = json!({ "diagram": top.to_string(), "element": stray.to_string(), "x": 120, "y": 160, "width": 240, "height": 148 });
            let card = id(s.execute("diagram.place", &at).unwrap().value);
            (top, lost, stray, card)
        };
        // As no command leaves it: a binding of Stray naming Lost's diagram.
        let rows = {
            let (tables, junctions) = archforge_notations::NOTATIONS.storage();
            let mut st = archforge_notations::NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_800_000, [9; 10]))).unwrap();
            archforge_mof::rows::restore(&mut st, &rows_now(&h), &tables, &junctions).unwrap();
            let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
            let lost_diagram = archforge_diagram::views_of(&st, st.by_uuid(lost).unwrap()).0[0];
            let binding = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
            st.set(binding, OWNER_ELEMENT, archforge_mof::Value::Ref(st.by_uuid(stray).unwrap())).unwrap();
            st.set(binding, DEFAULT_DIAGRAM, archforge_mof::Value::Ref(lost_diagram)).unwrap();
            st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(binding)).unwrap();
            archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap()
        };
        h.state_mut().open_project(archforge_ui_egui::Opened {
            name: "Commerce platform".into(),
            path: "/tmp/Stray.archforge".into(),
            model: Some(std::sync::Arc::new(rows)),
            ..Default::default()
        });
        h.run();
        h.state_mut().state.language = language.into();
        archforge_ui_egui::canvas::open(h.state_mut(), top);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [stray.to_string()] })).unwrap();
        h.state_mut().canvas.focused = true;
        h.run();
        // ⌘↓ opens nothing, and the note says to create a diagram first.
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND);
        assert_eq!(h.state().canvas.notice.as_deref(), Some(said), "{theme:?} {language}");
        assert_eq!(h.state().canvas.active, Some(top), "{theme:?} {language}: nothing opened");
        // Properties offers New diagram under its Default diagram, which opens no menu.
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        assert!(painted(&h).iter().any(|t| t == under), "{theme:?} {language}: {under}");
        let new = format!("{field}.new");
        assert!(rect_of(&h, &new).top() >= rect_of(&h, field).bottom(), "{theme:?}: under the field");
        assert!(!ids(&h).contains(&format!("{field}.choose")), "{theme:?}: nothing to choose");
        let at = rect_of(&h, field).center();
        click(&mut h, at);
        assert_eq!(h.state().panels.menu, None, "{theme:?} {language}: no menu");
        assert!(!ids(&h).iter().any(|i| i.starts_with(&format!("{field}.0"))), "{theme:?} {language}: no rows");
        // The card is badged until New diagram, chosen, mends it in one undo step.
        let badge = format!("workspace.canvas.problem.{card}");
        assert!(ids(&h).contains(&badge), "{theme:?} {language}: badged");
        let at = rect_of(&h, &new).center();
        click(&mut h, at);
        h.run();
        let st = h.state().session.as_ref().unwrap().doc();
        let stray_obj = st.by_uuid(stray).unwrap();
        let made = default_of(st, stray_obj).expect("a default of its own");
        assert_eq!(st.get(made, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()), Some(stray_obj), "{theme:?}: Stray's own");
        assert!(!ids(&h).contains(&badge), "{theme:?} {language}: the badge goes");
        assert_eq!(h.state().canvas.active, Some(top), "{theme:?} {language}: nothing opened");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert!(ids(&h).contains(&badge), "{theme:?} {language}: undone, badged again");
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// A package import's Properties header says its kind by its visibility, in English and in German
/// (AR-593): a public import is a package import, a private one a package access; a package
/// merge's says it is a package merge (AR-612). In light and dark.
#[test]
fn a_package_relationships_header_says_import_access_or_merge() {
    let words = [
        (
            "en",
            ["Package import · model", "Package import"],
            ["Package access · model", "Package access"],
            ["Package merge · model", "Package merge"],
        ),
        (
            "de",
            ["Paketimport · Modell", "Paketimport"],
            ["Paketzugriff · Modell", "Paketzugriff"],
            ["Paketverschmelzung · Modell", "Paketverschmelzung"],
        ),
    ];
    for (language, public, private, merged) in words {
        in_both_appearances(|theme| {
            let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
            h.state_mut().state.language = language.into();
            let [import, access, merge] = {
                let s = h.state_mut().session.as_mut().unwrap();
                let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
                let [sales, shared] = ["Sales", "Shared"].map(|n| id("uml.package.add", serde_json::json!({ "name": n })));
                // Each on the revision the session is at.
                let mut at = |cmd: &str, mut p: serde_json::Value| {
                    let at = s.token();
                    p["expected_revision"] = serde_json::json!({ "history": at.history, "revision": at.revision });
                    s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string()
                };
                let import = |importing: &str, imported: &str, visibility: &str| serde_json::json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility });
                [
                    at("uml.package-import.add", import(&sales, &shared, "public")),
                    at("uml.package-import.add", import(&shared, &sales, "private")),
                    at("uml.package-merge.add", serde_json::json!({ "receiving_package": sales, "merged_package": shared })),
                ]
            };
            h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
            for (id, said, not) in [(&import, public, private), (&access, private, public), (&merge, merged, public)] {
                h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
                h.run();
                let texts = painted(&h);
                for want in said {
                    assert!(texts.iter().any(|t| t == want), "{language} {theme:?}: {want} in {texts:?}");
                }
                assert!(!texts.iter().any(|t| t == not[0]), "{language} {theme:?}: not {} in {texts:?}", not[0]);
            }
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// The automation id of a package import's control `part` in Properties (400-14).
fn import_part(part: &str) -> String {
    format!("workspace.properties.package-import.{part}")
}

/// A model for a package import's Properties (400-14), Properties open at `panel` wide in
/// `language`: the packages Sales and Shared, each holding a class CurrencyConverter, and Sales's
/// public import of Shared, selected, whose CurrencyConverter Sales's own hides. Gives the harness,
/// the import, Sales and Sales's CurrencyConverter.
fn import_sample(theme: ThemeKind, panel: f32, language: &str) -> (Harness<'static, Shell>, [String; 3]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let [sales, shared] = ["Sales", "Shared"].map(|name| owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
    let [own, _] = [&sales, &shared]
        .map(|package| owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": package, "name": "CurrencyConverter" })));
    let at = h.state().session.as_ref().unwrap().token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let params = serde_json::json!({ "importing_package": sales, "imported_package": shared, "visibility": "public", "expected_revision": revision });
    let import = owning_path_made(&mut h, "uml.package-import.add", params);
    h.state_mut().state.language = language.into();
    h.state_mut().state.panel_width = panel;
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    select_dependency(&mut h, &import);
    (h, [import, sales, own])
}

/// The words of the finding row `id`, without its mark.
fn finding_words(h: &Harness<'static, Shell>, id: &str) -> Vec<String> {
    lines_in(h, id).into_iter().filter(|t| t != "!").collect()
}

/// Picks the row `row` of a package import's Visibility menu, and draws the frames it starts.
fn pick_visibility(h: &mut Harness<'static, Shell>, row: usize) {
    let at = rect_of(h, &import_part("visibility")).center();
    click(h, at);
    let at = rect_of(h, &import_part(&format!("visibility.{row}"))).center();
    click(h, at);
    h.run();
}

/// A package import's visibility in the model.
fn import_visibility(h: &Harness<'static, Shell>, import: &str) -> Option<archforge_uml::VisibilityKind> {
    let st = h.state().session.as_ref().unwrap().doc();
    let i = st.by_uuid(archforge_mof::Uuid::parse(import).unwrap()).unwrap();
    match st.get(i, archforge_uml::package_import::VISIBILITY) {
        Ok(archforge_mof::Value::Enum(v)) => archforge_uml::VisibilityKind::from_index(v),
        _ => None,
    }
}

/// A package import's Properties (400-14), in English and German, light and dark, wide and at
/// their narrowest: its Importing and Imported package by kind and owning path, its Visibility, and
/// the finding that names it, from UML's one source in the words the importing package's Problems
/// say it with; a click on the finding selects that package.
#[test]
fn a_package_import_shows_its_packages_its_visibility_and_its_findings() {
    let words = [
        ("en", ["Importing package", "Imported package", "Package", "Public"], "{member} is not imported into {namespace}: it is hidden by {others}"),
        (
            "de",
            ["Importierendes Paket", "Importiertes Paket", "Paket", "Öffentlich"],
            "{member} wird nicht in {namespace} importiert: Es wird von {others} verdeckt",
        ),
    ];
    for (language, [importing, imported, package, public], hidden) in words {
        in_both_appearances(|theme| {
            for panel in [420.0, 240.0] {
                let (mut h, [_, sales, _]) = import_sample(theme, panel, language);
                let root = root_name(&h);
                let found = ids(&h);
                for part in ["importing", "imported", "visibility", "findings", "findings.0"] {
                    assert!(found.contains(&import_part(part)), "{language} {theme:?} {panel}: {part} in {found:?}");
                }
                assert!(!found.contains(&import_part("refusal")), "{language} {theme:?} {panel}: nothing refused");
                assert!(!found.contains(&import_part("findings.1")), "{language} {theme:?} {panel}: one finding");
                let texts = painted(&h);
                for label in [importing, imported] {
                    assert!(texts.iter().any(|t| t == label), "{language} {theme:?} {panel}: {label} in {texts:?}");
                }
                assert_eq!(lines_in(&h, &import_part("visibility")), [public.to_string()], "{language} {theme:?} {panel}");
                for (part, name) in [("importing", "Sales"), ("imported", "Shared")] {
                    let shown = lines_in(&h, &import_part(part));
                    assert_eq!(shown[0], format!("{package} · {name}"), "{language} {theme:?} {panel}");
                    assert!(shown[1].ends_with(&format!(" › {name}")), "{language} {theme:?} {panel}: {shown:?}");
                    let panel_right = rect_of(&h, &import_part("visibility")).right();
                    assert!(rect_of(&h, &import_part(part)).right() <= panel_right + 0.5, "{language} {theme:?} {panel}: inside the panel");
                }
                if panel < 300.0 {
                    continue;
                }
                assert_eq!(lines_in(&h, &import_part("importing"))[1], format!("{root} › Sales"), "{language} {theme:?}");
                // Its words wrap, whole, inside its row, and the list holds the row.
                let said = finding_words(&h, &import_part("findings.0"));
                let whole = hidden
                    .replace("{member}", &format!("{root} › Shared › CurrencyConverter"))
                    .replace("{namespace}", &format!("{root} › Sales"))
                    .replace("{others}", &format!("{root} › Sales › CurrencyConverter"));
                assert_eq!(said, [whole], "{language} {theme:?}");
                assert!(rect_of(&h, &import_part("findings.0")).height() > 28.0, "{language} {theme:?}: on more than one line");
                assert!(rect_of(&h, &import_part("findings")).bottom() >= rect_of(&h, &import_part("findings.0")).bottom(), "{language} {theme:?}");
                // The same finding, in the same words, under the importing package's Problems.
                let at = rect_of(&h, &import_part("findings.0")).center();
                click(&mut h, at);
                h.run();
                let selected = h.state().session.as_ref().unwrap().view().selection.clone();
                let st = h.state().session.as_ref().unwrap().doc();
                assert_eq!(
                    selected.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect::<Vec<_>>(),
                    std::slice::from_ref(&sales),
                    "{language} {theme:?}"
                );
                assert_eq!(finding_words(&h, "workspace.properties.problem.0"), said, "{language} {theme:?}");
            }
            archforge_ui_egui::i18n::set_language("en");
        });
    }
}

/// A package import's Visibility changed in Properties (400-14), light and dark: Private makes it a
/// package access, header and select alike, in one undo step, which brings Public back; the
/// visibility it has already, chosen again, changes nothing.
#[test]
fn changing_a_package_imports_visibility_is_one_undo_step() {
    use archforge_uml::VisibilityKind::{Private, Public};
    in_both_appearances(|theme| {
        let (mut h, [import, _, own]) = import_sample(theme, 420.0, "en");
        let before = revision(&h);
        pick_visibility(&mut h, 0);
        assert_eq!((revision(&h), import_visibility(&h, &import)), (before, Some(Public)), "{theme:?}: Public again changes nothing");
        pick_visibility(&mut h, 1);
        assert_eq!(import_visibility(&h, &import), Some(Private), "{theme:?}");
        assert_eq!(lines_in(&h, &import_part("visibility")), ["Private"], "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Package access"), "{theme:?}: the header follows");
        assert!(!ids(&h).contains(&import_part("refusal")), "{theme:?}: nothing refused");
        let s = h.state_mut().session.as_mut().unwrap();
        assert_eq!(s.undo_label(), Some("Set package import"), "{theme:?}");
        s.undo().unwrap();
        assert_eq!(s.undo_label(), Some("Add package import"), "{theme:?}: one step");
        h.run();
        assert_eq!(import_visibility(&h, &import), Some(Public), "{theme:?}: undone");
        assert_eq!(lines_in(&h, &import_part("visibility")), ["Public"], "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Package import"), "{theme:?}: the header follows back");
        // Sales's class renamed, nothing hides Shared's: no finding names the import, and no list
        // shows, though Billing's import of Common, whose Money Billing's own hides, has one.
        assert!(ids(&h).contains(&import_part("findings")), "{theme:?}: hidden");
        let [billing, common] = ["Billing", "Common"].map(|name| owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
        for package in [&billing, &common] {
            owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": package, "name": "Money" }));
        }
        let at = h.state().session.as_ref().unwrap().token();
        let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
        let params =
            serde_json::json!({ "importing_package": billing, "imported_package": common, "visibility": "public", "expected_revision": revision });
        let other = owning_path_made(&mut h, "uml.package-import.add", params);
        select_dependency(&mut h, &other);
        assert!(ids(&h).contains(&import_part("findings.0")), "{theme:?}: Billing's import has its finding");
        h.state_mut().session.as_mut().unwrap().execute("uml.class.rename", &serde_json::json!({ "class": own, "name": "Converter" })).unwrap();
        select_dependency(&mut h, &import);
        let found = ids(&h);
        assert!(!found.iter().any(|i| i.starts_with(&import_part("findings"))), "{theme:?}: no findings in {found:?}");
    });
}

/// Whether the Properties body is wheeled down until the control `id` is wholly inside it, stopping
/// at the body's foot.
fn wheeled_to(h: &mut Harness<'static, Shell>, id: &str) -> bool {
    for _ in 0..120 {
        let body = h.state().panels.body.expect("the Properties body");
        let inside = h
            .state()
            .widgets()
            .iter()
            .find(|w| w.id == id)
            .map(|w| egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3])));
        if inside.is_some_and(|r| body.contains_rect(r)) {
            return true;
        }
        let before = h.state().panels.scroll;
        wheel_properties(h, -60.0);
        if (h.state().panels.scroll - before).abs() < 0.5 {
            return false;
        }
    }
    false
}

/// The words of each row `{stem}.{i}` of the Properties body, in order, each read wholly in view.
fn rows_of(h: &mut Harness<'static, Shell>, stem: &str) -> Vec<String> {
    let mut out = Vec::new();
    while wheeled_to(h, &format!("{stem}.{}", out.len())) {
        out.push(finding_words(h, &format!("{stem}.{}", out.len())).concat());
    }
    out
}

/// Agent and window say the same of imports (400-16): Sales imports Shared publicly and Billing
/// privately, each holding an Order, and owns a Money that hides Shared's. Each import's Properties
/// list, one row for one, in order, the findings `uml.relationship.list` gives it, each in its
/// rule's words, which are those of a row under Sales's Problems; Sales's Problems list as many as
/// `uml.package.list` gives Sales. In light and dark.
#[test]
fn imports_findings_listed_for_agents_are_those_properties_and_problems_show() {
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let made = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| owning_path_made(h, cmd, p);
        let [sales, shared, billing] =
            ["Sales", "Shared", "Billing"].map(|name| made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
        for (package, name) in [(&shared, "Order"), (&billing, "Order"), (&shared, "Money"), (&sales, "Money")] {
            made(&mut h, "uml.class.add", serde_json::json!({ "package": package, "name": name }));
        }
        let imports = [(&shared, "public"), (&billing, "private")].map(|(package, visibility)| {
            let at = h.state().session.as_ref().unwrap().token();
            let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
            let p = serde_json::json!({ "importing_package": sales, "imported_package": package, "visibility": visibility, "expected_revision": revision });
            made(&mut h, "uml.package-import.add", p)
        });
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        select_dependency(&mut h, &sales);
        let problems = rows_of(&mut h, "workspace.properties.problem");
        let listed = archforge_ui_egui::testing::run(h.state_mut(), "uml.package.list", serde_json::json!({})).unwrap();
        let of_sales = listed["packages"].as_array().unwrap().iter().find(|p| p["id"] == sales.as_str()).unwrap()["findings"].clone();
        assert_eq!(problems.len(), of_sales.as_array().unwrap().len(), "{theme:?}: {problems:?} for {of_sales}");
        assert_eq!(problems.len(), 3, "{theme:?}: two Orders left out and Shared's Money hidden");
        let related = archforge_ui_egui::testing::run(h.state_mut(), "uml.relationship.list", serde_json::json!({ "package": sales })).unwrap();
        let mut rules_shown = Vec::new();
        for import in &imports {
            let item = related["relationships"].as_array().unwrap().iter().find(|r| r["id"] == import.as_str()).unwrap().clone();
            let rules: Vec<String> = item["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap().to_string()).collect();
            select_dependency(&mut h, import);
            let shown = rows_of(&mut h, &import_part("findings"));
            assert_eq!(shown.len(), rules.len(), "{theme:?}: {shown:?} for {rules:?}");
            for (rule, words) in rules.iter().zip(&shown) {
                let said = if rule == "ns.shadowing" { "it is hidden by" } else { "it cannot be told apart from" };
                assert!(rule.starts_with("ns.") && words.contains(said), "{theme:?}: {rule} said as {words}");
                assert!(problems.contains(words), "{theme:?}: {words} under Sales's Problems too");
            }
            rules_shown.push(rules);
        }
        assert_eq!(rules_shown, [vec!["ns.members-distinguishable", "ns.shadowing"], vec!["ns.members-distinguishable"]], "{theme:?}");
    });
}

/// The automation id of a package merge's control `part` in Properties (401-20).
fn merge_part(part: &str) -> String {
    format!("workspace.properties.package-merge.{part}")
}

/// A model for a package merge's Properties (401-20), Properties open at `panel` wide in
/// `language`: the packages Sales and Shared, each holding a class Order with an attribute total,
/// Sales's typed Integer and Shared's as `shared` says: `Integer` alike, untyped (`""`), or Integer
/// and static (`static`); and Sales's merge of Shared, selected. Gives the harness, the merge,
/// Sales's total and Sales.
fn merge_sample(theme: ThemeKind, panel: f32, language: &str, shared: &str) -> (Harness<'static, Shell>, [String; 3]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let [sales, shared_package] = ["Sales", "Shared"].map(|name| owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
    let shared_type = if shared.is_empty() { "" } else { "Integer" };
    let totals = [(&sales, "Integer", false), (&shared_package, shared_type, shared == "static")].map(|(package, ty, is_static)| {
        let order = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": package, "name": "Order" }));
        let p = serde_json::json!({ "class": order, "name": "total", "type": ty, "static": is_static });
        owning_path_made(&mut h, "uml.attribute.add", p)
    });
    let at = h.state().session.as_ref().unwrap().token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let params = serde_json::json!({ "receiving_package": sales, "merged_package": shared_package, "expected_revision": revision });
    let merge = owning_path_made(&mut h, "uml.package-merge.add", params);
    h.state_mut().state.language = language.into();
    h.state_mut().state.panel_width = panel;
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    select_dependency(&mut h, &merge);
    let [own, _] = totals;
    (h, [merge, own, sales])
}

/// A package merge's Properties (401-20), in English and German, light and dark, wide and at their
/// narrowest: its Receiving and Merged package by kind and owning path, and its validation in words
/// with its count, as its status read answers it: no violations for two Orders' totals alike, not
/// fully verified for one untyped, violations for one static, each count the findings listed, a
/// broken rule's said by its clause and its sources, each by its full path joined by ` › ` as every
/// path in the window is, an untyped total's C6 too; nothing refused, so no refusal shows.
#[test]
fn a_package_merge_shows_its_packages_and_its_status_with_its_count_in_words() {
    let words = [
        (
            "en",
            ["Receiving package", "Merged package", "Package", "Validation"],
            ["No violations found in the checked scope.", "Not fully verified: 2 merge rule findings.", "Violations: 2 merge rule findings."],
            "Package merge rule UML 2.5.1 §12.2.3.6 C1 is broken: ",
        ),
        (
            "de",
            ["Empfangendes Paket", "Verschmolzenes Paket", "Paket", "Prüfung"],
            [
                "Keine Verstöße im geprüften Umfang gefunden.",
                "Nicht vollständig geprüft: 2 Befunde der Merge-Regeln.",
                "Verstöße: 2 Befunde der Merge-Regeln.",
            ],
            "Merge-Regel UML 2.5.1 §12.2.3.6 C1 ist verletzt: ",
        ),
    ];
    for (language, [receiving, merged, package, validation], statuses, broken) in words {
        in_both_appearances(|theme| {
            for panel in [420.0, 240.0] {
                for ((shared, total), said) in [("Integer", 0), ("", 2), ("static", 2)].into_iter().zip(statuses) {
                    let (h, _) = merge_sample(theme, panel, language, shared);
                    let at = format!("{language} {theme:?} {panel} {shared:?}");
                    let found = ids(&h);
                    for part in ["receiving", "merged", "status"] {
                        assert!(found.contains(&merge_part(part)), "{at}: {part} in {found:?}");
                    }
                    assert!(!found.contains(&merge_part("refusal")), "{at}: nothing refused");
                    let texts = painted(&h);
                    for label in [receiving, merged, validation] {
                        assert!(texts.iter().any(|t| t == label), "{at}: {label} in {texts:?}");
                    }
                    assert_eq!(lines_in(&h, &merge_part("status")).concat(), said, "{at}");
                    for (part, name) in [("receiving", "Sales"), ("merged", "Shared")] {
                        let shown = lines_in(&h, &merge_part(part));
                        assert_eq!(shown[0], format!("{package} · {name}"), "{at}");
                        assert!(shown[1].ends_with(&format!(" › {name}")), "{at}: {shown:?}");
                    }
                    if panel < 300.0 {
                        continue;
                    }
                    let rows: Vec<String> = (0..total).map(|i| finding_words(&h, &merge_part(&format!("findings.{i}"))).concat()).collect();
                    assert!(!found.contains(&merge_part(&format!("findings.{total}"))), "{at}: {total} findings in {found:?}");
                    assert_eq!(found.contains(&merge_part("findings")), total > 0, "{at}: the list only with findings");
                    if shared == "static" {
                        assert!(rows.iter().any(|r| r.starts_with(broken) && r.contains(" › Sales › Order › total")), "{at}: {rows:?}");
                    }
                    if shared.is_empty() {
                        let typed = |r: &String| {
                            r.contains("§12.2.3.3 C6") && r.contains(" › Sales › Order › total · ") && r.ends_with(" › Shared › Order › total")
                        };
                        assert!(rows.iter().any(typed), "{at}: C6 names each total by its full path: {rows:?}");
                    }
                    assert!(!rows.iter().any(|r| r.contains("::")), "{at}: each path joined by ` › `: {rows:?}");
                }
            }
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A merge's findings in Properties (401-20), light and dark: as many rows as
/// `uml.package-merge.findings` lists, read once for a state, so frames read them no more and
/// collect UML's findings no more; a click on the static total's finding selects that total, and
/// Sales's Problems list it in the same words; Shared's total made not static, the merge is read
/// again and has no violations.
#[test]
fn a_merge_finding_selects_its_source_whose_problems_list_it() {
    in_both_appearances(|theme| {
        let (mut h, [merge, own, sales]) = merge_sample(theme, 420.0, "en", "static");
        let page =
            archforge_ui_egui::testing::run(h.state_mut(), "uml.package-merge.findings", serde_json::json!({ "relationship": merge })).unwrap();
        let rows = rows_of(&mut h, &merge_part("findings"));
        assert_eq!(rows.len() as u64, page["total"].as_u64().unwrap(), "{theme:?}: {rows:?} for {page}");
        let kept = uml_of(h.state()).merge_read.clone().expect("the read kept");
        let collected = archforge_uml::findings::shared_collections();
        h.run();
        h.run();
        let again = uml_of(h.state()).merge_read.clone().expect("the read kept");
        assert!(std::sync::Arc::ptr_eq(&kept.read, &again.read), "{theme:?}: frames at the same state read nothing again");
        assert_eq!(archforge_uml::findings::shared_collections(), collected, "{theme:?}: none collected again");
        let i = rows.iter().position(|r| r.contains("§12.2.3.6 C1")).expect("the static totals' finding");
        let row = merge_part(&format!("findings.{i}"));
        assert!(wheeled_to(&mut h, &row), "{theme:?}: {row} in view");
        let at = rect_of(&h, &row).center();
        click(&mut h, at);
        h.run();
        let selected = h.state().session.as_ref().unwrap().view().selection.clone();
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(selected.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect::<Vec<_>>(), std::slice::from_ref(&own), "{theme:?}");
        select_dependency(&mut h, &sales);
        let problems = rows_of(&mut h, "workspace.properties.problem");
        assert!(problems.contains(&rows[i]), "{theme:?}: {} under {problems:?}", rows[i]);
        // Shared's total made not static: a new state, read again, with nothing broken.
        let st = h.state().session.as_ref().unwrap().doc();
        let shared_total = st.alive().find(|o| {
            st.class_of(*o).ok() == Some(archforge_uml::PROPERTY)
                && archforge_core::name_of(st, *o) == "total"
                && st.uuid(*o).unwrap().to_string() != own
        });
        let shared_total = st.uuid(shared_total.unwrap()).unwrap().to_string();
        archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.set", serde_json::json!({ "attribute": shared_total, "static": false }))
            .unwrap();
        select_dependency(&mut h, &merge);
        let read = uml_of(h.state()).merge_read.clone().expect("the read kept");
        assert!(!std::sync::Arc::ptr_eq(&kept.read, &read.read), "{theme:?}: read again after the change");
        assert_eq!(lines_in(&h, &merge_part("status")).concat(), "No violations found in the checked scope.", "{theme:?}");
        assert!(!ids(&h).iter().any(|i| i.starts_with(&merge_part("findings"))), "{theme:?}: no findings");
    });
}

/// A merge with more findings than one page of `uml.package-merge.findings` holds (401-20): 110
/// more attributes alike by name in the two Orders, each static in Shared's alone, give over 100
/// findings; Properties read every page, so they list as many as the status counts, the last row
/// among them. In light and dark.
#[test]
fn a_merge_lists_every_page_of_its_findings() {
    in_both_appearances(|theme| {
        let (mut h, [merge, ..]) = merge_sample(theme, 420.0, "en", "static");
        let st = h.state().session.as_ref().unwrap().doc();
        let orders: Vec<String> = st
            .alive()
            .filter(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == "Order")
            .map(|o| st.uuid(o).unwrap().to_string())
            .collect();
        for i in 0..110 {
            for (class, is_static) in orders.iter().zip([false, true]) {
                let p = serde_json::json!({ "class": class, "name": format!("n{i}"), "type": "Integer", "static": is_static });
                archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.add", p).unwrap();
            }
        }
        select_dependency(&mut h, &merge);
        let read = uml_of(h.state()).merge_read.clone().expect("the read kept");
        let v = read.read.as_ref().as_ref().expect("read");
        assert!(v.total > 100 && v.findings.len() as u64 == v.total, "{theme:?}: {} listed of {}", v.findings.len(), v.total);
        let last = merge_part(&format!("findings.{}", v.total - 1));
        assert!(wheeled_to(&mut h, &last), "{theme:?}: {last}");
    });
}

/// Every finding of the merge `merge` as an agent lists it (AR-635): `uml.package-merge.findings`
/// asked through the control channel, a page at a time from the cursor each page gives; the
/// findings and the total the pages give. A cursor given twice, an empty page with a next cursor,
/// or more findings than the total, fails at once rather than paging on.
fn listed_for_agents(h: &mut Harness<'static, Shell>, merge: &str) -> (Vec<serde_json::Value>, u64) {
    let (mut listed, mut cursor) = (Vec::new(), None::<serde_json::Value>);
    let mut seen = Vec::new();
    loop {
        let mut params = serde_json::json!({ "relationship": merge });
        if let Some(cursor) = cursor.take() {
            params["cursor"] = cursor;
        }
        let asked = serde_json::json!({ "command": "uml.package-merge.findings", "params": params });
        let page = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &asked).unwrap()["result"].clone();
        listed.extend(page["findings"].as_array().unwrap_or_else(|| panic!("{page}")).iter().cloned());
        let total = page["total"].as_u64().unwrap();
        assert!(listed.len() as u64 <= total, "more findings than the total {total}: {page}");
        match page.get("next_cursor") {
            Some(next) => {
                assert!(!page["findings"].as_array().unwrap().is_empty(), "an empty page with a next cursor: {page}");
                assert!(!seen.contains(next), "the cursor {next} came twice");
                seen.push(next.clone());
                cursor = Some(next.clone());
            }
            None => return (listed, total),
        }
    }
}

/// Agent and window say the same of a merge (AR-635), in light and dark: with 100 more attributes
/// alike by name in the two Orders, each static in Shared's alone, the merge has 102 findings, more
/// than a page, which an agent lists every one of through the control channel; the merge's
/// Validation says the total the query gives, its Properties list the findings one row for one in
/// the query's order, each in its rule's words with its sources' paths, the names the query gives
/// joined by ` › `, and Sales's Problems list every one of those rows.
#[test]
fn a_merges_findings_listed_for_agents_are_those_properties_and_problems_show() {
    in_both_appearances(|theme| {
        let (mut h, [merge, _, sales]) = merge_sample(theme, 420.0, "en", "static");
        let st = h.state().session.as_ref().unwrap().doc();
        let orders = st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == "Order");
        let orders: Vec<String> = orders.map(|o| st.uuid(o).unwrap().to_string()).collect();
        for i in 0..100 {
            for (class, is_static) in orders.iter().zip([false, true]) {
                let p = serde_json::json!({ "class": class, "name": format!("n{i:03}"), "type": "Integer", "static": is_static });
                archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.add", p).unwrap();
            }
        }
        let (listed, total) = listed_for_agents(&mut h, &merge);
        assert_eq!((listed.len(), total), (102, 102), "{theme:?}: every finding once");
        let distinct: std::collections::BTreeSet<String> = listed.iter().map(ToString::to_string).collect();
        assert_eq!(distinct.len(), 102, "{theme:?}: no finding listed twice");
        select_dependency(&mut h, &merge);
        assert_eq!(lines_in(&h, &merge_part("status")).concat(), "Violations: 102 merge rule findings.", "{theme:?}");
        let squeezed = |t: &str| t.split_whitespace().collect::<String>();
        let said = listed.iter().map(|f| {
            let rule = archforge_uml::merge::Rule::ALL.iter().find(|r| r.id() == f["rule"]).unwrap().clause();
            let how = if f["status"] == "violation" { "is broken" } else { "could not be checked" };
            let names = |path: &serde_json::Value| path.as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
            let site = |site: &serde_json::Value| site.as_array().unwrap().iter().map(names).collect::<Vec<_>>().join(" → ");
            let paths: Vec<String> = f["path_names"].as_array().unwrap().iter().map(site).collect();
            squeezed(&format!("Package merge rule {rule} {how}: {}", paths.join(" · ")))
        });
        let rows: Vec<String> = rows_of(&mut h, &merge_part("findings")).iter().map(|r| squeezed(r)).collect();
        assert_eq!(rows, said.collect::<Vec<_>>(), "{theme:?}: one row for each finding, in order, in its words");
        select_dependency(&mut h, &sales);
        let problems: Vec<String> = rows_of(&mut h, "workspace.properties.problem").iter().map(|r| squeezed(r)).collect();
        let missing: Vec<&String> = rows.iter().filter(|r| !problems.contains(r)).collect();
        assert!(missing.is_empty(), "{theme:?}: {missing:?} not under Sales's Problems");
    });
}

/// An earlier version is looked at read only with its merges' status as it was (AR-635), in light
/// and dark: Shared's total made not static in the work, Sales's merge has no violations there,
/// while the version from before, looked at, says Violations with the property C1 finding, as
/// `uml.package-merge.findings` answers an agent through the control channel; back at the work,
/// the merge again has no violations, its findings gone.
#[test]
fn an_earlier_version_shows_its_merges_status_as_it_was() {
    in_both_appearances(|theme| {
        let (mut h, [merge, own, _]) = merge_sample(theme, 420.0, "en", "static");
        let earlier = rows_now(&h);
        let st = h.state().session.as_ref().unwrap().doc();
        let total = |o: &archforge_mof::Obj| st.class_of(*o).ok() == Some(archforge_uml::PROPERTY) && archforge_core::name_of(st, *o) == "total";
        let shared_total = st.alive().filter(total).map(|o| st.uuid(o).unwrap().to_string()).find(|u| *u != own).unwrap();
        let mend = serde_json::json!({ "attribute": shared_total, "static": false });
        archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.set", mend).unwrap();
        let (mut h, host) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(rows_now(&h)), ..commerce() }), None);
        h.state_mut().state.theme = theme;
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        let status = |h: &mut Harness<'static, Shell>| {
            select_dependency(h, &merge);
            lines_in(h, &merge_part("status")).concat()
        };
        assert_eq!(status(&mut h), "No violations found in the checked scope.", "{theme:?}: the work");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}: looked at read only");
        assert_eq!(status(&mut h), "Violations: 2 merge rule findings.", "{theme:?}: the version");
        let rows = rows_of(&mut h, &merge_part("findings"));
        assert!(rows.iter().any(|r| r.contains("§12.2.3.6 C1")), "{theme:?}: {rows:?}");
        let (listed, total) = listed_for_agents(&mut h, &merge);
        assert_eq!((rows.len() as u64, total), (2, 2), "{theme:?}: {listed:?}");
        assert!(listed.iter().any(|f| f["rule"] == "merge.property.C1"), "{theme:?}: {listed:?}");
        assert!(h.state_mut().back_to_current_work());
        h.run_steps(4);
        assert_eq!(status(&mut h), "No violations found in the checked scope.", "{theme:?}: back at the work");
        assert!(!ids(&h).iter().any(|i| i.starts_with(&merge_part("findings"))), "{theme:?}: no findings");
    });
}

/// The harness's project opened again from its rows as `edit` leaves them, as a file edited by hand
/// or of an earlier version holds them, `edit` given the store and a lookup of an element by id;
/// Properties open, `language` chosen.
fn reopened(
    h: &mut Harness<'static, Shell>,
    language: &str,
    edit: impl FnOnce(&mut archforge_mof::Store, &dyn Fn(&archforge_mof::Store, &str) -> archforge_mof::Obj),
) {
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    // Ids of their own for what `edit` makes, however often a test opens the project again.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let next = || archforge_mof::Uuid::v7(1_761_670_800_000 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), [9; 10]);
    let mut st = archforge_notations::NOTATIONS.store(Box::new(next)).unwrap();
    archforge_mof::rows::restore(&mut st, &rows_now(h), &tables, &junctions).unwrap();
    edit(&mut st, &|st, id| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap());
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    h.state_mut().open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/tmp/Edited by hand.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    h.run();
    h.state_mut().state.language = language.into();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
}

/// A merge of `merged` held by `receiving`, as a loaded file may hold one; its id.
fn merge_stored(st: &mut archforge_mof::Store, receiving: archforge_mof::Obj, merged: archforge_mof::Obj) -> String {
    let m = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
    st.set(m, archforge_uml::package_merge::MERGED_PACKAGE, archforge_mof::Value::Ref(merged)).unwrap();
    st.push(receiving, archforge_uml::package::PACKAGE_MERGE, archforge_mof::Value::Ref(m)).unwrap();
    st.uuid(m).unwrap().to_string()
}

/// A merge that closes a cycle of merges, as no edit makes it and a loaded file may hold it
/// (401-20): Sales merges Shared and Shared merges Sales back; the merge back has violations by that
/// rule about its two packages alone, said in words, though no finding names it, and nothing is
/// refused. In English and German, light and dark.
#[test]
fn a_merge_that_closes_a_cycle_of_merges_has_violations_in_words() {
    let words = [
        ("en", "Violations: this merge closes a cycle of merges, or one of its packages holds the other."),
        ("de", "Verstöße: Dieses Merge schließt einen Kreis von Merges, oder eines seiner Pakete enthält das andere."),
    ];
    for (language, cycle) in words {
        in_both_appearances(|theme| {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            let [sales, shared] = ["Sales", "Shared"].map(|name| owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
            let mut back = String::new();
            reopened(&mut h, language, |st, by| {
                let (sales, shared) = (by(st, &sales), by(st, &shared));
                merge_stored(st, sales, shared);
                back = merge_stored(st, shared, sales);
            });
            let before = revision(&h);
            select_dependency(&mut h, &back);
            let at = format!("{language} {theme:?}");
            assert_eq!(lines_in(&h, &merge_part("status")).concat(), cycle, "{at}");
            let found = ids(&h);
            assert!(!found.contains(&merge_part("refusal")), "{at}: read, nothing refused");
            assert!(!found.iter().any(|i| i.starts_with(&merge_part("findings"))), "{at}: no finding names it");
            assert_eq!(revision(&h), before, "{at}: nothing changed");
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// Ids for what a project read back makes, apart from those the harness's project made.
fn later_ids() -> Box<dyn FnMut() -> archforge_mof::Uuid + Send> {
    let mut n: u64 = 0;
    Box::new(move || {
        n += 1;
        let mut r = [7u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_900_000, r)
    })
}

/// A merge whose status read is refused (401-20), as a project read back may hold it: its
/// receiving package nested 258 deep, past the 256 levels its rules read, which opening a file
/// refuses before, so the session is given the model as read. Its Properties say Not checked, the
/// refusal under it in the chosen language, and the finding of UML's one source that says its rules
/// could not be checked; nothing changes. In English and German, light and dark.
#[test]
fn a_merge_whose_status_read_is_refused_says_why() {
    let words = [
        ("en", ["Not checked", "nested more than 256 levels deep", "Package merge rule UML 2.5.1 §12.2.3.3 C5 could not be checked: "]),
        ("de", ["Nicht geprüft", "mehr als 256 Ebenen tief verschachtelt", "Merge-Regel UML 2.5.1 §12.2.3.3 C5 konnte nicht geprüft werden: "]),
    ];
    for (language, [unchecked, why, unresolved]) in words {
        in_both_appearances(|theme| {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            let [top, shared] = ["L0", "Shared"].map(|name| owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
            let mut merge = String::new();
            let read = archforge_notations::NOTATIONS.session_from_rows_repaired(&rows_now(&h), later_ids(), |st| {
                let by = |st: &archforge_mof::Store, id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
                let mut deep = by(st, &top);
                for level in 1..258 {
                    let p = st.create(archforge_uml::PACKAGE).unwrap();
                    st.set(p, archforge_uml::named_element::NAME, archforge_mof::Value::str(&format!("L{level}"))).unwrap();
                    st.push(deep, archforge_uml::package::PACKAGED_ELEMENT, archforge_mof::Value::Ref(p)).unwrap();
                    deep = p;
                }
                let shared = by(st, &shared);
                merge = merge_stored(st, deep, shared);
            });
            h.state_mut().session = Some(read.unwrap());
            h.state_mut().state.language = language.into();
            h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
            select_dependency(&mut h, &merge);
            let before = revision(&h);
            let at = format!("{language} {theme:?}");
            let found = ids(&h);
            for part in ["receiving", "merged", "status", "refusal"] {
                assert!(found.contains(&merge_part(part)), "{at}: {part} in {found:?}");
            }
            assert_eq!(lines_in(&h, &merge_part("status")).concat(), unchecked, "{at}");
            let refused = lines_in(&h, &merge_part("refusal")).concat();
            assert!(refused.contains(why), "{at}: {refused}");
            let rows = rows_of(&mut h, &merge_part("findings"));
            assert!(rows.len() == 1 && rows[0].starts_with(unresolved), "{at}: {rows:?}");
            assert_eq!(revision(&h), before, "{at}: nothing changed");
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A loaded package import held by a class, as no command leaves it (400-14): Properties name the
/// class as its importing end, and a change of its visibility is refused under the select, in
/// English and German, light and dark, with nothing changed.
#[test]
fn a_refused_visibility_change_is_said_under_the_select() {
    let refused = [
        (
            "en",
            "Class · Order",
            "The importing end is a class, not a package of this model. A package import joins two packages; nothing was changed.",
        ),
        (
            "de",
            "Klasse · Order",
            "Das importierende Ende ist eine Klasse, kein Paket dieses Modells. Ein Paketimport verbindet zwei Pakete; es wurde nichts geändert.",
        ),
    ];
    for (language, end, said) in refused {
        in_both_appearances(|theme| {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            let sales_id = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
            let order = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": sales_id, "name": "Order" }));
            let (rows, import) = {
                let (tables, junctions) = archforge_notations::NOTATIONS.storage();
                let mut st = archforge_notations::NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_800_000, [9; 10]))).unwrap();
                archforge_mof::rows::restore(&mut st, &rows_now(&h), &tables, &junctions).unwrap();
                let by = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
                let (sales, order) = (by(&sales_id), by(&order));
                let i = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
                st.set(i, archforge_uml::package_import::IMPORTED_PACKAGE, archforge_mof::Value::Ref(sales)).unwrap();
                // Package visibility, which no import takes: the select shows none.
                let package = archforge_mof::Value::Enum(archforge_uml::VisibilityKind::Package.index());
                st.set(i, archforge_uml::package_import::VISIBILITY, package).unwrap();
                st.push(order, archforge_uml::namespace::PACKAGE_IMPORT, archforge_mof::Value::Ref(i)).unwrap();
                let import = st.uuid(i).unwrap().to_string();
                (archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap(), import)
            };
            h.state_mut().open_project(archforge_ui_egui::Opened {
                name: "Commerce platform".into(),
                path: "/tmp/Held by a class.archforge".into(),
                model: Some(std::sync::Arc::new(rows)),
                ..Default::default()
            });
            h.run();
            h.state_mut().state.language = language.into();
            h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
            select_dependency(&mut h, &import);
            assert_eq!(lines_in(&h, &import_part("importing"))[0], end, "{language} {theme:?}");
            let shown = lines_in(&h, &import_part("visibility"));
            assert!(shown.concat().is_empty(), "{language} {theme:?}: neither public nor private: {shown:?}");
            let before = revision(&h);
            pick_visibility(&mut h, 1);
            assert!(ids(&h).contains(&import_part("refusal")), "{language} {theme:?}: the refusal's id");
            let shown = lines_in(&h, &import_part("refusal"));
            assert!(shown.iter().any(|t| t == said), "{language} {theme:?}: {shown:?}");
            assert_eq!(import_visibility(&h, &import), Some(archforge_uml::VisibilityKind::Package), "{language} {theme:?}: nothing changed");
            assert_eq!(revision(&h), before, "{language} {theme:?}: no step");
            // The refusal goes once the selection moves on, and stays gone on the way back.
            select_dependency(&mut h, &sales_id);
            select_dependency(&mut h, &import);
            assert!(!ids(&h).contains(&import_part("refusal")), "{language} {theme:?}: the refusal went with the selection");
            archforge_ui_egui::i18n::set_language("en");
        });
    }
}

/// A model for a classifier's and a package's Visibility (400-17b), Properties open at `panel` wide
/// in `language`: the package Sales holding the class Order, whose attribute `count : Integer`
/// makes the built-in type Integer. Gives the harness, Sales and Order.
fn visibility_sample(theme: ThemeKind, panel: f32, language: &str) -> (Harness<'static, Shell>, [String; 2]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let sales = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
    let order = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": sales, "name": "Order" }));
    owning_path_made(&mut h, "uml.attribute.add", serde_json::json!({ "class": order, "name": "count", "type": "Integer" }));
    h.state_mut().state.language = language.into();
    h.state_mut().state.panel_width = panel;
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    select_dependency(&mut h, &order);
    (h, [sales, order])
}

/// A classifier's or a package's visibility in the model (400-17b).
fn packaged_visibility(h: &Harness<'static, Shell>, element: &str) -> Option<archforge_uml::VisibilityKind> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::commands::packaged_visibility(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap())
}

/// Picks the row `row` of the Visibility menu `id` with the pointer, and draws the frames it starts.
fn pick_packaged_visibility(h: &mut Harness<'static, Shell>, id: &str, row: usize) {
    let at = rect_of(h, id).center();
    click(h, at);
    let at = rect_of(h, &format!("{id}.{row}")).center();
    click(h, at);
    h.run();
}

/// A classifier's and a package's Visibility in Properties (400-17b), in English and German, light
/// and dark, wide and at their narrowest: under the classifier's name and owner, and under the
/// package's Parent package, the whole row wide, it says Public, and its menu offers Public and
/// Private; a built-in type has none, as it keeps its own.
#[test]
fn a_classifier_and_a_package_show_their_visibility() {
    use uml_panel::{CLASS_VISIBILITY_ID, PACKAGE_VISIBILITY_ID};
    let words = [("en", ["Visibility", "Public", "Private"]), ("de", ["Sichtbarkeit", "Öffentlich", "Privat"])];
    for (language, [label, public, private]) in words {
        in_both_appearances(|theme| {
            for panel in [420.0, 240.0] {
                let (mut h, [sales, _]) = visibility_sample(theme, panel, language);
                let at = format!("{language} {theme:?} {panel}");
                for (id, beside, sibling) in
                    [(CLASS_VISIBILITY_ID, "workspace.properties.name", "workspace.properties.class.owner"), (PACKAGE_VISIBILITY_ID, "", "")]
                {
                    if id == PACKAGE_VISIBILITY_ID {
                        select_dependency(&mut h, &sales);
                    }
                    let found = ids(&h);
                    assert!(found.contains(&id.to_string()), "{at}: {id} in {found:?}");
                    assert!(!found.contains(&format!("{id}.refusal")), "{at}: nothing refused");
                    assert_eq!(lines_in(&h, id), [public.to_string()], "{at}: {id}");
                    assert!(painted(&h).iter().any(|t| t == label), "{at}: {label}");
                    // The whole row: from the name's left to the owner's right, or the parent's.
                    let field = rect_of(&h, id);
                    let (left, right) = match beside {
                        "" => (rect_of(&h, "workspace.properties.package.parent").left(), rect_of(&h, "workspace.properties.package.parent").right()),
                        _ => (rect_of(&h, beside).left(), rect_of(&h, sibling).right()),
                    };
                    assert_eq!((field.left(), field.right()), (left, right), "{at}: {id} the row wide");
                    let above = if beside.is_empty() { "workspace.properties.package.parent" } else { sibling };
                    assert!(field.top() > rect_of(&h, above).bottom(), "{at}: {id} under {above}");
                    let at_field = field.center();
                    click(&mut h, at_field);
                    assert_eq!(h.state().panels.menu, Some(uml_state::menus::PACKAGED_VISIBILITY), "{at}: {id}'s menu");
                    // Each row's words, over what the panel shows under the menu.
                    for (row, word, not) in [(0, public, private), (1, private, public)] {
                        let shown = lines_in(&h, &format!("{id}.{row}"));
                        assert!(shown.iter().any(|t| t == word) && !shown.iter().any(|t| t == not), "{at}: {id}.{row} {shown:?}");
                    }
                    assert!(!ids(&h).contains(&format!("{id}.2")), "{at}: two rows");
                    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
                    assert_eq!(h.state().panels.menu, None, "{at}: Escape closes {id}'s menu");
                }
                // The built-in type Integer, made by Order's attribute, keeps its own.
                select_named(&mut h, archforge_uml::PRIMITIVE_TYPE, "Integer");
                assert!(!ids(&h).contains(&CLASS_VISIBILITY_ID.to_string()), "{at}: none for a built-in type");
            }
            archforge_ui_egui::i18n::set_language("en");
        });
    }
}

/// A classifier's and a package's Visibility changed in Properties (400-17b), light and dark: the
/// visibility it has already, chosen again, changes nothing; Private makes it private, in the model
/// and in the select, in one undo step, which brings Public back.
#[test]
fn changing_a_classifiers_or_a_packages_visibility_is_one_undo_step() {
    use archforge_uml::VisibilityKind::{Private, Public};
    use uml_panel::{CLASS_VISIBILITY_ID, PACKAGE_VISIBILITY_ID};
    in_both_appearances(|theme| {
        let (mut h, [sales, order]) = visibility_sample(theme, 420.0, "en");
        for (id, element, label) in [(CLASS_VISIBILITY_ID, &order, "Set classifier"), (PACKAGE_VISIBILITY_ID, &sales, "Set package")] {
            select_dependency(&mut h, element);
            let before = revision(&h);
            let last = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
            pick_packaged_visibility(&mut h, id, 0);
            assert_eq!((revision(&h), packaged_visibility(&h, element)), (before, Some(Public)), "{theme:?} {id}: Public again changes nothing");
            pick_packaged_visibility(&mut h, id, 1);
            assert_eq!(packaged_visibility(&h, element), Some(Private), "{theme:?} {id}");
            assert_eq!(lines_in(&h, id), ["Private"], "{theme:?} {id}");
            assert!(!ids(&h).contains(&format!("{id}.refusal")), "{theme:?} {id}: nothing refused");
            let s = h.state_mut().session.as_mut().unwrap();
            assert_eq!(s.undo_label(), Some(label), "{theme:?} {id}");
            s.undo().unwrap();
            assert_eq!(s.undo_label().map(str::to_string), last, "{theme:?} {id}: one step");
            h.run();
            assert_eq!(packaged_visibility(&h, element), Some(Public), "{theme:?} {id}: undone");
            assert_eq!(lines_in(&h, id), ["Public"], "{theme:?} {id}");
        }
    });
}

/// A classifier's and a package's change of visibility refused while the model cannot be changed
/// (400-17b): the reason is said under the select, in English and German, light and dark, and
/// nothing changes; it goes once the selection moves on, and a change taken clears it.
#[test]
fn a_refused_change_of_a_classifiers_or_a_packages_visibility_is_said_under_it() {
    use uml_panel::{CLASS_VISIBILITY_ID, PACKAGE_VISIBILITY_ID};
    let refused = [
        ("en", "The model cannot be changed at the moment; nothing was changed."),
        ("de", "Das Modell kann gerade nicht geändert werden; nichts wurde geändert."),
    ];
    for (language, said) in refused {
        in_both_appearances(|theme| {
            let (mut h, [sales, order]) = visibility_sample(theme, 420.0, language);
            for (id, element, other) in [(CLASS_VISIBILITY_ID, &order, &sales), (PACKAGE_VISIBILITY_ID, &sales, &order)] {
                let at = format!("{language} {theme:?} {id}");
                select_dependency(&mut h, element);
                h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
                let before = revision(&h);
                pick_packaged_visibility(&mut h, id, 1);
                let refusal = format!("{id}.refusal");
                assert!(ids(&h).contains(&refusal), "{at}: the refusal's id");
                assert!(lines_in(&h, &refusal).iter().any(|t| t == said), "{at}: {:?}", lines_in(&h, &refusal));
                assert!(rect_of(&h, &refusal).top() > rect_of(&h, id).bottom(), "{at}: under the select");
                assert_eq!(
                    (revision(&h), packaged_visibility(&h, element)),
                    (before, Some(archforge_uml::VisibilityKind::Public)),
                    "{at}: nothing changed"
                );
                // The refusal goes once the selection moves on, and stays gone on the way back.
                select_dependency(&mut h, other);
                select_dependency(&mut h, element);
                assert!(!ids(&h).contains(&refusal), "{at}: the refusal went with the selection");
                // Refused again, then taken: the change clears it.
                pick_packaged_visibility(&mut h, id, 1);
                assert!(ids(&h).contains(&refusal), "{at}: refused again");
                h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
                pick_packaged_visibility(&mut h, id, 1);
                assert!(!ids(&h).contains(&refusal), "{at}: a change taken clears it");
                assert_eq!(packaged_visibility(&h, element), Some(archforge_uml::VisibilityKind::Private), "{at}");
            }
            archforge_ui_egui::i18n::set_language("en");
        });
    }
}

/// A model for a dependency's Properties (R1), Properties open at `panel` wide: the packages Sales,
/// Shared and Legacy under the root, and a class CurrencyConverter in both Shared and Legacy; the
/// dependency of Sales on Shared's CurrencyConverter, and of that class on Legacy's namesake. Gives
/// the harness, the two dependencies, and the packages Sales and Shared and Legacy's class.
fn dependency_sample(theme: ThemeKind, panel: f32) -> (Harness<'static, Shell>, [String; 5]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let made = |h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value| owning_path_made(h, command, params);
    let [sales, shared, legacy] = ["Sales", "Shared", "Legacy"].map(|name| made(&mut h, "uml.package.add", serde_json::json!({ "name": name })));
    let shared_converter = made(&mut h, "uml.class.add", serde_json::json!({ "package": shared, "name": "CurrencyConverter" }));
    let legacy_converter = made(&mut h, "uml.class.add", serde_json::json!({ "package": legacy, "name": "CurrencyConverter" }));
    let on_class = made(&mut h, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": shared_converter }));
    let namesakes = made(&mut h, "uml.dependency.add", serde_json::json!({ "client": shared_converter, "supplier": legacy_converter }));
    h.state_mut().state.panel_width = panel;
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, [on_class, namesakes, sales, shared, legacy_converter])
}

/// Selects the element `id` and draws the frame.
fn select_dependency(h: &mut Harness<'static, Shell>, id: &str) {
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
    h.run();
}

/// The texts the last frame painted inside the control `id`, top to bottom.
fn lines_in(h: &Harness<'static, Shell>, id: &str) -> Vec<String> {
    let field = rect_of(h, id);
    let mut found: Vec<(String, egui::Rect)> = text_boxes(h).into_iter().filter(|(_, r)| field.contains(r.center())).collect();
    found.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    found.into_iter().map(|(t, _)| t).collect()
}

/// The root package's name.
fn root_name(h: &Harness<'static, Shell>) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_core::name_of(st, archforge_uml::commands::root_package(st).unwrap())
}

/// Hovers `id` long enough for its tooltip, and gives what the frame painted.
fn hovered(h: &mut Harness<'static, Shell>, id: &str) -> Vec<String> {
    let at = rect_of(h, id).center();
    h.event(egui::Event::PointerMoved(at));
    for _ in 0..90 {
        h.step();
    }
    let shown = painted(h);
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    h.run();
    shown
}

/// A dependency's Properties name its client and supplier by kind and true owning path (AR-702,
/// R1), under their own ids, in light and dark: a package end and a class end; two classes of one
/// name in two branches read apart; the whole path is the accessible name and the tooltip; a move
/// changes the path shown while the dependency keeps its end; and German says the kinds in its
/// own words.
#[test]
fn a_dependency_shows_its_client_and_supplier_by_kind_and_owning_path() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, [on_class, namesakes, sales, _, legacy_converter]) = dependency_sample(theme, 420.0);
        let root = root_name(&h);
        select_dependency(&mut h, &on_class);
        let found = ids(&h);
        for id in ["workspace.properties.dependency.name", "workspace.properties.dependency.client", "workspace.properties.dependency.supplier"] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        for id in ["workspace.properties.name", "workspace.properties.relationship.from", "workspace.properties.relationship.to"] {
            assert!(!found.iter().any(|i| i == id), "{theme:?}: a dependency has no {id}");
        }
        let client = format!("{root} › Sales");
        let supplier = format!("{root} › Shared › CurrencyConverter");
        assert_eq!(lines_in(&h, "workspace.properties.dependency.client"), ["Package · Sales".to_string(), client.clone()], "{theme:?}");
        let class_end = |path: &str| ["Class · CurrencyConverter".to_string(), path.to_string()];
        assert_eq!(lines_in(&h, "workspace.properties.dependency.supplier"), class_end(&supplier), "{theme:?}");
        assert!(h.query_by_label(&format!("Client: Package · {client}")).is_some(), "{theme:?}: the client's accessible name");
        assert!(h.query_by_label(&format!("Supplier: Class · {supplier}")).is_some(), "{theme:?}: the supplier's accessible name");
        assert!(painted(&h).iter().any(|t| t == "Drag a line end onto another class or package."), "{theme:?}: the hint names both kinds");
        // Two classes of one name, in two branches, read apart by their paths.
        select_dependency(&mut h, &namesakes);
        let legacy = format!("{root} › Legacy › CurrencyConverter");
        assert_eq!(lines_in(&h, "workspace.properties.dependency.client"), class_end(&supplier), "{theme:?}");
        assert_eq!(lines_in(&h, "workspace.properties.dependency.supplier"), class_end(&legacy), "{theme:?}");
        // The field shows it whole here, so the tooltip is its second copy.
        let said = hovered(&mut h, "workspace.properties.dependency.supplier").into_iter().filter(|t| *t == legacy).count();
        assert_eq!(said, 2, "{theme:?}: the tooltip says the whole path");
        // Legacy's class moved into Sales: the path follows, and the dependency keeps that class.
        let moved = serde_json::json!({ "class": legacy_converter, "package": sales });
        h.state_mut().session.as_mut().unwrap().execute("uml.class.move", &moved).unwrap();
        select_dependency(&mut h, &namesakes);
        assert_eq!(lines_in(&h, "workspace.properties.dependency.supplier"), class_end(&format!("{root} › Sales › CurrencyConverter")), "{theme:?}");
        let st = h.state().session.as_ref().unwrap().doc();
        let d = st.by_uuid(archforge_mof::Uuid::parse(&namesakes).unwrap()).unwrap();
        let (_, end) = archforge_uml::figures::ends(st, d).unwrap();
        assert_eq!(st.uuid(end).unwrap().to_string(), legacy_converter, "{theme:?}: never retargeted by name");
        // German names the kinds in its own words; the path is the model's names.
        h.state_mut().state.language = "de".into();
        select_dependency(&mut h, &on_class);
        assert_eq!(lines_in(&h, "workspace.properties.dependency.client"), ["Paket · Sales".to_string(), client.clone()], "{theme:?}");
        assert_eq!(lines_in(&h, "workspace.properties.dependency.supplier")[0], "Klasse · CurrencyConverter", "{theme:?}");
        assert!(h.query_by_label(&format!("Lieferant: Klasse · {supplier}")).is_some(), "{theme:?}: German's accessible name");
        archforge_ui_egui::i18n::set_language("en");
    });
}

/// A dependency's end deep in the model, nested in a class, in Properties at its narrowest (AR-702,
/// R1), in light and dark: its path names every package and the class that nests it, cut from the
/// front so its own name shows, and reads whole as its accessible name and its tooltip.
#[test]
fn a_dependency_end_on_a_long_path_is_cut_from_its_front_in_a_narrow_panel() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, [_, _, sales, shared, _]) = dependency_sample(theme, 240.0);
        let mut parent = shared;
        for i in 1..=6 {
            parent = owning_path_made(&mut h, "uml.package.add", serde_json::json!({ "name": format!("Region {i}"), "parent": parent }));
        }
        let ledger = owning_path_made(&mut h, "uml.class.add", serde_json::json!({ "package": parent, "name": "Ledger" }));
        let rounding = owning_path_made(&mut h, "uml.nested.add", serde_json::json!({ "owner": ledger, "kind": "enumeration", "name": "Rounding" }));
        let d = owning_path_made(&mut h, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": rounding }));
        select_dependency(&mut h, &d);
        let root = root_name(&h);
        let regions: Vec<String> = (1..=6).map(|i| format!("Region {i}")).collect();
        let whole = format!("{root} › Shared › {} › Ledger › Rounding", regions.join(" › "));
        let shown = lines_in(&h, "workspace.properties.dependency.supplier");
        let [kind, path] = shown.as_slice() else { panic!("{theme:?}: two lines: {shown:?}") };
        assert_eq!(kind, "Enumeration · Rounding", "{theme:?}");
        assert!(
            path.starts_with("… › ") && path.ends_with(" › Ledger › Rounding") && !path.contains(root.as_str()),
            "{theme:?}: cut from its front: {path:?}"
        );
        let field = rect_of(&h, "workspace.properties.dependency.supplier");
        let boxes: Vec<egui::Rect> = text_boxes(&h).into_iter().filter(|(t, _)| t == path).map(|(_, r)| r).collect();
        assert!(!boxes.is_empty() && boxes.iter().all(|b| b.right() <= field.right() + 0.5), "{theme:?}: inside its field");
        assert!(h.query_by_label(&format!("Supplier: Enumeration · {whole}")).is_some(), "{theme:?}: the whole path is its accessible name");
        assert!(hovered(&mut h, "workspace.properties.dependency.supplier").contains(&whole), "{theme:?}: and its tooltip");
    });
}

/// The conversion review's id (402-N1), and its controls' under it.
const CONVERT: &str = archforge_uml_ui::snapshot::uml_convert::ID;

/// What a conversion review must leave as it was: the model's revision, the undo and redo steps
/// on top, and the selection.
fn untouched(h: &Harness<'static, Shell>) -> (archforge_engine::Revision, Option<String>, Option<String>, Vec<archforge_mof::Obj>) {
    let s = h.state().session.as_ref().unwrap();
    (s.token(), s.undo_label().map(str::to_string), s.redo_label().map(str::to_string), s.view().selection.clone())
}

/// Opens the review from the selected dependency's Change kind.
fn open_review(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, archforge_uml_ui::snapshot::uml_convert::OPEN_ID).center();
    click(h, at);
    assert!(ids(h).contains(&format!("{CONVERT}.kind")), "the review opens");
}

/// Picks row `row` of the review's select `part`, `kind` or `visibility`.
fn pick_in_review(h: &mut Harness<'static, Shell>, part: &str, row: usize) {
    pick_packaged_visibility(h, &format!("{CONVERT}.{part}"), row);
}

/// A dependency's Change kind opens the conversion review over the window (402-N1, R5), in light
/// and dark: the kind it becomes and an import's Visibility, both chosen, never assumed; the ends
/// under the new kind's roles; then what the change does and the fields it removes, read from the
/// preview, a merge's with what the merge rules find (AR-871), Apply off until the visibility is
/// chosen, then on. Choosing a kind or a visibility, a
/// press on Apply while it is off, Cancel conversion and Escape change neither the model, nor its
/// history, nor the selection; Escape closes an open menu first.
#[test]
fn a_dependency_opens_its_conversion_review_and_every_way_out_writes_nothing() {
    in_both_appearances(|theme| {
        let (mut h, [_, _, sales, shared, _]) = dependency_sample(theme, 420.0);
        let named = serde_json::json!({ "client": sales, "supplier": shared, "name": "Pricing lookup" });
        let d = owning_path_made(&mut h, "uml.dependency.add", named);
        // A diagram open behind, so the canvas reads keys while nothing holds them.
        let root = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
        };
        let top = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" });
        let top =
            archforge_ui_egui::testing::run(h.state_mut(), "diagram.add", top).unwrap()["id"].as_str().and_then(archforge_mof::Uuid::parse).unwrap();
        archforge_ui_egui::canvas::open(h.state_mut(), top);
        select_dependency(&mut h, &d);
        let before = untouched(&h);
        open_review(&mut h);
        {
            use egui_kittest::kittest::Queryable as _;
            let dialog = h.query_by_role_and_label(egui::accesskit::Role::Dialog, "Change relationship kind");
            assert!(dialog.is_some(), "{theme:?}: said as a dialog by its title (AR-1014)");
        }
        let shown = painted(&h);
        for said in ["Change relationship kind", "Dependency", "Choose the kind it becomes.", "Client", "Supplier"] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        assert!(!ids(&h).contains(&format!("{CONVERT}.visibility")), "{theme:?}: no visibility before an import is chosen");
        // An import: its roles, and its visibility asked for before anything is previewed.
        pick_in_review(&mut h, "kind", 0);
        let shown = painted(&h);
        for said in ["Dependency → Package import", "Importing package", "Imported package"] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        assert!(ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}: no visibility is assumed");
        // Apply is off, faded, until then: a press does nothing and the review stays.
        let apply = rect_of(&h, &format!("{CONVERT}.apply"));
        let palette = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
        let faded = egui::Color32::from(palette.accent_fill.gamma_multiply(0.45));
        assert!(rect_shapes(&h).iter().any(|(r, fill, _)| *r == apply && *fill == faded), "{theme:?}: Apply drawn off");
        let at = apply.center();
        click(&mut h, at);
        assert!(ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: Apply is off");
        assert_eq!(untouched(&h), before, "{theme:?}: a press on Apply off writes nothing");
        pick_in_review(&mut h, "visibility", 0);
        let shown = painted(&h);
        for said in ["The members of Shared become available in Sales.", "Name: Pricing lookup", "Visibility: Public", "No changes have been made."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        assert!(!ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}: nothing refused");
        assert_eq!(untouched(&h), before, "{theme:?}: choosing writes nothing");
        // The review complete, Apply is on, filled.
        let apply = rect_of(&h, &format!("{CONVERT}.apply"));
        let live = egui::Color32::from(palette.accent_fill);
        assert!(rect_shapes(&h).iter().any(|(r, fill, _)| *r == apply && *fill == live), "{theme:?}: Apply drawn on");
        // Cancel conversion closes it.
        let at = rect_of(&h, &format!("{CONVERT}.cancel")).center();
        click(&mut h, at);
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: Cancel closes it");
        assert_eq!(untouched(&h), before, "{theme:?}: Cancel writes nothing");
        // A merge, then Escape: the open menu first, then the review.
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 1);
        let shown = painted(&h);
        for said in [
            "Dependency → Package merge",
            "Receiving package",
            "Merged package",
            "Sales takes in the contents of Shared.",
            "Violations: 2 merge rule findings. The merge is made with them.",
            "merge.general.C5 (violation): Commerce platform › Sales → Commerce platform › Shared",
        ] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        let c7 = |t: &String| t.starts_with("merge.general.C7 (violation): ") && t.ends_with(" · Commerce platform › Shared › CurrencyConverter");
        assert!(shown.iter().any(c7), "{theme:?}: Sales's reference into Shared, as the preview finds it: {shown:?}");
        let at = rect_of(&h, &format!("{CONVERT}.kind")).center();
        click(&mut h, at);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: Escape closed the menu only");
        // The canvas behind takes no key while the review is open, even with no control holding
        // the keyboard: its tool stays armed.
        if let Some(focused) = h.ctx.memory(|m| m.focused()) {
            h.ctx.memory_mut(|m| m.surrender_focus(focused));
        }
        h.state_mut().canvas.focused = true;
        h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Note;
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: then the review");
        assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Note, "{theme:?}: the canvas took no Escape");
        assert_eq!(untouched(&h), before, "{theme:?}: Escape writes nothing");
    });
}

/// A dependency on a class can become no import and no merge (402-N1, R5 refusal), in light and
/// dark: the review names the end in words, the relationship stays as it is, and Apply says why
/// it is off; German says it in its own words. The selection moved on and the relationship removed
/// close it, with its menu. The review writes nothing.
#[test]
fn the_conversion_review_refuses_a_class_end_for_a_package_only_kind_in_words() {
    in_both_appearances(|theme| {
        let (mut h, [on_class, namesakes, ..]) = dependency_sample(theme, 420.0);
        select_dependency(&mut h, &on_class);
        let before = untouched(&h);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let import = "The imported end is a class, not a package of this model. A package import joins two packages; nothing was changed.";
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == import), "{theme:?}: {shown:?}");
        assert!(shown.iter().any(|t| t == "The relationship stays as it is."), "{theme:?}");
        assert!(ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}");
        pick_in_review(&mut h, "kind", 1);
        let merge = "The merged end is a class, not a package of this model. A package merge joins two packages; nothing was changed.";
        assert!(painted(&h).iter().any(|t| t == merge), "{theme:?}: a merge too");
        h.state_mut().state.language = "de".into();
        h.run();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Art der Beziehung ändern"), "{theme:?}: {shown:?}");
        assert!(shown.iter().any(|t| t == "Die Beziehung bleibt, wie sie ist."), "{theme:?}: {shown:?}");
        archforge_ui_egui::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        // The selection moved on, by an agent, closes it, its open menu with it.
        let at = rect_of(&h, &format!("{CONVERT}.kind")).center();
        click(&mut h, at);
        select_dependency(&mut h, &namesakes);
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: closed with the selection moved on");
        assert_eq!(h.state().panels.menu, None, "{theme:?}: and its menu");
        select_dependency(&mut h, &on_class);
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        // Its relationship removed, by an agent, closes it too, its open menu with it.
        open_review(&mut h);
        let at = rect_of(&h, &format!("{CONVERT}.kind")).center();
        click(&mut h, at);
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [on_class] })).unwrap();
        h.run();
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: closed with its relationship gone");
        assert_eq!(h.state().panels.menu, None, "{theme:?}: and its menu");
    });
}

/// In a window too narrow for the review (402-N1), in light and dark: it takes the window's width
/// less 16 on each side, and its actions stay inside the window while its body scrolls.
#[test]
fn the_conversion_review_fits_a_narrow_window_with_its_actions_in_sight() {
    in_both_appearances(|theme| {
        let (mut h, [on_class, ..]) = dependency_sample(theme, 420.0);
        select_dependency(&mut h, &on_class);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        h.set_size(egui::vec2(375.0, 420.0));
        h.run();
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(375.0, 420.0));
        for part in ["kind", "apply", "cancel"] {
            let r = rect_of(&h, &format!("{CONVERT}.{part}"));
            assert!(window.contains_rect(r), "{theme:?}: {part} at {r:?}");
        }
        let kind = rect_of(&h, &format!("{CONVERT}.kind"));
        assert_eq!((kind.left(), kind.right()), (16.0 + 24.0, 375.0 - 16.0 - 24.0), "{theme:?}: 16 from each side");
        assert!(!ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}: the refusal is below the fold");
    });
}

/// Sales's dependency Pricing lookup on Shared, described, beside Sales's private import of Shared,
/// and the three diagrams R7 names: Sales overview in Sales showing both lines, Shared overview in
/// Shared only the dependency's, Integration view in the root only the import's; the dependency
/// selected (402-N2). Gives the harness, the dependency, Sales and Shared.
fn survivor_sample(theme: ThemeKind) -> (Harness<'static, Shell>, String, [String; 2]) {
    let (mut h, [_, _, sales, shared, _]) = dependency_sample(theme, 420.0);
    let d = owning_path_made(&mut h, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": shared, "name": "Pricing lookup" }));
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("element.describe", &serde_json::json!({ "element": d, "text": "Looked up nightly" })).unwrap();
    let at = s.token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let import =
        serde_json::json!({ "importing_package": sales, "imported_package": shared, "visibility": "private", "expected_revision": revision });
    let import = owning_path_made(&mut h, "uml.package-import.add", import);
    let root = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap().to_string()
    };
    for (owner, name, lines) in
        [(&sales, "Sales overview", vec![&d, &import]), (&shared, "Shared overview", vec![&d]), (&root, "Integration view", vec![&import])]
    {
        let diagram = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": owner, "name": name });
        let diagram = owning_path_made(&mut h, "diagram.add", diagram);
        let place = |e: &str, x: i32| serde_json::json!({ "diagram": diagram, "element": e, "x": x, "y": 0 });
        let from = owning_path_made(&mut h, "diagram.place", place(&sales, 0));
        let to = owning_path_made(&mut h, "diagram.place", place(&shared, 400));
        for r in lines {
            owning_path_made(&mut h, "diagram.connect", serde_json::json!({ "diagram": diagram, "source": from, "target": to, "element": r }));
        }
    }
    select_dependency(&mut h, &d);
    (h, d, [sales, shared])
}

/// Pricing lookup under review to become a public import, with Sales's private import of Shared
/// reused in its place (402-N2, R7 and R8), in light and dark: the import shown, its Private beside
/// the Public requested, Private kept as its final visibility and said to stay, the three diagrams
/// with their owning paths and lines before and after, the comment moved, and the action "Reuse
/// existing and remove original"; an explicit Public is listed as a change to the import, and
/// Private again restores the review; German says it in its words. None of it writes anything.
#[test]
fn a_conversion_reusing_an_import_lists_its_diagrams_and_keeps_its_private_visibility() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, d, [sales, shared]) = survivor_sample(theme);
        let before = untouched(&h);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let kept = [
            "Review existing relationship",
            "Sales → Shared · Private",
            "Visibility: Private · requested conversion: Public",
            "Reuse the existing relationship Sales → Shared.",
            "Remove the original relationship Pricing lookup.",
            "Visibility stays Private.",
            "The existing import's onward visibility is unchanged.",
            "Diagram appearances · 3 diagrams",
            "Integration view · Commerce platform\nOnly the existing relationship's line is present; it stays as it is.\nLines: 1 before, 1 after.",
            "Sales overview · Commerce platform › Sales\nBoth lines are present: the original's is kept with its layout, and the existing one's removed.\nLines: 2 before, 1 after.",
            "Shared overview · Commerce platform › Shared\nThe original's line is kept with its layout.\nLines: 1 before, 1 after.",
            "Comment moved: Looked up nightly",
        ];
        let shown = painted(&h);
        for said in kept {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said:?} in {shown:?}");
        }
        assert_eq!(lines_in(&h, &format!("{CONVERT}.final-visibility")), ["Private"], "{theme:?}: Private kept by default");
        // A diagram's lines stand apart from the next diagram's; the lines of Changes do not.
        let boxes = text_boxes(&h);
        let top = |starts: &str| boxes.iter().find(|(t, _)| t.starts_with(starts)).map(|(_, r)| *r).unwrap();
        assert_eq!(top("Sales overview").top() - top("Integration view").bottom(), 12.0, "{theme:?}: diagrams apart");
        assert_eq!(top("Remove the original").top() - top("Reuse the existing").bottom(), 4.0, "{theme:?}: lines together");
        assert!(h.query_by_label("Reuse existing and remove original").is_some(), "{theme:?}: the action says what it does");
        assert!(h.query_by_label("Apply conversion").is_none(), "{theme:?}: never as a harmless apply");
        // The survivor's menu, open with one survivor and so no select, as after an edit that
        // leaves one, closes alone: the review stays.
        h.state_mut().panels.menu = Some(archforge_uml_ui::snapshot::uml_state::menus::CONVERT_SURVIVOR);
        h.run();
        assert_eq!(h.state().panels.menu, None, "{theme:?}: a menu with no select closes");
        assert!(ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the review stays");
        // An explicit Public: a change to the existing import, and what it does onward.
        pick_in_review(&mut h, "final-visibility", 0);
        let shown = painted(&h);
        for said in ["Visibility changes: Private → Public.", "Eligible imported members may be exposed onward."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        assert!(!shown.iter().any(|t| t == "Visibility stays Private."), "{theme:?}: no longer kept");
        // Private again restores the review.
        pick_in_review(&mut h, "final-visibility", 1);
        let shown = painted(&h);
        assert!(
            shown.iter().any(|t| t == "Visibility stays Private.") && !shown.iter().any(|t| t == "Visibility changes: Private → Public."),
            "{theme:?}"
        );
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        // A merge reused takes no final visibility.
        let at = h.state().session.as_ref().unwrap().token();
        let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
        let p = serde_json::json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": revision });
        h.state_mut().session.as_mut().unwrap().execute("uml.package-merge.add", &p).unwrap();
        select_dependency(&mut h, &d);
        let before = untouched(&h);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 1);
        assert!(painted(&h).iter().any(|t| t == "Reuse the existing relationship Sales → Shared."), "{theme:?}: the merge reused");
        assert!(!ids(&h).contains(&format!("{CONVERT}.final-visibility")), "{theme:?}: and no final visibility");
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        h.state_mut().state.language = "de".into();
        h.run();
        let shown = painted(&h);
        for said in ["Bestehende Beziehung prüfen", "Endgültige Sichtbarkeit", "Sichtbarkeit bleibt Privat."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        archforge_ui_egui::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        h.run();
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
    });
}

/// Two imports from Sales to Shared, as a project from before reuse may hold (402-N2), in light and
/// dark: the review asks which one to reuse, nothing chosen for the user, and offers nothing else
/// until one is, Apply saying so; one chosen gives its values, its final visibility and the action
/// that reuses it; another kind drops the choice, as no merge joins them. Nothing is written.
#[test]
fn several_existing_imports_need_one_chosen_before_the_review_offers_anything_else() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, d, [sales, shared]) = survivor_sample(theme);
        super::canvas::edited_by_hand(&mut h, |st| {
            let at = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
            let (sales, shared) = (at(&sales), at(&shared));
            let second = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
            st.push(sales, archforge_uml::namespace::PACKAGE_IMPORT, archforge_mof::Value::Ref(second)).unwrap();
            st.set(second, archforge_uml::package_import::IMPORTED_PACKAGE, archforge_mof::Value::Ref(shared)).unwrap();
            st.set(second, archforge_uml::package_import::VISIBILITY, archforge_mof::Value::Enum(1)).unwrap();
        });
        select_dependency(&mut h, &d);
        let before = untouched(&h);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.survivor")), ["Choose…"], "{theme:?}: nothing chosen for the user");
        assert!(painted(&h).iter().any(|t| t == "Existing relationship"), "{theme:?}: under its label");
        for part in ["values", "final-visibility", "effects", "losses", "appearances", "references", "refusal"] {
            assert!(!ids(&h).contains(&format!("{CONVERT}.{part}")), "{theme:?}: no {part} before a choice");
        }
        assert!(painted(&h).iter().any(|t| t == "Choose the existing relationship to reuse."), "{theme:?}: Apply says why it is off");
        // Two private imports alike read apart by their ids.
        let at = rect_of(&h, &format!("{CONVERT}.survivor")).center();
        click(&mut h, at);
        // A row's own words, whatever it is drawn over.
        let row = |row: usize| lines_in(&h, &format!("{CONVERT}.survivor.{row}")).into_iter().find(|t| t.starts_with("Sales → Shared · Private · "));
        let rows = [row(0), row(1)];
        assert!(rows[0].is_some() && rows[1].is_some() && rows[0] != rows[1], "{theme:?}: {rows:?}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        pick_in_review(&mut h, "survivor", 0);
        for part in ["values", "final-visibility", "effects", "losses"] {
            assert!(ids(&h).contains(&format!("{CONVERT}.{part}")), "{theme:?}: {part} once one is chosen");
        }
        assert!(h.query_by_label("Reuse existing and remove original").is_some(), "{theme:?}");
        // Another import chosen starts from its own visibility again.
        pick_in_review(&mut h, "final-visibility", 0);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.final-visibility")), ["Public"], "{theme:?}");
        pick_in_review(&mut h, "survivor", 1);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.final-visibility")), ["Private"], "{theme:?}: its own");
        // Another kind drops the import chosen: no merge joins them, so nothing is refused.
        pick_in_review(&mut h, "kind", 1);
        assert!(!ids(&h).contains(&format!("{CONVERT}.refusal")) && !ids(&h).contains(&format!("{CONVERT}.survivor")), "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Sales takes in the contents of Shared."), "{theme:?}: a new merge instead");
        assert!(!ids(&h).contains(&format!("{CONVERT}.values")), "{theme:?}: no survivor's values");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        // The selection moved on, and the relationship removed, close it with the survivor's menu.
        pick_in_review(&mut h, "kind", 0);
        let at = rect_of(&h, &format!("{CONVERT}.survivor")).center();
        click(&mut h, at);
        select_dependency(&mut h, &sales);
        assert!(uml_review_closed(&h), "{theme:?}: closed with the selection moved on, and its menu");
        select_dependency(&mut h, &d);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let at = rect_of(&h, &format!("{CONVERT}.survivor")).center();
        click(&mut h, at);
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [d] })).unwrap();
        h.run();
        assert!(uml_review_closed(&h), "{theme:?}: closed with its relationship gone, and its menu");
    });
}

/// Whether the conversion review is closed with no menu open.
fn uml_review_closed(h: &Harness<'static, Shell>) -> bool {
    !ids(h).contains(&format!("{CONVERT}.kind")) && h.state().panels.menu.is_none()
}

/// The review's body scrolls under its header and over its actions (402-N2, the lower-scroll
/// frames), in light and dark: at its foot the last section and what Undo restores are in view and
/// the kind is out of it, while the title, Cancel conversion and the action stay where they were,
/// inside the window, and the action applies from there (402-N3).
#[test]
fn the_conversion_review_body_scrolls_with_its_header_and_actions_in_place() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let title = |h: &Harness<'static, Shell>| text_boxes(h).into_iter().find(|(t, _)| t == "Review existing relationship").map(|(_, r)| r);
        let fixed = |h: &Harness<'static, Shell>| (title(h), rect_of(h, &format!("{CONVERT}.apply")), rect_of(h, &format!("{CONVERT}.cancel")));
        let was = fixed(&h);
        assert!(!ids(&h).contains(&format!("{CONVERT}.references")), "{theme:?}: the last section starts below the fold");
        let at = rect_of(&h, &format!("{CONVERT}.kind")).center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..20 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -120.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run();
        }
        assert!(ids(&h).contains(&format!("{CONVERT}.references")), "{theme:?}: the foot in view");
        let undo = "Undo restores both relationships, their previous values, and every previous line and layout across these diagrams.";
        assert_eq!(lines_in(&h, &format!("{CONVERT}.undo")), [undo], "{theme:?}: what Undo restores, last");
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the kind scrolled out of it");
        assert_eq!(fixed(&h), was, "{theme:?}: the title and the actions stay");
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
        assert!(window.contains_rect(was.1) && window.contains_rect(was.2), "{theme:?}: inside the window");
        // Apply, on and in sight at the foot, applies from there (402-N3).
        press_apply(&mut h);
        assert!(uml_review_closed(&h), "{theme:?}: applied from the foot");
    });
}

/// The control with the keyboard, by its id, the review's part alone for one of the review's;
/// another's egui id where the shell records no control there, such as the veil.
fn review_focus(h: &Harness<'static, Shell>) -> Option<String> {
    let held = h.ctx.memory(|m| m.focused())?;
    let control = h.state().widgets().iter().find(|w| archforge_ui_egui::widgets::egui_id(&w.id) == held).map(|w| w.id.clone());
    let id = control.unwrap_or_else(|| format!("{held:?}"));
    Some(id.strip_prefix(&format!("{CONVERT}.")).map_or_else(|| id.clone(), str::to_string))
}

/// Whether the last frame drew the ring of a control with the keyboard around `r`.
fn ringed(h: &Harness<'static, Shell>, theme: ThemeKind, r: egui::Rect) -> bool {
    let focus = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).focus);
    rect_shapes(h).iter().any(|(at, _, stroke)| *at == r.expand(1.0) && *stroke == focus)
}

/// Presses `k` with `modifiers` and gives the review's control that has the keyboard then.
fn pressed(h: &mut Harness<'static, Shell>, k: egui::Key, modifiers: egui::Modifiers) -> Option<String> {
    key(h, k, modifiers);
    review_focus(h)
}

/// The keyboard stays in the conversion review (402-N4), in light and dark, key by key: Tab goes
/// round its controls as they read, Cancel before Apply, each ringed, back to the kind, and
/// Shift+Tab the other way, never behind it. Enter opens a select, the arrows reach a row, and
/// Enter picks it and nothing else, the select keeping the keyboard; Tab leaves an open select, its
/// menu closed. With no control holding the keyboard and the canvas taking keys, Delete, an arrow,
/// Undo, Redo and History… reach nothing behind it. Escape closes an open menu, then the review,
/// and History… opens again. Nothing is written.
#[test]
fn the_keyboard_stays_in_the_conversion_review_key_by_key() {
    use egui::{Key, Modifiers};
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        // Sales overview open behind, Pricing lookup's line on it selected.
        let overview = named(&h, archforge_diagram::DIAGRAM, "Sales overview");
        archforge_ui_egui::canvas::open(h.state_mut(), overview);
        select_dependency(&mut h, &d);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let before = untouched(&h);
        let ring = |h: &Harness<'static, Shell>, part: &str| ringed(h, theme, rect_of(h, &format!("{CONVERT}.{part}")));
        for part in ["kind", "visibility", "final-visibility", "cancel", "apply", "kind"] {
            assert_eq!(pressed(&mut h, Key::Tab, Modifiers::NONE).as_deref(), Some(part), "{theme:?}: Tab");
            assert!(ring(&h, part), "{theme:?}: {part} ringed");
        }
        for part in ["apply", "cancel", "final-visibility", "visibility", "kind"] {
            assert_eq!(pressed(&mut h, Key::Tab, Modifiers::SHIFT).as_deref(), Some(part), "{theme:?}: Shift+Tab");
            assert!(ring(&h, part), "{theme:?}: {part} ringed");
        }
        // Enter on the visibility opens it; the arrows reach Private, and Enter picks it alone.
        assert_eq!(pressed(&mut h, Key::Tab, Modifiers::NONE).as_deref(), Some("visibility"), "{theme:?}");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert!(h.state().panels.menu.is_some(), "{theme:?}: Enter opens the select");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        assert_eq!(pressed(&mut h, Key::ArrowDown, Modifiers::NONE).as_deref(), Some("visibility"), "{theme:?}: the arrows stay in the menu");
        assert_eq!(pressed(&mut h, Key::Enter, Modifiers::NONE).as_deref(), Some("visibility"), "{theme:?}: the select keeps the keyboard");
        assert_eq!(lines_in(&h, &format!("{CONVERT}.visibility")), ["Private"], "{theme:?}: Enter picked the row reached");
        assert!(h.state().panels.menu.is_none() && ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: and nothing else");
        assert_eq!(untouched(&h), before, "{theme:?}: never Apply");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(pressed(&mut h, Key::Tab, Modifiers::NONE).as_deref(), Some("final-visibility"), "{theme:?}: Tab leaves the open select");
        assert!(h.state().panels.menu.is_none(), "{theme:?}: and its menu closes");
        // Nothing behind takes a key, the canvas holding the keys and no control the keyboard.
        if let Some(held) = h.ctx.memory(|m| m.focused()) {
            h.ctx.memory_mut(|m| m.surrender_focus(held));
        }
        h.state_mut().canvas.focused = true;
        let history = "workspace.header.version.filter".to_string();
        let behind = [(Key::Delete, Modifiers::NONE), (Key::ArrowRight, Modifiers::NONE), (Key::Z, Modifiers::COMMAND)];
        for (k, m) in behind.into_iter().chain([(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT), (Key::H, Modifiers::COMMAND | Modifiers::SHIFT)]) {
            key(&mut h, k, m);
            assert_eq!(untouched(&h), before, "{theme:?}: {m:?} {k:?} reaches nothing behind");
            assert!(ids(&h).contains(&format!("{CONVERT}.kind")) && !ids(&h).contains(&history), "{theme:?}: {m:?} {k:?}");
        }
        // Escape closes the open select's menu first, then the review.
        assert_eq!(pressed(&mut h, Key::Tab, Modifiers::NONE).as_deref(), Some("kind"), "{theme:?}");
        key(&mut h, Key::Enter, Modifiers::NONE);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().panels.menu.is_none() && ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the menu first");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(uml_review_closed(&h), "{theme:?}: then the review");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        key(&mut h, Key::H, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(ids(&h).contains(&history), "{theme:?}: History… opens once it is closed");
    });
}

/// A select whose menu a click opened, which gives it no keyboard (402-N4), in light and dark: Tab
/// goes on to the control after it and Shift+Tab to the one before, round the ends, as from a
/// select holding the keyboard, the menu closed; and Shift+Tab from the kind with its menu opened by
/// Enter goes round to Apply too, never to the menu's rows. Nothing is picked or written.
#[test]
fn tab_from_a_select_a_click_opened_goes_on_from_that_select() {
    use egui::{Key, Modifiers};
    in_both_appearances(|theme| {
        let (mut h, _, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let before = untouched(&h);
        let steps = [
            ("kind", Modifiers::NONE, "visibility"),
            ("visibility", Modifiers::NONE, "final-visibility"),
            ("final-visibility", Modifiers::NONE, "cancel"),
            ("visibility", Modifiers::SHIFT, "kind"),
            ("kind", Modifiers::SHIFT, "apply"),
        ];
        for (opened, modifiers, then) in steps {
            if let Some(held) = h.ctx.memory(|m| m.focused()) {
                h.ctx.memory_mut(|m| m.surrender_focus(held));
            }
            let at = rect_of(&h, &format!("{CONVERT}.{opened}")).center();
            click(&mut h, at);
            assert!(h.state().panels.menu.is_some() && review_focus(&h).is_none(), "{theme:?}: a click opens {opened}, no keyboard given");
            assert_eq!(pressed(&mut h, Key::Tab, modifiers).as_deref(), Some(then), "{theme:?}: {modifiers:?} Tab from {opened}");
            assert!(h.state().panels.menu.is_none(), "{theme:?}: {opened}'s menu closed");
        }
        // The kind's menu opened by Enter, Shift+Tab goes round to Apply too, never to one of its rows.
        assert_eq!(pressed(&mut h, Key::Tab, Modifiers::NONE).as_deref(), Some("kind"), "{theme:?}: Tab from Apply");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert!(h.state().panels.menu.is_some(), "{theme:?}: Enter opens the kind");
        assert_eq!(pressed(&mut h, Key::Tab, Modifiers::SHIFT).as_deref(), Some("apply"), "{theme:?}: Shift+Tab from the open kind");
        assert_eq!(lines_in(&h, &format!("{CONVERT}.visibility")), ["Public"], "{theme:?}: nothing picked");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
    });
}

/// A review needing updating in a window too short for its words and Refresh (402-N4), in light
/// and dark: Refresh starts below the body's foot, and Tab brings it into sight over the footer,
/// ringed, the footer staying where it was.
#[test]
fn tab_brings_refresh_into_sight_in_a_short_window() {
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let rename = serde_json::json!({ "relationship": d, "name": "Price check" });
        h.state_mut().session.as_mut().unwrap().execute("uml.relationship.rename", &rename).unwrap();
        h.set_size(egui::vec2(1024.0, 260.0));
        h.run();
        let foot = |h: &Harness<'static, Shell>| [rect_of(h, &format!("{CONVERT}.unchanged")), rect_of(h, &format!("{CONVERT}.cancel"))];
        let fixed = foot(&h);
        let below = |h: &Harness<'static, Shell>| {
            h.state().widgets().iter().find(|w| w.id == format!("{CONVERT}.refresh")).is_none_or(|w| w.rect[3] > fixed[0].top())
        };
        assert!(below(&h), "{theme:?}: Refresh starts below the body's foot");
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        let held = h.ctx.memory(|m| m.focused());
        assert_eq!(held, Some(archforge_ui_egui::widgets::egui_id(&format!("{CONVERT}.refresh"))), "{theme:?}: Tab reaches Refresh");
        assert!(!below(&h), "{theme:?}: Refresh, with the keyboard, in sight over the footer");
        let refresh = rect_of(&h, &format!("{CONVERT}.refresh"));
        assert!(ringed(&h, theme, refresh), "{theme:?}: Refresh ringed at {refresh:?}");
        assert_eq!(foot(&h), fixed, "{theme:?}: the footer stays");
    });
}

/// The review in a window of 1024 by 768 (402-N4, R12), in light and dark: its title, its footer's
/// words and its actions inside the window, and its body scrolling between them. Scrolled to its
/// foot, Tab brings the kind back into sight under the header and over the footer, and Shift+Tab
/// goes round to Apply; the title and the actions stay where they were.
#[test]
fn the_conversion_review_fits_1024_by_768_and_tab_scrolls_its_body_alone() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = survivor_sample(theme);
        open_review(&mut h);
        h.set_size(egui::vec2(1024.0, 768.0));
        h.run();
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let title = |h: &Harness<'static, Shell>| text_boxes(h).into_iter().find(|(t, _)| t == "Review existing relationship").map(|(_, r)| r);
        let foot = |h: &Harness<'static, Shell>| {
            [rect_of(h, &format!("{CONVERT}.unchanged")), rect_of(h, &format!("{CONVERT}.cancel")), rect_of(h, &format!("{CONVERT}.apply"))]
        };
        let (heading, fixed) = (title(&h).unwrap(), foot(&h));
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 768.0));
        assert!([heading].iter().chain(&fixed).all(|r| window.contains_rect(*r)), "{theme:?}: {heading:?} {fixed:?}");
        assert!(!ids(&h).contains(&format!("{CONVERT}.references")), "{theme:?}: the body goes on below the fold");
        let at = rect_of(&h, &format!("{CONVERT}.kind")).center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..20 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -120.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run();
        }
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the kind scrolled out of sight");
        assert_eq!(pressed(&mut h, egui::Key::Tab, egui::Modifiers::NONE).as_deref(), Some("kind"), "{theme:?}");
        let kind = rect_of(&h, &format!("{CONVERT}.kind"));
        assert!(kind.top() > heading.bottom() && kind.bottom() < fixed[0].top(), "{theme:?}: the kind in sight at {kind:?}");
        assert_eq!((title(&h), foot(&h)), (Some(heading), fixed), "{theme:?}: the header and the footer stay");
        assert_eq!(pressed(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT).as_deref(), Some("apply"), "{theme:?}: round to Apply");
        assert_eq!((title(&h), foot(&h)), (Some(heading), fixed), "{theme:?}: still");
    });
}

/// Presses the review's Apply.
fn press_apply(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, &format!("{CONVERT}.apply")).center();
    click(h, at);
}

/// The element `id`, while the model holds it.
fn held(h: &Harness<'static, Shell>, id: &str) -> Option<archforge_mof::Obj> {
    h.state().session.as_ref().unwrap().doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap())
}

/// Pricing lookup, Sales's dependency on Shared, applied as a public package import from its
/// review (402-N3), in light and dark, Shared described while the review is open, more often than
/// the session keeps previews, edits the preview does not list, which leave the review as it was:
/// the review closes, the new import is selected with the original's
/// line, on the diagram that was open, and a toast names the change; one Undo, from the toast,
/// restores the model exactly, and Redo brings the import back under the same id.
#[test]
fn applying_a_conversion_selects_the_new_import_on_the_original_line_and_one_undo_restores_it() {
    in_both_appearances(|theme| {
        let (mut h, [_, _, sales, shared, _]) = dependency_sample(theme, 420.0);
        let d = owning_path_made(&mut h, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": shared, "name": "Pricing lookup" }));
        let diagram = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" });
        let diagram = owning_path_made(&mut h, "diagram.add", diagram);
        let place = |e: &str, x: i32| serde_json::json!({ "diagram": diagram, "element": e, "x": x, "y": 0 });
        let (from, to) =
            (owning_path_made(&mut h, "diagram.place", place(&sales, 0)), owning_path_made(&mut h, "diagram.place", place(&shared, 400)));
        let line = owning_path_made(&mut h, "diagram.connect", serde_json::json!({ "diagram": diagram, "source": from, "target": to, "element": d }));
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
        select_dependency(&mut h, &d);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        assert!(!ids(&h).contains(&format!("{CONVERT}.undo")), "{theme:?}: what Undo restores is said for a reuse only");
        for n in 0..65 {
            let elsewhere = serde_json::json!({ "element": shared, "text": format!("Shared kinds {n}") });
            h.state_mut().session.as_mut().unwrap().execute("element.describe", &elsewhere).unwrap();
            h.step();
        }
        assert!(!ids(&h).contains(&format!("{CONVERT}.apply-refusal")), "{theme:?}: an edit the preview does not list changes nothing");
        let before = rows_now(&h);
        press_apply(&mut h);
        assert!(uml_review_closed(&h), "{theme:?}: applied, the review closes");
        let (st, view) = (h.state().session.as_ref().unwrap().doc(), h.state().session.as_ref().unwrap().view());
        let [import] = view.selection[..] else { panic!("{theme:?}: one result selected: {:?}", view.selection) };
        let result = st.uuid(import).unwrap().to_string();
        assert_eq!(st.class_of(import).unwrap(), archforge_uml::PACKAGE_IMPORT, "{theme:?}: a new import");
        assert_eq!(archforge_uml::package_relationships::visibility_of(st, import), Some(archforge_uml::VisibilityKind::Public), "{theme:?}");
        assert!(held(&h, &d).is_none(), "{theme:?}: the dependency retired");
        let edge = held(&h, &line).unwrap();
        assert_eq!(st.get(edge, archforge_diagram::edge::ELEMENT).unwrap(), archforge_mof::Value::Ref(import), "{theme:?}: on its line");
        assert_eq!(h.state().canvas.active, archforge_mof::Uuid::parse(&diagram), "{theme:?}: the diagram stays");
        let toast = "Changed Pricing lookup: Dependency → Package import.";
        assert!(painted(&h).iter().any(|t| t == toast), "{theme:?}: the toast says it");
        assert_eq!(lines_in(&h, "workspace.properties.package-import.visibility").last().map(String::as_str), Some("Public"), "{theme:?}");
        // One Undo restores the model exactly; Redo the import, under its id.
        let at = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, at);
        assert_eq!(rows_now(&h).as_ref(), before.as_ref(), "{theme:?}: one Undo restores it all");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert!(held(&h, &result).is_some() && held(&h, &d).is_none(), "{theme:?}: Redo applies it again");
    });
}

/// Pricing lookup applied as an import with Sales's private import of Shared reused in its place,
/// its final visibility Public (402-N3, R10), in light and dark: applied, the review closes, the
/// import keeps its id, takes Public and is selected, the dependency is retired and the toast names
/// both; one Undo restores both relationships and the import's Private exactly, and Redo the
/// outcome.
#[test]
fn applying_a_conversion_that_reuses_an_import_selects_it_and_one_undo_restores_both() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        pick_in_review(&mut h, "final-visibility", 0);
        assert!(h.query_by_label("Reuse existing and remove original").is_some(), "{theme:?}");
        let before = rows_now(&h);
        press_apply(&mut h);
        assert!(uml_review_closed(&h), "{theme:?}: applied, the review closes");
        let st = h.state().session.as_ref().unwrap().doc();
        let [import] = h.state().session.as_ref().unwrap().view().selection[..] else { panic!("{theme:?}: one result selected") };
        assert_eq!(st.class_of(import).unwrap(), archforge_uml::PACKAGE_IMPORT, "{theme:?}: the import reused");
        assert_eq!(archforge_uml::package_relationships::visibility_of(st, import), Some(archforge_uml::VisibilityKind::Public), "{theme:?}");
        assert!(held(&h, &d).is_none(), "{theme:?}: the dependency retired");
        let toast = "Reused the existing relationship Sales → Shared. Removed Pricing lookup.";
        assert!(painted(&h).iter().any(|t| t == toast), "{theme:?}: the toast says it");
        let after = rows_now(&h);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(rows_now(&h).as_ref(), before.as_ref(), "{theme:?}: one Undo restores both, and the import's Private");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert_eq!(rows_now(&h).as_ref(), after.as_ref(), "{theme:?}: Redo the outcome");
    });
}

/// Whether the review's Apply is drawn on, filled, in `theme`.
fn apply_on(h: &Harness<'static, Shell>, theme: ThemeKind) -> bool {
    let (apply, live) = (rect_of(h, &format!("{CONVERT}.apply")), archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent_fill);
    rect_shapes(h).iter().any(|(r, fill, _)| *r == apply && *fill == egui::Color32::from(live))
}

/// Whether every text of `said` is painted, said with what is.
fn all_painted(h: &Harness<'static, Shell>, said: &[&str]) -> Result<(), String> {
    let shown = painted(h);
    said.iter().find(|s| !shown.iter().any(|t| t == *s)).map_or(Ok(()), |s| Err(format!("{s} not in {shown:?}")))
}

/// Sales's public import of Shared changes kind from its Properties (402-N5), in light and dark:
/// Change kind under its packages opens the same review, the kind and no Visibility to choose; as a
/// merge, what the merge rules find, the two CurrencyConverters' rates unlike, is listed and Apply
/// stays on; as a dependency, the dependency's
/// sentence, what the import stops doing, its availability and, public, its passing on, and its
/// Visibility removed, none of it written. Applied, the review closes, the dependency is selected
/// and the toast names the change; one Undo restores the import exactly.
#[test]
fn an_import_changes_kind_to_a_dependency_from_its_properties_and_one_undo_restores_it() {
    in_both_appearances(|theme| {
        let (mut h, [import, _, own]) = import_sample(theme, 420.0, "en");
        // A rate in each CurrencyConverter, static in Sales's alone, which breaks a merge rule.
        let theirs = {
            let st = h.state().session.as_ref().unwrap().doc();
            let other = |o: &archforge_mof::Obj| archforge_core::name_of(st, *o) == "CurrencyConverter" && st.uuid(*o).unwrap().to_string() != own;
            st.uuid(st.alive().find(other).unwrap()).unwrap().to_string()
        };
        for (class, is_static) in [(own, true), (theirs, false)] {
            let rate = serde_json::json!({ "class": class, "name": "rate", "type": "Integer", "static": is_static });
            owning_path_made(&mut h, "uml.attribute.add", rate);
        }
        select_dependency(&mut h, &import);
        let before = untouched(&h);
        let at = rect_of(&h, &import_part("change-kind")).center();
        click(&mut h, at);
        assert!(ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the review opens");
        all_painted(&h, &["Change relationship kind", "Package import", "Importing package", "Imported package"]).unwrap();
        let lost = [
            "The members of Shared are no longer available in Sales through this import.",
            "Sales no longer passes the members of Shared on through this import to the packages that import it.",
            "Visibility: Public",
        ];
        // A merge: what its rules find, Apply on all the same.
        pick_in_review(&mut h, "kind", 1);
        all_painted(&h, &["Package import → Package merge", "Receiving package", "Merged package", "Sales takes in the contents of Shared."])
            .unwrap();
        all_painted(&h, &lost).unwrap();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t.starts_with("Violations: ")), "{theme:?}: the merge rules' findings listed: {shown:?}");
        assert!(apply_on(&h, theme), "{theme:?}: a merge rule never blocks the conversion");
        assert!(!ids(&h).contains(&format!("{CONVERT}.visibility")), "{theme:?}: no visibility for a merge");
        // A dependency.
        pick_in_review(&mut h, "kind", 0);
        all_painted(&h, &["Package import → Dependency", "Client", "Supplier", "Sales depends on Shared."]).unwrap();
        all_painted(&h, &lost).unwrap();
        assert!(!ids(&h).contains(&format!("{CONVERT}.visibility")), "{theme:?}: no visibility for a dependency");
        assert!(apply_on(&h, theme), "{theme:?}: Apply on");
        assert_eq!(untouched(&h), before, "{theme:?}: choosing writes nothing");
        let rows = rows_now(&h);
        press_apply(&mut h);
        assert!(uml_review_closed(&h), "{theme:?}: applied, the review closes");
        let st = h.state().session.as_ref().unwrap().doc();
        let [d] = h.state().session.as_ref().unwrap().view().selection[..] else { panic!("{theme:?}: one result selected") };
        assert_eq!(st.class_of(d).unwrap(), archforge_uml::DEPENDENCY, "{theme:?}: a new dependency");
        assert!(held(&h, &import).is_none(), "{theme:?}: the import retired");
        all_painted(&h, &["Changed Sales → Shared: Package import → Dependency."]).unwrap();
        assert!(ids(&h).contains(&archforge_uml_ui::snapshot::uml_convert::OPEN_ID.to_string()), "{theme:?}: its Properties shown");
        let at = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, at);
        assert_eq!(rows_now(&h).as_ref(), rows.as_ref(), "{theme:?}: one Undo restores the import");
    });
}

/// Sales's merge of Shared changes kind from its Properties (402-N5), in light and dark: Change
/// kind under its packages opens the same review; as a dependency, no Visibility, and what the
/// merge stops doing, no member deleted, and nothing removed; as an import, the Visibility asked
/// for, never assumed, Apply off until it is chosen; German says it in its words. Applied, the
/// review closes, the private import is selected and the toast names the change; one Undo restores
/// the merge exactly.
#[test]
fn a_merge_changes_kind_to_an_import_from_its_properties_with_its_visibility_chosen() {
    in_both_appearances(|theme| {
        let (mut h, [merge, ..]) = merge_sample(theme, 420.0, "en", "Integer");
        let before = untouched(&h);
        let at = rect_of(&h, &merge_part("change-kind")).center();
        click(&mut h, at);
        assert!(ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: the review opens");
        all_painted(&h, &["Package merge", "Receiving package", "Merged package"]).unwrap();
        let lost = "Sales no longer takes in the contents of Shared through this merge; no member of either package is deleted.";
        pick_in_review(&mut h, "kind", 0);
        all_painted(&h, &["Package merge → Dependency", "Sales depends on Shared.", lost, "Nothing is removed."]).unwrap();
        assert!(!ids(&h).contains(&format!("{CONVERT}.visibility")), "{theme:?}: no visibility for a dependency");
        pick_in_review(&mut h, "kind", 1);
        all_painted(&h, &["Package merge → Package import", "Importing package", "Imported package"]).unwrap();
        assert!(ids(&h).contains(&format!("{CONVERT}.visibility")), "{theme:?}: an import's visibility asked for");
        assert!(ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}: never assumed");
        assert!(!apply_on(&h, theme), "{theme:?}: Apply off until it is chosen");
        pick_in_review(&mut h, "visibility", 1);
        all_painted(&h, &["The members of Shared become available in Sales.", lost, "Nothing is removed."]).unwrap();
        assert!(apply_on(&h, theme), "{theme:?}: Apply on");
        h.state_mut().state.language = "de".into();
        h.run();
        let german = "Sales übernimmt den Inhalt von Shared über diese Verschmelzung nicht mehr; kein Element der beiden Pakete wird gelöscht.";
        all_painted(&h, &["Art der Beziehung ändern", german]).unwrap();
        archforge_ui_egui::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        h.run();
        assert_eq!(untouched(&h), before, "{theme:?}: choosing writes nothing");
        let rows = rows_now(&h);
        press_apply(&mut h);
        assert!(uml_review_closed(&h), "{theme:?}: applied, the review closes");
        let st = h.state().session.as_ref().unwrap().doc();
        let [import] = h.state().session.as_ref().unwrap().view().selection[..] else { panic!("{theme:?}: one result selected") };
        assert_eq!(st.class_of(import).unwrap(), archforge_uml::PACKAGE_IMPORT, "{theme:?}: a new import");
        assert_eq!(archforge_uml::package_relationships::visibility_of(st, import), Some(archforge_uml::VisibilityKind::Private), "{theme:?}");
        assert!(held(&h, &merge).is_none(), "{theme:?}: the merge retired");
        all_painted(&h, &["Changed Sales → Shared: Package merge → Package import."]).unwrap();
        let at = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, at);
        assert_eq!(rows_now(&h).as_ref(), rows.as_ref(), "{theme:?}: one Undo restores the merge");
    });
}

/// Pricing lookup renamed by an agent while its review is open (402-N3, R9), in light and dark:
/// on that revision the review needs updating at once, said in place of the body, never the read
/// preview beside the live model, with Refresh conversion review, Apply off and nothing written,
/// and so it stays until Refresh, the rename undone too; German says it in its words. Refresh reads the preview again, the kind, visibility and final
/// visibility chosen kept, and Apply then applies it.
#[test]
fn an_edit_while_the_review_is_open_is_refreshed_before_applying_and_the_choices_stay() {
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        pick_in_review(&mut h, "final-visibility", 0);
        let rename = serde_json::json!({ "relationship": d, "name": "Price check" });
        h.state_mut().session.as_mut().unwrap().execute("uml.relationship.rename", &rename).unwrap();
        h.step();
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Review needs updating", STALE], "{theme:?}: on the first frame");
        assert!(!painted(&h).iter().any(|t| t.starts_with("Name: ")), "{theme:?}: neither name");
        let before = untouched(&h);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.unchanged")), ["No changes have been made."], "{theme:?}");
        assert!(!ids(&h).contains(&format!("{CONVERT}.kind")), "{theme:?}: in place of the body");
        let apply = rect_of(&h, &format!("{CONVERT}.apply"));
        let faded = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent_fill.gamma_multiply(0.45));
        assert!(rect_shapes(&h).iter().any(|(r, fill, _)| *r == apply && *fill == faded), "{theme:?}: Apply off");
        press_apply(&mut h);
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written, nothing retried");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(
            lines_in(&h, &format!("{CONVERT}.apply-refusal")).first().map(String::as_str),
            Some("Review needs updating"),
            "{theme:?}: until Refresh"
        );
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.state_mut().state.language = "de".into();
        h.run();
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")).first().map(String::as_str), Some("Prüfung muss aktualisiert werden"));
        archforge_ui_egui::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        h.run();
        let at = rect_of(&h, &format!("{CONVERT}.refresh")).center();
        click(&mut h, at);
        let shown = painted(&h);
        for said in ["Name: Price check", "Visibility changes: Private → Public."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said} in {shown:?}");
        }
        assert_eq!(lines_in(&h, &format!("{CONVERT}.kind")).last().map(String::as_str), Some("Package import"), "{theme:?}: kept");
        assert_eq!(lines_in(&h, &format!("{CONVERT}.final-visibility")), ["Public"], "{theme:?}: kept");
        press_apply(&mut h);
        assert!(uml_review_closed(&h) && held(&h, &d).is_none(), "{theme:?}: then applied");
    });
}

/// Apply refused for a reason no fresh preview answers, the model read only (402-N3), in light and
/// dark: said in its words in place of the body, Apply off and no Refresh, nothing written. Made
/// writable again, the review reads its preview again on the first frame: renamed meanwhile, it
/// needs updating; else the refusal goes, the choices kept and Apply on, never Refresh. And a
/// review applied, undone and pressed again with the token it applied is refused as applied
/// already, with Refresh, nothing applied twice, and so it stays across an edit until Refresh;
/// refreshed, it applies once more.
#[test]
fn a_refused_apply_keeps_the_choices_and_a_replayed_one_is_refused_as_applied_already() {
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let draft = uml_of(h.state()).convert.clone().unwrap();
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        let before = untouched(&h);
        press_apply(&mut h);
        let words = "The model cannot be changed at the moment; nothing was changed.";
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Conversion cannot be applied", words], "{theme:?}");
        assert!(!ids(&h).contains(&format!("{CONVERT}.refresh")), "{theme:?}: no Refresh");
        let tip = hovered(&mut h, &format!("{CONVERT}.apply"));
        assert_eq!(tip.iter().filter(|t| *t == words).count(), 2, "{theme:?}: Apply's tooltip says why it is off, beside the body");
        press_apply(&mut h);
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        let review = uml_of(h.state()).convert.clone().unwrap();
        assert_eq!((review.target, review.visibility, review.survivor), (draft.target, draft.visibility, draft.survivor), "{theme:?}: kept");
        // Writable again and renamed in the meantime: read again, it needs updating.
        let s = h.state_mut().session.as_mut().unwrap();
        s.set_read_only(false).unwrap();
        s.execute("uml.relationship.rename", &serde_json::json!({ "relationship": d, "name": "Price check" })).unwrap();
        h.step();
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Review needs updating", STALE], "{theme:?}: read again");
        h.run();
        let at = rect_of(&h, &format!("{CONVERT}.refresh")).center();
        click(&mut h, at);
        // Read only again, refused again, then writable with nothing else changed: Apply on again.
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        press_apply(&mut h);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Conversion cannot be applied", words], "{theme:?}: again");
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        h.step();
        assert!(!ids(&h).contains(&format!("{CONVERT}.apply-refusal")), "{theme:?}: gone on the first frame");
        h.run();
        for part in ["apply-refusal", "refresh"] {
            assert!(!ids(&h).contains(&format!("{CONVERT}.{part}")), "{theme:?}: no {part} once writable");
        }
        assert_eq!(lines_in(&h, &format!("{CONVERT}.kind")).last().map(String::as_str), Some("Package import"), "{theme:?}: kept");
        let apply = rect_of(&h, &format!("{CONVERT}.apply"));
        let faded = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent_fill.gamma_multiply(0.45));
        assert!(!rect_shapes(&h).iter().any(|(r, fill, _)| *r == apply && *fill == faded), "{theme:?}: Apply on");
        // Applied, undone, and the review as it was before applying pressed again: its token is spent.
        let draft = uml_of(h.state()).convert.clone().unwrap();
        press_apply(&mut h);
        assert!(held(&h, &d).is_none(), "{theme:?}: applied");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        select_dependency(&mut h, &d);
        uml_of_mut(h.state_mut()).convert = Some(draft.clone());
        h.run();
        let before = untouched(&h);
        press_apply(&mut h);
        let spent =
            "This conversion has been applied already, so it is not applied again. Review it again to convert once more; nothing was changed.";
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Review needs updating", spent], "{theme:?}");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing applied twice");
        let elsewhere = serde_json::json!({ "element": d, "text": "Looked up hourly" });
        h.state_mut().session.as_mut().unwrap().execute("element.describe", &elsewhere).unwrap();
        h.run();
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")), ["Review needs updating", spent], "{theme:?}: until Refresh");
        let at = rect_of(&h, &format!("{CONVERT}.refresh")).center();
        click(&mut h, at);
        press_apply(&mut h);
        assert!(uml_review_closed(&h) && held(&h, &d).is_none(), "{theme:?}: refreshed, applied once more");
    });
}

/// A commit check for the test alone: it keeps no change that leaves a package called Frozen in the
/// model.
fn frozen_keeps_nothing(st: &archforge_mof::Store, _: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    let frozen = st.alive().any(|o| st.class_of(o) == Ok(archforge_uml::PACKAGE) && archforge_core::name_of(st, o) == "Frozen");
    if frozen { Err(archforge_engine::CommandError::new("Frozen keeps every change out")) } else { Ok(()) }
}

/// Apply refused by the model's own commit check, which keeps nothing while the package Frozen is
/// in the model (402-N3), in light and dark: said under Conversion cannot be applied, with no
/// Refresh. Frozen removed by an agent, a change of the model, the review reads its preview again
/// on the first frame: the refusal goes, the choices kept and Apply on, and Apply applies.
#[test]
fn a_refusal_a_change_of_the_model_clears_goes_and_the_review_is_read_again() {
    in_both_appearances(|theme| {
        let (mut h, d, _) = survivor_sample(theme);
        let frozen = h.state_mut().session.as_mut().unwrap().execute("uml.package.add", &serde_json::json!({ "name": "Frozen" })).unwrap();
        let frozen = frozen.value["id"].as_str().unwrap().to_string();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let old = h.state_mut().session.take().unwrap();
        let rows = archforge_mof::rows::snapshot(old.doc(), &tables, &junctions).unwrap();
        let mut n = 0u64;
        let mint = move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_690_000_000, r)
        };
        let st = archforge_mof::rows::restore_into_empty(archforge_notations::NOTATIONS.store(Box::new(mint)).unwrap(), &rows, &tables, &junctions)
            .unwrap();
        let checked = archforge_notations::NOTATIONS.registry_checked(frozen_keeps_nothing).unwrap();
        let view = old.view().clone();
        h.state_mut().session = Some(archforge_engine::Session::with_view(checked, st, old.counter(), archforge_engine::Options::default(), view));
        select_dependency(&mut h, &d);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        let before = untouched(&h);
        press_apply(&mut h);
        assert_eq!(lines_in(&h, &format!("{CONVERT}.apply-refusal")).first().map(String::as_str), Some("Conversion cannot be applied"), "{theme:?}");
        assert!(!ids(&h).contains(&format!("{CONVERT}.refresh")), "{theme:?}: no Refresh");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [frozen] })).unwrap();
        h.step();
        assert!(!ids(&h).contains(&format!("{CONVERT}.apply-refusal")), "{theme:?}: gone on the first frame");
        h.run();
        assert!(!ids(&h).contains(&format!("{CONVERT}.refresh")), "{theme:?}: never Refresh");
        assert_eq!(lines_in(&h, &format!("{CONVERT}.kind")).last().map(String::as_str), Some("Package import"), "{theme:?}: kept");
        press_apply(&mut h);
        assert!(uml_review_closed(&h) && held(&h, &d).is_none(), "{theme:?}: applied");
    });
}

/// Picks, in the review's survivor select, the row that names `id`.
fn pick_survivor(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, &format!("{CONVERT}.survivor")).center();
    click(h, at);
    let row = (0..8).find(|row| lines_in(h, &format!("{CONVERT}.survivor.{row}")).iter().any(|t| t.ends_with(id))).unwrap();
    let at = rect_of(h, &format!("{CONVERT}.survivor.{row}")).center();
    click(h, at);
    h.run();
}

/// [`survivor_sample`] with `more` private imports from Sales to Shared beside its own, as a project
/// from before reuse may hold: the harness, the dependency, and the imports' ids.
fn several_imports(theme: ThemeKind, more: usize) -> (Harness<'static, Shell>, String, Vec<String>) {
    let (mut h, d, [sales, shared]) = survivor_sample(theme);
    let mut made = Vec::new();
    super::canvas::edited_by_hand(&mut h, |st| {
        let at = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
        let (sales, shared) = (at(&sales), at(&shared));
        for _ in 0..more {
            let i = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
            st.push(sales, archforge_uml::namespace::PACKAGE_IMPORT, archforge_mof::Value::Ref(i)).unwrap();
            st.set(i, archforge_uml::package_import::IMPORTED_PACKAGE, archforge_mof::Value::Ref(shared)).unwrap();
            st.set(i, archforge_uml::package_import::VISIBILITY, archforge_mof::Value::Enum(1)).unwrap();
            made.push(st.uuid(i).unwrap().to_string());
        }
    });
    select_dependency(&mut h, &d);
    (h, d, made)
}

/// The words the review gives when the relationship chosen to reuse changed under it.
const CHOSEN_CHANGED: &str = "The relationship chosen to reuse is gone or no longer joins these ends; the review now shows those that do.";

/// The words of a review whose preview the model changed since it was read.
const STALE: &str = "The model has changed since this conversion was reviewed. Review it again before applying it; nothing was changed.";

/// Checks, on the first frame after an edit, that the review needs updating (402-N3), Apply
/// pressed writing nothing; then presses Refresh.
fn stale_then_refreshed(h: &mut Harness<'static, Shell>) {
    h.step();
    assert_eq!(lines_in(h, &format!("{CONVERT}.apply-refusal")), ["Review needs updating", STALE], "on the first frame");
    let before = untouched(h);
    press_apply(h);
    assert_eq!(untouched(h), before, "Apply off writes nothing");
    let at = rect_of(h, &format!("{CONVERT}.refresh")).center();
    click(h, at);
    assert!(!ids(h).contains(&format!("{CONVERT}.apply-refusal")), "refreshed");
}

/// A survivor chosen among three, removed while the review is open (402-N2), in light and dark:
/// the review needs updating at once and Refresh reads it again (402-N3); then it drops the
/// survivor and the final visibility chosen for it, says so, and asks again among the two left,
/// nothing chosen for the user and nothing refused; Undo brings it back among the choices, still
/// unchosen; chosen again and removed again by Redo, the choice is asked again. The review writes
/// nothing.
#[test]
fn a_survivor_removed_while_the_review_is_open_is_asked_for_again() {
    in_both_appearances(|theme| {
        let (mut h, _, imports) = several_imports(theme, 2);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        pick_survivor(&mut h, &imports[0]);
        pick_in_review(&mut h, "final-visibility", 0);
        let asked_again = |h: &mut Harness<'static, Shell>, rows: usize| {
            let before = untouched(h);
            h.run();
            assert_eq!(lines_in(h, &format!("{CONVERT}.survivor")), ["Choose…"], "{theme:?}: nothing chosen for the user");
            assert!(painted(h).iter().any(|t| t == CHOSEN_CHANGED), "{theme:?}: said");
            for part in ["refusal", "values", "final-visibility", "effects"] {
                assert!(!ids(h).contains(&format!("{CONVERT}.{part}")), "{theme:?}: no {part}");
            }
            let at = rect_of(h, &format!("{CONVERT}.survivor")).center();
            click(h, at);
            assert!(
                ids(h).contains(&format!("{CONVERT}.survivor.{}", rows - 1)) && !ids(h).contains(&format!("{CONVERT}.survivor.{rows}")),
                "{theme:?}: {rows} offered"
            );
            key(h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!(untouched(h), before, "{theme:?}: the review writes nothing");
        };
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [imports[0]] })).unwrap();
        stale_then_refreshed(&mut h);
        asked_again(&mut h, 2);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        asked_again(&mut h, 3);
        pick_survivor(&mut h, &imports[0]);
        assert!(!painted(&h).iter().any(|t| t == CHOSEN_CHANGED), "{theme:?}: a choice clears the words");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        stale_then_refreshed(&mut h);
        asked_again(&mut h, 2);
    });
}

/// A survivor chosen between two, removed while the review is open (402-N2), in light and dark:
/// the review needs updating at once, and refreshed (402-N3), the one left is the survivor, as the
/// preview offers it, its values and final visibility its own, and the review says the choice
/// changed. That one removed too after a final visibility was chosen for it, the review needs
/// updating, as Apply of its token is refused as ReviewRequired; refreshed, it makes a new import.
/// The review writes nothing.
#[test]
fn a_survivor_removed_leaving_one_shows_that_one() {
    in_both_appearances(|theme| {
        let (mut h, d, imports) = several_imports(theme, 1);
        open_review(&mut h);
        pick_in_review(&mut h, "kind", 0);
        pick_in_review(&mut h, "visibility", 0);
        pick_survivor(&mut h, &imports[0]);
        pick_in_review(&mut h, "final-visibility", 0);
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [imports[0]] })).unwrap();
        let before = untouched(&h);
        stale_then_refreshed(&mut h);
        let shown = painted(&h);
        for said in [CHOSEN_CHANGED, "Sales → Shared · Private", "Visibility stays Private."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said:?} in {shown:?}");
        }
        assert_eq!(lines_in(&h, &format!("{CONVERT}.final-visibility")), ["Private"], "{theme:?}: its own");
        assert!(!ids(&h).contains(&format!("{CONVERT}.refusal")), "{theme:?}: nothing refused");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
        // A final visibility chosen for the only one, then that one removed too: a new import.
        pick_in_review(&mut h, "final-visibility", 0);
        assert!(!painted(&h).iter().any(|t| t == CHOSEN_CHANGED), "{theme:?}: a choice clears the words");
        let left: Vec<String> = {
            let st = h.state().session.as_ref().unwrap().doc();
            let (sales, shared) = archforge_uml::figures::ends(st, st.by_uuid(archforge_mof::Uuid::parse(&d).unwrap()).unwrap()).unwrap();
            let left = archforge_uml::matches::existing_matches(st, archforge_uml::matches::Kind::PackageImport, sales, shared);
            left.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect()
        };
        let params = serde_json::json!({ "relationship": d, "target_kind": "package_import", "visibility": "public", "final_visibility": "public" });
        let token = h.state_mut().session.as_mut().unwrap().execute("uml.relationship.convert.preview", &params).unwrap().value["token"].clone();
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": left })).unwrap();
        let before = untouched(&h);
        let mut applied = params.clone();
        applied["token"] = token;
        let Err(archforge_engine::EngineError::Failed { error, .. }) =
            h.state_mut().session.as_mut().unwrap().execute("uml.relationship.convert.apply", &applied)
        else {
            panic!("{theme:?}: refused")
        };
        assert_eq!((error.key.as_deref(), error.reason), (Some("token"), Some(archforge_engine::Reason::ReviewRequired)), "{theme:?}");
        stale_then_refreshed(&mut h);
        let shown = painted(&h);
        for said in [CHOSEN_CHANGED, "The members of Shared become available in Sales."] {
            assert!(shown.iter().any(|t| t == said), "{theme:?}: {said:?} in {shown:?}");
        }
        assert!(!ids(&h).contains(&format!("{CONVERT}.refusal")) && !ids(&h).contains(&format!("{CONVERT}.final-visibility")), "{theme:?}");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing written");
    });
}
