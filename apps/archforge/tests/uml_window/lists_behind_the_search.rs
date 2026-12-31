use super::links::{associate, draw, family, with_tom};
use super::toolbars::press;
use super::use_case_contexts::{run, select, tap, typed};
use super::*;
use archforge_shell_api::state::Panel;
use archforge_uml_ui::snapshot::uml_stereotypes;
use egui::{Event, Key, Modifiers};
use serde_json::json;

type Window = Harness<'static, Shell>;

const STEREOTYPES: &str = "the stereotypes";
const LISTS: [&str; 5] = ["Owner", "an object's Package", "a link's end", "a slot's object", STEREOTYPES];

fn opened(list: &str) -> (Window, String) {
    let (mut h, mut ids) = family(ThemeKind::Light);
    with_tom(&mut h, &mut ids);
    run(&mut h, "uml.package.add", json!({ "name": "Tom", "parent": ids["package"] }));
    h.state_mut().state.show_panel(Panel::Properties);
    let field = match list {
        "Owner" => {
            let actor = run(&mut h, "uml.actor.add", json!({ "package": ids["package"], "name": "Member" }));
            select(&mut h, &[&actor]);
            "workspace.properties.actor.owner".to_string()
        }
        "an object's Package" => {
            select(&mut h, &[&ids["don"]]);
            "workspace.properties.object.package".to_string()
        }
        "a link's end" => {
            associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
            draw(&mut h, &ids, "card:don", "card:jim");
            "workspace.properties.link.end.1".to_string()
        }
        "a slot's object" => {
            let friend = run(&mut h, "uml.attribute.add", json!({ "class": ids["Person"], "name": "friend", "type": ids["Person"] }));
            select(&mut h, &[&ids["don"]]);
            format!("workspace.properties.slot.{friend}.value.0")
        }
        _ => {
            let profile = run(&mut h, "uml.profile.add", json!({ "name": "Marks" }));
            for name in ["Don", "Tom"] {
                run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": name, "extends": ["Class"] }));
            }
            archforge_ui_egui::testing::run(h.state_mut(), "uml.profile.apply", json!({ "package": ids["package"], "profile": profile })).unwrap();
            select(&mut h, &[&ids["Person"]]);
            uml_stereotypes::ADD_ID.to_string()
        }
    };
    h.run();
    press(&mut h, &field);
    (h, field)
}

fn narrowed(h: &Window) -> Option<String> {
    painted(h).into_iter().find(|t| t.starts_with("Filter: "))
}

fn as_opened(h: &Window) -> (bool, Option<String>, Option<(String, usize)>) {
    (h.state().panels.menu.is_some(), narrowed(h), h.state().panels.menu_reached.clone())
}

#[test]
fn what_is_typed_over_an_open_list_stays_out_of_it() {
    let overs: [(&str, fn(&mut Window), fn(&Window) -> bool); 4] = [
        ("the search", |h| key(h, Key::K, Modifiers::COMMAND), |h| h.state().home_search.open),
        ("the version list", |h| key(h, Key::H, Modifiers::COMMAND | Modifiers::SHIFT), |h| has_id(h, "workspace.header.version.filter")),
        ("Settings", |h| key(h, Key::Comma, Modifiers::COMMAND), |h| h.state().settings.is_some()),
        (
            "New diagram",
            |h| archforge_ui_egui::testing::open_new_diagram(h.state_mut(), archforge_uml::STRUCTURE_DIAGRAM),
            |h| h.state().diagrams.new.is_some(),
        ),
    ];
    for (over, opens, shows) in overs {
        for list in LISTS {
            let at = format!("{over} over {list}");
            let (mut h, field) = opened(list);
            let (was, rows) = (as_opened(&h), rows_now(&h));
            assert!(was.0 && was.1.is_none(), "{at}: {was:?}");
            let listens_at = h.output().platform_output.ime.unwrap().rect;
            opens(&mut h);
            h.run();
            typed(&mut h, "tom");
            assert!(shows(&h), "{at}");
            assert_eq!(as_opened(&h), was, "{at}: typed");
            if over == "the search" {
                assert_eq!(h.state().home_search.query, "tom", "{at}");
                assert_ne!(h.output().platform_output.ime.unwrap().rect, listens_at, "{at}: the input method is at the search");
            }
            for pressed in [Key::Backspace, Key::Space, Key::Tab, Key::ArrowDown] {
                tap(&mut h, pressed);
                assert_eq!(as_opened(&h), was, "{at}: {pressed:?}");
            }
            let escape = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
            h.input_mut().events.extend([Event::Text("s".into()), escape]);
            h.run();
            assert!(!shows(&h), "{at}: Escape closes it alone");
            assert_eq!(as_opened(&h), was, "{at}: Escape");
            if list != STEREOTYPES {
                tap(&mut h, Key::Enter);
                assert_eq!(*rows_now(&h), *rows, "{at}: Enter picks nothing new");
            }
            if h.state().panels.menu.is_none() {
                assert!(was.2.is_some(), "{at}: Enter closes a list only on the row it opened on");
                press(&mut h, &field);
            }
            typed(&mut h, "tom");
            assert_eq!(narrowed(&h).as_deref(), Some("Filter: tom"), "{at}: the list takes what is typed again");
            tap(&mut h, Key::Enter);
            assert!(h.state().panels.menu.is_none() && *rows_now(&h) != *rows, "{at}: Enter picks the first that matches");
        }
    }
}
