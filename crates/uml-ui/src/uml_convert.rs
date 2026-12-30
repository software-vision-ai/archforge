use archforge_mof::{ClassId, Obj, Store, Uuid};
use archforge_uml::{DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE};
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_state::{menus, uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::panels::{Look, button_in, control_in, focus_ring, menu_cx, path_field_cx, refusal, said, select_field_cx};
use archforge_shell_api::widgets;

pub const ID: &str = "workspace.properties.relationship.convert";
pub const OPEN_ID: &str = "workspace.properties.dependency.change-kind";

const PREVIEW: &str = "uml.relationship.convert.preview";
const APPLY: &str = "uml.relationship.convert.apply";
const KINDS: [(&str, ClassId); 3] = [
    (archforge_uml::convert::TARGET_KINDS[0], DEPENDENCY),
    (archforge_uml::convert::TARGET_KINDS[1], PACKAGE_IMPORT),
    (archforge_uml::convert::TARGET_KINDS[2], PACKAGE_MERGE),
];
const SELECTS: [&str; 4] = ["kind", "visibility", "survivor", "final-visibility"];
const VISIBILITIES: [&str; 2] = ["public", "private"];
const WIDTH: f32 = 460.0;
const INSET: f32 = 24.0;
const BUTTON: f32 = 28.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub relationship: Uuid,
    pub target: Option<usize>,
    pub visibility: Option<usize>,
    pub survivor: Option<Uuid>,
    pub final_visibility: Option<usize>,
    changed: bool,
    read: Option<(archforge_engine::Revision, Choices, Said)>,
    refused: Option<(String, bool)>,
    held: Option<(archforge_engine::Revision, bool)>,
}

type Choices = (Option<usize>, Option<usize>, Option<Uuid>, Option<usize>);

impl Review {
    pub fn new(relationship: Uuid) -> Review {
        Review {
            relationship,
            target: None,
            visibility: None,
            survivor: None,
            final_visibility: None,
            changed: false,
            read: None,
            refused: None,
            held: None,
        }
    }

