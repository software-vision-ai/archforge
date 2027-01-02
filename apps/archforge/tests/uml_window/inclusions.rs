use super::toolbars::press;
use super::use_case_contexts::{SIZE, asked, doc, library, run, select, undo};
use super::*;
use archforge_engine::{End, InclusionRule, Reason};
use archforge_mof::Uuid;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::i18n::{LANGUAGES, set_language};
use archforge_ui_egui::testing::notation_uis;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

type Made = BTreeMap<&'static str, String>;

fn reserving(theme: ThemeKind) -> (Harness<'static, Shell>, Made) {
    let (mut h, mut made) = library(theme, SIZE);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.run();
    for (name, owner) in
        [("Reserve a book", "Services"), ("Renew a loan", "Services"), ("Check availability", "Desk"), ("Find a copy", "Check availability")]
    {
        made.insert(name, run(&mut h, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
    }
    for (line, including, included) in [
        ("reserving", "Reserve a book", "Check availability"),
        ("renewing", "Renew a loan", "Check availability"),
        ("checking", "Check availability", "Find a copy"),
    ] {
        made.insert(line, run(&mut h, "uml.include.add", json!({ "including": made[including], "included": made[included] })));
    }
    (h, made)
}

#[test]
fn the_question_before_a_use_case_goes_counts_its_includes() {
    in_both_appearances(|theme| {
        let (mut h, made) = reserving(theme);
        let before = rows_now(&h);
        let finding = "1 use case goes with it: Desk::Check availability::Find a copy.";
        for (name, lines) in [
            ("Reserve a book", vec!["1 relationship goes with it."]),
            ("Check availability", vec!["3 relationships go with it.", finding]),
            ("Desk", vec!["4 relationships go with it."]),
        ] {
            let said = asked(&mut h, &made[name], None).unwrap_or_default();
            assert!(lines.iter().all(|line| said.contains(&line.to_string())), "{theme:?} {name}: {said:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
            assert!(doc(&h).by_uuid(Uuid::parse(&made["reserving"]).unwrap()).is_none(), "{theme:?} {name}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?} {name}: all back");
        }
    });
}

#[test]
fn a_selected_include_is_called_an_include() {
    for (language, word, skills) in
        [("en", "Include", "Relationships carry no skills"), ("de", "Include-Beziehung", "Beziehungen tragen keine Skills")]
    {
        in_both_appearances(|theme| {
            let (mut h, made) = reserving(theme);
            h.state_mut().state.language = language.into();
            select(&mut h, &[&made["reserving"]]);
            assert!(painted(&h).iter().any(|t| t == word), "{language} {theme:?}: {:?}", painted(&h));
            h.state_mut().state.show_panel(Panel::Skills);
            h.run();
            assert!(painted_has(&h, skills), "{language} {theme:?}: {:?}", painted(&h));
        });
    }
    set_language("en");
}

#[test]
fn a_refused_include_is_said_in_every_language() {
    let (h, _) = reserving(ThemeKind::Light);
    let circle = |through: &[&str], omitted: usize| {
        let through = through.iter().map(|name| (*name).into()).collect();
        Reason::Inclusion(Box::new(InclusionRule::Circle { included: "Renew a loan".into(), through, omitted, including: "Lend a book".into() }))
    };
    let unnamed = || archforge_engine::Named::Unnamed { kind: "use case" };
    let again = |including, included| Reason::Inclusion(Box::new(InclusionRule::Again { including, included }));
    let not_one = |end| Reason::WrongEnd { relationship: "include", end, kind: "actor" };
    let reasons = [
        Reason::Itself { relationship: "include", kind: "use case" },
        not_one(End::Source),
        not_one(End::Target),
        again("Lend a book".into(), "Renew a loan".into()),
        again(unnamed(), "Renew a loan".into()),
        circle(&[], 0),
        circle(&["Find a copy"], 0),
        circle(&["Find a copy", "Scan the shelf", "Sort the books"], 3),
    ];
    let mut english = Vec::new();
    for lang in LANGUAGES {
        set_language(lang.code);
        let said: Vec<String> = reasons.iter().map(|r| archforge_shell_api::panels::said(notation_uis(h.state()), r).expect("said")).collect();
        assert_eq!(said.iter().collect::<BTreeSet<_>>().len(), reasons.len(), "{}: each its own sentence", lang.code);
        assert!(!said.concat().contains('{'), "{}: {said:?}", lang.code);
        for (at, names) in [
            (3, vec!["Lend a book", "Renew a loan"]),
            (4, vec!["Renew a loan"]),
            (5, vec!["Lend a book", "Renew a loan"]),
            (6, vec!["Lend a book", "Renew a loan", "Find a copy"]),
            (7, vec!["Lend a book", "Renew a loan", "Find a copy", "Scan the shelf", "3", "Sort the books"]),
        ] {
            assert!(names.iter().all(|name| said[at].contains(name)), "{}: {}", lang.code, said[at]);
        }
        if lang.code == "en" {
            english = said;
        } else {
            assert!(!english.is_empty() && said.iter().zip(&english).all(|(own, en)| own != en), "{}: {said:?}", lang.code);
        }
    }
    set_language("en");
    assert_eq!(
        english,
        [
            "A use case cannot include itself",
            "The including end is an actor, not a use case. An include joins two use cases.",
            "The included end is an actor, not a use case. An include joins two use cases.",
            "Lend a book includes Renew a loan already",
            "Use case includes Renew a loan already",
            "Renew a loan already includes Lend a book. A use case cannot include itself, even through another use case.",
            "Renew a loan already includes Lend a book through Find a copy. A use case cannot include itself, even through another use case.",
            "Renew a loan already includes Lend a book through Find a copy, Scan the shelf, 3 more use cases and Sort the books. A use case cannot include itself, even through another use case.",
        ]
    );
}
