//! Drawing links on a UML structure diagram (AR-965): the Link tool joins the objects whose cards it
//! is dragged between, along an association whose ends they fit (`archforge_uml::links::offers`).
//!
//! With one such association the link is drawn at once; with several a menu opens at the card the
//! drag ended on, a row for each, saying which object sits at which end, and Escape or a press
//! outside it adds nothing. With none, the canvas's top says so, naming the objects, or that only an
//! association class fits them. The link and its line come as one undo step, the link then
//! selected. The tool starts and ends at objects alone: a class is refused in words, and a drop on
//! empty canvas adds nothing.

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::{links, objects};
use egui::Rect;
use serde_json::json;

use crate::uml_state::{UmlState, menus, uml, uml_mut};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::{NotationUi, Overlaid};
use archforge_shell_api::panels::{menu_noted_cx, refusal, run_cx};

/// The Link tool's key (`workspace.tools.object-link`).
pub(crate) const TOOL: &str = "object-link";
/// The menu of the associations that fit: its rows are this with `.{i}`.
pub const MENU_ID: &str = "workspace.canvas.link.association";

/// An end of a link being drawn: an object and the card it was picked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkEnd {
    pub object: Uuid,
    pub node: Uuid,
}

/// A link that could be drawn: its association, and what sits at its ends, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub association: Uuid,
    pub ends: Vec<LinkEnd>,
}

/// The several links that could join the objects picked on `diagram`, while their menu is open at
/// the card `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choosing {
    pub diagram: Uuid,
    pub at: Uuid,
    pub choices: Vec<Choice>,
}

/// Why the Link tool starts no line at `element`, when it does not: it joins objects alone.
pub(crate) fn start_problem(store: &Store, element: Obj) -> Option<String> {
    (!objects::is_object(store, element)).then(joins)
}

/// What a link joins, said where the tool meets anything but an object.
fn joins() -> String {
    tr("A link joins objects; the Relationship tool joins classes")
}

/// The end a link has at the card `node`: the object it shows, if it shows one.
fn end_at(store: &Store, node: Uuid) -> Option<LinkEnd> {
    let shown = store.get(store.by_uuid(node)?, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
    let object = store.uuid(shown).ok().filter(|_| objects::is_object(store, shown))?;
    Some(LinkEnd { object, node })
}

/// Links the objects of two cards of diagram `d`, the one the drag began on first ([`link`]); a
/// card of anything else is refused in words.
pub(crate) fn connect(cx: &mut Ctx, d: Obj, from_node: Uuid, to_node: Uuid) {
    cx.canvas.notice = None;
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let (Some(from), Some(to)) = (end_at(store, from_node), end_at(store, to_node)) else {
        cx.canvas.notice = Some(joins());
        return;
    };
    let Ok(diagram) = store.uuid(d) else { return };
    link(cx, diagram, &[from, to]);
}

/// A drag let go on empty canvas: a link joins objects the diagram shows, so nothing is added.
pub(crate) fn dropped_on_nothing(cx: &mut Ctx) {
    cx.canvas.notice = Some(tr("A link joins two objects: let it go on an object"));
}

/// Draws the link that joins the objects of `ends` on `diagram`: the one that could, at once; of
/// several, the one picked in the menu this opens at the last of them. When none could, it says so.
fn link(cx: &mut Ctx, diagram: Uuid, ends: &[LinkEnd]) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(picked) = ends.iter().map(|e| store.by_uuid(e.object)).collect::<Option<Vec<Obj>>>() else { return };
    let choices: Vec<Choice> = links::offers(store, &picked).iter().filter_map(|offer| choice(store, offer, ends)).collect();
    match (choices.as_slice(), ends.last()) {
        ([], _) => cx.canvas.notice = Some(none_fits(cx.notation_uis, store, &picked)),
        ([only], _) => add(cx, diagram, only),
        (_, Some(last)) => {
            let at = last.node;
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.choosing = Some(Choosing { diagram, at, choices });
                cx.panels.menu = Some(menus::LINK_ASSOCIATION);
            }
        }
        _ => {}
    }
}

/// The link `offer` makes of the cards picked: each end's object on the card it was picked on.
fn choice(store: &Store, offer: &links::Offer, picked: &[LinkEnd]) -> Option<Choice> {
    let mut left = picked.to_vec();
    let seated = offer.ends.iter().map(|o| {
        let id = store.uuid(*o).ok()?;
        Some(left.remove(left.iter().position(|e| e.object == id)?))
    });
    Some(Choice { ends: seated.collect::<Option<Vec<LinkEnd>>>()?, association: store.uuid(offer.association).ok()? })
}

