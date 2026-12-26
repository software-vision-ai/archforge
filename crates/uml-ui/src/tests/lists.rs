//! The row the arrow keys reach in a list of UML's Properties, and what Enter does with it: in the lists
//! of the shared menu and in those UML draws itself (AR-992).

use std::collections::BTreeMap;

use archforge_mof::Uuid;
use archforge_shell_api::testing::TestContext;
use archforge_shell_api::widgets::egui_id;
use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};

use super::slots::{Panel, press};
use super::{Appearance, context, ids, key, properties, run, select, uml};
use crate::{uml_nesting, uml_profiles};

type Made = BTreeMap<&'static str, String>;

const KIND: &str = "workspace.properties.class.templateParameter.0.kind";

/// A list of Properties: the element of [`shop`] it is for, the control it hangs from, how many presses of
/// Down reach a row that changes something, and what the model or the editor has that Enter there changes.
struct List {
    of: &'static str,
    control: &'static str,
    downs: usize,
    has: fn(&TestContext, &str) -> String,
}

/// The Package and the Classifiers of an object, the Owner of a class, the profiles a package applies, the
/// metaclasses a stereotype extends, the Kind of a template parameter and the stereotypes a class takes.
const LISTS: [List; 7] = [
    List { of: "lamp", control: "workspace.properties.object.package", downs: 3, has: holder },
    List {
        of: "lamp",
        control: "workspace.properties.object.classifiers.add",
        downs: 1,
        has: |tc, id| {
            let st = tc.session.as_ref().unwrap().doc();
            archforge_uml::objects::classifiers_of(st, st.by_uuid(Uuid::parse(id).unwrap()).unwrap()).len().to_string()
        },
    },
    List { of: "Desk", control: uml_nesting::OWNER_ID, downs: 3, has: holder },
    List {
        of: "Shop",
        control: uml_profiles::APPLIED_ADD_ID,
        downs: 1,
        has: |tc, id| {
            let st = tc.session.as_ref().unwrap().doc();
            archforge_uml::profiles::applied(st, st.by_uuid(Uuid::parse(id).unwrap()).unwrap()).len().to_string()
        },
    },
    List {
        of: "Entity",
        control: uml_profiles::EXTENDS_ADD_ID,
        downs: 1,
        has: |tc, id| {
            let st = tc.session.as_ref().unwrap().doc();
            archforge_uml::profiles::extended(st, st.by_uuid(Uuid::parse(id).unwrap()).unwrap()).join(", ")
        },
    },
    List { of: "Repository", control: KIND, downs: 2, has: |tc, _| format!("{:?}", uml(tc).template.as_ref().map(|edit| edit.kind)) },
    STEREOTYPES,
];

/// The one of them where Enter takes the first row while none is reached.
const STEREOTYPES: List = List { of: "Desk", control: "workspace.properties.stereotypes.add", downs: 2, has: applied };

/// The names of the stereotypes applied to the element `id`.
fn applied(tc: &TestContext, id: &str) -> String {
    let st = tc.session.as_ref().unwrap().doc();
    let element = st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    archforge_uml::applications::applied_to(st, element).iter().map(|(s, _)| archforge_core::name_of(st, *s)).collect::<Vec<_>>().join(", ")
}

/// The name of what holds the element `id`.
fn holder(tc: &TestContext, id: &str) -> String {
    let st = tc.session.as_ref().unwrap().doc();
    let (holder, _) = st.container(st.by_uuid(Uuid::parse(id).unwrap()).unwrap()).unwrap().unwrap();
    archforge_core::name_of(st, holder)
}

