//! Links in the shell (AR-968): a link is an ordinary row of its package in Models, after the
//! package's objects, in its order, its label its ends (`don —father/son— jim`,
//! `archforge_uml::links::row_text`), which the filter matches. It opens onto nothing: its slots
//! are its ends, which its text says. It has no name, so it never renames in place, and Delete
//! removes it with its slots, which go unsaid. The search finds a link by the same text, `Link ·
//! Snapshots` beside it, after the objects, and chosen, it brings into view the object its first end
//! names (AR-934).
//!
//! Its Properties (AR-966) say what it is of and where, `Link of parenthood · in package Snapshots ·
//! model`, under the same text; then its association, a row that selects it, and its ends, each with
//! the object there, which the list of [`crate::uml_object_pick`] changes for another the end takes.

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::{links, nary, objects};
use egui::{Rect, pos2, vec2};
use serde_json::json;

use crate::uml_object_pick::{self, Pick, Picked};
use crate::uml_state::{menus, uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_core::name_of;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
use archforge_shell_api::notation_ui::{Row, Tree, Words};
use archforge_shell_api::panels::{self, FIELD, PAD, ROW, run_cx, section_cx};
use archforge_shell_api::widgets::egui_id;

/// The row of a link's association, and the select of each of its ends, with `.{place}`.
pub const ASSOCIATION_ID: &str = "workspace.properties.link.association";
pub const END_ID: &str = "workspace.properties.link.end";

pub(crate) fn is_plain_link(store: &Store, o: Obj) -> bool {
    links::is_link(store, o) && !objects::is_object(store, o)
}

/// The package that holds the link `l`: where it belongs in Models and where `+` adds beside it.
pub(crate) fn home_of(store: &Store, l: Obj) -> Option<Obj> {
    is_plain_link(store, l).then(|| archforge_uml::commands::package_of(store, l)).flatten()
}

/// The rows of the links `package` holds, at `depth`, in its order, each its text; a row whose
/// text holds the filter shows.
pub(crate) fn rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    links::links(store, package)
        .into_iter()
        .filter(|l| is_plain_link(store, *l))
        .filter_map(|l| {
            let label = links::row_text(store, l);
            if t.matches(&label) { t.row(l, depth, "link", &icons::LINK, label) } else { None }
        })
        .collect()
}

/// The link whose Properties `o` shows: itself, or the one `o` is a slot of.
pub(crate) fn shown_by(store: &Store, o: Obj) -> Option<Obj> {
    let slot = store.class_of(o).ok() == Some(archforge_uml::SLOT);
    let l = if slot { store.container(o).ok().flatten()?.0 } else { o };
    is_plain_link(store, l).then_some(l)
}

/// How Properties names the link `l`, its title its text.
pub(crate) fn words(store: &Store, l: Obj) -> Words {
    let named = |o: Option<Obj>| o.map(|o| name_of(store, o)).unwrap_or_default();
    let (association, package) = (named(links::association_of(store, l)), named(archforge_uml::commands::package_of(store, l)));
    let kind = if association.is_empty() {
        fmt(&tr("Link · in package {package} · model"), &[("package", &package)])
    } else {
        fmt(&tr("Link of {association} · in package {package} · model"), &[("association", &association), ("package", &package)])
    };
    Words { kind, word: tr_ctx("uml", "Link"), this: tr("This link"), on_this: tr("On this link · {n}"), name: links::row_text(store, l) }
}

struct End {
    end: Uuid,
    label: String,
    type_name: String,
    object: Option<(Uuid, String)>,
}

/// An association's text, or its kind's word when neither it nor an end of it has one.
pub(crate) fn association_said(text: String) -> String {
    if text.is_empty() { tr("Association") } else { text }
}

/// Ends whose labels read alike are counted, `Person, 1 of 2`; one without a role or a type, as a
/// file may leave it, is said by its place, `End 1` ([`end_labels`]).
fn ends(store: &Store, l: Obj) -> Vec<End> {
    let held = links::link_ends(store, l);
    let labels = end_labels(store, &held.iter().map(|(e, _)| *e).collect::<Vec<Obj>>());
    let end = |((e, o), label): ((Obj, Option<Obj>), String)| {
        Some(End {
            end: store.uuid(e).ok()?,
            label,
            type_name: nary::end_type(store, e).map(|ty| name_of(store, ty)).unwrap_or_default(),
            object: o.and_then(|o| Some((store.uuid(o).ok()?, objects::header(store, o)))),
        })
    };
    held.into_iter().zip(labels).filter_map(end).collect()
}

