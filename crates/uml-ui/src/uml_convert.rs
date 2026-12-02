//! The conversion review (402-N1): Change kind in a dependency's Properties opens it over the
//! window, behind a veil, as R5 draws it. A fixed header names the change (`Dependency → Package
//! import`); under it the body scrolls: the kind it becomes, the two ends under the roles the new
//! kind gives them, a Visibility for an import, never assumed, then what the change does and the
//! fields it removes, or why it is refused, as `uml.relationship.convert.preview` reads them from
//! the session for the revision shown; the action footer stays at its foot. It writes nothing:
//! choosing a kind or a visibility only reads the preview again, Apply is off with its reason in
//! text (applying comes with 402-N3), and Cancel conversion or Escape closes it, the model, its
//! history and the selection as they were. A relationship gone, a version shown, or a selection
//! moved on closes it too.

use archforge_mof::{ClassId, Obj, Store, Uuid};
use archforge_uml::{DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE};
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_state::{menus, uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::panels::{Look, button_in, control_in, menu_cx, path_field_cx, refusal, select_field_cx};
use archforge_shell_api::widgets;

/// The review's automation id; its controls' are this with `.kind`, `.from`, `.to`,
/// `.visibility`, `.effects`, `.losses`, `.refusal`, `.apply` and `.cancel`.
pub const ID: &str = "workspace.properties.relationship.convert";
/// Change kind in a dependency's Properties, which opens the review.
pub const OPEN_ID: &str = "workspace.properties.dependency.change-kind";

/// The command the review reads.
const PREVIEW: &str = "uml.relationship.convert.preview";
/// The kinds a relationship changes to, by the preview's `target_kind`, with their classes.
const KINDS: [(&str, ClassId); 3] = [
    (archforge_uml::convert::TARGET_KINDS[0], DEPENDENCY),
    (archforge_uml::convert::TARGET_KINDS[1], PACKAGE_IMPORT),
    (archforge_uml::convert::TARGET_KINDS[2], PACKAGE_MERGE),
];
/// An import's visibilities, by the preview's `visibility`.
const VISIBILITIES: [&str; 2] = ["public", "private"];
/// The card's width in a window wide enough, its inset, and an action's side.
const WIDTH: f32 = 460.0;
const INSET: f32 = 24.0;
const BUTTON: f32 = 28.0;

/// An open review: the relationship, the kind and the visibility chosen so far, and the preview
/// last read, kept for the revision and choices it was read for.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub relationship: Uuid,
    /// The kind it becomes, by its place in the kinds; none until one is chosen.
    pub target: Option<usize>,
    /// An import's visibility, by its place in the visibilities; none until one is chosen.
    pub visibility: Option<usize>,
    read: Option<(archforge_engine::Revision, usize, Option<usize>, Result<Json, String>)>,
}

impl Review {
    /// A review of `relationship`, nothing chosen.
    pub fn new(relationship: Uuid) -> Review {
        Review { relationship, target: None, visibility: None, read: None }
    }
}

/// Change kind at `at` in the Properties of the relationship `id`, off while a version is shown;
/// a click opens the review. Gives the y under it.
pub(crate) fn entry(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: Uuid) -> f32 {
    let live = !cx.looking_only;
    let off = (!live).then(|| archforge_shell_api::panels::off_words_cx(&cx.cx_ref()));
    let (r, resp) = button_in(cx.registry, ui, p, OPEN_ID, at, &tr("Change kind"), Look::Secondary, live, off.as_deref());
    if resp.clicked()
        && let Some(state) = uml_mut(cx.notation_states)
    {
        state.convert = Some(Review::new(id));
    }
    r.bottom() + 12.0
}

/// Closes the review, and its menu with it, nothing written.
fn close(cx: &mut Ctx) {
    if let Some(state) = uml_mut(cx.notation_states) {
        state.convert = None;
    }
    if cx.panels.menu.is_some_and(|m| m == menus::CONVERT_KIND || m == menus::CONVERT_VISIBILITY) {
        cx.panels.menu = None;
    }
}