/// The Properties of what `list` is for, and its id. In the package Shop: the classes Desk, Lamp and
/// Repository, with the template parameter K, whose editor is open for its Kind, and lamp, an object of
/// Desk. Beside it the packages Area and Yard, and the profiles Persistence, with the stereotype Entity
/// that extends Class, and Logging. For [`STEREOTYPES`] Shop applies Persistence, which has Root as well.
fn shown(list: &List) -> (Panel, String) {
    let mut tc = context();
    let mut made = Made::new();
    let mut add = |name: &'static str, cmd: &str, params: Json| {
        let id = run(&mut tc, cmd, params).unwrap_or_else(|e| panic!("{cmd} {name}: {e}"))["id"].as_str().unwrap().to_string();
        made.insert(name, id.clone());
        id
    };
    let shop = add("Shop", "uml.package.add", json!({ "name": "Shop" }));
    for name in ["Area", "Yard"] {
        add(name, "uml.package.add", json!({ "name": name }));
    }
    let [desk, _, repository] = ["Desk", "Lamp", "Repository"].map(|name| add(name, "uml.class.add", json!({ "package": shop, "name": name })));
    add("lamp", "uml.object.add", json!({ "package": shop, "name": "lamp", "classifiers": [desk] }));
    add("K", "uml.template-parameter.add", json!({ "classifier": repository, "name": "K" }));
    let [persistence, _] = ["Persistence", "Logging"].map(|name| add(name, "uml.profile.add", json!({ "name": name })));
    add("Entity", "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    if list.control == STEREOTYPES.control {
        run(&mut tc, "uml.stereotype.add", json!({ "profile": persistence, "name": "Root", "extends": ["Class"] })).unwrap();
        run(&mut tc, "uml.profile.apply", json!({ "package": shop, "profile": persistence })).unwrap();
    }
    let mut h = properties(tc, Appearance::Light, egui::vec2(900.0, 1400.0));
    // The test's faces have no ▸, which Properties of a package says.
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let id = made[list.of].clone();
    select(h.state_mut(), &id);
    h.run();
    if list.control == KIND {
        press(&mut h, "workspace.properties.class.templateParameter.0.edit");
    }
    (h, id)
}

/// Gives the control `id` the keyboard.
fn focus(h: &mut Panel, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(egui_id(id)));
    h.run();
}

fn plain(h: &mut Panel, k: Key) {
    key(h, k, Modifiers::NONE);
}

