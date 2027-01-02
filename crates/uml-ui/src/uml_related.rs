use std::collections::BTreeMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{self, PAD, PATH_SEP, ROW, control_cx, focus_ring, section_cx, select_element_cx};
use archforge_shell_api::widgets::row_name;
use egui::{Rect, pos2, vec2};

use crate::uml_state::uml_mut;
use crate::uml_use_case::face;
use crate::ux::{self, Icon, Palette, types};

const ROWS: &str = "workspace.properties.associations";

#[derive(Debug)]
pub struct Listed {
    of: (Obj, Revision, &'static str),
    rows: Vec<Row>,
}

#[derive(Debug)]
struct Row {
    id: Uuid,
    control: String,
    name: String,
    icon: &'static Icon,
    note: Vec<String>,
    said: String,
}

fn rows(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Vec<Row> {
    let word = tr("Association");
    let mut out: Vec<(Uuid, String, Obj, String)> = Vec::new();
    for a in archforge_uml::relations::relationships_of(store, o) {
        if !store.class_of(a).is_ok_and(archforge_uml::is_association) {
            continue;
        }
        let Ok(id) = store.uuid(a) else { continue };
        let ends: Vec<Obj> = archforge_uml::nary::ends(store, a).into_iter().filter_map(|end| archforge_uml::nary::end_type(store, end)).collect();
        let mut others: Vec<Obj> = ends.iter().copied().filter(|end| *end != o).collect();
        others.dedup();
        let first = others.first().copied().unwrap_or(o);
        let called = |x: &Obj| archforge_shell_api::notation_ui::label(uis, store, *x);
        let names = if others.is_empty() { called(&o) } else { others.iter().map(called).collect::<Vec<_>>().join(", ") };
        out.push((id, names, first, archforge_core::name_of(store, a)));
    }
    out.sort_by_cached_key(|(id, name, ..)| (name_key(name), *id));
    let placed: Vec<(String, Vec<String>)> =
        out.iter().map(|(_, name, other, _)| (name_key(name), crate::uml_use_cases::owner_path(store, *other))).collect();
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    let mut together: BTreeMap<&(String, Vec<String>), usize> = BTreeMap::new();
    for at in &placed {
        *named.entry(&at.0).or_default() += 1;
        *together.entry(at).or_default() += 1;
    }
    let row = |((id, name, other, called), at): ((Uuid, String, Obj, String), &(String, Vec<String>))| {
        let alone = named.get(at.0.as_str()) == Some(&1);
        let note = match together.get(at) {
            Some(1) if !alone => at.1.clone(),
            Some(2..) if !called.is_empty() => vec![called.clone()],
            _ => vec![word.clone()],
        };
        let said = row_name([name.as_str(), &word, &called, &at.1.join(PATH_SEP)]);
        Row { id, control: format!("{ROWS}.{id}"), name, icon: face(store, other).icon, note, said }
    };
    out.into_iter().zip(&placed).map(row).collect()
}

pub(crate) fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, none: &str) -> f32 {
    let Some((store, token)) = cx.session.as_ref().map(|s| (s.doc(), s.token())) else { return y };
    let of = (o, token, language());
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.related.take()).filter(|kept| kept.of == of);
    let listed = kept.unwrap_or_else(|| Listed { of, rows: rows(cx.notation_uis, store, o) });
    let rows = &listed.rows;
    let title = fmt(&tr("Associations · {n}"), &[("n", &rows.len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let g = ux::galley_rows(ui.painter(), none, types::CAPTION, p.text_muted, Some(width), 4);
        let tall = g.size().y;
        ui.painter().galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let live = panels::going(cx, ui, ROWS);
    let ui = live.as_ref().unwrap_or(ui);
    for row in rows {
        let at = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        if row_at(cx, ui, p, at, row).clicked() {
            select_element_cx(cx, row.id);
        }
        y += ROW;
    }
    cx.registry.reach_past(y);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.related = Some(listed);
    }
    y + 10.0
}

fn row_at(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, row: &Row) -> egui::Response {
    let resp = control_cx(cx, ui, &row.control, "row", at, true).accessible_name(&row.said).on_hover_text(&row.said);
    if !ui.is_rect_visible(at) {
        return resp;
    }
    let paint = ui.painter();
    if resp.contains_pointer() {
        paint.rect_filled(at, 6.0, p.page);
    }
    let (mid, room) = (at.center().y, (at.width() - 44.0).max(0.0));
    ux::icon_mid(paint, pos2(at.left() + 17.0, mid), row.icon, p.text_secondary);
    let fits = |text: &str| ux::galley(paint, text, types::SMALL, p.text_muted, None).size().x <= room / 2.0;
    let note = ux::galley(paint, &ux::cut_front(&row.note, PATH_SEP, fits).0, types::SMALL, p.text_muted, Some(room / 2.0));
    let note_at = pos2(at.right() - 10.0 - note.size().x, mid - note.size().y / 2.0);
    let _ = ux::text_mid(paint, at.left() + 34.0, mid, &row.name, types::UI, p.text, Some((room - note.size().x - 8.0).max(0.0)));
    paint.galley(note_at, note, p.text_muted.into());
    focus_ring(paint, p, at, 6.0, &resp);
    resp
}
