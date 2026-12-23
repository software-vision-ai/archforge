//! The conversion review (402-N1): Change kind in a dependency's Properties opens it over the
//! window, behind a veil, as R5 draws it, and the same entry in a package import's or a package
//! merge's (402-N5). A fixed header names the change (`Dependency → Package import`); under it the
//! body scrolls: the kind it becomes, the two ends under the roles the new kind gives them, a
//! Visibility for an import only, never assumed, then what the change does, with what the
//! relationship stops doing as it is, and the fields it removes, or why it is refused, as
//! `uml.relationship.convert.preview` reads them from the session for the choices made; the action
//! footer stays at its foot. Choosing a kind or a visibility only reads the preview again, and
//! Cancel conversion or Escape closes it, the model, its history and the selection as they were. A
//! relationship gone, a version shown, or a selection moved on closes it too.
//!
//! Where relationships of the new kind join the ends already (402-N2, R7 and R8), the review asks
//! which one to reuse when there are several, nothing chosen for the user, and shows the only one;
//! then the existing and requested values, an import's Final visibility, its own kept until another
//! is chosen and listed as a change to it, every diagram that shows either line with its owning
//! path and its lines before and after, the labels and note links removed, the comments moved and
//! the stereotype applications carried over, and Apply reads "Reuse existing and remove original".
//!
//! Apply (402-N3) turns on once the preview reads a complete review, and sends its token with the
//! values reviewed through `uml.relationship.convert.apply`. On each revision while it is open the
//! review reads its preview again, once: an edit the preview does not list leaves it as reviewed;
//! when it no longer matches, the review needs updating at once, said in place of its body, Apply
//! off, with Refresh conversion review, which reads it again, the choices kept where they still
//! apply. Apply's own refusal is said in the command's words, the choices kept; nothing is retried,
//! but one no fresh preview answers, such as a model read only, goes once the session or the model
//! changes, the preview read again.
//! Applied, the review closes, the result selected where the original was, and a toast names it
//! with Undo, one step back.
//!
//! The keyboard stays in the review (402-N4): Tab and Shift+Tab go round its controls as they read,
//! never behind it, and a select or Refresh they come to scrolls into sight while the header and
//! the footer stay put; Escape closes an open select's menu, then the review; Enter on an open menu picks its
//! row, never Apply. While it is open, nothing behind it takes a key: not the canvas, not the
//! window's shortcuts, Undo and Redo among them, and not the menu bar.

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

/// The review's automation id; its controls' are this with `.kind`, `.from`, `.to`,
/// `.visibility`, `.survivor`, `.values`, `.final-visibility`, `.effects`, `.losses`,
/// `.appearances`, `.references`, `.refusal`, `.undo`, `.apply-refusal`, `.refresh`, `.reason`
/// (Apply's) or `.unchanged`, `.apply` and `.cancel`.
pub const ID: &str = "workspace.properties.relationship.convert";
/// Change kind in a dependency's Properties, which opens the review; an import's and a merge's is
/// their Properties' stem with `.change-kind`.
pub const OPEN_ID: &str = "workspace.properties.dependency.change-kind";

/// The command the review reads, and the one Apply runs.
const PREVIEW: &str = "uml.relationship.convert.preview";
const APPLY: &str = "uml.relationship.convert.apply";
/// The kinds a relationship changes to, by the preview's `target_kind`, with their classes.
const KINDS: [(&str, ClassId); 3] = [
    (archforge_uml::convert::TARGET_KINDS[0], DEPENDENCY),
    (archforge_uml::convert::TARGET_KINDS[1], PACKAGE_IMPORT),
    (archforge_uml::convert::TARGET_KINDS[2], PACKAGE_MERGE),
];
/// The review's selects, by their places among the fields drawn, as their ids end.
const SELECTS: [&str; 4] = ["kind", "visibility", "survivor", "final-visibility"];
/// An import's visibilities, by the preview's `visibility`.
const VISIBILITIES: [&str; 2] = ["public", "private"];
/// The card's width in a window wide enough, its inset, and an action's side.
const WIDTH: f32 = 460.0;
const INSET: f32 = 24.0;
const BUTTON: f32 = 28.0;