/// Presses each of `frames` in a frame of its own, its keys together: the harness gives every event it queues
/// one, and lets the panel settle between two presses.
fn quick(h: &mut Panel, frames: &[&[Key]]) {
    for keys in frames {
        for (k, pressed) in keys.iter().flat_map(|k| [(*k, true), (*k, false)]) {
            h.input_mut().events.push(egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        }
        h.step();
    }
    h.run();
}

/// The place of the row reached, whatever list it is of.
fn reached(h: &Panel) -> Option<usize> {
    h.state().panels.menu_reached.as_ref().map(|(_, i)| *i)
}

/// Opens `list` with the key `opener`, or with a click.
fn open(h: &mut Panel, list: &List, opener: Option<Key>) {
    match opener {
        Some(opener) => {
            focus(h, list.control);
            plain(h, opener);
        }
        None => press(h, list.control),
    }
}

/// Opens `list` with `opener`, a key on its control, or with a click for none, and reaches the row that
/// changes something. Gives what there was before.
fn reach(h: &mut Panel, id: &str, list: &List, opener: Option<Key>) -> String {
    open(h, list, opener);
    let before = (list.has)(h.state(), id);
    for _ in 0..list.downs {
        plain(h, Key::ArrowDown);
    }
    assert!(h.state().panels.menu.is_some() && reached(h).is_some(), "{}: open, a row reached", list.control);
    before
}

/// Shut by the control it hangs from, with a key or a click, a list has no row reached any more: Enter on
/// that control opens it anew, with none, and changes nothing, also in the very next frame.
#[test]
fn a_list_shut_by_its_control_gives_up_the_row_reached() {
    for list in &LISTS {
        for by_key in [true, false] {
            let what = format!("{}, shut {}", list.control, if by_key { "with Space" } else { "with a click" });
            let (mut h, id) = shown(list);
            let before = reach(&mut h, &id, list, Some(Key::Space));
            if by_key {
                focus(&mut h, list.control);
                plain(&mut h, Key::Space);
            } else {
                press(&mut h, list.control);
            }
            assert_eq!((h.state().panels.menu, reached(&h)), (None, None), "{what}");
            focus(&mut h, list.control);
            plain(&mut h, Key::Enter);
            assert_eq!((list.has)(h.state(), &id), before, "{what}: Enter changes nothing");
            assert!(h.state().panels.menu.is_some() && reached(&h).is_none(), "{what}: Enter opens it anew");
        }
        let (mut h, id) = shown(list);
        let before = reach(&mut h, &id, list, Some(Key::Space));
        focus(&mut h, list.control);
        quick(&mut h, &[&[Key::Space], &[Key::Enter]]);
        assert_eq!(((list.has)(h.state(), &id), reached(&h)), (before, None), "{}: Enter right after", list.control);
        assert!(h.state().panels.menu.is_some(), "{}: open anew", list.control);
    }
}

/// Presses Tab, with `held`, until the keyboard is at a control that is neither the one `list` hangs from
/// nor one of its rows.
fn leave(h: &mut Panel, list: &List, held: Modifiers) {
    for _ in 0..40 {
        key(h, Key::Tab, held);
        let at = h.ctx.memory(|m| m.focused()).and_then(|at| h.ctx.read_response(at));
        if at.is_some_and(|at| at.id != egui_id(list.control) && at.layer_id.id != egui_id(&format!("{}.layer", list.control))) {
            return;
        }
    }
    panic!("{}: Tab never leaves the list", list.control);
}

/// Once Tab or Shift+Tab takes the keyboard to another control, Enter is for that one and no longer for the
/// row reached, whether a key opened the list, so that the keyboard was at its control, or a click, so that
/// it was nowhere; and also where the arrow and Tab come in one frame.
#[test]
fn a_list_the_keyboard_left_gives_up_the_row_reached() {
    for list in &LISTS {
        for opener in [Some(Key::Space), None] {
            for held in [Modifiers::NONE, Modifiers::SHIFT] {
                let what = format!("{}, opened with {opener:?}, {held:?}", list.control);
                let (mut h, id) = shown(list);
                let before = reach(&mut h, &id, list, opener);
                leave(&mut h, list, held);
                assert_eq!(reached(&h), None, "{what}");
                if held.is_none() {
                    plain(&mut h, Key::Enter);
                    assert_eq!((list.has)(h.state(), &id), before, "{what}: Enter changes nothing here");
                }
            }
        }
    }
    let package = &LISTS[0];
    let (mut h, id) = shown(package);
    let before = reach(&mut h, &id, package, Some(Key::Space));
    quick(&mut h, &[&[Key::ArrowDown, Key::Tab]]);
    assert_eq!((reached(&h), (package.has)(h.state(), &id)), (None, before), "an arrow and Tab in one frame");
}

/// The picker of stereotypes takes its first row on Enter while none is reached, as its filter left it, also
/// where an arrow walked the keyboard off its button. Not once Tab took the keyboard to another control, until
/// its filter is typed in again, an arrow reaches a row or it is opened anew; nor at one of its rows, which
/// Enter then takes.
#[test]
fn enter_takes_the_first_stereotype_only_while_the_picker_has_the_keyboard() {
    let typed = |h: &mut Panel, text: &str| {
        h.input_mut().events.push(egui::Event::Text(text.to_string()));
        h.run();
    };
    for opener in [Some(Key::Space), None] {
        let (mut h, id) = shown(&STEREOTYPES);
        reach(&mut h, &id, &STEREOTYPES, opener);
        typed(&mut h, "o");
        assert_eq!(reached(&h), None, "{opener:?}: typing leaves no row reached");
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "Root", "{opener:?}: the first as filtered");

        let (mut h, id) = shown(&STEREOTYPES);
        open(&mut h, &STEREOTYPES, opener);
        leave(&mut h, &STEREOTYPES, Modifiers::NONE);
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "", "{opener:?}: Enter is the other control's");

        let (mut h, id) = shown(&STEREOTYPES);
        reach(&mut h, &id, &STEREOTYPES, opener);
        leave(&mut h, &STEREOTYPES, Modifiers::NONE);
        typed(&mut h, "o");
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "Root", "{opener:?}: typed in again");

        let (mut h, id) = shown(&STEREOTYPES);
        reach(&mut h, &id, &STEREOTYPES, opener);
        leave(&mut h, &STEREOTYPES, Modifiers::NONE);
        plain(&mut h, Key::ArrowDown);
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "Entity", "{opener:?}: a row reached anew");

        let (mut h, id) = shown(&STEREOTYPES);
        reach(&mut h, &id, &STEREOTYPES, opener);
        leave(&mut h, &STEREOTYPES, Modifiers::NONE);
        for _ in 0..2 {
            press(&mut h, STEREOTYPES.control);
        }
        assert!(h.state().panels.menu.is_some(), "{opener:?}: shut and opened anew");
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "Entity", "{opener:?}: opened anew");

        let (mut h, id) = shown(&STEREOTYPES);
        open(&mut h, &STEREOTYPES, opener);
        let rows = format!("{}.", STEREOTYPES.control);
        let last = ids(&h).into_iter().rfind(|i| i.starts_with(&rows) && !i.ends_with(".menu")).unwrap();
        focus(&mut h, &last);
        plain(&mut h, Key::Enter);
        assert_eq!(applied(h.state(), &id), "Root", "{opener:?}: the row the keyboard is at");
    }
}