    fn choices(&self) -> Choices {
        (self.target, self.visibility, self.survivor, self.final_visibility)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Said {
    Body(Json),
    Choose(Vec<Uuid>),
    Refused(String),
}

pub(crate) fn entry(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (at, control): (egui::Pos2, &str), id: Uuid) -> f32 {
    let live = !cx.looking_only;
    let off = (!live).then(|| archforge_shell_api::panels::off_words_cx(&cx.cx_ref()));
    let (r, resp) = button_in(cx.registry, ui, p, control, at, &tr("Change kind"), Look::Secondary, live, off.as_deref());
    if resp.clicked()
        && let Some(state) = uml_mut(cx.notation_states)
    {
        state.convert = Some(Review::new(id));
    }
    r.bottom() + 12.0
}

fn close(cx: &mut Ctx) {
    if let Some(state) = uml_mut(cx.notation_states) {
        state.convert = None;
    }
    if cx.panels.menu.is_some_and(|m| menus::CONVERT.contains(&m)) {
        cx.panels.menu = None;
    }
}

struct Facts {
    from: ClassId,
    ends: [(String, Vec<String>, String); 2],
    called: String,
}

fn facts(store: &Store, id: Uuid) -> Option<Facts> {
    let o = store.by_uuid(id)?;
    let from = store.class_of(o).ok()?;
    let (a, b) = archforge_uml::figures::ends(store, o)?;
    let end = |e: Obj| (crate::uml_relate::end_kind(store, e), crate::uml_relate::end_parts(store, e), archforge_core::name_of(store, e));
    Some(Facts { from, ends: [end(a), end(b)], called: called(store, id)? })
}

fn called(store: &Store, id: Uuid) -> Option<String> {
    let o = store.by_uuid(id)?;
    let (a, b) = archforge_uml::figures::ends(store, o)?;
    let name = archforge_core::name_of(store, o);
    let ends = || archforge_shell_api::notation_ui::ends_label(&archforge_core::name_of(store, a), &archforge_core::name_of(store, b));
    Some(if name.is_empty() { ends() } else { name })
}

fn candidate(store: &Store, id: Uuid, several: bool) -> Option<String> {
    let mut out = called(store, id)?;
    let visibility = store.by_uuid(id).and_then(|o| archforge_uml::package_relationships::visibility_of(store, o));
    if let Some(v) = visibility {
        out = format!("{out} · {}", crate::uml_panel::visibility_word(v.literal()));
    }
    Some(if several { format!("{out} · {id}") } else { out })
}

fn kind_word(kind: ClassId) -> String {
    match kind {
        k if k == PACKAGE_IMPORT => tr("Package import"),
        k if k == PACKAGE_MERGE => tr("Package merge"),
        _ => tr("Dependency"),
    }
}

fn roles(kind: ClassId) -> [String; 2] {
    match kind {
        k if k == PACKAGE_IMPORT => [tr("Importing package"), tr("Imported package")],
        k if k == PACKAGE_MERGE => [tr("Receiving package"), tr("Merged package")],
        _ => [tr("Client"), tr("Supplier")],
    }
}

fn params(review: &Review) -> Option<Json> {
    let (kind, class) = KINDS.get(review.target?)?;
    let word = |v: Option<usize>| v.and_then(|v| VISIBILITIES.get(v)).filter(|_| *class == PACKAGE_IMPORT);
    let mut params = json!({ "relationship": review.relationship.to_string(), "target_kind": kind });
    if let Some(fields) = params.as_object_mut() {
        fields.extend(word(review.visibility).map(|v| ("visibility".to_string(), json!(v))));
        fields.extend(review.survivor.map(|s| ("survivor".to_string(), json!(s.to_string()))));
        fields.extend(word(review.final_visibility).map(|v| ("final_visibility".to_string(), json!(v))));
    }
    Some(params)
}

fn read(cx: &mut Ctx, review: &Review) -> Option<Said> {
    let session = cx.session.as_ref()?;
    let (at, read_only) = (session.token(), session.read_only());
    if let Some((was, _, said)) = review.read.as_ref().filter(|(_, chose, _)| *chose == review.choices()) {
        let unheld = review.held.is_some_and(|held| held != (at, read_only));
        match said {
            Said::Body(body) if unheld => return check(cx, review, body, at),
            _ if *was == at || review.refused.is_some() => return Some(said.clone()),
            Said::Body(body) => return check(cx, review, body, at),
            _ => {}
        }
    }
    let params = params(review)?;
    let session = cx.session.as_mut()?;
    let said = match session.execute(PREVIEW, &params) {
        Ok(out) => Said::Body(out.value),
        Err(e) if (review.survivor.is_some() || review.final_visibility.is_some()) && stale(&e) => {
            let mut again = review.clone();
            (again.survivor, again.final_visibility, again.changed) = (None, None, true);
            if let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
                *open = again.clone();
            }
            return read(cx, &again);
        }
        Err(e) => needed(&e).map_or_else(|| Said::Refused(refusal(cx.notation_uis, &e)), Said::Choose),
    };
    if let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
        open.read = Some((at, review.choices(), said.clone()));
    }
    Some(said)
}

fn check(cx: &mut Ctx, review: &Review, body: &Json, at: archforge_engine::Revision) -> Option<Said> {
    let params = params(review)?;
    let now = cx.session.as_mut()?.execute(PREVIEW, &params);
    let digest = |b: &Json| b["token"]["digest"].clone();
    let (kept, why) = match now {
        Ok(out) if digest(&out.value) == digest(body) => (Said::Body(out.value), None),
        _ => (Said::Body(body.clone()), Some(said(cx.notation_uis, &archforge_engine::Reason::ReviewRequired).unwrap_or_default())),
    };
    if let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
        open.read = Some((at, review.choices(), kept.clone()));
        (open.refused, open.held) = (why.map(|w| (w, true)), None);
    }
    Some(kept)
}

pub(crate) fn stale(e: &archforge_engine::EngineError) -> bool {
    let archforge_engine::EngineError::Failed { error, .. } = e else { return false };
    match error.key.as_deref() {
        Some("survivor") => matches!(error.reason, Some(archforge_engine::Reason::StaleChoice { .. })),
        Some("final_visibility") => true,
        _ => false,
    }
}

fn needed(e: &archforge_engine::EngineError) -> Option<Vec<Uuid>> {
    match e {
        archforge_engine::EngineError::Failed { error, .. } => match error.reason.as_ref()? {
            archforge_engine::Reason::SurvivorNeeded { candidates } => Some(candidates.iter().filter_map(|c| Uuid::parse(c)).collect()),
            _ => None,
        },
        _ => None,
    }
}

