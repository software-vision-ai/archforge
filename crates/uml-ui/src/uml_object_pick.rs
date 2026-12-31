use std::collections::HashMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use egui::Rect;

use crate::uml_state::uml_mut;
use crate::ux::Palette;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr};
use archforge_shell_api::menu_filter::MenuFilter;
use archforge_shell_api::panels::{self, Filtered, PATH_SEP};
use archforge_shell_api::search::Typed;
use archforge_shell_api::widgets::egui_id;

pub const NOT_SHOWN: &str = "not-shown";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    object: Uuid,
    header: String,
    note: Vec<String>,
}

impl Row {
    fn said(&self) -> String {
        std::iter::once(self.header.clone()).chain((!self.note.is_empty()).then(|| self.note.join(PATH_SEP))).collect::<Vec<_>>().join(" · ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Offered {
    read_for: (Revision, &'static str, Uuid),
    rows: Vec<Row>,
    filter: String,
    left: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picker {
    filter: MenuFilter,
    offered: Option<Offered>,
    opened: bool,
    typed: bool,
    aimed: Option<Uuid>,
}

fn rows(store: &Store, objects: Vec<Obj>) -> Vec<Row> {
    let all: Vec<(Obj, String, Option<Obj>)> =
        objects.into_iter().map(|o| (o, archforge_uml::objects::header(store, o), archforge_uml::commands::package_of(store, o))).collect();
    let mut alike: HashMap<String, HashMap<Option<Obj>, usize>> = HashMap::new();
    for (_, header, package) in &all {
        *alike.entry(header.to_lowercase()).or_default().entry(*package).or_default() += 1;
    }
    let mut met: HashMap<(String, Option<Obj>), usize> = HashMap::new();
    let mut row = |(o, header, package): (Obj, String, Option<Obj>)| {
        let reads = header.to_lowercase();
        let held = alike.get(&reads)?;
        let beside = held.get(&package).copied().unwrap_or(1);
        let mut note = Vec::new();
        if held.len() > 1 || beside > 1 {
            note = package.map(|p| crate::uml_panel::path_below_root(store, p)).unwrap_or_default();
        }
        if beside > 1 {
            let n = met.entry((reads, package)).and_modify(|n| *n += 1).or_insert(1).to_string();
            let name = note.pop().unwrap_or_default();
            note.push(fmt(&tr("{package}, {n} of {count}"), &[("package", &name), ("n", &n), ("count", &beside.to_string())]));
        }
        Some(Row { object: store.uuid(o).ok()?, header, note })
    };
    all.into_iter().filter_map(&mut row).collect()
}

impl Offered {
    fn filter_by(&mut self, filter: &str) {
        if self.filter != filter {
            let wanted = Typed::trimmed(filter);
            self.left = (0..self.rows.len()).filter(|i| self.rows.get(*i).is_some_and(|r| wanted.in_any(&[&r.said()]))).collect();
            self.filter = filter.to_string();
        }
    }
}

pub(crate) struct Pick<'a> {
    pub feature: Uuid,
    pub takes: fn(&Store, Obj) -> Vec<Obj>,
    pub of: &'a str,
    pub id: &'a str,
    pub at: Rect,
    pub current: Option<Uuid>,
    pub taken: &'a [Uuid],
    pub offers_not_shown: bool,
}

pub(crate) fn open(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = Picker { opened: true, ..Picker::default() };
    }
}

pub(crate) fn take_keys(cx: &mut Ctx, ui: &egui::Ui) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker.typed = uml.picker.filter.take(ui);
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
    if ui.input(|i| i.key_pressed(egui::Key::Tab)) {
        cx.panels.menu = None;
    }
}

pub(crate) fn narrowed_by(cx: &mut Ctx) -> Option<(String, bool)> {
    let picker = &mut uml_mut(cx.notation_states)?.picker;
    let changed = std::mem::take(&mut picker.opened) | std::mem::take(&mut picker.typed);
    Some((picker.filter.text().to_string(), changed))
}

pub(crate) enum Picked {
    NotShown,
    Object(Uuid),
}

pub(crate) fn list(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, pick: &Pick<'_>) -> Option<Picked> {
    let session = cx.session.as_ref()?;
    let mut picker = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.picker))?;
    let read_for = (session.token(), language(), pick.feature);
    let mut offered = match picker.offered.take().filter(|o| o.read_for == read_for) {
        Some(kept) => kept,
        None => {
            let rows = session.doc().by_uuid(pick.feature).map(|f| rows(session.doc(), (pick.takes)(session.doc(), f))).unwrap_or_default();
            Offered { read_for, left: (0..rows.len()).collect(), rows, filter: String::new() }
        }
    };
    offered.filter_by(picker.filter.text());
    let left: Vec<&Row> = offered.left.iter().filter_map(|i| offered.rows.get(*i)).filter(|r| !pick.taken.contains(&r.object)).collect();
    let (opened, typed) = (std::mem::take(&mut picker.opened), std::mem::take(&mut picker.typed));
    let aimed_went_meanwhile = !typed && picker.aimed.is_some_and(|o| !left.iter().any(|r| r.object == o));
    if aimed_went_meanwhile {
        cx.panels.notice = Some(tr(crate::uml_slots::MEANWHILE));
    }
    let filtering = !picker.filter.is_empty();
    let offers_not_shown = pick.offers_not_shown && !filtering && !left.is_empty();
    let first = usize::from(offers_not_shown);
    let of = [("name", pick.of)];
    let (line, none) = match (left.is_empty(), filtering) {
        (false, false) => (tr("Type to filter"), String::new()),
        (false, true) => (fmt(&tr("Filter: {text}"), &[("text", picker.filter.text())]), String::new()),
        (true, true) if !offered.rows.is_empty() => (fmt(&tr("Filter: {text}"), &[("text", picker.filter.text())]), tr("No object matches.")),
        (true, _) if offered.rows.is_empty() => (String::new(), fmt(&tr("No object is an instance of {name} yet."), &of)),
        (true, _) => (String::new(), fmt(&tr("Every instance of {name} is a value here already."), &of)),
    };
    let current = pick.current.and_then(|o| left.iter().position(|r| r.object == o)).map(|i| i + first);
    if opened || typed {
        let reached = if opened { current } else { (filtering && !left.is_empty()).then_some(0) };
        panels::menu_reach(cx.panels, pick.id, reached);
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    let shown: Vec<(String, Vec<String>, String)> = offers_not_shown
        .then(|| (tr("not shown"), Vec::new(), NOT_SHOWN.to_string()))
        .into_iter()
        .chain(left.iter().map(|r| (r.header.clone(), r.note.clone(), r.object.to_string())))
        .collect();
    let items: Vec<String> = shown.iter().map(|(item, ..)| item.clone()).collect();
    let note_parts: Vec<Vec<String>> = shown.iter().map(|(_, parts, _)| parts.clone()).collect();
    let notes: Vec<String> = note_parts.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let keys: Vec<&str> = shown.iter().map(|(.., key)| key.as_str()).collect();
    let widest = panels::widest(ui, p, offered.rows.iter().map(Row::said));
    let menu = Filtered {
        line: &line,
        typed: filtering,
        items: &items,
        notes: &notes,
        note_parts: &note_parts,
        keys: &keys,
        current,
        widest,
        none: &none,
        ..Filtered::default()
    };
    let picked = panels::menu_filtered_cx(cx, ui, p, pick.at, pick.id, &menu);
    let row = |key: &str| panels::menu_row_id(pick.id, (key, ""), 0);
    let reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == pick.id).and_then(|(_, i)| keys.get(*i).copied());
    if let Some(row) = panels::menu_active(cx.panels, pick.id) {
        ui.ctx().accesskit_node_builder(egui_id(pick.id), |node| node.set_active_descendant(row.accesskit_id()));
    }
    let down = |key: &&str| ui.ctx().read_response(row(key)).is_some_and(|r| r.is_pointer_button_down_on());
    let pressed = ui.input(|i| i.pointer.any_down()).then(|| keys.iter().copied().find(down)).flatten();
    picker.aimed = pressed.or(reached).and_then(Uuid::parse);
    let picked = picked.map(|i| i.checked_sub(first).and_then(|i| left.get(i)).map_or(Picked::NotShown, |r| Picked::Object(r.object)));
    picker.offered = Some(offered);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = picker;
    }
    picked
}