/// An open review: the relationship, the choices made so far, the preview last read, kept for the
/// revision and choices it was read for, and why it cannot be applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub relationship: Uuid,
    /// The kind it becomes, by its place in the kinds; none until one is chosen.
    pub target: Option<usize>,
    /// An import's visibility, by its place in the visibilities; none until one is chosen.
    pub visibility: Option<usize>,
    /// The relationship of the new kind reused in its place, chosen among several; none until one
    /// is, the only one being the preview's own.
    pub survivor: Option<Uuid>,
    /// An import reused's final visibility, by its place in the visibilities; none keeps its own.
    pub final_visibility: Option<usize>,
    /// Whether the survivor chosen, or the one a final visibility was chosen for, went stale and
    /// was dropped, until the next choice.
    changed: bool,
    read: Option<(archforge_engine::Revision, Choices, Said)>,
    /// Why the review cannot be applied, in the user's words, and whether reading the preview again
    /// answers it: its preview no longer matching, or Apply refused; none again after Refresh. The
    /// body, and so every choice, waits under it.
    refused: Option<(String, bool)>,
    /// The revision, and whether the session was read only, when Apply was refused for a reason no
    /// fresh preview answers; once either differs the refusal may be gone, and the preview is read
    /// again ([`check`]).
    held: Option<(archforge_engine::Revision, bool)>,
}

/// A review's choices, by which its preview is kept: the kind, the visibility, the survivor and
/// the final visibility.
type Choices = (Option<usize>, Option<usize>, Option<Uuid>, Option<usize>);

impl Review {
    /// A review of `relationship`, nothing chosen.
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

    /// Its choices.
    fn choices(&self) -> Choices {
        (self.target, self.visibility, self.survivor, self.final_visibility)
    }
}

/// What the preview says of a review's choices.
#[derive(Debug, Clone, PartialEq)]
enum Said {
    /// Its body.
    Body(Json),
    /// Several relationships of the new kind join the ends already and none is chosen: their ids.
    Choose(Vec<Uuid>),
    /// Its refusal, in the user's words.
    Refused(String),
}

/// Change kind at `at`, recorded as `control`, in the Properties of the relationship `id`: a
/// dependency's, a package import's or a package merge's; off while a version is shown, a click
/// opens the review. Gives the y under it.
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

/// Closes the review, and its menu with it, nothing written.
fn close(cx: &mut Ctx) {
    if let Some(state) = uml_mut(cx.notation_states) {
        state.convert = None;
    }
    if cx.panels.menu.is_some_and(|m| menus::CONVERT.contains(&m)) {
        cx.panels.menu = None;
    }
}

/// What the review shows of its relationship: its kind, each end's kind, path and name, and how
/// it is called.
struct Facts {
    from: ClassId,
    ends: [(String, Vec<String>, String); 2],
    called: String,
}

/// The facts of the relationship `id`; none once it is gone.
fn facts(store: &Store, id: Uuid) -> Option<Facts> {
    let o = store.by_uuid(id)?;
    let from = store.class_of(o).ok()?;
    let (a, b) = archforge_uml::figures::ends(store, o)?;
    let end = |e: Obj| (crate::uml_relate::end_kind(store, e), crate::uml_relate::end_parts(store, e), archforge_core::name_of(store, e));
    Some(Facts { from, ends: [end(a), end(b)], called: called(store, id)? })
}

/// How the relationship `id` is called: its name, or its ends (`Sales → Shared`) when it has none;
/// none once it is gone.
fn called(store: &Store, id: Uuid) -> Option<String> {
    let o = store.by_uuid(id)?;
    let (a, b) = archforge_uml::figures::ends(store, o)?;
    let name = archforge_core::name_of(store, o);
    let ends = || archforge_shell_api::notation_ui::ends_label(&archforge_core::name_of(store, a), &archforge_core::name_of(store, b));
    Some(if name.is_empty() { ends() } else { name })
}