fn apply(cx: &mut Ctx, review: &Review, body: &Json, done: String) {
    let Some(mut params) = params(review) else { return };
    if let Some(fields) = params.as_object_mut() {
        fields.insert("token".to_string(), body["token"].clone());
    }
    let Some(session) = cx.session.as_mut() else { return };
    match session.execute(APPLY, &params) {
        Ok(_) => {
            let undo_label = session.undo_label().map(str::to_string);
            cx.canvas.toast = Some(archforge_shell_api::canvas::Toast { text: done, until: cx.frames.saturating_add(300), undo_label });
        }
        Err(e) => {
            let token = matches!(&e, archforge_engine::EngineError::Failed { error, .. } if error.key.as_deref() == Some("token"));
            let refused = (refusal(cx.notation_uis, &e), token);
            let held = (!token).then(|| (session.token(), session.read_only()));
            if let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
                (open.refused, open.held) = (Some(refused), held);
            }
        }
    }
}

pub(crate) fn effects(to: ClassId, names: [&str; 2], body: &Json, reuse: Option<[&str; 2]>) -> Vec<String> {
    let mut out = match reuse {
        Some([original, survivor]) => vec![
            fmt(&tr("Reuse the existing relationship {relationship}."), &[("relationship", survivor)]),
            fmt(&tr("Remove the original relationship {relationship}."), &[("relationship", original)]),
        ],
        None if to == PACKAGE_MERGE => {
            vec![fmt(&tr("{receiving} takes in the contents of {merged}."), &[("receiving", names[0]), ("merged", names[1])])]
        }
        None if to == PACKAGE_IMPORT => {
            vec![fmt(&tr("The members of {imported} become available in {importing}."), &[("imported", names[1]), ("importing", names[0])])]
        }
        None => vec![fmt(&tr("{client} depends on {supplier}."), &[("client", names[0]), ("supplier", names[1])])],
    };
    out.extend(losses(names, body));
    let changed = |key: &str| body["changes"].as_array().into_iter().flatten().find(|c| c["field"] == key);
    for (key, existing) in reused_fields(body) {
        let (field, was) = (field_word(key), value_word(key, existing));
        out.push(match changed(key) {
            Some(c) => {
                fmt(&tr("{field} changes: {existing} → {final}."), &[("field", &field), ("existing", &was), ("final", &value_word(key, &c["final"]))])
            }
            None => fmt(&tr("{field} stays {value}."), &[("field", &field), ("value", &was)]),
        });
    }
    if to == PACKAGE_IMPORT && reuse.is_some() {
        out.push(match changed("visibility").and_then(|c| c["final"].as_str()) {
            Some("public") => tr("Eligible imported members may be exposed onward."),
            Some(_) => tr("Imported members are no longer exposed onward."),
            None => tr("The existing import's onward visibility is unchanged."),
        });
    }
    out.extend(merge_findings(&body["validation"]));
    out
}

fn losses(names: [&str; 2], body: &Json) -> Vec<String> {
    let said = |loss: &Json| match loss["loss"].as_str() {
        Some("importAvailability") => fmt(&tr("The members of {imported} are no longer available in {importing} through this import."), &args(names)),
        Some("importReexport") => {
            fmt(&tr("{importing} no longer passes the members of {imported} on through this import to the packages that import it."), &args(names))
        }
        Some("mergeContribution") => merge_lost(names),
        _ => loss["said"].as_str().unwrap_or_default().to_string(),
    };
    body["losses"].as_array().into_iter().flatten().map(said).collect()
}

fn args(names: [&str; 2]) -> [(&'static str, &str); 2] {
    [("importing", names[0]), ("imported", names[1])]
}

#[rustfmt::skip]
fn merge_lost(names: [&str; 2]) -> String {
    fmt(&tr("{receiving} no longer takes in the contents of {merged} through this merge; no member of either package is deleted."), &[("receiving", names[0]), ("merged", names[1])])
}

fn merge_findings(validation: &Json) -> Vec<String> {
    let n = validation["total"].as_u64().unwrap_or_default();
    let head = match validation["status"].as_str() {
        Some("violations") => violations_said(n),
        Some("notFullyVerified") => trn("Not fully verified: {n} merge rule finding.", "Not fully verified: {n} merge rule findings.", n),
        _ => return Vec::new(),
    };
    let finding = |f: &Json| {
        let status = match f["status"].as_str() {
            Some("violation") => tr("violation"),
            Some("unresolved") => tr("unresolved"),
            Some("diagnostic") => tr("diagnostic"),
            other => other.unwrap_or_default().to_string(),
        };
        let paths: Vec<String> = crate::uml_merges::sites(f).iter().map(crate::uml_findings::shown).collect();
        format!("{} ({status}): {}", f["rule"].as_str().unwrap_or_default(), paths.join(" · "))
    };
    std::iter::once(head).chain(validation["findings"].as_array().into_iter().flatten().map(finding)).collect()
}

#[rustfmt::skip]
fn violations_said(n: u64) -> String {
    trn("Violations: {n} merge rule finding. The merge is made with it.", "Violations: {n} merge rule findings. The merge is made with them.", n)
}

fn reused_fields(body: &Json) -> impl Iterator<Item = (&str, &Json)> {
    body["existing"].as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v)).filter(|(k, _)| !["owner", "name_expression"].contains(k))
}