/// How Properties labels each of `ends`, an association's ends in its order, a link's panel and a link
/// object's slots alike: by its role or else its type's name ([`links::end_word`]), those that read
/// alike counted, `Person, 1 of 2`, and one with neither, as a file may leave it, by its place, `End 1`.
pub(crate) fn end_labels(store: &Store, ends: &[Obj]) -> Vec<String> {
    let mut labels: Vec<String> = ends.iter().map(|e| links::end_word(store, *e)).collect();
    for (i, label) in labels.iter_mut().enumerate().filter(|(_, label)| label.is_empty()) {
        *label = fmt(&tr("End {n}"), &[("n", &(i + 1).to_string())]);
    }
    let reads: Vec<String> = labels.iter().map(|label| label.to_lowercase()).collect();
    for (i, label) in labels.iter_mut().enumerate() {
        let alike: Vec<usize> = (0..reads.len()).filter(|j| reads.get(*j) == reads.get(i)).collect();
        if let Some(n) = alike.iter().position(|j| *j == i).filter(|_| alike.len() > 1) {
            let (n, count) = ((n + 1).to_string(), alike.len().to_string());
            *label = fmt(&tr("{package}, {n} of {count}"), &[("package", label), ("n", &n), ("count", &count)]);
        }
    }
    labels
}

/// What the list of an end's objects was opened over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    link: Uuid,
    end: Uuid,
    object: Option<Uuid>,
}

impl End {
    fn over(&self, link: Uuid) -> Opened {
        Opened { link, end: self.end, object: self.object.as_ref().map(|(o, _)| *o) }
    }
}

pub(crate) fn body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, mut y: f32, l: Obj) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Ok(link) = store.uuid(l) else { return };
    let association = links::association_of(store, l).and_then(|a| Some((store.uuid(a).ok()?, association_said(links::association_text(store, a)))));
    let ends = ends(store, l);
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    if let Some((a, text)) = association {
        let (clicked, _) = crate::uml_profiles::row(cx, ui, p, pos2(left, y), width, ASSOCIATION_ID, &text, &icons::LINK, false, false);
        if clicked {
            panels::select_element_cx(cx, a);
        }
        y += ROW + 10.0;
    }
    let title = fmt(&tr("Ends · {n}"), &[("n", &ends.len().to_string())]);
    y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0);
    let open = cx.panels.menu.and_then(|m| m.index_in(menus::LINK_END));
    let mut under = None;
    for (i, end) in ends.iter().enumerate() {
        let field = end_select(cx, ui, p, Rect::from_min_size(pos2(left, y), vec2(width, 17.0 + FIELD)), i, end, link);
        if open == Some(i) {
            under = Some((end, field));
        }
        y = field.bottom() + 12.0;
    }
    cx.registry.reach_past(y);
    let Some(i) = open.filter(|i| cx.panels.menu == Some(menus::LINK_END.at(*i))) else { return };
    let opened = uml(cx.notation_states).and_then(|uml| uml.link_end);
    match under.filter(|(end, _)| opened == Some(end.over(link))) {
        Some((end, field)) => list(cx, ui, p, i, end, link, field),
        None => {
            cx.panels.menu = None;
            // Or an Enter meant for the list would open it again.
            ui.memory_mut(|m| m.surrender_focus(egui_id(&format!("{END_ID}.{i}"))));
            cx.panels.notice = Some(tr(crate::uml_slots::MEANWHILE));
        }
    }
}

/// The end's label at the top of `at` and the select of its object under it; gives the select's box.
fn end_select(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, i: usize, end: &End, link: Uuid) -> Rect {
    let menu = menus::LINK_END.at(i);
    let was_open = cx.panels.menu == Some(menu);
    if was_open {
        uml_object_pick::take_keys(cx, ui);
    }
    ux::text(ui.painter(), at.min, &end.label, types::CAPTION, p.text_secondary, Some(at.width()));
    let field = Rect::from_min_max(pos2(at.left(), at.top() + 17.0), at.max);
    ui.painter().rect_filled(field, 6.0, p.field);
    let (shown, ink) = end.object.as_ref().map_or_else(|| (tr("no object"), p.text_muted), |(_, header)| (header.clone(), p.text));
    let said = format!("{}: {shown}", end.label);
    let resp = crate::uml_values::select(cx, ui, p, field, field.right() - 28.0, &format!("{END_ID}.{i}"), (&shown, ink), said);
    panels::focus_ring(ui.painter(), p, field, 6.0, &resp);
    panels::select_pressed(cx, ui, &resp, menu);
    if cx.looking_only {
        cx.panels.menu = cx.panels.menu.filter(|m| *m != menu);
    }
    let open = cx.panels.menu == Some(menu);
    if open && !was_open {
        uml_object_pick::open(cx);
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.link_end = Some(end.over(link));
        }
        resp.request_focus();
        ui.ctx().request_repaint();
    }
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(open));
    field
}

fn list(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, i: usize, end: &End, link: Uuid, field: Rect) {
    let pick = Pick {
        feature: end.end,
        takes: links::candidates,
        of: &end.type_name,
        id: &format!("{END_ID}.{i}"),
        at: field,
        current: end.object.as_ref().map(|(o, _)| *o),
        taken: &[],
        offers_not_shown: false,
    };
    let Some(Picked::Object(to)) = uml_object_pick::list(cx, ui, p, &pick) else { return };
    let params = json!({ "link": link.to_string(), "end": i, "object": to.to_string() });
    cx.panels.notice = run_cx(cx, "uml.link.reconnect", params).err();
}
