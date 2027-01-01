use super::actors::agent;
use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, asked, doc, library, run, select, undo, with_store};
use super::*;
use archforge_engine::{CommonSubject, ParticipationRule, Reason};
use archforge_mof::{Store, Uuid, Value};
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{notation_uis, unnamed};
use archforge_uml as u;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

type Made = BTreeMap<&'static str, String>;

const END: &str = "workspace.properties.end";
const HINT: &str = "Drag a line end onto";
const MOVES: &str = "Drag a line end onto another actor or use case.";

fn shown(h: &mut Harness<'static, Shell>) {
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.run();
}

fn lending(theme: ThemeKind) -> (Harness<'static, Shell>, Made) {
    let (mut h, mut made) = library(theme, SIZE);
    shown(&mut h);
    for name in ["Member", "Librarian"] {
        made.insert(name, run(&mut h, "uml.actor.add", json!({ "package": made["Services"], "name": name })));
    }
    for (name, owner) in [("Lend a book", "Services"), ("Scan the book", "Desk")] {
        made.insert(name, run(&mut h, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
    }
    made.insert("Kiosk", run(&mut h, "uml.component.add", json!({ "package": made["Services"], "name": "Kiosk" })));
    made.insert("Pay a fine", run(&mut h, "uml.use-case.add", json!({ "owner": made["Kiosk"], "name": "Pay a fine" })));
    for (line, actor, goal) in [("borrows", "Member", "Lend a book"), ("returns", "Member", "Scan the book"), ("lends", "Librarian", "Lend a book")] {
        made.insert(line, run(&mut h, "uml.association.add", json!({ "from": made[actor], "to": made[goal] })));
    }
    (h, made)
}

fn kept(h: &Harness<'static, Shell>, theme: ThemeKind, made: &Made, ends: [&str; 2]) -> (Harness<'static, Shell>, String) {
    let mut line = String::new();
    let mut h = with_store(h, theme, SIZE, |st: &mut Store| {
        let of = |st: &Store, name: &str| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap();
        let (services, types) = (of(st, "Services"), ends.map(|end| of(st, end)));
        let a = st.create(u::ASSOCIATION).unwrap();
        st.push(services, u::package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
        for ty in types {
            let end = st.create(u::PROPERTY).unwrap();
            st.set(end, u::typed_element::TYPE, Value::Ref(ty)).unwrap();
            st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
            st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
        }
        line = st.uuid(a).unwrap().to_string();
    });
    shown(&mut h);
    (h, line)
}

fn end_of(h: &mut Harness<'static, Shell>, of: &str, line: &str, at: usize) -> Json {
    let all = agent(h, "uml.relationship.list", json!({ "class": of }));
    let found = all["relationships"].as_array().unwrap().iter().find(|r| r["id"] == json!(line)).cloned();
    found.unwrap()["ends"][at].clone()
}

fn write(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    press(h, id);
    h.event(egui::Event::Text(text.into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

#[test]
fn properties_of_a_participation_offer_nothing_that_the_command_refuses() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["borrows"]]);
        for text in ["Member", "Lend a book", "End at Member", "End at Lend a book"] {
            assert!(painted_has(&h, text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        assert!(painted_has(&h, MOVES), "{theme:?}");
        for end in ["0", "1"] {
            for (control, there) in [("role", true), ("multiplicity", true), ("modifiers", true), ("navigable", false), ("aggregation", false)] {
                assert_eq!(ids(&h).contains(&format!("{END}.{end}.{control}")), there, "{theme:?}: {end} {control}");
            }
        }
        write(&mut h, &format!("{END}.1.role"), "loan");
        write(&mut h, &format!("{END}.0.multiplicity"), "1..3");
        let [actor, goal] = [0, 1].map(|at| end_of(&mut h, &made["Member"], &made["borrows"], at));
        assert_eq!((&goal["role"], &actor["multiplicity"]), (&json!("loan"), &json!("1..3")), "{theme:?}");
        assert!(unnamed(&h).is_empty(), "{theme:?}");

        let between_classes = run(&mut h, "uml.association.add", json!({ "from": made["Desk"], "to": made["Loan"] }));
        select(&mut h, &[&between_classes]);
        assert!(painted_has(&h, "Drag a line end onto another class."), "{theme:?}");
        assert!([0, 1].iter().all(|end| ids(&h).contains(&format!("{END}.{end}.aggregation"))), "{theme:?}: classes keep theirs");
    });
}

#[test]
fn properties_of_an_association_that_only_a_file_has_read_true() {
    in_both_appearances(|theme| {
        let (h, made) = lending(theme);
        for ends in [
            ["Member", "Desk"],
            ["Lend a book", "Desk"],
            ["Lend a book", "Scan the book"],
            ["Member", "Kiosk"],
            ["Kiosk", "Lend a book"],
            ["Desk", "Kiosk"],
        ] {
            let (mut h, line) = kept(&h, theme, &made, ends);
            select(&mut h, &[&line]);
            for end in ends {
                assert!(painted_has(&h, &format!("End at {end}")), "{theme:?}: {end}");
            }
            let hints: Vec<String> = painted(&h).into_iter().filter(|t| t.starts_with(HINT)).collect();
            let drawn = !ends.iter().any(|end| ["Desk", "Kiosk"].contains(end));
            assert_eq!(hints, vec![MOVES; usize::from(drawn)], "{theme:?} {ends:?}: the line of a class or a component is drawn on no diagram");
            write(&mut h, &format!("{END}.1.role"), "one");
            assert_eq!(end_of(&mut h, &made[ends[0]], &line, 1)["role"], json!("one"), "{theme:?} {ends:?}");
            archforge_ui_egui::explorer::remove_selection(h.state_mut());
            h.run();
            assert!(h.state().explorer.delete.is_none(), "{theme:?} {ends:?}: an association goes without a question");
            assert!(doc(&h).by_uuid(Uuid::parse(&line).unwrap()).is_none(), "{theme:?} {ends:?}");
        }
    });
}

#[test]
fn the_question_before_an_end_goes_counts_its_participations() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let before = rows_now(&h);
        let along = "1 use case goes with it: Desk::Scan the book.";
        for (name, lines) in [
            ("Member", vec!["2 relationships go with it."]),
            ("Librarian", vec!["1 relationship goes with it."]),
            ("Lend a book", vec!["2 relationships go with it."]),
            ("Scan the book", vec!["1 relationship goes with it."]),
            ("Desk", vec!["2 relationships go with it.", along]),
        ] {
            let said = asked(&mut h, &made[name], None).unwrap_or_default();
            assert!(lines.iter().all(|line| said.contains(&line.to_string())), "{theme:?} {name}: {said:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
            assert!(rows_now(&h) != before, "{theme:?} {name}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?} {name}: all back");
        }
    });
}

#[test]
fn the_question_before_a_component_goes_counts_the_associations_that_a_file_has_with_it() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let plain = asked(&mut h, &made["Kiosk"], None).unwrap_or_default();
        assert!(!plain.concat().contains("relationship"), "{theme:?}: {plain:?}");
        press(&mut h, "workspace.explorer.delete.cancel");
        run(&mut h, "uml.association.add", json!({ "from": made["Pay a fine"], "to": made["Member"] }));
        let (mut h, line) = kept(&h, theme, &made, ["Member", "Kiosk"]);
        let before = rows_now(&h);
        let said = asked(&mut h, &made["Kiosk"], None).unwrap_or_default();
        for wanted in ["2 relationships go with it.", "1 use case goes with it: Kiosk::Pay a fine."] {
            assert!(said.iter().any(|s| s == wanted), "{theme:?}: {said:?}");
        }
        press(&mut h, "workspace.explorer.delete.confirm");
        assert!(doc(&h).by_uuid(Uuid::parse(&line).unwrap()).is_none(), "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: all back");
    });
}