/// An existing relationship the review may reuse, in words: how it is called and an import's
/// visibility, then, among several, its id, as two may be called alike; none once it is gone.
fn candidate(store: &Store, id: Uuid, several: bool) -> Option<String> {
    let mut out = called(store, id)?;
    let visibility = store.by_uuid(id).and_then(|o| archforge_uml::package_relationships::visibility_of(store, o));
    if let Some(v) = visibility {
        out = format!("{out} · {}", crate::uml_panel::visibility_word(v.literal()));
    }
    Some(if several { format!("{out} · {id}") } else { out })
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

/// The parameters of the review's choices, as the preview and Apply take them; none until a kind is
/// chosen. An import's visibility and final visibility are sent only for an import, the survivor
/// once one is chosen.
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

/// The preview of the review's choices ([`params`]), read from the session once per revision and
/// choices, a body read before checked ([`check`]), as it is once the session or the model is no
/// longer as when Apply was refused for a reason no fresh preview answers; none until a kind is
/// chosen. A survivor chosen
/// that is gone or no longer joins the ends, or a final visibility left with no survivor, is
/// dropped with the other and the preview read again without them, never another picked for the
/// user.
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

/// The preview `body` read for the review's choices, checked at the revision `at`: read again with
/// the same digest, as an edit it does not list leaves it, it stays as reviewed with the new token;
/// with another, or refused, the model changed what was reviewed, so the review needs updating,
/// kept as it was, in the words of [`Reason::ReviewRequired`](archforge_engine::Reason::ReviewRequired).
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

/// Whether the preview refused `e` for a survivor chosen that is gone or no longer joins the ends,
/// or for a final visibility with no survivor to take it.
pub(crate) fn stale(e: &archforge_engine::EngineError) -> bool {
    let archforge_engine::EngineError::Failed { error, .. } = e else { return false };
    match error.key.as_deref() {
        Some("survivor") => matches!(error.reason, Some(archforge_engine::Reason::StaleChoice { .. })),
        Some("final_visibility") => true,
        _ => false,
    }
}

/// The relationships to choose among, where the preview refused `e` for want of a survivor.
fn needed(e: &archforge_engine::EngineError) -> Option<Vec<Uuid>> {
    match e {
        archforge_engine::EngineError::Failed { error, .. } => match error.reason.as_ref()? {
            archforge_engine::Reason::SurvivorNeeded { candidates } => Some(candidates.iter().filter_map(|c| Uuid::parse(c)).collect()),
            _ => None,
        },
        _ => None,
    }
}

/// Applies the preview `body` the review read for its choices: its token with the values reviewed
/// ([`params`]) through `uml.relationship.convert.apply`. Applied, the command has selected the
/// result and retired the original, which closes the review ([`draw`]), and a toast says `done`
/// with Undo; refused, the review keeps its choices and says why in the command's words, with
/// Refresh where reading the preview again answers it, a refusal of the token: applied already, or
/// one the session cannot vouch for. A model changed under it the review has said already
/// ([`check`]). Another refusal, such as a model read only, holds until the model or whether the
/// session is read only changes, and the preview is then read again ([`read`]).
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

/// What a change to `to` does, in sentences: what the new kind does between the ends `names`, or,
/// reusing the relationship called `reuse[1]` in the place of the one called `reuse[0]`, that;
/// what the relationship stops doing as it is ([`losses`]); each of the survivor's values the
/// preview `body` changes or keeps and, for an import, what its visibility does onward; and what
/// the merge rules found ([`merge_findings`]).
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

/// What the relationship between the ends `names` stops doing as it is, as the preview `body` lists
/// it by code, in fixed sentences that name the two packages, never a list of members, each through
/// this relationship alone, as another may still do it: an import's members no longer available, a
/// public import's no longer passed on, a merge's contents no longer taken in, though no member is
/// deleted; a loss it has no words for as the preview says it.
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

/// An import's ends `names` as its sentences take them.
fn args(names: [&str; 2]) -> [(&'static str, &str); 2] {
    [("importing", names[0]), ("imported", names[1])]
}

/// That the merge between the ends `names` no longer takes in the merged package's contents through
/// itself, another merge of them aside.
#[rustfmt::skip]
fn merge_lost(names: [&str; 2]) -> String {
    fmt(&tr("{receiving} no longer takes in the contents of {merged} through this merge; no member of either package is deleted."), &[("receiving", names[0]), ("merged", names[1])])
}

/// What the merge rules found, as the preview's `validation` gives it (AR-871): its status with
/// the total of its findings, violations or not fully verified, then each finding of its first page
/// by its rule, its status and its paths, each joined as the window joins a path; nothing when none
/// is broken and none unresolved.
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

/// The head of a merge's findings when it breaks a rule, `n` of them.
#[rustfmt::skip]
fn violations_said(n: u64) -> String {
    trn("Violations: {n} merge rule finding. The merge is made with it.", "Violations: {n} merge rule findings. The merge is made with them.", n)
}

/// The survivor's own values the preview `body` lists, each by its key: none without a survivor;
/// never its owner, which a conversion never changes, or its name expression, an element of its own.
fn reused_fields(body: &Json) -> impl Iterator<Item = (&str, &Json)> {
    body["existing"].as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v)).filter(|(k, _)| !["owner", "name_expression"].contains(k))
}

