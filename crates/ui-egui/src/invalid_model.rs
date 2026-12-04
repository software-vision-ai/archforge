//! The banner of a model invalid as stored (AR-632; design E14, "Invalid stored model"): over the
//! centre while the open session was opened on a model that broke, as stored, rules no edit can
//! break (`Session::invalid`) and the model still breaks one. It says what each notation found,
//! that the authored contents remain, and lists the first findings, each of which goes to the
//! element it comes from. What the notations find (`NotationUi::invalid_stored`) is asked once a
//! revision and language, never once a frame, so a finding put right leaves the list after the
//! edit, the banner goes with the last one, and a language chosen says the findings in it. A rule about what the model holds, which an edit can break as
//! well, raises no banner: its findings stay in Problems.

use archforge_engine::Revision;
use archforge_mof::Obj;
use archforge_shell_api::notation_ui::Invalid;
use egui::{Rect, Sense, pos2, vec2};

use crate::Shell;
use crate::home::control;
use crate::i18n::{fmt, tr, trn};
use crate::ux::{self, Palette, icons, types};
use crate::workspace::room;

/// The banner's automation id.
pub(crate) const BANNER: &str = "workspace.invalid-model.banner";

/// How many findings the banner lists; it says how many more there are past them.
const LISTED: usize = 3;

/// The height of a finding's row, and of the line saying how many more there are.
const ROW: f32 = 28.0;

/// What the notations found in the open session's model at a revision of it, in a language.
pub(crate) struct Kept {
    at: (Revision, String),
    found: Vec<Invalid>,
}

/// Asks the notations what of their rules no edit can break the open session's model breaks, when
/// the session was opened on a model invalid as stored and is at another revision, or the
/// interface in another language, than last asked; forgets what was found for any other session.
pub(crate) fn refresh(shell: &mut Shell) {
    let Some(session) = shell.session.as_ref().filter(|s| s.invalid().is_some()) else {
        shell.invalid_model = None;
        return;
    };
    let at = (session.token(), shell.state.language.clone());
    if shell.invalid_model.as_ref().is_some_and(|kept| kept.at == at) {
        return;
    }
    let found = shell.notation_uis.iter().filter_map(|ui| ui.invalid_stored(session.doc())).collect();
    shell.invalid_model = Some(Kept { at, found });
}

/// Draws the banner over the top of `r` while the model breaks what [`refresh`] found: the band
/// saying what was found, a row for each of the first findings, which a click or Enter takes to the
/// element it comes from, and how many more there are. Gives the room left below it.
pub(crate) fn banner(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) -> Rect {
    let Some(kept) = shell.invalid_model.as_ref().filter(|kept| !kept.found.is_empty()) else { return r };
    let found: Vec<&str> = kept.found.iter().map(|f| f.found.as_str()).collect();
    let words = fmt(&tr("Invalid model · {found} Authored contents remain available."), &[("found", &found.join(" "))]);
    let listed: Vec<(String, Obj)> = kept.found.iter().flat_map(|f| &f.findings).take(LISTED).map(|f| (f.text.clone(), f.element)).collect();
    let more = kept.found.iter().fold(0usize, |n, f| n.saturating_add(f.total)).saturating_sub(listed.len());
    let paint = ui.painter().clone();
    let (band, text_start) = crate::workspace::band(&paint, r, (p.danger_tint, &icons::WARNING, p.danger));
    ux::text_mid(&paint, text_start, band.center().y, &words, types::UI, p.danger, room(band.right() - 12.0 - text_start));
    crate::widgets::record_visible(ui, &mut shell.registry, BANNER, "status", band);
    let _ = ui.interact(band, crate::widgets::egui_id(BANNER), Sense::hover()).on_hover_text(&words).accessible_name(&words);
    let mut y = band.bottom();
    for (n, (text, element)) in listed.into_iter().enumerate() {
        let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW));
        paint.rect_filled(row, 0.0, p.surface);
        let resp = control(shell, ui, &format!("workspace.invalid-model.finding.{n}"), "button", row, true);
        let resp = resp.on_hover_text(&text).accessible_name(&text);
        crate::settings::focus_ring(&paint, p, row.shrink(2.0), 4.0, &resp);
        ux::text_mid(&paint, text_start, row.center().y, &text, types::UI, p.text, room(row.right() - 40.0 - text_start));
        ux::icon_mid(&paint, pos2(row.right() - 20.0, row.center().y), &icons::ARROW, p.text_secondary);
        if resp.clicked() {
            go_to(shell, element);
        }
        y += ROW;
    }
    if more > 0 {
        let rest = trn("… and {n} more finding", "… and {n} more findings", u64::try_from(more).unwrap_or(u64::MAX));
        paint.rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW)), 0.0, p.surface);
        ux::text_mid(&paint, text_start, y + ROW / 2.0, &rest, types::UI, p.text_muted, room(r.right() - 12.0 - text_start));
        y += ROW;
    }
    paint.rect_filled(Rect::from_min_size(pos2(r.left(), y - 1.0), vec2(r.width(), 1.0)), 0.0, p.border);
    Rect::from_min_max(pos2(r.left(), y), r.max)
}

/// Goes to `element`, as the project search goes to an element it found: selected, and shown on
/// the open diagram or the first that draws it.
fn go_to(shell: &mut Shell, element: Obj) {
    let id = shell.session.as_ref().and_then(|s| s.doc().uuid(element).ok());
    if let Some(id) = id {
        crate::project_search::go(shell, crate::project_search::Found::Element(id));
    }
}