pub(crate) fn values(body: &Json) -> Vec<String> {
    let said = |key: &str, existing: &Json| {
        let (field, requested) = (field_word(key), value_word(key, &body["requested"][key]));
        let args = [("field", field.as_str()), ("existing", &value_word(key, existing)), ("requested", &requested)];
        fmt(&tr("{field}: {existing} · requested conversion: {requested}"), &args)
    };
    reused_fields(body).map(|(key, existing)| said(key, existing)).collect()
}

fn field_word(key: &str) -> String {
    match key {
        "name" => tr("Name"),
        "visibility" => tr("Visibility"),
        "name_expression" => tr("Name expression"),
        other => other.to_string(),
    }
}

fn value_word(key: &str, value: &Json) -> String {
    match (key, value) {
        (_, Json::Null) => tr("none"),
        (_, Json::String(v)) if v.is_empty() => tr("none"),
        ("visibility", Json::String(v)) => crate::uml_panel::visibility_word(v),
        (_, Json::String(v)) => v.clone(),
        _ => value.to_string(),
    }
}

pub(crate) fn appearances(store: &Store, body: &Json) -> Vec<String> {
    let mut blocks = Vec::new();
    for a in body["appearances"].as_array().into_iter().flatten() {
        let mut out = Vec::new();
        let element = a["diagram"].as_str().and_then(Uuid::parse).and_then(|d| store.by_uuid(d));
        let element = element.and_then(|d| store.get(d, archforge_diagram::diagram::ELEMENT).ok()?.as_ref());
        let path = element.map(|e| crate::uml_relate::end_parts(store, e).join(" › ")).or_else(|| a["path"].as_str().map(str::to_string));
        let name = a["name"].as_str().unwrap_or_default();
        out.push(path.map_or_else(|| name.to_string(), |p| format!("{name} · {p}")));
        out.push(match (a["kept"].is_null(), a["survivor_line"].is_null()) {
            (false, false) => tr("Both lines are present: the original's is kept with its layout, and the existing one's removed."),
            (false, true) => tr("The original's line is kept with its layout."),
            _ => tr("Only the existing relationship's line is present; it stays as it is."),
        });
        let count = |key: &str| a[key].as_u64().unwrap_or_default().to_string();
        out.push(fmt(&tr("Lines: {before} before, {after} after."), &[("before", &count("before")), ("after", &count("after"))]));
        for label in a["removed_labels"].as_array().into_iter().flatten() {
            let text = label["text"].as_str().filter(|t| !t.is_empty()).or_else(|| label["kind"].as_str()).unwrap_or_default();
            out.push(fmt(&tr("Label removed: {text}"), &[("text", text)]));
        }
        let links = |key: &str| a[key].as_array().map_or(0, Vec::len) as u64;
        if links("redirected_links") > 0 {
            out.push(trn("{n} note link moves to the kept line.", "{n} note links move to the kept line.", links("redirected_links")));
        }
        if links("removed_links") > 0 {
            out.push(links_removed(links("removed_links")));
        }
        blocks.push(out.join("\n"));
    }
    if blocks.is_empty() { vec![tr("No diagram shows the relationship.")] } else { blocks }
}

#[rustfmt::skip]
fn links_removed(n: u64) -> String {
    trn("{n} note link is removed: its note is linked to the kept line already.", "{n} note links are removed: their notes are linked to the kept line already.", n)
}

pub(crate) fn references(store: &Store, body: &Json) -> Vec<String> {
    let list = |key: &str| body[key].as_array().cloned().unwrap_or_default();
    let mut out: Vec<String> = list("comments")
        .iter()
        .filter(|c| c["from"] == "original")
        .map(|c| fmt(&tr("Comment moved: {body}"), &[("body", c["body"].as_str().unwrap_or_default())]))
        .collect();
    for r in list("references") {
        let id = r["referrer"].as_str().unwrap_or_default();
        let named = Uuid::parse(id).and_then(|u| store.by_uuid(u)).map(|o| archforge_core::name_of(store, o)).filter(|n| !n.is_empty());
        let args = [("field", r["field"].as_str().unwrap_or_default()), ("referrer", named.as_deref().unwrap_or(id))];
        out.push(match r["joins_survivor"].as_bool() {
            Some(true) => fmt(&tr("{field} of {referrer} lists the existing relationship already; its reference to the original is removed."), &args),
            _ => fmt(&tr("{field} of {referrer} is redirected to the result."), &args),
        });
    }
    for a in list("applications") {
        let args = [("name", a["name"].as_str().unwrap_or_default())];
        out.push(match a["joins"].is_null() {
            true => fmt(&tr("Stereotype {name} is carried over."), &args),
            false => fmt(&tr("Stereotype {name} joins the existing relationship's own."), &args),
        });
    }
    out
}