/// Why no link joins `objects`, in the user's words: the model's, when an association class would
/// have fitted them, else that no association does, naming them.
fn none_fits(uis: &[&'static dyn NotationUi], store: &Store, picked: &[Obj]) -> String {
    let link_object = links::link_object(store, picked).and_then(|offer| offer.refusal(store)).and_then(|e| e.reason);
    if let Some(words) = link_object.and_then(|reason| archforge_shell_api::panels::said(uis, &reason)) {
        return words;
    }
    let named: Vec<String> = picked.iter().map(|o| objects::header(store, *o)).collect();
    match named.as_slice() {
        [first, second] => {
            fmt(&tr("No association joins {first} and {second}. Draw one between their classes first."), &[("first", first), ("second", second)])
        }
        _ => fmt(&tr("No association has an end for each of {objects}."), &[("objects", &named.join(", "))]),
    }
}

/// Adds the link `choice` to the model and its line to `diagram`, as one undo step, and selects it.
/// A refusal is said at the canvas's top and leaves neither.
fn add(cx: &mut Ctx, diagram: Uuid, choice: &Choice) {
    let Some(session) = cx.session.as_mut() else { return };
    let (objects, cards): (Vec<String>, Vec<String>) = choice.ends.iter().map(|e| (e.object.to_string(), e.node.to_string())).unzip();
    let out = session.batch(&tr("Add link"), |b| {
        let made = b.execute("uml.link.add", &json!({ "association": choice.association.to_string(), "ends": objects }))?;
        if let [from, to] = cards.as_slice() {
            b.execute("diagram.connect", &json!({ "diagram": diagram.to_string(), "element": made.get("id"), "source": from, "target": to }))?;
        }
        Ok(())
    });
    match out {
        Ok(o) => {
            if let Some(id) = o.value.get(0).and_then(|v| v.get("id")).and_then(|v| v.as_str())
                && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id] }))
            {
                cx.canvas.notice = Some(e);
            }
        }
        Err(e) => cx.canvas.notice = Some(refusal(cx.notation_uis, &e)),
    }
}

/// Closes the menu of several links once it no longer holds on the centre `canvas` shows: its
/// diagram is not the open one, or a card or an association it offers is gone.
pub(crate) fn retain(state: &mut UmlState, canvas: &archforge_shell_api::canvas::State, store: &Store) {
    let alive = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.is_alive(o));
    let offered = |c: &Choice| alive(&c.association) && c.ends.iter().all(|e| alive(&e.object) && alive(&e.node));
    if state.choosing.as_ref().is_some_and(|c| canvas.active != Some(c.diagram) || !c.choices.iter().all(offered)) {
        state.choosing = None;
    }
}

/// Draws the menu of several links at the card it is open for, under the part of it the canvas
/// shows, and reads it: a row picked draws its link; closed otherwise, by Escape, a press outside it
/// or another menu, it adds nothing, and the canvas takes nothing from that press.
pub(crate) fn menu(cx: &mut Ctx, ui: &egui::Ui, on: &Overlaid<'_>) {
    let Some(open) = uml(cx.notation_states).and_then(|uml| uml.choosing.clone()) else { return };
    let close = |cx: &mut Ctx| {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.choosing = None;
        }
    };
    let held = cx.panels.menu == Some(menus::LINK_ASSOCIATION);
    let shown =
        cx.session.as_ref().map(|s| s.doc()).filter(|st| held && !cx.looking_only && st.uuid(on.d).ok() == Some(open.diagram)).and_then(|st| {
            let card = on.view.rect(&archforge_diagram::grid::bounds_of(st, st.by_uuid(open.at)?));
            let said: Option<Vec<(String, String)>> = open.choices.iter().map(|c| said(st, c)).collect();
            Some((Rect::from_min_max(on.r.clamp(card.min), on.r.clamp(card.max)), said?))
        });
    let Some((anchor, said)) = shown else {
        if held {
            cx.panels.menu = None;
        }
        close(cx);
        return;
    };
    let (items, notes): (Vec<String>, Vec<String>) = said.into_iter().unzip();
    let picked = menu_noted_cx(cx, ui, on.p, anchor, MENU_ID, &items, &notes, &[]);
    if let Some(choice) = picked.and_then(|i| open.choices.get(i)) {
        close(cx);
        add(cx, open.diagram, choice);
    } else if cx.panels.menu != Some(menus::LINK_ASSOCIATION) {
        close(cx);
        cx.canvas.dismissing |= ui.input(|i| i.pointer.any_pressed());
    }
}

/// A row of the menu: the link's association, and the object at each of its ends
/// ([`links::Offer::text`]).
fn said(store: &Store, choice: &Choice) -> Option<(String, String)> {
    let ends = choice.ends.iter().map(|e| store.by_uuid(e.object)).collect::<Option<Vec<Obj>>>()?;
    Some(links::Offer { association: store.by_uuid(choice.association)?, ends }.text(store))
}