/// The survivor's existing values against the values requested, as the preview `body` lists them.
pub(crate) fn values(body: &Json) -> Vec<String> {
    let said = |key: &str, existing: &Json| {
        let (field, requested) = (field_word(key), value_word(key, &body["requested"][key]));
        let args = [("field", field.as_str()), ("existing", &value_word(key, existing)), ("requested", &requested)];
        fmt(&tr("{field}: {existing} · requested conversion: {requested}"), &args)
    };
    reused_fields(body).map(|(key, existing)| said(key, existing)).collect()
}

/// A field by its key in the preview, in words; one it has no words for by its key.
fn field_word(key: &str) -> String {
    match key {
        "name" => tr("Name"),
        "visibility" => tr("Visibility"),
        "name_expression" => tr("Name expression"),
        other => other.to_string(),
    }
}

/// A value of the field `key` as the preview gives it: a visibility in words, other text as it is,
/// none for no text or an empty one, and anything else as the preview writes it.
fn value_word(key: &str, value: &Json) -> String {
    match (key, value) {
        (_, Json::Null) => tr("none"),
        (_, Json::String(v)) if v.is_empty() => tr("none"),
        ("visibility", Json::String(v)) => crate::uml_panel::visibility_word(v),
        (_, Json::String(v)) => v.clone(),
        _ => value.to_string(),
    }
}

/// Each diagram that shows the relationship or the survivor, as the preview `body` lists them, in
/// words, its lines one text: its name and owning path (read from `store` as the ends' are, else as the preview gives
/// it), which lines it shows and what becomes of them, its lines before and after, and the labels
/// and note links removed or moved; or that no diagram shows either.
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

/// The words for `n` note links removed, their notes linked to the kept line already.
#[rustfmt::skip]
fn links_removed(n: u64) -> String {
    trn("{n} note link is removed: its note is linked to the kept line already.", "{n} note links are removed: their notes are linked to the kept line already.", n)
}

/// The comments moved from the original, the model's references redirected to the result and the
/// stereotype applications carried over, as the preview `body` lists them, in words: each
/// comment's text, each referrer named from `store` with its field, each stereotype by its name.
/// The survivor's own comments stay as they are and are not listed.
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

/// The fields the preview `body` says are removed, each with its value but a name expression, which
/// is an element of its own; a field or a visibility it has no words for as the preview says it,
/// never as another; or that none is.
pub(crate) fn removed(body: &Json) -> Vec<String> {
    let out: Vec<String> = body["removed"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| match f["field"].as_str() {
            Some("name_expression") => tr("Name expression"),
            Some(key) => fmt(&tr("{field}: {value}"), &[("field", &field_word(key)), ("value", &value_word(key, &f["value"]))]),
            // No key: the value alone.
            None => f["value"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    if out.is_empty() { vec![tr("Nothing is removed.")] } else { out }
}

/// Draws the open review over the window, on a modal layer, and reads it: a kind or a visibility
/// picked, or Refresh, reads the preview again; Apply applies it; Cancel conversion, or Escape with
/// no menu open, closes it. It closes once its relationship is gone, as applying retires it, or a
/// version is shown.
pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(review) = uml(cx.notation_states).and_then(|u| u.convert.clone()) else { return };
    let Some(facts) = cx.session.as_ref().filter(|_| !cx.looking_only).and_then(|s| facts(s.doc(), review.relationship)) else {
        return close(cx);
    };
    let said = read(cx, &review);
    // Reading may have dropped a survivor gone stale, or found that the review needs updating.
    let review = uml(cx.notation_states).and_then(|u| u.convert.clone()).unwrap_or(review);
    let window = ui.ctx().content_rect();
    let p = *p;
    egui::Area::new(widgets::egui_id(ID)).order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        // A modal layer: Tab and clicks stay in the review, so nothing behind it takes them.
        ui.ctx().memory_mut(|m| m.set_modal_layer(ui.layer_id()));
        ui.painter().rect_filled(window, 0.0, p.scrim);
        // The veil takes every press outside the card, so nothing behind it does; never the keyboard.
        let _ = ui.interact(window, widgets::egui_id(&format!("{ID}.veil")), Sense::CLICK | Sense::DRAG);
        card(cx, ui, &p, window, (&review, &facts, said.as_ref()));
        ui.expand_to_include_rect(window);
    });
}