pub(crate) fn removed(body: &Json) -> Vec<String> {
    let out: Vec<String> = body["removed"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| match f["field"].as_str() {
            Some("name_expression") => tr("Name expression"),
            Some(key) => fmt(&tr("{field}: {value}"), &[("field", &field_word(key)), ("value", &value_word(key, &f["value"]))]),
            None => f["value"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    if out.is_empty() { vec![tr("Nothing is removed.")] } else { out }
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(review) = uml(cx.notation_states).and_then(|u| u.convert.clone()) else { return };
    let Some(facts) = cx.session.as_ref().filter(|_| !cx.looking_only).and_then(|s| facts(s.doc(), review.relationship)) else {
        return close(cx);
    };
    let said = read(cx, &review);
    let review = uml(cx.notation_states).and_then(|u| u.convert.clone()).unwrap_or(review);
    let window = ui.ctx().content_rect();
    let p = *p;
    let reuse = cx.session.as_ref().map(|s| reuse(s.doc(), said.as_ref())).unwrap_or_default();
    let title = if reuse.survivor.is_some() { tr("Review existing relationship") } else { tr("Change relationship kind") };
    let area = egui::Area::new(widgets::egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id(&format!("{ID}.veil")));
        card(cx, ui, &p, window, (&review, &facts, said.as_ref()), (&title, reuse));
        ui.expand_to_include_rect(window);
    });
}

fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (top, y, width): (egui::Pos2, f32, f32), id: &str, title: &str, lines: &[String]) -> f32 {
    let paint = ui.painter();
    let head = ux::text(paint, top + vec2(0.0, y), title, types::UI, p.text, Some(width));
    let mut below = head.bottom() + 8.0;
    for line in lines {
        let g = ux::galley_rows(paint, line, types::SMALL, p.text, Some(width), usize::MAX);
        let (at, gap) = (pos2(top.x, below), if line.contains('\n') { 12.0 } else { 4.0 });
        below += g.size().y + gap;
        paint.galley(at, g, p.text.into());
    }
    widgets::announce(ui, cx.registry, id, Rect::from_min_max(head.min, pos2(top.x + width, below)), &lines.join(" "));
    below - top.y + 16.0
}

fn note(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (top, y, width): (egui::Pos2, f32, f32), id: &str, words: &str) -> f32 {
    let paint = ui.painter();
    let g = ux::galley_rows(paint, words, types::SMALL, p.text_secondary, Some(width), usize::MAX);
    let r = Rect::from_min_size(top + vec2(0.0, y), g.size());
    paint.galley(r.min, g, p.text_secondary.into());
    widgets::announce(ui, cx.registry, id, r, words);
    y + r.height() + 12.0
}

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
    let resp = control_in(cx.registry, ui, id, "button", r, live).on_hover_text(hint);
    let resp = archforge_shell_api::widgets::name_control(resp, name, (!live).then_some(hint));
    focus_ring(paint, p, r, 6.0, &resp);
    resp.clicked()
}

#[derive(Default)]
struct Reuse {
    offered: Vec<(Uuid, String)>,
    survivor: Option<String>,
    appearances: Vec<String>,
    references: Vec<String>,
}

fn reuse(store: &Store, said: Option<&Said>) -> Reuse {
    let body = match said {
        Some(Said::Body(b)) => Some(b),
        _ => None,
    };
    let ids: Vec<Uuid> = match said {
        Some(Said::Choose(ids)) => ids.clone(),
        _ => body.and_then(|b| b["candidates"].as_array()).into_iter().flatten().filter_map(|c| c["id"].as_str().and_then(Uuid::parse)).collect(),
    };
    let survivor = body.and_then(|b| b["survivor"]["id"].as_str()).and_then(Uuid::parse).and_then(|s| called(store, s));
    Reuse {
        offered: ids.iter().filter_map(|id| Some((*id, candidate(store, *id, ids.len() > 1)?))).collect(),
        survivor,
        appearances: body.map(|b| appearances(store, b)).unwrap_or_default(),
        references: body.map(|b| references(store, b)).unwrap_or_default(),
    }
}

