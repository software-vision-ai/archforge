use std::collections::BTreeMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr, tr_ctx};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::owner_names::Step;
use archforge_shell_api::panels::{self, PAD, PATH_SEP, ROW, control_cx, focus_ring, section_cx, select_element_cx};
use archforge_shell_api::widgets::row_name;
use archforge_uml::{inclusions, nary};
use egui::{Rect, pos2, vec2};

use crate::uml_state::uml_mut;
use crate::uml_use_case::face;
use crate::uml_use_cases::owner_path;
use crate::ux::{self, Icon, Palette, icons, types};

const ROWS: &str = "workspace.properties.relationships";
const ASSOCIATIONS: &str = "workspace.properties.associations";
const INCLUDES: &str = "workspace.properties.includes";
const UNDER: f32 = 14.0;

#[derive(Debug)]
pub struct Listed {
    of: (Obj, Revision, &'static str),
    rows: Vec<Row>,
}

#[derive(Debug)]
pub(crate) struct Row {
    pub id: Uuid,
    pub control: String,
    pub name: String,
    pub icon: &'static Icon,
    pub word: String,
    pub under: Vec<String>,
    pub said: String,
}

impl Row {
    pub(crate) fn height(&self) -> f32 {
        if self.under.is_empty() { ROW } else { ROW + UNDER }
    }
}

struct Line {
    id: Uuid,
    called: String,
    list: &'static str,
    word: String,
    icon: &'static Icon,
    name: String,
    place: Vec<String>,
}

fn line(uis: &[&'static dyn NotationUi], store: &Store, o: Obj, l: Obj) -> Option<Line> {
    let (id, called, class) = (store.uuid(l).ok()?, archforge_core::name_of(store, l), store.class_of(l).ok()?);
    let name_of = |x: Obj| Step::read(uis, store, x, None).name;
    if class == archforge_uml::INCLUDE {
        let (including, included) = inclusions::ends(store, l);
        let (word, other) = if including == Some(o) { (tr_ctx("relationship row", "Include"), included?) } else { (tr("Included by"), including?) };
        let (name, place) = (name_of(other), owner_path(store, other));
        return Some(Line { id, called, list: INCLUDES, word, icon: &icons::INCLUDE, name, place });
    }
    if !archforge_uml::is_association(class) {
        return None;
    }
    let mut others: Vec<Obj> = nary::ends(store, l).into_iter().filter_map(|end| nary::end_type(store, end)).filter(|end| *end != o).collect();
    others.dedup();
    let other = others.first().copied().unwrap_or(o);
    let name = if others.is_empty() { name_of(o) } else { others.iter().map(|x| name_of(*x)).collect::<Vec<_>>().join(", ") };
    let (word, icon, place) = (tr("Association"), face(store, other).icon, owner_path(store, other));
    Some(Line { id, called, list: ASSOCIATIONS, word, icon, name, place })
}

fn rows(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Vec<Row> {
    let lines = archforge_uml::relations::relationships_of(store, o).into_iter().filter_map(|l| line(uis, store, o, l));
    let mut alike: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    for line in lines {
        alike.entry(name_key(&line.name)).or_default().push(line);
    }
    let told_apart = |mut lines: Vec<Line>| {
        lines.sort_by_key(|line| (line.list, line.id));
        let mut together: BTreeMap<(&str, &[String]), usize> = BTreeMap::new();
        for line in &lines {
            *together.entry((&line.word, &line.place)).or_default() += 1;
        }
        let elsewhere = lines.iter().zip(lines.iter().skip(1)).any(|(line, next)| line.place != next.place);
        let under = |line: &Line| match together.get(&(line.word.as_str(), line.place.as_slice())) {
            Some(2..) if !line.called.is_empty() => vec![line.called.clone()],
            _ if elsewhere => line.place.clone(),
            _ => Vec::new(),
        };
        let under: Vec<Vec<String>> = lines.iter().map(under).collect();
        lines.into_iter().zip(under).collect::<Vec<_>>()
    };
    let row = |(line, under): (Line, Vec<String>)| {
        let Line { id, called, list, word, icon, name, place } = line;
        let said = row_name([name.as_str(), &word, &called, &place.join(PATH_SEP)]);
        Row { id, control: format!("{list}.{id}"), name, icon, word, under, said }
    };
    alike.into_values().flat_map(told_apart).map(row).collect()
}

pub(crate) fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, none: &str) -> f32 {
    let Some((store, token)) = cx.session.as_ref().map(|s| (s.doc(), s.token())) else { return y };
    let of = (o, token, language());
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.related.take()).filter(|kept| kept.of == of);
    let listed = kept.unwrap_or_else(|| Listed { of, rows: rows(cx.notation_uis, store, o) });
    let rows = &listed.rows;
    let title = fmt(&tr("Relationships · {n}"), &[("n", &rows.len().to_string())]);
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
        let at = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, row.height()));
        if row_at(cx, ui, p, at, row).clicked() {
            select_element_cx(cx, row.id);
        }
        y = at.bottom();
    }
    cx.registry.reach_past(y);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.related = Some(listed);
    }
    y + 10.0
}

pub(crate) fn row_at(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, row: &Row) -> egui::Response {
    let resp = control_cx(cx, ui, &row.control, "row", at, true).accessible_name(&row.said).on_hover_text(&row.said);
    if !ui.is_rect_visible(at) {
        return resp;
    }
    let paint = ui.painter();
    if resp.contains_pointer() {
        paint.rect_filled(at, 6.0, p.page);
    }
    let (mid, room) = (at.top() + ROW / 2.0, (at.width() - 44.0).max(0.0));
    ux::icon_mid(paint, pos2(at.left() + 17.0, mid), row.icon, p.text_secondary);
    let word = ux::galley(paint, &row.word, types::SMALL, p.text_muted, Some(room / 2.0));
    let word_at = pos2(at.right() - 10.0 - word.size().x, mid - word.size().y / 2.0);
    let _ = ux::text_mid(paint, at.left() + 34.0, mid, &row.name, types::UI, p.text, Some((room - word.size().x - 8.0).max(0.0)));
    paint.galley(word_at, word, p.text_muted.into());
    if !row.under.is_empty() {
        ux::text_mid_front(paint, at.left() + 34.0, at.bottom() - UNDER, &row.under, PATH_SEP, types::CAPTION, p.text_muted, room);
    }
    focus_ring(paint, p, at, 6.0, &resp);
    resp
}