/// A section of the body at `y` from `top`: its `title`, then each of `lines` wrapped to `width` in
/// full, as the body scrolls, one of several rows (a diagram's) set apart from the next; recorded
/// as text under `id`. Gives the y under it.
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

/// A note of the body at `y` from `top`, its `words` wrapped to `width` in the secondary ink and
/// recorded as text under `id`. Gives the y under it.
fn note(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (top, y, width): (egui::Pos2, f32, f32), id: &str, words: &str) -> f32 {
    let paint = ui.painter();
    let g = ux::galley_rows(paint, words, types::SMALL, p.text_secondary, Some(width), usize::MAX);
    let r = Rect::from_min_size(top + vec2(0.0, y), g.size());
    paint.galley(r.min, g, p.text_secondary.into());
    widgets::announce(ui, cx.registry, id, r, words);
    y + r.height() + 12.0
}

/// One of the footer's actions at `r`: Apply filled, Cancel bordered, each its icon, its accessible
/// name `name`, its hover `hint` and its ring while it has the keyboard; one not `live` is faded
/// and takes no click. Gives whether it was clicked.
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

/// What the review says of the relationships it may reuse and of the diagrams and references the
/// preview lists, read from the store: the relationships offered, each with its words; the one
/// reused, called; the diagrams' lines and the references' lines.
#[derive(Default)]
struct Reuse {
    offered: Vec<(Uuid, String)>,
    survivor: Option<String>,
    appearances: Vec<String>,
    references: Vec<String>,
}

/// The [`Reuse`] of the preview `said`, read from `store`.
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