fn card(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    window: Rect,
    (review, facts, said): (&Review, &Facts, Option<&Said>),
    (heading_words, reuse): (&str, Reuse),
) {
    let paint = ui.painter().clone();
    let target = review.target.and_then(|i| KINDS.get(i)).map(|(_, c)| *c);
    let width = WIDTH.min((window.width() - 32.0).max(0.0));
    let inner = (width - 2.0 * INSET).max(0.0);
    let from = kind_word(facts.from);
    let change = target.map_or_else(|| from.clone(), |t| archforge_shell_api::notation_ui::ends_label(&from, &kind_word(t)));
    let title = ux::galley_rows(&paint, heading_words, types::CARD_TITLE, p.text, Some(inner), 2);
    let subtitle = ux::galley_rows(&paint, &change, types::UI, p.text, Some(inner), 2);
    let header = INSET + title.size().y + 12.0 + subtitle.size().y + 20.0;
    let names = [facts.ends[0].2.as_str(), facts.ends[1].2.as_str()];
    let previewed = match said {
        Some(Said::Body(b)) => Some(b),
        _ => None,
    };
    let (changes, fields, refused) = match (target, said) {
        (Some(t), Some(Said::Body(body))) => {
            let reused = reuse.survivor.as_deref().map(|s| [facts.called.as_str(), s]);
            (effects(t, names, body, reused), Some(removed(body)), None)
        }
        (_, Some(Said::Refused(why))) => (vec![tr("The relationship stays as it is.")], None, Some(why.clone())),
        _ => (Vec::new(), None, None),
    };
    let reason = match (target, said) {
        (None, _) => Some(tr("Choose the kind it becomes.")),
        (_, Some(Said::Choose(_))) => Some(tr("Choose the existing relationship to reuse.")),
        _ => None,
    };
    let live = matches!(said, Some(Said::Body(_))) && review.refused.is_none();
    let foot = reason.clone().unwrap_or_else(|| tr("No changes have been made."));
    let actions = 2.0 * BUTTON + 16.0;
    let said_off = ux::galley_rows(&paint, &foot, types::SMALL, p.text_secondary, Some((inner - actions - 16.0).max(0.0)), 3);
    let footer = 16.0 + said_off.size().y.max(BUTTON) + INSET;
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
    widgets::name_text(ui.interact(heading, widgets::egui_id(&format!("{ID}.title")), Sense::hover()), heading_words);
    paint.galley(pos2(left, title_at.y + title_h + 12.0), subtitle, p.text.into());
    let body = Rect::from_min_max(pos2(dialog.left(), dialog.top() + header), pos2(dialog.right(), dialog.bottom() - footer));
    let mut scrolled = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    scrolled.set_clip_rect(body.intersect(ui.clip_rect()));
    let (mut fields_at, mut refresh) = ([Rect::NOTHING; 4], false);
    let menu_of = cx.panels.menu.and_then(|m| menus::CONVERT.iter().position(|c| *c == m)).and_then(|i| SELECTS.get(i));
    if let Some(id) = menu_of.filter(|_| ui.input(|i| i.key_pressed(egui::Key::Tab))) {
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(&format!("{ID}.{id}"))));
    }
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id(&format!("{ID}.body"))).auto_shrink([false, false]);
    scroll.show_viewport(&mut scrolled, |ui, viewport| {
        let top = pos2(left, body.top() - viewport.min.y);
        let end = |ui: &mut egui::Ui, y: f32| {
            ui.allocate_rect(Rect::from_min_size(pos2(dialog.left(), top.y), vec2(width, y)), Sense::hover());
            ui.data_mut(|d| d.insert_temp(widgets::egui_id(&format!("{ID}.content")), y));
        };
        if let Some((words, again)) = &review.refused {
            let title = if *again { tr("Review needs updating") } else { tr("Conversion cannot be applied") };
            let mut y = section(cx, ui, p, (top, 0.0, inner), &format!("{ID}.apply-refusal"), &title, std::slice::from_ref(words));
            if *again {
                let (r, name) = (Rect::from_min_size(top + vec2(0.0, y), Vec2::splat(BUTTON)), tr("Refresh conversion review"));
                refresh = action(cx, ui, p, r, &format!("{ID}.refresh"), &icons::LOOK_AGAIN, &name, (true, &name));
                if gained(ui, &format!("{ID}.refresh")) {
                    ui.scroll_to_rect(r, None);
                }
                y += BUTTON + 16.0;
            }
            return end(ui, y);
        }
        let value = target.map_or_else(|| tr("Choose…"), kind_word);
        let menu = menus::CONVERT_KIND;
        fields_at[0] = select_field_cx(cx, ui, p, top, inner, &format!("{ID}.kind"), &tr("New kind"), &value, menu);
        let mut y = fields_at[0].bottom() - top.y + 16.0;
        let roles = roles(target.unwrap_or(facts.from));
        for (i, ((kind, parts, _), role)) in facts.ends.iter().zip(roles).enumerate() {
            let id = format!("{ID}.{}", ["from", "to"][i]);
            y = path_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &id, &role, kind, parts).bottom() - top.y + 12.0;
        }
        if target == Some(PACKAGE_IMPORT) {
            let value = review.visibility.map_or_else(|| tr("Choose…"), |v| [tr("Public"), tr("Private")].into_iter().nth(v).unwrap_or_default());
            let menu = menus::CONVERT_VISIBILITY;
            fields_at[1] = select_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &format!("{ID}.visibility"), &tr("Visibility"), &value, menu);
            y = fields_at[1].bottom() - top.y + 16.0;
        }
        if review.changed {
            let words = tr("The relationship chosen to reuse is gone or no longer joins these ends; the review now shows those that do.");
            y = note(cx, ui, p, (top, y, inner), &format!("{ID}.survivor-changed"), &words);
        }
        let survivor_id = format!("{ID}.survivor");
        if reuse.offered.len() > 1 {
            let chosen = reuse.offered.iter().find(|(id, _)| Some(*id) == review.survivor).map(|(_, w)| w.clone());
            let value = chosen.unwrap_or_else(|| tr("Choose…"));
            let menu = menus::CONVERT_SURVIVOR;
            fields_at[2] = select_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &survivor_id, &tr("Existing relationship"), &value, menu);
            y = fields_at[2].bottom() - top.y + 16.0;
        } else if let (Some(_), [(_, words)]) = (&reuse.survivor, reuse.offered.as_slice()) {
            y = section(cx, ui, p, (top, y, inner), &survivor_id, &tr("Existing relationship"), std::slice::from_ref(words));
        }
        if let Some(body) = previewed.filter(|_| reuse.survivor.is_some()) {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.values"), &tr("Existing values"), &values(body));
            if target == Some(PACKAGE_IMPORT) {
                let value = value_word("visibility", &body["final"]["visibility"]);
                let (id, menu) = (format!("{ID}.final-visibility"), menus::CONVERT_FINAL_VISIBILITY);
                fields_at[3] = select_field_cx(cx, ui, p, top + vec2(0.0, y), inner, &id, &tr("Final visibility"), &value, menu);
                y = fields_at[3].bottom() - top.y + 16.0;
            }
        }
        if !changes.is_empty() {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.effects"), &tr("Changes"), &changes);
        }
        if let Some(fields) = &fields {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.losses"), &tr("Fields removed"), fields);
        }
        if let Some(n) = previewed.and_then(|b| b["appearances"].as_array()).map(|a| a.len() as u64) {
            let title = trn("Diagram appearances · {n} diagram", "Diagram appearances · {n} diagrams", n);
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.appearances"), &title, &reuse.appearances);
        }
        if !reuse.references.is_empty() {
            y = section(cx, ui, p, (top, y, inner), &format!("{ID}.references"), &tr("Comments and references"), &reuse.references);
        }
        if reuse.survivor.is_some() && previewed.is_some() {
            let words = tr("Undo restores both relationships, their previous values, and every previous line and layout across these diagrams.");
            y = note(cx, ui, p, (top, y, inner), &format!("{ID}.undo"), &words);
        }
        if let Some(why) = &refused {
            let paint = ui.painter();
            let text = ux::galley_rows(paint, why, types::SMALL, p.text, Some((inner - 42.0).max(0.0)), 8);
            let r = Rect::from_min_size(top + vec2(0.0, y), vec2(inner, text.size().y + 20.0));
            paint.rect_filled(r, 6.0, p.danger_tint);
            ux::icon_in(paint, Rect::from_min_size(r.min + vec2(10.0, 11.5), Vec2::splat(14.0)), &icons::WARNING, p.danger);
            paint.galley(r.min + vec2(32.0, 10.0), text, p.text.into());
            widgets::announce(ui, cx.registry, &format!("{ID}.refusal"), r, why);
            y += r.height() + 12.0;
        }
        let reached = SELECTS.iter().zip(fields_at).find(|(id, _)| gained(ui, &format!("{ID}.{id}")));
        if let Some((_, r)) = reached {
            ui.scroll_to_rect(r, None);
        }
        end(ui, y);
    });
    let open = cx.panels.menu;
    picked(cx, ui, p, (facts.from, &reuse.offered), fields_at);
    let row = dialog.bottom() - INSET - BUTTON;
    let r = Rect::from_min_size(pos2(left, dialog.bottom() - INSET - said_off.size().y.max(BUTTON)), said_off.size());
    paint.galley(r.min, said_off, p.text_secondary.into());
    widgets::announce(ui, cx.registry, &format!("{ID}.{}", if reason.is_some() { "reason" } else { "unchanged" }), r, &foot);
    let apply_at = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, row), Vec2::splat(BUTTON));
    let name = if reuse.survivor.is_some() { tr("Reuse existing and remove original") } else { tr("Apply conversion") };
    let why_off = review.refused.as_ref().map(|(w, _)| w.as_str());
    let hint = reason.as_deref().or(refused.as_deref()).or(why_off).unwrap_or(&name);
    let at = apply_at.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = action(cx, ui, p, at, &format!("{ID}.cancel"), &icons::CLOSE, &tr("Cancel conversion"), (true, &tr("Cancel conversion")));
    let applied = action(cx, ui, p, apply_at, &format!("{ID}.apply"), &icons::TICK, &name, (live, hint));
    let escape = open.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if cancelled || escape {
        close(cx);
    } else if refresh && let Some(open) = uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut()) {
        (open.read, open.refused) = (None, None);
    } else if let (true, Some(body)) = (applied, previewed) {
        let done = match &reuse.survivor {
            Some(s) => fmt(&tr("Reused the existing relationship {survivor}. Removed {original}."), &[("survivor", s), ("original", &facts.called)]),
            None => fmt(&tr("Changed {relationship}: {change}."), &[("relationship", &facts.called), ("change", &change)]),
        };
        apply(cx, review, body, done);
    }
}