/// What the review shows of its relationship: its kind, and each end's kind, path and name.
struct Facts {
    from: ClassId,
    ends: [(String, Vec<String>, String); 2],
}

/// The facts of the relationship `id`; none once it is gone or is no kind the review converts.
fn facts(store: &Store, id: Uuid) -> Option<Facts> {
    let o = store.by_uuid(id)?;
    let from = store.class_of(o).ok().filter(|c| KINDS.iter().any(|(_, k)| k == c))?;
    let (a, b) = archforge_uml::figures::ends(store, o)?;
    let end = |e: Obj| (crate::uml_relate::end_kind(store, e), crate::uml_relate::end_parts(store, e), archforge_core::name_of(store, e));
    Some(Facts { from, ends: [end(a), end(b)] })
}

/// A kind's word.
fn kind_word(kind: ClassId) -> String {
    match kind {
        k if k == PACKAGE_IMPORT => tr("Package import"),
        k if k == PACKAGE_MERGE => tr("Package merge"),
        _ => tr("Dependency"),
    }
}

/// The roles a kind gives its two ends, the one it is drawn from first.
fn roles(kind: ClassId) -> [String; 2] {
    match kind {
        k if k == PACKAGE_IMPORT => [tr("Importing package"), tr("Imported package")],
        k if k == PACKAGE_MERGE => [tr("Receiving package"), tr("Merged package")],
        _ => [tr("Client"), tr("Supplier")],
    }
}

/// The preview of the review's choices, read from the session once per revision and choice and
/// kept: its body, or the refusal in the user's words; none until a kind is chosen.
fn read(cx: &mut Ctx, review: &Review) -> Option<Result<Json, String>> {
    let target = review.target?;
    let session = cx.session.as_mut()?;
    let at = session.token();
    if let Some((_, _, _, said)) = review.read.as_ref().filter(|(was, t, v, _)| *was == at && *t == target && *v == review.visibility) {
        return Some(said.clone());
    }
    let (kind, class) = KINDS.get(target)?;
    let mut params = json!({ "relationship": review.relationship.to_string(), "target_kind": kind });
    if let (true, Some(v), Some(fields)) = (*class == PACKAGE_IMPORT, review.visibility.and_then(|v| VISIBILITIES.get(v)), params.as_object_mut()) {
        fields.insert("visibility".to_string(), json!(v));
    }
    let said = session.execute(PREVIEW, &params).map(|o| o.value).map_err(|e| refusal(cx.notation_uis, &e));
    if let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
        open.read = Some((at, target, review.visibility, said.clone()));
    }
    Some(said)
}

/// What a change to `to` does, in sentences: what the new kind does between the ends `names`, what
/// the preview `body` says the old one stops doing (by each loss's code), and a merge not fully
/// verified.
fn effects(to: ClassId, names: [&str; 2], body: &Json) -> Vec<String> {
    let mut out = vec![match to {
        k if k == PACKAGE_IMPORT => {
            fmt(&tr("The members of {imported} become available in {importing}."), &[("imported", names[1]), ("importing", names[0])])
        }
        k if k == PACKAGE_MERGE => fmt(&tr("{receiving} takes in the contents of {merged}."), &[("receiving", names[0]), ("merged", names[1])]),
        _ => fmt(&tr("{client} depends on {supplier}."), &[("client", names[0]), ("supplier", names[1])]),
    }];
    for loss in body["losses"].as_array().into_iter().flatten().filter_map(|l| l["loss"].as_str()) {
        out.push(match loss {
            "importAvailability" => available_no_more(),
            "importReexport" => passed_on_no_more(),
            _ => merged_no_more(),
        });
    }
    if body["validation"]["status"] == "notFullyVerified" {
        out.push(tr("Not fully verified: the rules about what the two packages hold are not checked yet."));
    }
    out
}

/// What an import's loss says.
#[rustfmt::skip]
fn available_no_more() -> String {
    tr("The imported package's members are no longer available in the importing package through this import.")
}

/// What a public import's second loss says.
#[rustfmt::skip]
fn passed_on_no_more() -> String {
    tr("The importing package no longer passes the imported members on to the packages that import it.")
}

