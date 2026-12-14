//! What the top bar's search finds in an open project: its diagrams and its
//! elements (those each notation lists, skills and notes) by name, each with what it is and where
//! it lives. The index is made once the list opens and again only when the model changes, so typing
//! stays quick in a large model; a rebuild folds only the texts the last index did not hold. A diagram opens in its tab; an element is selected, its row shows
//! in the Models tree, and the canvas brings it into view on the open diagram, or on the first
//! diagram that shows it. On a tab drawing a scene of Effective contents the result that holds it
//! is brought into view and selected instead, or the canvas says it is not among them.

use archforge_diagram::{DIAGRAM, NODE, diagram, node};
use std::collections::HashMap;
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid};
use serde_json::json;

use craft_i18n::Folded;

use crate::Shell;
use crate::i18n::tr;
use crate::ux::{self, icons};

/// The most diagrams and elements the list shows.
pub(crate) const MAX_DIAGRAMS: usize = 5;
pub(crate) const MAX_ELEMENTS: usize = 10;
/// The longest label or detail kept for a row; a note's first line is cut there too.
const MAX_TEXT: usize = 120;

/// One thing the search can find: a diagram, or an element (a note's node is one too).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Found {
    Diagram(Uuid),
    Element(Uuid),
}

/// A row of the index: what it finds, its icon, its name, what it is and where, its kind's place
/// in the list, and its name and what it is and where folded, for ranking and matching.
#[derive(Debug, Clone)]
pub struct Entry {
    pub found: Found,
    pub icon: &'static ux::Icon,
    pub label: String,
    pub detail: String,
    kind: u8,
    name: Arc<Folded>,
    place: Arc<Folded>,
}

/// The texts the last index folded, each once however many rows share it (`Class · Shop`): the
/// next index folds only what is new, so a rebuild after an edit costs little more than the
/// notations' own words. Each index keeps only the texts it holds.
#[derive(Debug, Default)]
pub struct Folds {
    kept: HashMap<String, Arc<Folded>>,
}

/// `s` cut to [`MAX_TEXT`] characters, never inside a letter: a letter the cut would part from
/// its combining marks or the rest of its Hangul syllable goes whole, unless it is the first.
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