#[test]
fn a_refused_participation_is_said_in_every_language() {
    let (h, _) = lending(ThemeKind::Light);
    let shared = |other: Option<&str>| {
        Reason::CommonSubject(Box::new(CommonSubject { goal: "Lend a book".into(), other: other.map(Into::into), subject: "Desk".into() }))
    };
    let rules = {
        use ParticipationRule::*;
        [ActorPartner, OnlyActorWithGoal, TwoEnds, KeepsKind, Plain, DrawnBetweenBoth]
    };
    let reasons: Vec<Reason> = rules
        .into_iter()
        .map(Reason::Participation)
        .chain([Reason::Again { relationship: "association" }, shared(Some("Renew a loan")), shared(None)])
        .collect();
    let mut english = Vec::new();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let said: Vec<String> = reasons.iter().map(|r| archforge_shell_api::panels::said(notation_uis(h.state()), r).expect("said")).collect();
        assert_eq!(said.iter().collect::<BTreeSet<_>>().len(), reasons.len(), "{}: each its own sentence", lang.code);
        for name in ["Lend a book", "Renew a loan", "Desk"] {
            assert!(said[7].contains(name), "{}: {}", lang.code, said[7]);
        }
        assert!(said[8].contains("Lend a book") && said[8].contains("Desk") && !said.concat().contains('{'), "{}: {said:?}", lang.code);
        if lang.code == "en" {
            english = said;
        } else {
            assert!(!english.is_empty() && said.iter().zip(&english).all(|(own, en)| own != en), "{}: {said:?}", lang.code);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_participation_is_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (mut h, made) = lending(ThemeKind::Light);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        select(&mut h, &[]);
        let elsewhere = cut_short(&h);
        select(&mut h, &[&made["borrows"]]);
        assert!(painted_has(&h, "Member") && painted_has(&h, "Lend a book"), "{}", lang.code);
        let cut: Vec<_> = cut_short(&h).into_iter().filter(|c| !elsewhere.contains(c)).collect();
        assert_eq!((cut, unnamed(&h)), (Vec::new(), Vec::new()), "{}", lang.code);
    }
    archforge_ui_egui::i18n::set_language("en");
}
