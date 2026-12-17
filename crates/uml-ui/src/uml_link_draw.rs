//! Drawing links on a UML structure diagram (AR-965): the Link tool joins objects along an
//! association whose ends they fit (`archforge_uml::links::offers`). It is dragged from one object to
//! another, or clicks each in turn, for a link of more than two.
//!
//! With one such association the link is drawn at once; with several a menu opens at the object
//! picked last, a row for each, saying which object sits at which end, and Escape or a press outside
//! it adds nothing. With none, the canvas's top says so, naming the objects, or that only an
//! association class fits them. The link and its figure come as one undo step, the link then
//! selected. The tool takes objects alone: a class is refused in words, and a drop on empty canvas
//! adds nothing.
//!
//! The objects clicked are a draft the shell keeps and draws alone, as an n-ary association's
//! ([`crate::uml_nary::Preview`]), but that two are joined by a line, as their link would be: the
//! diamond shows from the third. Enter, or a double click on the last, finishes at two or more;
//! Backspace drops the last; Escape, a click on empty canvas, another tool or another diagram drops
//! the draft. An object clicked twice is at two ends.

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::{links, nary, objects};
use egui::Rect;
use serde_json::json;

use crate::uml_state::{UmlState, menus, uml, uml_mut};
use crate::ux::Palette;
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::editing::Action;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::kinds::Press;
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

/// A link under way on a diagram, before anything of it is in the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Linking {
    /// The objects clicked so far, one or more, in order.
    Draft { diagram: Uuid, ends: Vec<LinkEnd> },
    /// The several links that could join the objects picked, while their menu is open at the card
    /// `at`.
    Choosing { diagram: Uuid, at: Uuid, choices: Vec<Choice> },
}

/// How many objects a link joins at least.
const MIN_ENDS: usize = 2;

/// Why the Link tool starts no line at `element`, when it does not: it joins objects alone.
pub(crate) fn start_problem(store: &Store, element: Obj) -> Option<String> {
    (!objects::is_object(store, element)).then(joins)
}

/// Whether the Link tool is armed on a UML structure diagram.
fn armed(cx: &CtxRef) -> bool {
    cx.canvas.tool == Tool::Connect(TOOL) && crate::uml_nary::on_class_diagram(cx)
}

/// The objects clicked so far on the open diagram.
fn draft(cx: &Ctx) -> Vec<LinkEnd> {
    match uml(cx.notation_states).and_then(|uml| uml.link.as_ref()) {
        Some(Linking::Draft { diagram, ends }) if cx.canvas.active == Some(*diagram) => ends.clone(),
        _ => Vec::new(),
    }
}

fn set(cx: &mut Ctx, link: Option<Linking>) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.link = link;
    }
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

/// What a click of the armed tool does ([`archforge_shell_api::kinds::DiagramKind::pointer`]): on a
/// card it picks the link's next end, or finishes; anywhere else it drops the drawing. A drag is not
/// the drawing's: the canvas draws it as any connecting tool's.
pub(crate) fn pointer(cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
    let at = press.at.filter(|_| press.clicked && armed(cx))?;
    let (d, double) = (press.d, press.double);
    Some(match (press.node_at)(at).and_then(|n| press.store.uuid(n).ok()) {
        Some(node) => Action::Own(Box::new(move |cx| click(cx, d, node, double))),
        None => Action::Own(Box::new(cancel)),
    })
}