/// The open project's diagrams and elements, in a stable order, folding only the texts `folds`
/// does not hold yet; `folds` then holds this index's texts alone.
pub(crate) fn index(
    kinds: &[&'static dyn crate::kinds::DiagramKind],
    uis: &[&'static dyn crate::notation_ui::NotationUi],
    store: &Store,
    folds: &mut Folds,
) -> Vec<Entry> {
    // Sized as the last index, so moving its texts over never grows the map.
    let room = folds.kept.len();
    let mut last = std::mem::replace(&mut folds.kept, HashMap::with_capacity(room));
    let mut fold = |text: &str| -> Arc<Folded> {
        if let Some(f) = folds.kept.get(text) {
            return f.clone();
        }
        // A text the last index held moves over with its key; only a new one is copied and folded.
        let (key, f) = last.remove_entry(text).unwrap_or_else(|| (text.to_string(), Arc::new(crate::home_search::fold(text))));
        folds.kept.insert(key, f.clone());
        f
    };
    let mut out = Vec::new();
    let mut push = |found: Found, icon: &'static ux::Icon, kind: u8, label: String, detail: String| {
        if label.trim().is_empty() {
            return;
        }
        // Matched in full: the cut is only for the row, so it never parts a match from its accent.
        let (name, place) = (fold(&label), fold(&detail));
        out.push(Entry { found, icon, label: cut(&label), detail: cut(&detail), kind, name, place });
    };
    for o in store.alive() {
        let Ok(id) = store.uuid(o) else { continue };
        let Ok(class) = store.class_of(o) else { continue };
        let place = |kind: String, at: String| if at.is_empty() { kind } else { format!("{kind} · {at}") };
        match class {
            c if c == DIAGRAM => {
                let label = store.get(o, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
                push(Found::Diagram(id), crate::kinds::diagram_icon(kinds, store, o), 0, label, tr("Diagram"));
            }
            c if c == archforge_core::SKILL => push(Found::Element(id), &icons::SKILL, 6, archforge_core::skills::name_of(store, o), tr("Skill")),
            // A note: a node that shows no element, found by its text's first line.
            c if c == NODE && store.get(o, node::ELEMENT).ok().and_then(|v| v.as_ref()).is_none() => {
                let text = store.get(o, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
                let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string();
                let on = archforge_diagram::diagram_of(store, o)
                    .and_then(|d| store.get(d, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)))
                    .unwrap_or_default();
                push(Found::Element(id), &icons::TOOL_NOTE, 7, first, place(tr("Note"), on));
            }
            // An element of a notation, as its notation lists it.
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

/// How well a row's name answers the query's first word, both folded: the name itself, its
/// start, a word's start inside it, anywhere. Starts are folded offsets on the search's own
/// boundaries (`home_search::starts`), so `ハ` doesn't start `バ`, `fi` doesn't start `ﬃles` and
/// an accent left out of `Réorder` parts no word. A word starts after a character that is no
/// letter or digit, looking past the marks a letter keeps (`バ`'s voicing mark).
fn rank(e: &Entry, first: &str) -> u8 {
    let text = e.name.as_str();
    if text == first {
        return 0;
    }
    let before = |at: usize| text.get(..at).and_then(|t| t.chars().rev().find(|&c| !crate::home_search::joins(None, c)));
    let word = |at: usize| before(at).is_some_and(|c| !c.is_alphanumeric());
    crate::home_search::starts(&e.name, first).map(|at| if at == 0 { 1 } else { 3 - u8::from(word(at)) }).min().unwrap_or(3)
}

/// The diagrams and the elements whose name or place holds every word of `query`, whatever its
/// capitals and accents: the best answers first, at most [`MAX_DIAGRAMS`] and [`MAX_ELEMENTS`].
pub(crate) fn hits<'a>(index: &'a [Entry], query: &str) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    let typed = crate::home_search::Typed::words(query);
    let mut found: Vec<&Entry> = index.iter().filter(|e| typed.in_folded(&[&e.name, &e.place])).collect();
    if let Some(first) = typed.first() {
        found.sort_by_key(|e| (rank(e, first), e.kind));
    }
    let diagrams = found.iter().filter(|e| matches!(e.found, Found::Diagram(_))).take(MAX_DIAGRAMS).copied().collect();
    let elements = found.iter().filter(|e| matches!(e.found, Found::Element(_))).take(MAX_ELEMENTS).copied().collect();
    (diagrams, elements)
}

/// Goes to what a row found: a diagram opens in its tab; an element is selected and shown on the
/// open diagram, or on the first diagram that draws it, which then opens. A tab drawing a scene of
/// Effective contents shows the result that holds the element ([`crate::effective_view::go_to`]).
pub(crate) fn go(shell: &mut Shell, found: Found) {
    match found {
        Found::Diagram(id) => crate::canvas::open(shell, id),
        Found::Element(id) => {
            let Some(o) = shell.session.as_ref().and_then(|s| s.doc().by_uuid(id)) else { return };
            if crate::effective_view::go_to(shell, o) {
                return;
            }
            let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
            // What the canvas draws for it: the element a part belongs to, the first end of a
            // line's element, a note's own node.
            let shown = match crate::notation_ui::of(shell.notation_uis, store, o) {
                Some(ui) => ui.shown(store, o),
                None => Some(o),
            };
            let nodes: Vec<Obj> = match shown {
                Some(n) if store.class_of(n).ok() == Some(NODE) => vec![n],
                Some(e) => archforge_diagram::views_of(store, e).2,
                None => Vec::new(),
            };
            let active = shell.canvas.active.and_then(|a| store.by_uuid(a));
            let node = nodes.iter().copied().find(|n| archforge_diagram::diagram_of(store, *n) == active).or_else(|| nodes.first().copied());
            let target = node.and_then(|n| {
                let d = archforge_diagram::diagram_of(store, n)?;
                Some((store.uuid(d).ok()?, store.uuid(n).ok()?))
            });
            if let Some((d, n)) = target {
                // The tab gone to may draw a scene of Effective contents itself.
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project named Shop, its ids from a counter.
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

    /// Every word must be found, and the name itself, then its start, then a word's start inside
    /// it comes first.
    #[test]
    fn the_index_finds_diagrams_and_elements_best_answers_first() {
        let mut s = session();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &json!({ "name": "shop" })).unwrap().value);
        let order = id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Order" })).unwrap().value);
        id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Customer_order" })).unwrap().value);
        s.execute("sketch.attribute.add", &json!({ "class": order, "name": "order_id" })).unwrap();
        s.execute("diagram.add", &json!({ "kind": crate::tests::SKETCH, "element": schema, "name": "Orders" })).unwrap();
        let index = index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc(), &mut Folds::default());
        let (diagrams, elements) = hits(&index, "order");
        assert_eq!(diagrams.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Orders"]);
        // The element named so first, then what starts so, then a word inside a name.
        assert_eq!(elements.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Order", "order_id", "Customer_order"]);
        // Every word must be found, in the name or where it lives.
        let (_, both) = hits(&index, "ORDER_ID order");
        assert_eq!(both.len(), 1);
        assert!(hits(&index, "nothing like it").1.is_empty());
    }

    /// A rebuild that keeps the last index's folds finds what the model holds now: a renamed class
    /// by its new name and never its old, an added one, and every row a fresh index has, in its
    /// order; it keeps only the texts this index holds.
    #[test]
    fn a_rebuild_with_the_last_folds_finds_what_the_model_holds_now() {
        let mut s = session();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &json!({ "name": "shop" })).unwrap().value);
        let order = id(s.execute("sketch.class.add", &json!({ "package": schema, "name": "Order" })).unwrap().value);
        s.execute("sketch.class.add", &json!({ "package": schema, "name": "Invoice" })).unwrap();
        let (kinds, uis) = (crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis());
        let mut folds = Folds::default();
        assert_eq!(hits(&index(kinds, uis, s.doc(), &mut folds), "order").1.len(), 1);
        s.execute("sketch.class.rename", &json!({ "class": order, "name": "Purchase" })).unwrap();
        s.execute("sketch.class.add", &json!({ "package": schema, "name": "Receipt" })).unwrap();
        let kept = index(kinds, uis, s.doc(), &mut folds);
        let fresh = index(kinds, uis, s.doc(), &mut Folds::default());
        let rows = |i: &[Entry], q: &str| hits(i, q).1.iter().map(|e| (e.label.clone(), e.detail.clone())).collect::<Vec<_>>();
        assert!(rows(&kept, "order").is_empty(), "the old name is gone");
        assert_eq!(rows(&kept, "purchase").len(), 1, "the new name is found");
        assert_eq!(rows(&kept, "receipt").len(), 1, "the added class is found");
        for q in ["shop", "class", "o", "invoice"] {
            assert_eq!(rows(&kept, q), rows(&fresh, q), "{q}");
        }
        assert!(!folds.kept.contains_key("Order"), "a text the index no longer holds is let go");
    }

    /// Capitals, accents and `ß` count for nothing, and the best answers still come first.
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
        let index = index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc(), &mut Folds::default());
        let labels = |query: &str| hits(&index, query).1.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels("PRUFUNG"), ["Prüfung", "prüfung_id", "Kunde_prüfung"]);
        assert_eq!(labels("bestellung"), ["Bestellungen prüfen"]);
        assert_eq!(labels("prufen"), ["Bestellungen prüfen"]);
        assert_eq!(labels("STRASSE"), ["Straße"]);
        // A zero-width space before the first word leaves the ranking to it.
        assert_eq!(labels("\u{200B} PRUFUNG"), ["Prüfung", "prüfung_id", "Kunde_prüfung"]);
        // A name past the row's cut is matched in full, its last letter's accent with it.
        let long = format!("{}Cafe\u{301}", "a".repeat(116));
        s.execute("sketch.class.add", &json!({ "package": schema, "name": long })).unwrap();
        assert_eq!(
            hits(&super::index(crate::tests::SCREENS.kinds(), crate::tests::SCREENS.notation_uis(), s.doc(), &mut Folds::default()), "cafe").1.len(),
            1
        );
    }

    /// A name starts with the first word only where the search would match it, after what folds
    /// to nothing: `ハ` doesn't start `バ`, whose voicing mark makes it another letter.
    #[test]
    fn a_name_starts_with_a_word_only_where_the_search_matches_it() {
        let fold = crate::home_search::fold;
        let entry = |label: &str| Entry {
            found: Found::Element(Uuid([1; 16])),
            icon: &icons::TABLE,
            label: label.into(),
            detail: String::new(),
            kind: 2,
            name: Arc::new(fold(label)),
            place: Arc::new(fold("")),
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
        // The cut never parts a letter from its voicing mark: ハ alone isn't kept.
        assert_eq!(cut(&format!("{}ハ\u{3099}", "a".repeat(119))), "a".repeat(119));
        assert_eq!((rank(&entry("ハ予定"), fold("ハ").as_str()), rank(&entry("バ"), fold("ハ").as_str())), (1, 3));
    }
}
