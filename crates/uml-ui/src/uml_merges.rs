use std::sync::Arc;

use archforge_engine::Revision;
use archforge_mof::{Obj, Uuid};
use archforge_uml::effective::Path;
use archforge_uml::findings::Site;
use egui::{Rect, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_state::{uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{tr, trn};
use archforge_shell_api::notation_ui::Subject;
use archforge_shell_api::panels::{PAD, path_field_cx, problems_list_cx, run_cx};

pub const ID: &str = "workspace.properties.package-merge";

const PAGE: u64 = 100;

#[derive(Debug, Clone)]
pub struct MergeRead {
    pub at: (Uuid, Revision, u64, &'static str),
    pub read: Arc<Result<Validation, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub status: Option<String>,
    pub total: u64,
    pub findings: Vec<Listed>,
    pub omitted: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub rule: String,
    pub status: String,
    pub first: Option<Uuid>,
    pub paths: Vec<Site>,
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some((receiving, merged)) = archforge_uml::figures::ends(store, o) else { return };
    let Ok(receiving_id) = store.uuid(receiving) else { return };
    let ends = [receiving, merged].map(|e| (crate::uml_relate::end_kind(store, e), crate::uml_relate::end_parts(store, e)));
    let [at_receiving, at_merged] = ends;
    for (key, label, (kind, parts)) in [("receiving", tr("Receiving package"), at_receiving), ("merged", tr("Merged package"), at_merged)] {
        let field = path_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, &format!("{ID}.{key}"), &label, &kind, &parts);
        y = field.bottom() + 12.0;
    }
    y = crate::uml_convert::entry(cx, ui, p, (pos2(r.left() + PAD, y), &format!("{ID}.change-kind")), id);
    let read = validation(cx, id, receiving_id);
    y = status(cx, ui, p, (r.left() + PAD, width), y, &read);
    let found: Vec<(Option<Uuid>, String)> = match &*read {
        Ok(v) => v.findings.iter().map(|f| (f.first, crate::uml_findings::merge_said(&f.rule, &f.status, &f.paths))).collect(),
        Err(why) => {
            y = crate::uml_stereotypes::refusal(cx, ui, p, r.left() + PAD, y, width, why, &format!("{ID}.refusal"));
            unread(cx, o, id)
        }
    };
    let top = y;
    let below = problems_list_cx(cx, ui, p, r, y + 4.0, &format!("{ID}.findings"), &found, Some(id));
    if !found.is_empty() {
        archforge_shell_api::widgets::record_visible(
            ui,
            cx.registry,
            &format!("{ID}.findings"),
            "panel",
            Rect::from_x_y_ranges(r.x_range(), top..=below),
        );
    }
}

fn unread(cx: &Ctx, o: Obj, id: Uuid) -> Vec<(Option<Uuid>, String)> {
    let Some(session) = cx.session.as_ref() else { return Vec::new() };
    let store = session.doc();
    let found = crate::uml_ui::findings_at(store, session.token());
    found.iter().filter(|f| f.names(id)).filter_map(|f| Some((f.subjects.first().copied(), crate::uml_findings::said(store, f, o)?))).collect()
}

fn validation(cx: &mut Ctx, id: Uuid, receiving: Uuid) -> Arc<Result<Validation, String>> {
    let Some(session) = cx.session.as_ref() else { return Arc::new(Err(String::new())) };
    let at = (id, session.token(), session.doc().changes(), archforge_shell_api::i18n::language());
    if let Some(kept) = uml(cx.notation_states).and_then(|u| u.merge_read.as_ref()).filter(|k| k.at == at) {
        return Arc::clone(&kept.read);
    }
    let read = Arc::new(read(cx, id, receiving));
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.merge_read = Some(MergeRead { at, read: Arc::clone(&read) });
    }
    read
}

fn read(cx: &mut Ctx, id: Uuid, receiving: Uuid) -> Result<Validation, String> {
    let listed = run_cx(cx, "uml.relationship.list", json!({ "package": receiving.to_string() }))?;
    let merge = listed["relationships"].as_array().into_iter().flatten().find(|m| m["id"] == id.to_string());
    let status = merge.and_then(|m| m["status"].as_str()).map(str::to_string);
    let relationship = id.to_string();
    let (total, findings, omitted) =
        pages(|cursor| run_cx(cx, "uml.package-merge.findings", json!({ "relationship": relationship, "cursor": cursor, "page_size": PAGE })))?;
    Ok(Validation { status, total, findings, omitted })
}

pub(crate) fn pages(mut page: impl FnMut(Json) -> Result<Json, String>) -> Result<(u64, Vec<Listed>, u64), String> {
    let first = page(Json::Null)?;
    let total = first["total"].as_u64().unwrap_or_default();
    let most = total.div_ceil(PAGE) + 1;
    let mut findings = Vec::new();
    let (mut at, mut asked) = (first, 1);
    loop {
        findings.extend(at["findings"].as_array().into_iter().flatten().map(listed_of));
        let Some(next) = at.get("next_cursor").cloned() else { return Ok((total, findings, 0)) };
        if asked >= most {
            let omitted = total.saturating_sub(findings.len() as u64);
            return Ok((total, findings, omitted));
        }
        at = page(next)?;
        asked += 1;
    }
}

fn listed_of(f: &Json) -> Listed {
    let text = |key: &str| f[key].as_str().unwrap_or_default().to_string();
    let first = f["subjects"][0].as_str().and_then(Uuid::parse);
    Listed { rule: text("rule"), status: text("status"), first, paths: sites(f) }
}

pub(crate) fn sites(f: &Json) -> Vec<Site> {
    let path = |names: &Json| names.as_array().map(|names| names.iter().filter_map(Json::as_str).collect::<Path>());
    let site = |paths: &Json| -> Option<Site> {
        let mut paths = paths.as_array()?.iter().map(path).collect::<Option<Vec<Path>>>()?;
        let last = paths.pop()?;
        match paths.pop() {
            None => Some(Site::Element(last)),
            Some(first) if paths.is_empty() => Some(Site::Between([first, last])),
            Some(_) => None,
        }
    };
    f["path_names"].as_array().into_iter().flatten().filter_map(site).collect()
}

fn status(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (left, width): (f32, f32), y: f32, read: &Result<Validation, String>) -> f32 {
    let Some((said, clean)) = status_said(read) else { return y };
    let paint = ui.painter().clone();
    ux::text(&paint, pos2(left, y), &tr("Validation"), types::CAPTION, p.text_secondary, Some(width));
    let indent = if clean { 0.0 } else { 22.0 };
    let text = ux::galley_rows(&paint, &said, types::SMALL, p.text, Some((width - indent).max(0.0)), 6);
    let row = Rect::from_min_size(pos2(left, y + 17.0), vec2(width, text.size().y.max(16.0)));
    if !clean {
        ux::icon_in(&paint, Rect::from_min_size(pos2(left, row.top() + 1.0), vec2(14.0, 14.0)), &icons::WARNING, p.warning);
    }
    paint.galley(pos2(left + indent, row.top()), text, p.text.into());
    archforge_shell_api::widgets::record_visible(ui, cx.registry, &format!("{ID}.status"), "text", row);
    row.bottom() + 14.0
}

pub(crate) fn status_said(read: &Result<Validation, String>) -> Option<(String, bool)> {
    let Ok(v) = read else { return Some((tr("Not checked"), false)) };
    let (said, clean) = counted(v)?;
    if v.omitted == 0 {
        return Some((said, clean));
    }
    let partial = trn("The list is partial: {n} finding could not be read.", "The list is partial: {n} findings could not be read.", v.omitted);
    Some((format!("{said} {partial}"), false))
}

fn counted(v: &Validation) -> Option<(String, bool)> {
    let n = v.total;
    Some(match v.status.as_deref()? {
        "noViolations" => (tr("No violations found in the checked scope."), true),
        "notFullyVerified" => (trn("Not fully verified: {n} merge rule finding.", "Not fully verified: {n} merge rule findings.", n), false),
        "violations" if n == 0 => (tr("Violations: this merge closes a cycle of merges, or one of its packages holds the other."), false),
        "violations" => (trn("Violations: {n} merge rule finding.", "Violations: {n} merge rule findings.", n), false),
        _ => return None,
    })
}