/// What a merge's loss says.
#[rustfmt::skip]
fn merged_no_more() -> String {
    tr("The receiving package no longer takes in the merged package's contents; no member of either package is deleted.")
}

/// The fields the preview `body` says are removed, each with its value, or that none is.
fn removed(body: &Json) -> Vec<String> {
    let out: Vec<String> = body["removed"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let value = f["value"].as_str().unwrap_or_default();
            let (field, value) = match f["field"].as_str() {
                Some("name") => (tr("Name"), value.to_string()),
                Some("visibility") => (tr("Visibility"), crate::uml_panel::visibility_word(value)),
                _ => (tr("Name expression"), value.to_string()),
            };
            fmt(&tr("{field}: {value}"), &[("field", &field), ("value", &value)])
        })
        .collect();
    if out.is_empty() { vec![tr("Nothing is removed.")] } else { out }
}

/// Draws the open review over the window, and reads it: a kind or a visibility picked reads the
/// preview again; Cancel conversion, or Escape with no menu open, closes it. It closes, nothing
/// written, once its relationship is gone or a version is shown.
pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(review) = uml(cx.notation_states).and_then(|u| u.convert.clone()) else { return };
    let Some(facts) = cx.session.as_ref().filter(|_| !cx.looking_only).and_then(|s| facts(s.doc(), review.relationship)) else {
        return close(cx);
    };
    let said = read(cx, &review);
    let window = ui.ctx().content_rect();
    let p = *p;
    egui::Area::new(widgets::egui_id(ID)).order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.painter().rect_filled(window, 0.0, p.scrim);
        // The veil takes every press outside the card, so nothing behind it does.
        let _ = ui.interact(window, widgets::egui_id(&format!("{ID}.veil")), Sense::click_and_drag());
        card(cx, ui, &p, window, (&review, &facts, said.as_ref()));
        ui.expand_to_include_rect(window);
    });
}

/// A section of the body at `y` from `top`: its `title`, then each of `lines` wrapped to `width`,
/// recorded as text under `id`. Gives the y under it.
fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (top, y, width): (egui::Pos2, f32, f32), id: &str, title: &str, lines: &[String]) -> f32 {
    let paint = ui.painter();
    let head = ux::text(paint, top + vec2(0.0, y), title, types::UI, p.text, Some(width));
    let mut below = head.bottom() + 8.0;
    for line in lines {
        below = ux::text(paint, pos2(top.x, below), line, types::SMALL, p.text, Some(width)).bottom() + 4.0;
    }
    widgets::announce(ui, cx.registry, id, Rect::from_min_max(head.min, pos2(top.x + width, below)), &lines.join(" "));
    below - top.y + 16.0
}