/// While a list is open its keys do what they did. The arrows walk its rows and stop at the last, though the
/// toolkit walks the keyboard on from a button at the same time, and Enter picks the row reached: also in the
/// very next frame after the one the list opens in, and with the keyboard taken to one of the list's own rows.
#[test]
fn an_open_list_keeps_the_row_reached() {
    for list in &LISTS {
        for opener in [Some(Key::Enter), None] {
            let (mut h, id) = shown(list);
            let before = reach(&mut h, &id, list, opener);
            plain(&mut h, Key::Enter);
            assert_ne!((list.has)(h.state(), &id), before, "{}, opened with {opener:?}: Enter picks the row", list.control);
            assert_eq!((h.state().panels.menu, reached(&h)), (None, None), "{}", list.control);
        }
        let (mut h, id) = shown(list);
        reach(&mut h, &id, list, Some(Key::Enter));
        let mut last = reached(&h);
        for _ in 0..20 {
            plain(&mut h, Key::ArrowDown);
            assert!(reached(&h) >= last, "{}: {:?} after {last:?}", list.control, reached(&h));
            last = reached(&h);
        }
        plain(&mut h, Key::ArrowUp);
        assert!(reached(&h).is_some() && reached(&h) < last, "{}: back from the last row", list.control);

        let (mut h, id) = shown(list);
        focus(&mut h, list.control);
        let before = (list.has)(h.state(), &id);
        let downs = vec![&[Key::ArrowDown][..]; list.downs];
        quick(&mut h, &[&[&[Key::Space][..]], &downs[..], &[&[Key::Enter][..]]].concat());
        assert_ne!((list.has)(h.state(), &id), before, "{}: a key a frame", list.control);

        let (mut h, id) = shown(list);
        let before = reach(&mut h, &id, list, Some(Key::Enter));
        let layer = egui::LayerId::new(egui::Order::Foreground, egui_id(&format!("{}.layer", list.control)));
        let clicked = |w: &&egui::WidgetRect| w.sense.senses_click();
        let rows: Vec<egui::Id> = h.ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(clicked).map(|w| w.id).collect());
        assert!(rows.len() > 1, "{}: {rows:?}", list.control);
        for row in rows {
            h.ctx.memory_mut(|m| m.request_focus(row));
            h.run();
            assert!(reached(&h).is_some(), "{}: at a row of its own", list.control);
        }
        plain(&mut h, Key::Enter);
        assert_ne!((list.has)(h.state(), &id), before, "{}: Enter picks the row reached", list.control);
    }
}