/// A click of the armed tool on the card `node` of diagram `d`: its object becomes the draft's next
/// end. A double click on the last one finishes once there are two, its first click having picked it.
fn click(cx: &mut Ctx, d: Obj, node: Uuid, double: bool) {
    cx.canvas.notice = None;
    let mut ends = draft(cx);
    if double && ends.len() >= MIN_ENDS && ends.last().is_some_and(|last| last.node == node) {
        finish(cx);
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let (Some(end), Ok(diagram)) = (end_at(store, node), store.uuid(d)) else {
        cx.canvas.notice = Some(joins());
        return;
    };
    if ends.len() >= nary::MAX_ENDS {
        cx.canvas.notice = Some(fmt(&tr("An association takes at most {n} ends"), &[("n", &nary::MAX_ENDS.to_string())]));
        return;
    }
    ends.push(end);
    set(cx, Some(Linking::Draft { diagram, ends }));
}

/// Drops the draft and hands back to Select: nothing is written.
fn cancel(cx: &mut Ctx) {
    set(cx, None);
    cx.canvas.tool = Tool::Select;
}

/// Links the objects clicked, two or more; with fewer it says what is missing and keeps the draft.
fn finish(cx: &mut Ctx) {
    let ends = draft(cx);
    match cx.canvas.active.filter(|_| ends.len() >= MIN_ENDS) {
        Some(diagram) => link(cx, diagram, &ends),
        None => cx.canvas.notice = Some(tr("A link joins two objects or more: click another object")),
    }
}

/// The keys while the tool is armed: Enter finishes, Backspace (or Delete) drops the last object
/// while there is one, Escape cancels. True when a key was taken.
pub(crate) fn keys(cx: &mut Ctx, ui: &egui::Ui) -> bool {
    if !armed(&cx.cx_ref()) {
        return false;
    }
    let pressed = |key| ui.input(|i| i.key_pressed(key));
    if pressed(egui::Key::Escape) {
        cancel(cx);
        return true;
    }
    if pressed(egui::Key::Enter) {
        finish(cx);
        return true;
    }
    let mut ends = draft(cx);
    // Before the first object it reaches the selection's removal, as everywhere else.
    if !(pressed(egui::Key::Backspace) || pressed(egui::Key::Delete)) || ends.pop().is_none() {
        return false;
    }
    let left = cx.canvas.active.filter(|_| !ends.is_empty()).map(|diagram| Linking::Draft { diagram, ends });
    set(cx, left);
    true
}

/// The hint at the canvas's top while the tool is armed: how a link is drawn, then how many ends it
/// has and what the keys do.
pub(crate) fn hint_bar(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
    if !armed(&cx.cx_ref()) {
        return;
    }
    let (main, keys) = match u64::try_from(draft(cx).len()).unwrap_or(u64::MAX) {
        0 => (tr("Link: drag from one object to another, or click each in turn"), tr("Esc cancels")),
        n => (
            trn("Link · {n} end — click an object for the next end", "Link · {n} ends — click an object for the next end", n),
            tr("Enter finishes at 2+ · Backspace drops the last · Esc cancels"),
        ),
    };
    crate::uml_nary::draw_hint(cx, ui, p, r, below, &main, &keys);
}

/// What the canvas draws over the diagram for a link under way: the draft's preview, or the menu of
/// several links.
pub(crate) fn overlay(cx: &mut Ctx, ui: &egui::Ui, on: &Overlaid<'_>) {
    if armed(&cx.cx_ref())
        && cx.canvas.gesture.is_none()
        && let Some(store) = cx.session.as_ref().map(|s| s.doc())
    {
        let nodes: Vec<Uuid> = draft(cx).iter().map(|e| e.node).collect();
        let takes = |node: Uuid| end_at(store, node).is_some();
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|at| on.r.contains(*at));
        let preview = crate::uml_nary::Preview { nodes: &nodes, texts: &[], diamond_from: nary::MIN_ENDS, takes: &takes };
        preview.draw(cx, &ui.painter().with_clip_rect(on.r), on.p, on.view, on.d, pointer);
    }
    menu(cx, ui, on);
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
            set(cx, Some(Linking::Choosing { diagram, at, choices }));
            cx.panels.menu = Some(menus::LINK_ASSOCIATION);
            cx.canvas.tool = Tool::Select;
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

/// Adds the link `choice` to the model and its figure to `diagram`, as one undo step: a line between
/// its two objects, or a diamond among its three or more with a leg to each. The link is then
/// selected and the tool put down. A refusal is said at the canvas's top and leaves all as it was.
fn add(cx: &mut Ctx, diagram: Uuid, choice: &Choice) {
    let Some(session) = cx.session.as_mut() else { return };
    let nodes: Vec<Uuid> = choice.ends.iter().map(|e| e.node).collect();
    let Some(place) = crate::uml_nary::diamond_place(&crate::uml_nary::cards(session.doc(), &nodes)) else { return };
    let (objects, cards): (Vec<String>, Vec<String>) = choice.ends.iter().map(|e| (e.object.to_string(), e.node.to_string())).unzip();
    let diagram = diagram.to_string();
    let out = session.batch(&tr("Add link"), |b| {
        let made = b.execute("uml.link.add", &json!({ "association": choice.association.to_string(), "ends": objects }))?;
        if let [from, to] = cards.as_slice() {
            b.execute("diagram.connect", &json!({ "diagram": diagram, "element": made.get("id"), "source": from, "target": to }))?;
            return Ok(());
        }
        let id = made.get("id").and_then(|id| id.as_str()).unwrap_or_default();
        let slots: Vec<String> =
            made.get("slots").and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
        crate::uml_nary::place_diamond(b, &diagram, id, &place, slots.iter().zip(&cards))
    });
    match out {
        Ok(o) => {
            cancel(cx);
            if let Some(id) = o.value.get(0).and_then(|v| v.get("id")).and_then(|v| v.as_str())
                && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id] }))
            {
                cx.canvas.notice = Some(e);
            }
        }
        Err(e) => cx.canvas.notice = Some(refusal(cx.notation_uis, &e)),
    }
}

