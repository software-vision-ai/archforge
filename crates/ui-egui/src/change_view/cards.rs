//! The Before and After cards of a changed element (frames V1.1, V3.3 and V6.2 of page 09): what it
//! is and is called on each side, its values and its grouped lists, worded while drawing, so the
//! language shown is the one used. What differs is marked with a sign as well as a tint.

use archforge_mof::{PropId, TypeRef, Universe, Value};
use archforge_notations::differences::{CardList, ElementSides, ListKind, ListRow, Named};
use egui::{CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};

use super::{related, summary};
use crate::Shell;
use crate::explorer::scroll_tree;
use crate::i18n::{fmt, tr};
use crate::model_words::{kind_label_by, literal_label, property_label};
use crate::notation_ui::{NotationUi, of_class};
use crate::settings::control;
use crate::ux::{self, Palette, types};
use crate::version_details::{MARGIN, page_keys, scroll_keys};
use crate::versions::{kind_look, when};

/// The room between the cards, and from a side's eyebrow to its card.
pub(super) const GUTTER: f32 = 24.0;
pub(super) const EYEBROW: f32 = 24.0;
/// The room between the summary and the eyebrows.
const UNDER_SUMMARY: f32 = 18.0;
/// A card's head band, the top of its identity, where its rows start and the room under them.
pub(super) const BAND: f32 = 46.0;
const IDENTITY: f32 = 52.0;
const ROWS_AT: f32 = 116.0;
const BELOW: f32 = 16.0;
/// The distance between rows, a card's inset, and how much further in a marked line starts.
const ROW: f32 = 28.0;
const INSET: f32 = 24.0;
const MARK: f32 = 16.0;
/// A list's heading, from its top to its first row, and the room after its last row (frames V1.1, V3.3).
const HEADING: f32 = 20.0;
const AFTER_LIST: f32 = 7.0;

