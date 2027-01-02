use archforge_diagram::{DIAGRAM, NODE, diagram, node};
use archforge_mof::{Obj, Store, Uuid};
use serde_json::json;

use craft_i18n::Folded;

use crate::Shell;
use crate::i18n::tr;
use crate::notation_ui::Detail;
use crate::ux::{self, icons};

pub(crate) const MAX_DIAGRAMS: usize = 5;
pub(crate) const MAX_ELEMENTS: usize = 10;
const MAX_TEXT: usize = archforge_diagram::rules::MAX_NAME;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Found {
    Diagram(Uuid),
    Element(Uuid),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub found: Found,
    pub icon: &'static ux::Icon,
    pub label: String,
    pub detail: Detail,
    kind: u8,
    name: Folded,
    text: Folded,
}

fn cut(s: &str) -> String {
    let mut end = s.char_indices().nth(MAX_TEXT).map_or(s.len(), |(at, _)| at);
    while let (Some(next), Some((at, prev))) = (s.get(end..).and_then(|t| t.chars().next()), s.get(..end).and_then(|t| t.char_indices().next_back()))
        && at > 0
        && crate::home_search::joins(Some(prev), next)
    {
        end = at;
    }
    s.get(..end).unwrap_or_default().to_string()
}

pub(crate) fn index(
    kinds: &[&'static dyn crate::kinds::DiagramKind],
    uis: &[&'static dyn crate::notation_ui::NotationUi],
    store: &Store,
) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut push = |found: Found, icon: &'static ux::Icon, kind: u8, label: String, mut detail: Detail| {
        if label.trim().is_empty() {
            return;
        }
        let text = crate::home_search::fold(&format!("{label}\n{}", detail.text()));
        let name = crate::home_search::fold(&label);
        for name in std::iter::once(&mut detail.kind).chain(&mut detail.way) {
            *name = cut(name);
        }
        out.push(Entry { found, icon, label: cut(&label), detail, kind, name, text });
    };
    for o in store.alive() {
        let Ok(id) = store.uuid(o) else { continue };
        let Ok(class) = store.class_of(o) else { continue };
        match class {
            c if c == DIAGRAM => {
                let word = crate::kinds::diagram_word(kinds, store, o).unwrap_or_else(|| tr("Diagram"));
                push(
                    Found::Diagram(id),
                    crate::kinds::diagram_icon(kinds, store, o),
                    0,
                    crate::diagrams::subject_name(store, o),
                    Detail::new(word, String::new()),
                );
            }
            c if c == archforge_core::SKILL => {
                push(Found::Element(id), &icons::SKILL, 6, archforge_core::skills::name_of(store, o), Detail::new(tr("Skill"), String::new()))
            }
            c if c == NODE && store.get(o, node::ELEMENT).ok().and_then(|v| v.as_ref()).is_none() => {
                let text = store.get(o, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
                let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string();
                let on = archforge_diagram::diagram_of(store, o)
                    .and_then(|d| store.get(d, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)))
                    .unwrap_or_default();
                push(Found::Element(id), &icons::TOOL_NOTE, 7, first, Detail::new(tr("Note"), on));
            }
            _ => {
                if let Some(e) = crate::notation_ui::of(uis, store, o).and_then(|ui| ui.entry(store, o)) {
                    push(Found::Element(id), e.icon, e.order, e.label, e.detail);
                }
            }
        }
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.as_str().cmp(b.name.as_str())).then_with(|| a.detail.cmp(&b.detail)));
    out
}

fn rank(e: &Entry, first: &str) -> u8 {
    let text = e.name.as_str();
    if text == first {
        return 0;
    }
    let before = |at: usize| text.get(..at).and_then(|t| t.chars().rev().find(|&c| !crate::home_search::joins(None, c)));
    let word = |at: usize| before(at).is_some_and(|c| !c.is_alphanumeric());
    crate::home_search::starts(&e.name, first).map(|at| if at == 0 { 1 } else { 3 - u8::from(word(at)) }).min().unwrap_or(3)
}

pub(crate) fn hits<'a>(index: &'a [Entry], query: &str) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    let typed = crate::home_search::Typed::words(query);
    let mut found: Vec<&Entry> = index.iter().filter(|e| typed.in_folded(&[&e.text])).collect();
    if let Some(first) = typed.first() {
        found.sort_by_key(|e| (rank(e, first), e.kind));
    }
    let diagrams = found.iter().filter(|e| matches!(e.found, Found::Diagram(_))).take(MAX_DIAGRAMS).copied().collect();
    let elements = found.iter().filter(|e| matches!(e.found, Found::Element(_))).take(MAX_ELEMENTS).copied().collect();
    (diagrams, elements)
}