/// One of the footer's actions at `r`: Apply filled, Cancel bordered, each its icon, its accessible
/// name `name` and its hover `hint`; one not `live` is faded and takes no click. Gives whether it
/// was clicked.
#[allow(clippy::too_many_arguments, reason = "an action is drawn at its place with its look and words")]
fn action(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, id: &str, icon: &ux::Icon, name: &str, (live, hint): (bool, &str)) -> bool {
    let paint = ui.painter();
    let primary = id.ends_with(".apply");
    if primary {
        paint.rect_filled(r, 6.0, if live { p.accent_fill } else { p.accent_fill.gamma_multiply(0.45) });
    } else {
        paint.rect_stroke(r, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    let ink = if primary { p.on_accent } else { p.text_secondary };
    ux::icon_in(paint, Rect::from_center_size(r.center(), Vec2::splat(14.0)), icon, ink);
    control_in(cx.registry, ui, id, "button", r, live).on_hover_text(hint).accessible_name(name).clicked()
}

/// The review's card, centred in `window`: the header, the scrolling body and the footer, then the
/// open select's menu over them; a pick, Cancel conversion and Escape are read here.
fn card(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, (review, facts, said): (&Review, &Facts, Option<&Result<Json, String>>)) {
    let paint = ui.painter().clone();
    let target = review.target.and_then(|i| KINDS.get(i)).map(|(_, c)| *c);
    let width = WIDTH.min((window.width() - 32.0).max(0.0));
    let inner = (width - 2.0 * INSET).max(0.0);
    let from = kind_word(facts.from);
    let change = target.map_or_else(|| from.clone(), |t| archforge_shell_api::notation_ui::ends_label(&from, &kind_word(t)));
    let title = ux::galley_rows(&paint, &tr("Change relationship kind"), types::CARD_TITLE, p.text, Some(inner), 2);
    let subtitle = ux::galley_rows(&paint, &change, types::UI, p.text, Some(inner), 2);
    let header = INSET + title.size().y + 12.0 + subtitle.size().y + 20.0;
    let names = [facts.ends[0].2.as_str(), facts.ends[1].2.as_str()];
    let (changes, fields, refused) = match (target, said) {
        (Some(t), Some(Ok(body))) => (effects(t, names, body), Some(removed(body)), None),
        (_, Some(Err(why))) => (vec![tr("The relationship stays as it is.")], None, Some(why.clone())),
        _ => (Vec::new(), None, None),
    };
    // Apply's reason: the refusal where there is one, else what is missing or not built yet.
    let reason = match (target, &refused) {
        (None, _) => Some(tr("Choose the kind it becomes.")),
        (_, Some(_)) => None,
        _ => Some(tr("Applying a conversion is not available yet.")),
    };
    let actions = 2.0 * BUTTON + 16.0;
    let said_off = reason.as_ref().map(|r| ux::galley_rows(&paint, r, types::SMALL, p.text_secondary, Some((inner - actions - 16.0).max(0.0)), 3));
    let footer = 16.0 + said_off.as_ref().map_or(BUTTON, |g| g.size().y.max(BUTTON)) + INSET;
    // As tall as the body drawn last frame, within the window.
    let content = ui.data(|d| d.get_temp::<f32>(widgets::egui_id(&format!("{ID}.content")))).unwrap_or(BUTTON);
    let height = ((window.height() - 32.0).max(0.0)).min(header + content + footer);
    let dialog = Rect::from_center_size(window.center(), vec2(width, height));
    ux::shadow(&paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    let left = dialog.left() + INSET;
    let title_at = pos2(left, dialog.top() + INSET);
    let title_h = title.size().y;
    paint.galley(title_at, title, p.text.into());
    let heading = Rect::from_min_size(title_at, vec2(inner, title_h));
    let _ = ui.interact(heading, widgets::egui_id(&format!("{ID}.title")), Sense::hover()).accessible_name(tr("Change relationship kind"));
    paint.galley(pos2(left, title_at.y + title_h + 12.0), subtitle, p.text.into());
    // The body scrolls between the header and the footer, which stay in place.
    let body = Rect::from_min_max(pos2(dialog.left(), dialog.top() + header), pos2(dialog.right(), dialog.bottom() - footer));
    let mut scrolled = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    scrolled.set_clip_rect(body.intersect(ui.clip_rect()));
    let mut fields_at = (Rect::NOTHING, Rect::NOTHING);
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id(&format!("{ID}.body"))).auto_shrink([false, false]);
    scroll.show_viewport(&mut scrolled, |ui, viewport| {
        let top = pos2(left, body.top() - viewport.min.y);
        let value = target.map_or_else(|| tr("Choose…"), kind_word);
        let menu = menus::CONVERT_KIND;
        fields_at.0 = select_field_cx(cx, ui, p, top, inner, &format!("{ID}.kind"), &tr("New kind"), &value, menu);
        let mut y = fields_at.0.bottom() - top.y + 16.0;
        let roles = roles(target.unwrap_or(facts.from));
        for (i, ((kind, parts, _), role)) in facts.ends.iter().zip(roles).enumerate() {
            let id = format!("{ID}.{}", ["from", "to"][i]);
            y = path_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &id, &role, kind, parts).bottom() - top.y + 12.0;
        }
        if target == Some(PACKAGE_IMPORT) {
            let value = review.visibility.map_or_else(|| tr("Choose…"), |v| [tr("Public"), tr("Private")].into_iter().nth(v).unwrap_or_default());
            let menu = menus::CONVERT_VISIBILITY;
            fields_at.1 = select_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &format!("{ID}.visibility"), &tr("Visibility"), &value, menu);
            y = fields_at.1.bottom() - top.y + 16.0;
        }
        if !changes.is_empty() {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.effects"), &tr("Changes"), &changes);
        }
        if let Some(fields) = &fields {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.losses"), &tr("Fields removed"), fields);
        }
        if let Some(why) = &refused {
            // On the danger tint, its warning mark at its top left, as Properties' refusals are.
            let paint = ui.painter();
            let text = ux::galley_rows(paint, why, types::SMALL, p.text, Some((inner - 42.0).max(0.0)), 8);
            let r = Rect::from_min_size(top + vec2(0.0, y), vec2(inner, text.size().y + 20.0));
            paint.rect_filled(r, 6.0, p.danger_tint);
            ux::icon_in(paint, Rect::from_min_size(r.min + vec2(10.0, 11.5), Vec2::splat(14.0)), &icons::WARNING, p.danger);
            paint.galley(r.min + vec2(32.0, 10.0), text, p.text.into());
            widgets::announce(ui, cx.registry, &format!("{ID}.refusal"), r, why);
            y += r.height() + 12.0;
        }
        ui.allocate_rect(Rect::from_min_size(pos2(dialog.left(), top.y), vec2(width, y)), Sense::hover());
        ui.data_mut(|d| d.insert_temp(widgets::egui_id(&format!("{ID}.content")), y));
    });
    // The footer: Apply's reason, then Cancel conversion and Apply conversion, off.
    let row = dialog.bottom() - INSET - BUTTON;
    if let (Some(g), Some(words)) = (said_off, reason.as_deref()) {
        let r = Rect::from_min_size(pos2(left, dialog.bottom() - INSET - g.size().y.max(BUTTON)), g.size());
        paint.galley(r.min, g, p.text_secondary.into());
        widgets::announce(ui, cx.registry, &format!("{ID}.reason"), r, words);
    }
    let apply = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, row), Vec2::splat(BUTTON));
    let hint = reason.as_deref().or(refused.as_deref()).unwrap_or_default();
    action(cx, ui, p, apply, &format!("{ID}.apply"), &icons::TICK, &tr("Apply conversion"), (false, hint));
    let at = apply.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = action(cx, ui, p, at, &format!("{ID}.cancel"), &icons::CLOSE, &tr("Cancel conversion"), (true, &tr("Cancel conversion")));
    let open = cx.panels.menu;
    picked(cx, ui, p, facts.from, fields_at);
    // Escape closes an open menu first, which takes it itself; then the review.
    let escape = open.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if cancelled || escape {
        close(cx);
    }
}

/// The open select's menu under its field: the kinds other than `from`, or Public and Private; a
/// pick is the review's new choice, its preview read again on the next frame.
fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, from: ClassId, (kind, visibility): (Rect, Rect)) {
    let offered: Vec<usize> = (0..KINDS.len()).filter(|i| KINDS.get(*i).is_some_and(|(_, c)| *c != from)).collect();
    let pick = match cx.panels.menu {
        Some(m) if m == menus::CONVERT_KIND => {
            let words: Vec<String> = offered.iter().filter_map(|i| KINDS.get(*i)).map(|(_, c)| kind_word(*c)).collect();
            menu_cx(cx, ui, p, kind, &format!("{ID}.kind"), &words).and_then(|i| offered.get(i).copied()).map(|t| (Some(t), None))
        }
        Some(m) if m == menus::CONVERT_VISIBILITY => {
            menu_cx(cx, ui, p, visibility, &format!("{ID}.visibility"), &[tr("Public"), tr("Private")]).map(|v| (None, Some(v)))
        }
        _ => None,
    };
    if let (Some((target, visibility)), Some(open)) = (pick, uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut())) {
        open.target = target.or(open.target);
        open.visibility = visibility.or(open.visibility);
        ui.ctx().request_repaint();
    }
}