/// Draws the summary, the cards of `sides` and their related changes from `top` to the end of `r`, scrolling as one, so a value
/// stays level with itself across them; Page Up, Page Down, Home and End scroll them while a related link has the keyboard,
/// and the arrows too while nothing has it.
/// Everything comes from the sides already held: nothing here asks the host.
pub(super) fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, top: f32, sides: &ElementSides) {
    let Some(universe) = shell.session.as_ref().map(|s| s.doc().universe().clone()) else { return };
    let head = head_before(shell);
    let said = summary::words(shell.notation_uis, &universe, sides, shell.versions.compare_failed.is_none());
    let whole = (r.width() - 2.0 * MARGIN).max(0.0);
    let body = summary::laid_out(ui.painter(), p, &said, whole);
    let tall = summary::height(&body);
    let tree = Rect::from_min_max(pos2(r.left(), top), pos2(r.right() - 1.0, r.bottom().max(top)));
    let links = related::links(&shell.versions.changes, &sides.lists.related);
    let under = related::height(links.len());
    // The keys are the cards' while no panel's menu and no dialog is up: the page keys while a link
    // of theirs has the keyboard, so no text field has it (AR-481), and the arrows too while nothing
    // and not the explorer has it, as a version's changed items take them (AR-486). The in-window
    // bar's menu, open or opening in this frame, holds every key from the window (`hold_keys`).
    let free = shell.panels.menu.is_none() && crate::actions::free(shell);
    let (linked, explorer) = (related::keyed(shell, ui.ctx(), &links).is_some(), shell.explorer.focused);
    let Some(o) = shell.versions.element.as_mut() else { return };
    let lists = lists_height(&sides.lists.before).max(lists_height(&sides.lists.after));
    let tail = tall + UNDER_SUMMARY + EYEBROW + ROWS_AT + lists + BELOW + under;
    // A page is what shows, as scroll_tree measures it, less a row, and never less than a row;
    // scroll_tree brings End's far offset back to the end before anything follows a link.
    let page = (tree.bottom() - top - 8.0 - ROW).max(ROW);
    if free && linked {
        page_keys(ui, &mut o.scroll.offset, page);
    } else if free {
        scroll_keys(ui, explorer, &mut o.scroll, ROW, page);
    }
    let offset = scroll_tree(ui, p, tree, top, sides.fields.len(), ROW, tail, true, None, &mut o.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    let at = pos2(r.left() + MARGIN, top - offset);
    summary::draw(shell, &clip, p, Rect::from_min_size(at, vec2(whole, tall)), &said, body);
    let each = ((whole - GUTTER) / 2.0).max(0.0);
    let size = vec2(each, ROWS_AT + sides.fields.len() as f32 * ROW + lists + BELOW);
    let before = Rect::from_min_size(at + vec2(0.0, tall + UNDER_SUMMARY + EYEBROW), size);
    card(shell, &clip, p, &universe, (before, true), sides, &head);
    card(shell, &clip, p, &universe, (before.translate(vec2(each + GUTTER, 0.0)), false), sides, &tr("Current work"));
    related::draw(shell, &clip, p, &universe, Rect::from_min_size(pos2(at.x, before.bottom()), vec2(whole, under)), &links);
}

/// What the Before card's head calls its side: the version compared with, by its date while the
/// history holds it, as a version further down the list is not read for this.
pub(super) fn head_before(shell: &Shell) -> String {
    let v = &shell.versions;
    let hash = v.element.as_ref().and_then(|o| o.read_of.as_ref()).and_then(|key| key.0.as_ref());
    let listed = hash.and_then(|hash| v.page.iter().flat_map(|page| &page.versions).find(|e| e.hash == *hash));
    let clock = crate::chat_panel::clock(shell);
    listed.map_or_else(|| tr("Last version"), |e| fmt(&tr("Version of {when}"), &[("when", &when(&e.date, clock))]))
}

/// One side's card in `body` under its eyebrow; `before` says which. A side the element is not on
/// is a tinted card saying so: nothing yet on an added element's Before, Removed on a removed one's After.
fn card(shell: &mut Shell, clip: &egui::Ui, p: &Palette, universe: &Universe, (body, before): (Rect, bool), sides: &ElementSides, head: &str) {
    let (side, words, on_it, eyebrow) =
        if before { ("before", tr("Nothing here yet"), &sides.before, tr("Before")) } else { ("after", tr("Removed"), &sides.after, tr("After")) };
    let paint = clip.painter().clone();
    ux::text(&paint, body.min - vec2(0.0, EYEBROW), &eyebrow.to_uppercase(), types::EYEBROW, p.text_secondary, None);
    let Some(card) = on_it else {
        let id = format!("workspace.change-view.{side}");
        let _ = control(shell, clip, &id, "status", body, false).accessible_name(format!("{eyebrow}, {words}"));
        paint.rect_filled(body, 8.0, p.field);
        paint.rect_stroke(body, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let g = ux::galley(&paint, &words, types::UI, p.text_muted, Some((body.width() - 2.0 * INSET).max(0.0)));
        paint.galley(body.center() - g.size() / 2.0, g, p.text_muted.into());
        return;
    };
    let _ = control(shell, clip, &format!("workspace.change-view.{side}"), "status", body, false).accessible_name(format!("{eyebrow}, {head}"));
    paint.rect_filled(body, 8.0, p.surface);
    paint.rect_filled(Rect::from_min_size(body.min, vec2(body.width(), BAND)), CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, p.page);
    paint.rect_stroke(body, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint.hline(body.x_range(), body.top() + BAND, Stroke::new(1.0, p.border));
    ux::text_mid(&paint, body.left() + 20.0, body.top() + BAND / 2.0, head, types::UI, p.text, Some((body.width() - 40.0).max(0.0)));
    let line = Rect::from_min_size(body.min + vec2(MARK, IDENTITY), vec2((body.width() - MARK - INSET).max(0.0), ROWS_AT - IDENTITY - 14.0));
    let marked = sides.before.as_ref().zip(sides.after.as_ref()).is_some_and(|(a, b)| b.renamed_from(a) || a.class != b.class);
    if marked {
        mark(&paint, p, line, before);
    }
    let x = line.left() + INSET - MARK + if marked { MARK } else { 0.0 };
    let name = card.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Unnamed"));
    let kind = kind_label_by(shell.notation_uis, universe, card.class, card.worded_by);
    let room = Some((line.right() - 8.0 - x).max(0.0));
    ux::text(&paint, pos2(x, line.top() + 4.0), &kind.to_uppercase(), types::EYEBROW_SMALL, p.text_secondary, room);
    ux::text(&paint, pos2(x, line.top() + 19.0), &name, types::SECTION, p.text, room);
    let said = if marked { format!("{kind}, {name}, {}", tr("Changed")) } else { format!("{kind}, {name}") };
    let _ = control(shell, clip, &format!("workspace.change-view.{side}.name"), "status", line, false).on_hover_text(&said).accessible_name(said);
    paint.hline(body.left() + INSET..=body.right() - INSET, body.top() + ROWS_AT - 10.0, Stroke::new(1.0, p.border));
    rows(shell, clip, p, universe, (body, before), sides);
    lists(shell, clip, p, universe, (body, before), sides);
}

/// The values of one side, one row a field, labelled and worded as the shell's notations say them;
/// a field this side has no such property for leaves its row empty.
fn rows(shell: &mut Shell, clip: &egui::Ui, p: &Palette, universe: &Universe, (body, before): (Rect, bool), sides: &ElementSides) {
    let side = if before { "before" } else { "after" };
    let value_at = body.left() + INSET + (body.width() - 2.0 * INSET) * 0.45;
    let paint = clip.painter().clone();
    for (i, field) in sides.fields.iter().enumerate() {
        let Some(value) = (if before { &field.before } else { &field.after }) else { continue };
        let at = pos2(body.left() + MARK, body.top() + ROWS_AT + i as f32 * ROW);
        let row = Rect::from_min_size(at, vec2((body.width() - MARK - INSET).max(0.0), ROW - 2.0));
        if !row.intersects(clip.clip_rect()) {
            continue;
        }
        if field.changed {
            mark(&paint, p, row, before);
        }
        let label = property_label(shell.notation_uis, universe, field.prop).unwrap_or_else(|| tr("Unknown"));
        let value = worded(shell.notation_uis, universe, field.prop, value);
        let x = body.left() + INSET + if field.changed { MARK } else { 0.0 };
        ux::text_mid(&paint, x, row.center().y, &label, types::UI, p.text_secondary, Some((value_at - x - 8.0).max(0.0)));
        ux::text_mid(&paint, value_at, row.center().y, &value, types::UI, p.text, Some((row.right() - 8.0 - value_at).max(0.0)));
        let said = if field.changed { format!("{label}, {value}, {}", tr("Changed")) } else { format!("{label}, {value}") };
        let id = format!("workspace.change-view.{side}.field.{i}");
        let _ = control(shell, clip, &id, "status", row, false).on_hover_text(&said).accessible_name(said);
    }
}

/// How tall a side's `lists` stand.
fn lists_height(lists: &[CardList]) -> f32 {
    lists.iter().map(|list| HEADING + list.rows.len() as f32 * ROW + AFTER_LIST).sum::<f32>()
}

/// The grouped lists of one side under its values. Only rows in view are worded and drawn, so a
/// list of any length costs a frame only what shows.
fn lists(shell: &mut Shell, clip: &egui::Ui, p: &Palette, universe: &Universe, (body, before): (Rect, bool), sides: &ElementSides) {
    let (side, held) = if before { ("before", &sides.lists.before) } else { ("after", &sides.lists.after) };
    let uis = shell.notation_uis;
    let (paint, view) = (clip.painter().clone(), clip.clip_rect());
    let mut top = body.top() + ROWS_AT + sides.fields.len() as f32 * ROW;
    for (l, list) in held.iter().enumerate() {
        let (first, end) = (top + HEADING, top + HEADING + list.rows.len() as f32 * ROW + AFTER_LIST);
        if end >= view.top() && top <= view.bottom() {
            let heading = heading(uis, list.kind);
            ux::text_mid(&paint, body.left() + INSET, top + 14.0, &heading.to_uppercase(), types::EYEBROW_SMALL, p.text_secondary, None);
            // `as usize` floors a fraction and stops at zero, so the range never leaves the list.
            let shown = ((view.top() - first) / ROW).floor() as usize..(((view.bottom() - first) / ROW).ceil() as usize).min(list.rows.len());
            for i in shown {
                let at = pos2(body.left() + MARK, first + i as f32 * ROW);
                let row = Rect::from_min_size(at, vec2((body.width() - MARK - INSET).max(0.0), ROW - 2.0));
                let item = &list.rows[i];
                if item.change.is_some() {
                    mark(&paint, p, row, before);
                }
                let x = body.left() + INSET + if item.change.is_some() { MARK } else { 0.0 };
                let words = row_words(shell.notation_uis, universe, list.kind, item);
                ux::text_mid(&paint, x, row.center().y, &words, types::UI, p.text, Some((row.right() - 8.0 - x).max(0.0)));
                let said = item.change.map_or_else(|| format!("{heading}, {words}"), |c| format!("{heading}, {words}, {}", kind_look(c, p).0));
                let id = format!("workspace.change-view.{side}.list.{l}.{i}");
                let _ = control(shell, clip, &id, "status", row, false).on_hover_text(&said).accessible_name(said);
            }
        }
        top = end;
    }
}

/// The heading of a list in the language shown: a list of features as the notation of their class
/// among `uis` names it ([`NotationUi::list_heading`]), Members when none does.
fn heading(uis: &[&'static dyn NotationUi], kind: ListKind) -> String {
    match kind {
        ListKind::Features(class) => of_class(uis, class).and_then(|ui| ui.list_heading(class)).unwrap_or_else(|| tr("Members")),
        ListKind::Members => tr("Members"),
        ListKind::Relationships => tr("Relationships"),
        ListKind::Ownership => tr("Ownership"),
    }
}

/// What a row of a list of `kind` says in the language shown: one with no name goes by its kind, a
/// relationship by what it joins to as well, and what isn't there is said to be missing, in words.
/// A kind is said as the notations of `uis` say it.
fn row_words(uis: &[&'static dyn NotationUi], universe: &Universe, kind: ListKind, row: &ListRow) -> String {
    let name = said(&row.name).unwrap_or_else(|| kind_label_by(uis, universe, row.class, row.worded_by));
    match &row.to {
        Some((_, to)) if kind == ListKind::Relationships => {
            let to = said(to).unwrap_or_else(|| tr("Unnamed"));
            fmt(&tr("{name} → {to}{note}"), &[("name", &name), ("to", &to), ("note", &row.note)])
        }
        _ => name,
    }
}

/// `name` in the language shown; none when it is empty, for the caller to word.
fn said(name: &Named) -> Option<String> {
    match name {
        Named::Said(words) | Named::Made(words) if !words.is_empty() => Some(words.clone()),
        Named::Said(_) | Named::Made(_) | Named::Unnamed => None,
        Named::Nothing => Some(tr("None")),
        Named::Unavailable => Some(tr("Not available on this side")),
    }
}

/// Tints `row` and writes its sign at its start: minus on the Before card, plus on the After card.
fn mark(paint: &egui::Painter, p: &Palette, row: Rect, before: bool) {
    let (sign, ink, tint) = if before { ("−", p.danger, p.danger_tint) } else { ("+", p.green, p.green_tint) };
    paint.rect_filled(row, 4.0, tint);
    ux::text_mid(paint, row.left() + 8.0, row.center().y, sign, types::UI, ink, None);
}

/// `value` of `prop` for a person to read in the language shown, a literal as the notations of `uis`
/// word it; a literal the metamodel does not know, or none of them words, is Unknown.
pub(super) fn worded(uis: &[&'static dyn NotationUi], universe: &Universe, prop: PropId, value: &Value) -> String {
    match value {
        Value::Null => tr("Not set"),
        Value::Bool(true) => tr("Yes"),
        Value::Bool(false) => tr("No"),
        Value::Int(n) => n.to_string(),
        Value::Real(x) => x.to_string(),
        Value::Str(s) if s.is_empty() => tr("Not set"),
        Value::Str(s) => s.to_string(),
        Value::Unlimited(None) => "*".to_owned(),
        Value::Unlimited(Some(n)) => n.to_string(),
        Value::Enum(i) => match universe.prop(prop).map(|p| &p.ty) {
            Some(TypeRef::Data(ty)) => literal_label(uis, universe, *ty, *i).unwrap_or_else(|| tr("Unknown")),
            _ => tr("Unknown"),
        },
        Value::Ref(_) => tr("Unknown"),
    }
}