/// The review's card, centred in `window`: the header, the scrolling body and the footer, then the
/// open select's menu over them; a pick, Refresh, Apply, Cancel conversion and Escape are read here.
fn card(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, (review, facts, said): (&Review, &Facts, Option<&Said>)) {
    let paint = ui.painter().clone();
    let target = review.target.and_then(|i| KINDS.get(i)).map(|(_, c)| *c);
    let width = WIDTH.min((window.width() - 32.0).max(0.0));
    let inner = (width - 2.0 * INSET).max(0.0);
    let from = kind_word(facts.from);
    let change = target.map_or_else(|| from.clone(), |t| archforge_shell_api::notation_ui::ends_label(&from, &kind_word(t)));
    let reuse = cx.session.as_ref().map(|s| reuse(s.doc(), said)).unwrap_or_default();
    let heading_words = if reuse.survivor.is_some() { tr("Review existing relationship") } else { tr("Change relationship kind") };
    let title = ux::galley_rows(&paint, &heading_words, types::CARD_TITLE, p.text, Some(inner), 2);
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
    // Apply's reason, what is still to choose; else, refused or not, that nothing has changed.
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
    let _ = ui.interact(heading, widgets::egui_id(&format!("{ID}.title")), Sense::hover()).accessible_name(heading_words);
    paint.galley(pos2(left, title_at.y + title_h + 12.0), subtitle, p.text.into());
    // The body scrolls between the header and the footer, which stay in place.
    let body = Rect::from_min_max(pos2(dialog.left(), dialog.top() + header), pos2(dialog.right(), dialog.bottom() - footer));
    let mut scrolled = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    scrolled.set_clip_rect(body.intersect(ui.clip_rect()));
    let (mut fields_at, mut refresh) = ([Rect::NOTHING; 4], false);
    // Tab, or Shift+Tab, with a select's menu open goes on from that select, its menu opened by a
    // click too, which gives it no keyboard: it takes the keyboard before the selects are drawn.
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
        // Gone stale or Apply refused: why, in place of the body, which the choices come back to; Refresh where
        // reading the preview again answers it.
        if let Some((words, again)) = &review.refused {
            let title = if *again { tr("Review needs updating") } else { tr("Conversion cannot be applied") };
            let mut y = section(cx, ui, p, (top, 0.0, inner), &format!("{ID}.apply-refusal"), &title, std::slice::from_ref(words));
            if *again {
                let (r, name) = (Rect::from_min_size(top + vec2(0.0, y), Vec2::splat(BUTTON)), tr("Refresh conversion review"));
                refresh = action(cx, ui, p, r, &format!("{ID}.refresh"), &icons::LOOK_AGAIN, &name, (true, &name));
                // Refresh, which the review's words can push below the body's foot, comes into sight
                // when the keyboard reaches it, as a select does.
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
        // The relationship reused: chosen among several, nothing chosen for the user; the only one
        // shown. Then its values, and an import's final visibility.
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
        // A select the keyboard has just reached comes into sight; the header and footer stay put.
        let reached = SELECTS.iter().zip(fields_at).find(|(id, _)| gained(ui, &format!("{ID}.{id}")));
        if let Some((_, r)) = reached {
            ui.scroll_to_rect(r, None);
        }
        end(ui, y);
    });
    // The open select's menu, over the card, before the footer: so Apply stays the last control,
    // where Shift+Tab from the first goes round to, never one of the menu's rows.
    let open = cx.panels.menu;
    picked(cx, ui, p, (facts.from, &reuse.offered), fields_at);
    // The footer: Apply's reason or that nothing has changed, then Cancel conversion and Apply.
    let row = dialog.bottom() - INSET - BUTTON;
    let r = Rect::from_min_size(pos2(left, dialog.bottom() - INSET - said_off.size().y.max(BUTTON)), said_off.size());
    paint.galley(r.min, said_off, p.text_secondary.into());
    widgets::announce(ui, cx.registry, &format!("{ID}.{}", if reason.is_some() { "reason" } else { "unchanged" }), r, &foot);
    let apply_at = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, row), Vec2::splat(BUTTON));
    // Reusing a survivor reads as what it does, never as a harmless selection (Decision 20).
    let name = if reuse.survivor.is_some() { tr("Reuse existing and remove original") } else { tr("Apply conversion") };
    let why_off = review.refused.as_ref().map(|(w, _)| w.as_str());
    let hint = reason.as_deref().or(refused.as_deref()).or(why_off).unwrap_or(&name);
    // Cancel first, as they read, so Tab reaches it before Apply.
    let at = apply_at.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = action(cx, ui, p, at, &format!("{ID}.cancel"), &icons::CLOSE, &tr("Cancel conversion"), (true, &tr("Cancel conversion")));
    let applied = action(cx, ui, p, apply_at, &format!("{ID}.apply"), &icons::TICK, &name, (live, hint));
    // Escape closes an open menu first, which takes it itself; then the review.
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

/// Whether the control `id` has just come to have the keyboard, which a click never gives it.
fn gained(ui: &egui::Ui, id: &str) -> bool {
    ui.ctx().read_response(widgets::egui_id(id)).is_some_and(|r| r.gained_focus())
}

/// A pick in one of the review's menus.
enum Pick {
    Kind(usize),
    Visibility(usize),
    Survivor(Uuid),
    FinalVisibility(usize),
}

/// The open select's menu under its field, at `at` in the order kind, visibility, survivor and
/// final visibility: the kinds other than `from`, Public and Private, or the relationships
/// `offered`; a pick is the review's new choice, its preview read again on the next frame. Another
/// kind drops the survivor and the final visibility chosen for the one before, and another survivor
/// the final visibility; any pick ends the words that a stale choice was dropped. A menu whose
/// select is not drawn, or left by Tab, closes, nothing picked.
fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (from, offered): (ClassId, &[(Uuid, String)]), at: [Rect; 4]) {
    // A menu whose select is not drawn, as a survivor's once an edit leaves one, closes.
    let open = cx.panels.menu.and_then(|m| menus::CONVERT.iter().position(|c| *c == m));
    if open.and_then(|i| at.get(i)).is_some_and(|r| !r.is_finite()) {
        cx.panels.menu = None;
        return;
    }
    // Tab, or Shift+Tab, leaves an open select, and its menu closes, nothing picked.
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