/// Drops what is under way once it no longer holds on the centre `canvas` shows: its diagram is not
/// the open one, an object, a card or an association of it is gone, or, for a draft, another tool is
/// armed.
pub(crate) fn retain(state: &mut UmlState, canvas: &archforge_shell_api::canvas::State, store: &Store) {
    let alive = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.is_alive(o));
    let picked = |ends: &[LinkEnd]| ends.iter().all(|e| alive(&e.object) && alive(&e.node));
    let keep = match &state.link {
        None => true,
        Some(Linking::Draft { diagram, ends }) => canvas.active == Some(*diagram) && canvas.tool == Tool::Connect(TOOL) && picked(ends),
        Some(Linking::Choosing { diagram, choices, .. }) => {
            canvas.active == Some(*diagram) && choices.iter().all(|c| alive(&c.association) && picked(&c.ends))
        }
    };
    if !keep {
        state.link = None;
    }
}

/// The link a line or a diamond of `element` shows: itself, or that of an n-ary link's leg, whose
/// element is a slot.
pub(crate) fn link_shown(store: &Store, element: Obj) -> Option<Obj> {
    links::leg_of(store, element).map(|leg| leg.link).or_else(|| links::is_link(store, element).then_some(element))
}

/// The link and the place of the end that moves when an end of the line of `element` is dragged,
/// its source or its target: a binary link's line has both, an n-ary link's leg only its object's.
/// None for a line that is no link's.
pub(crate) fn end_dragged(store: &Store, element: Obj, source: bool) -> Option<(Obj, usize)> {
    let link = link_shown(store, element)?;
    let end = match links::leg_of(store, element) {
        Some(leg) => nary::ends(store, leg.association).iter().position(|e| *e == leg.end)?,
        None => usize::from(!source),
    };
    Some((link, end))
}

/// Moves the end `end` of `link` onto the object of the card `to_node`, its line or leg following on
/// every diagram, one undo step; let go on its own object it changes nothing. A card of anything
/// else, and an object its association's end does not take, is refused in words.
pub(crate) fn reconnect(cx: &mut Ctx, link: Obj, end: usize, to_node: Uuid) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(to) = end_at(store, to_node) else {
        cx.canvas.notice = Some(joins());
        return;
    };
    let now = links::link_ends(store, link).get(end).and_then(|(_, o)| *o);
    let (Ok(id), false) = (store.uuid(link), now.is_some() && now == store.by_uuid(to.object)) else { return };
    if let Err(e) = run_cx(cx, "uml.link.reconnect", json!({ "link": id.to_string(), "end": end, "object": to.object.to_string() })) {
        cx.canvas.notice = Some(e);
    }
}

/// Draws the menu of several links at the card it is open for, under the part of it the canvas
/// shows, and reads it: a row picked draws its link; closed otherwise, by Escape, a press outside it
/// or another menu, it adds nothing, and the canvas takes nothing from that press.
fn menu(cx: &mut Ctx, ui: &egui::Ui, on: &Overlaid<'_>) {
    let Some(Linking::Choosing { diagram, at, choices }) = uml(cx.notation_states).and_then(|uml| uml.link.clone()) else { return };
    let held = cx.panels.menu == Some(menus::LINK_ASSOCIATION);
    let shown = cx.session.as_ref().map(|s| s.doc()).filter(|st| held && !cx.looking_only && st.uuid(on.d).ok() == Some(diagram)).and_then(|st| {
        let card = on.view.rect(&archforge_diagram::grid::bounds_of(st, st.by_uuid(at)?));
        let said: Option<Vec<(String, String)>> = choices.iter().map(|c| said(st, c)).collect();
        Some((Rect::from_min_max(on.r.clamp(card.min), on.r.clamp(card.max)), said?))
    });
    let Some((anchor, said)) = shown else {
        if held {
            cx.panels.menu = None;
        }
        set(cx, None);
        return;
    };
    let (items, notes): (Vec<String>, Vec<String>) = said.into_iter().unzip();
    let picked = menu_noted_cx(cx, ui, on.p, anchor, MENU_ID, &items, &notes, &[]);
    if let Some(choice) = picked.and_then(|i| choices.get(i)) {
        set(cx, None);
        add(cx, diagram, choice);
    } else if cx.panels.menu != Some(menus::LINK_ASSOCIATION) {
        set(cx, None);
        cx.canvas.dismissing |= ui.input(|i| i.pointer.any_pressed());
    }
}

/// A row of the menu: the link's association, and the object at each of its ends
/// ([`links::Offer::text`]).
fn said(store: &Store, choice: &Choice) -> Option<(String, String)> {
    let ends = choice.ends.iter().map(|e| store.by_uuid(e.object)).collect::<Option<Vec<Obj>>>()?;
    Some(links::Offer { association: store.by_uuid(choice.association)?, ends }.text(store))
}