fn gained(ui: &egui::Ui, id: &str) -> bool {
    ui.ctx().read_response(widgets::egui_id(id)).is_some_and(|r| r.gained_focus())
}

enum Pick {
    Kind(usize),
    Visibility(usize),
    Survivor(Uuid),
    FinalVisibility(usize),
}

fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (from, offered): (ClassId, &[(Uuid, String)]), at: [Rect; 4]) {
    let open = cx.panels.menu.and_then(|m| menus::CONVERT.iter().position(|c| *c == m));
    if open.and_then(|i| at.get(i)).is_some_and(|r| !r.is_finite()) {
        cx.panels.menu = None;
        return;
    }
    if open.is_some() && ui.input(|i| i.key_pressed(egui::Key::Tab)) {
        cx.panels.menu = None;
        return;
    }
    let kinds: Vec<usize> = (0..KINDS.len()).filter(|i| KINDS.get(*i).is_some_and(|(_, c)| *c != from)).collect();
    let visibilities = [tr("Public"), tr("Private")];
    let pick = match cx.panels.menu {
        Some(m) if m == menus::CONVERT_KIND => {
            let words: Vec<String> = kinds.iter().filter_map(|i| KINDS.get(*i)).map(|(_, c)| kind_word(*c)).collect();
            menu_cx(cx, ui, p, at[0], &format!("{ID}.kind"), &words).and_then(|i| kinds.get(i).copied()).map(Pick::Kind)
        }
        Some(m) if m == menus::CONVERT_VISIBILITY => menu_cx(cx, ui, p, at[1], &format!("{ID}.visibility"), &visibilities).map(Pick::Visibility),
        Some(m) if m == menus::CONVERT_SURVIVOR => {
            let words: Vec<String> = offered.iter().map(|(_, w)| w.clone()).collect();
            menu_cx(cx, ui, p, at[2], &format!("{ID}.survivor"), &words).and_then(|i| offered.get(i)).map(|(id, _)| Pick::Survivor(*id))
        }
        Some(m) if m == menus::CONVERT_FINAL_VISIBILITY => {
            menu_cx(cx, ui, p, at[3], &format!("{ID}.final-visibility"), &visibilities).map(Pick::FinalVisibility)
        }
        _ => None,
    };
    if let (Some(pick), Some(open)) = (pick, uml_mut(cx.notation_states).and_then(|s| s.convert.as_mut())) {
        match pick {
            Pick::Kind(t) => (open.target, open.survivor, open.final_visibility) = (Some(t), None, None),
            Pick::Visibility(v) => open.visibility = Some(v),
            Pick::Survivor(s) => (open.survivor, open.final_visibility) = (Some(s), None),
            Pick::FinalVisibility(v) => open.final_visibility = Some(v),
        }
        open.changed = false;
        ui.ctx().request_repaint();
    }
}