pub(crate) fn go(shell: &mut Shell, found: Found) {
    crate::editing::close_menus(shell);
    match found {
        Found::Diagram(id) => crate::canvas::open(shell, id),
        Found::Element(id) => {
            let Some(o) = shell.session.as_ref().and_then(|s| s.doc().by_uuid(id)) else { return };
            if crate::effective_view::go_to(shell, o) {
                return;
            }
            let Some(session) = shell.session.as_ref() else { return };
            let store = session.doc();
            let shown = match crate::notation_ui::of(shell.notation_uis, store, o) {
                Some(ui) => ui.shown(store, o),
                None => Some(o),
            };
            let (cards, lines): (Vec<Obj>, Vec<Obj>) = match shown {
                Some(n) if store.class_of(n).ok() == Some(NODE) => (vec![n], Vec::new()),
                Some(e) => {
                    let lines = archforge_diagram::views_of(store, e).1;
                    let cards = archforge_shell_api::editing::figures_showing(store, session.view(), o, e);
                    (cards, lines.into_iter().filter(|l| archforge_diagram::drawable(store, *l).is_some()).collect())
                }
                None => (Vec::new(), Vec::new()),
            };
            let active = shell.canvas.active.and_then(|a| store.by_uuid(a));
            let here = |f: &&Obj| archforge_diagram::diagram_of(store, **f) == active;
            let node = cards.iter().find(here).or_else(|| lines.iter().find(here)).or_else(|| cards.first()).or_else(|| lines.first()).copied();
            let target = node.and_then(|n| {
                let d = archforge_diagram::diagram_of(store, n)?;
                Some((store.uuid(d).ok()?, store.uuid(n).ok()?))
            });
            if let Some((d, n)) = target {
                if shell.canvas.active != Some(d) {
                    crate::canvas::open(shell, d);
                    if crate::effective_view::go_to(shell, o) {
                        return;
                    }
                }
                shell.canvas.centre_on = Some(n);
            }
            if let Some(session) = shell.session.as_mut()
                && let Err(e) = session.execute("view.select", &json!({ "ids": [id.to_string()] }))
            {
                shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e));
            }
            if target.is_some() {
                crate::explorer::reveal_again(shell);
            } else if crate::explorer::to_row(shell, id) {
                shell.state.show_explorer(crate::state::Explorer::Models);
                crate::explorer::chosen_in(shell);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> archforge_notations::Session {
        let mut n = 0u64;
        let ids = Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        });
        crate::tests::NOTATIONS.new_project_session("Shop", ids).unwrap()
    }

    #[test]
    fn the_index_finds_diagrams_and_elements_best_answers_first() {
        let mut s = session();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &json!({ "name": "shop" })).unwrap().value);
        let order = id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Order" })).unwrap().value);
        id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Customer_order" })).unwrap().value);
        s.execute("sketch.attribute.add", &json!({ "class": order, "name": "order_id" })).unwrap();
        s.execute("diagram.add", &json!({ "kind": crate::tests::SKETCH, "element": schema, "name": "Orders" })).unwrap();
        let index = index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc());
        let (diagrams, elements) = hits(&index, "order");
        assert_eq!(diagrams.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Orders"]);
        assert_eq!(elements.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Order", "order_id", "Customer_order"]);
        let (_, both) = hits(&index, "ORDER_ID order");
        assert_eq!(both.len(), 1);
        assert!(hits(&index, "nothing like it").1.is_empty());
    }

    #[test]
    fn the_index_ignores_capitals_and_accents_and_keeps_the_best_answers_first() {
        let mut s = session();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &json!({ "name": "shop" })).unwrap().value);
        let check = id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Prüfung" })).unwrap().value);
        s.execute("sketch.class.add", &json!({ "package": schema, "name": "Kunde_prüfung" })).unwrap();
        for name in ["Bestellungen prüfen", "Straße"] {
            s.execute("sketch.class.add", &json!({ "package": schema, "name": name })).unwrap();
        }
        s.execute("sketch.attribute.add", &json!({ "class": check, "name": "prüfung_id" })).unwrap();
        let index = index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc());
        let labels = |query: &str| hits(&index, query).1.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels("PRUFUNG"), ["Prüfung", "prüfung_id", "Kunde_prüfung"]);
        assert_eq!(labels("bestellung"), ["Bestellungen prüfen"]);
        assert_eq!(labels("prufen"), ["Bestellungen prüfen"]);
        assert_eq!(labels("STRASSE"), ["Straße"]);
        assert_eq!(labels("\u{200B} PRUFUNG"), ["Prüfung", "prüfung_id", "Kunde_prüfung"]);
        let long = format!("{}Cafe\u{301}", "a".repeat(MAX_TEXT - 4));
        let sketch = id(s.execute("diagram.add", &json!({ "kind": crate::tests::SKETCH, "element": schema, "name": "Checks" })).unwrap().value);
        s.execute("diagram.note", &json!({ "diagram": sketch, "text": long, "x": 0, "y": 0 })).unwrap();
        assert_eq!(hits(&super::index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc()), "cafe").1.len(), 1);
    }

    #[test]
    fn a_name_starts_with_a_word_only_where_the_search_matches_it() {
        let fold = crate::home_search::fold;
        let entry = |label: &str| Entry {
            found: Found::Element(Uuid([1; 16])),
            icon: &icons::TABLE,
            label: label.into(),
            detail: Detail::default(),
            kind: 2,
            name: fold(label),
            text: fold(label),
        };
        let ranks = ["Prüfung", "\u{AD}Prüfungen", "Kunde_prüfung", "Abprüfung"].map(|label| rank(&entry(label), fold("PRUFUNG").as_str()));
        assert_eq!(ranks, [0, 1, 2, 3]);
        let cases = [
            ("ﬃles", "fi", 3),
            ("ffiles", "fi", 3),
            ("Réorder", "order", 3),
            ("Re\u{301}order", "order", 3),
            ("Kunde_order", "order", 2),
            ("xid-id-id", "id-id", 2),
            ("ㅋㅠ", "ㅋ", 1),
            ("バナナ", "ナナ", 3),
            ("猫_ナナ", "ナナ", 2),
        ];
        for (label, word, wanted) in cases {
            assert_eq!(rank(&entry(label), fold(word).as_str()), wanted, "{label} {word}");
        }
        let before = "a".repeat(MAX_TEXT - 1);
        assert_eq!(cut(&format!("{before}ハ\u{3099}")), before);
        let long = format!("{}North", "n".repeat(archforge_diagram::rules::MAX_NAME - 5));
        assert_eq!(cut(&long), long);
        assert_eq!((rank(&entry("ハ予定"), fold("ハ").as_str()), rank(&entry("バ"), fold("ハ").as_str())), (1, 3));
    }
}
