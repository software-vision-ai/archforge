//! Objects in the shell (AR-969): an object is an ordinary row of its package in Models, after the
//! package's classifiers and generalization sets, its label its header (`don : Person`,
//! `archforge_uml::objects::header`), opening onto its slots, one row each (`name = "Don"`), as a
//! class opens onto its attributes. A stereotype application is never a row: only the objects a
//! package holds are listed (`archforge_uml::objects::objects`). The search finds an object by the
//! same header, `Object · Snapshots` beside it, after the classifiers (AR-936).
//!
//! An object's Properties hold its name, which renames it and, emptied, makes it anonymous; its
//! package, a pick moving it there; and its classifiers in their order, each removed from its row and
//! another added from the model's classifiers; then the Value it specifies (AR-926), typed and
//! written as it is left, a refusal under it; then its Slots, which give it its values
//! ([`crate::uml_slots`]). Each change is one undo step through the `uml.object.*` commands. A slot's
//! row shows its object's panel with the slot's line marked, as a member's shows its class's.
//!
//! A classifier's Properties end with its Instances (AR-970): the objects it classifies itself, a
//! row each, a click selecting one ([`instances_section`]).
//!
//! On a UML structure diagram the Object tool makes a new object with its card ([`place_object`]),
//! and an object dragged from Models gets a card of its own on each diagram it is dropped on
//! ([`drop_object`]) (AR-945).

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::objects;
use egui::{Rect, pos2, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_state::{menus, uml, uml_mut};
use crate::uml_values::{Field, Typed};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::notation_ui::{Row, Subject, Tree, Words};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, ROW, control_cx, run_cx, section_cx};

/// The Object tool's key (`workspace.tools.object`).
pub(crate) const TOOL: &str = "object";
/// The least width of the Object tool's card: its header is empty yet, and a name and a class given
/// next, as in `don : Person`, are cut at the least width of a card sized by its header.
const TOOL_CARD_WIDTH: f64 = 180.0;

/// The Package select's id; its menu's rows add `.{i}`.
pub const PACKAGE_ID: &str = "workspace.properties.object.package";
/// The Classifiers section's `+`, its menu's rows `.{i}`; each classifier's row is
/// [`CLASSIFIER_ROW_ID`]`.{id}`, with `.edit` and `.remove`.
pub const CLASSIFIER_ADD_ID: &str = "workspace.properties.object.classifiers.add";
pub const CLASSIFIER_ROW_ID: &str = "workspace.properties.object.classifier";
/// A classifier's Instances: each object's row is [`INSTANCE_ROW_ID`]`.{id}` (AR-970).
pub const INSTANCE_ROW_ID: &str = "workspace.properties.class.instance";
/// The Value field (AR-926); its refusal under it is `.refusal`.
pub const VALUE_ID: &str = "workspace.properties.object.value";

/// An object's value as typed into its Value field and not yet written, and why it was refused, when
/// it was (AR-926).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTyped {
    pub object: Uuid,
    pub text: String,
    pub refused: Option<String>,
}

/// The value the object `o` specifies as it is typed, empty for none.
fn value_text(store: &Store, o: Obj) -> String {
    objects::specification(store, o).map(|v| archforge_uml::values::text(store, v)).unwrap_or_default()
}

/// Whether the value typed is not the one `store` has for its object.
pub(crate) fn value_unkept(store: &Store, typed: &ValueTyped) -> bool {
    store.by_uuid(typed.object).is_some_and(|o| value_text(store, o).trim() != typed.text.trim())
}

/// Writes `text` as the value of `object`, an empty one clearing it, one undo step; a refusal stays
/// with the text, said under the field.
fn write_value(cx: &mut Ctx, object: Uuid, text: String) {
    let typed = match run_cx(cx, "uml.object.set", json!({ "object": object.to_string(), "specification": text })) {
        Ok(_) => {
            cx.panels.notice = None;
            None
        }
        Err(why) => Some(ValueTyped { object, text, refused: Some(why) }),
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.object_value = typed;
    }
}

/// Writes the value typed for an object that is no longer `subject`, the selection, or the object
/// whose slot it is, as leaving its field would; a refusal is the panel's notice, naming the object
/// ([`archforge_shell_api::panels::refused_on_cx`]). One refused already, or typed while only
/// looking, goes unwritten.
pub(crate) fn finish_value(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let object = subject.map(|id| store.by_uuid(id).and_then(|s| objects::object_of(store, s)).and_then(|o| store.uuid(o).ok()).unwrap_or(id));
    let Some(typed) = uml_mut(cx.notation_states).and_then(|uml| uml.object_value.take_if(|v| Some(v.object) != object)) else { return };
    let unkept = cx.session.as_ref().is_some_and(|s| value_unkept(s.doc(), &typed));
    if cx.looking_only || typed.refused.is_some() || !unkept {
        return;
    }
    if let Err(why) = run_cx(cx, "uml.object.set", json!({ "object": typed.object.to_string(), "specification": typed.text })) {
        cx.panels.notice = Some(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), typed.object, why));
    }
}

/// The Value field at `y` (AR-926): the value the object `o` specifies, as typed, which the card writes
/// after `=`. What is typed is written as the field is left, an empty text clearing it; Escape gives
/// it up; a refusal stays under it with the text. Gives the y under it.
fn value_field(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, id: Uuid) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let current = value_text(store, o);
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let paint = ui.painter().clone();
    let label = tr("Value");
    ux::text(&paint, pos2(left, y), &label, types::CAPTION, p.text_secondary, Some(width));
    let at = Rect::from_min_size(pos2(left, y + 17.0), vec2(width, FIELD));
    let editing = uml(cx.notation_states).and_then(|uml| uml.object_value.clone()).filter(|v| v.object == id);
    let mut text = editing.as_ref().map_or_else(|| current.clone(), |v| v.text.clone());
    let refused = editing.as_ref().and_then(|v| v.refused.clone());
    paint.rect_filled(at, 6.0, p.field);
    crate::uml_values::forget_edit_unless_focused(ui, archforge_shell_api::widgets::egui_id(VALUE_ID));
    let hint = tr("No value");
    let look = Field {
        id: VALUE_ID,
        at,
        right: at.right() - 8.0,
        hint: &hint,
        refused: refused.as_deref(),
        said: label,
        most: archforge_uml::values::MAX_TEXT,
    };
    let typed = crate::uml_values::field(cx, ui, p, look, &mut text);
    let changed = editing.as_ref().is_none_or(|v| v.text != text);
    let kept = match typed {
        Typed::Cancelled => None,
        Typed::Left { enter } if editing.is_some() && (enter || !cx.looking_only) => {
            if text.trim() != current.trim() || refused.is_some() {
                write_value(cx, id, text);
            } else if let Some(uml) = uml_mut(cx.notation_states) {
                uml.object_value = None;
            }
            return under_value(cx, ui, p, at, id);
        }
        _ if text != current || refused.is_some() => Some(ValueTyped { object: id, text, refused: refused.filter(|_| !changed) }),
        _ => None,
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.object_value = kept;
    }
    under_value(cx, ui, p, at, id)
}

/// Why the value typed for `id` was refused, under the Value field `at`, when it was; gives the y
/// under it.
fn under_value(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid) -> f32 {
    let why = uml(cx.notation_states).and_then(|uml| uml.object_value.as_ref()).filter(|v| v.object == id).and_then(|v| v.refused.clone());
    why.map_or(at.bottom() + 6.0, |why| crate::uml_values::refusal_under(cx, ui, p, at, VALUE_ID, &why))
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

/// Whether `o` is an object, which an object's row, words and panel are for.
pub(crate) fn is_object(store: &Store, o: Obj) -> bool {
    objects::is_object(store, o)
}

/// Whether the object `o` holds a slot, so its row opens.
pub(crate) fn has_slots(store: &Store, o: Obj) -> bool {
    !objects::slots(store, o).is_empty()
}

/// The package that holds the object `o`, or the object whose slot `o` is: where it belongs in
/// Models and where `+` adds beside it.
pub(crate) fn home_of(store: &Store, o: Obj) -> Option<Obj> {
    let object = objects::object_of(store, o).unwrap_or(o);
    is_object(store, object).then(|| archforge_uml::commands::package_of(store, object)).flatten()
}

/// The rows of the objects `package` holds, at `depth`, in its order: each object's row, its header
/// its label, then, when open, a row for each of its slots. A row whose text holds the filter shows,
/// and an object with a slot that does.
pub(crate) fn rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    objects::objects(store, package).into_iter().flat_map(|o| object_rows(store, o, depth, t)).collect()
}

/// An object's row and, when open, its slots' rows. A folded row builds none of them.
fn object_rows(store: &Store, o: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let mut under = Vec::new();
    if t.filtering() || t.open(o) {
        for s in objects::slots(store, o) {
            let label = objects::slot_text(store, s);
            if t.matches(&label) {
                under.extend(t.row(s, depth.saturating_add(1), "slot", &icons::ATTRIBUTE, label));
            }
        }
    }
    let label = objects::header(store, o);
    if !t.matches(&label) && under.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !under.is_empty() } else { has_slots(store, o) };
    let expanded = expandable && t.open(o);
    let mut out: Vec<Row> =
        t.row(o, depth, "object", &icons::OBJECT, label).map(|row| Row { expandable, expanded, draggable: true, ..row }).into_iter().collect();
    if expanded {
        out.extend(under);
    }
    out
}

/// How Properties names the object `o`: `Object · in package Snapshots · model`, its title its
/// header.
pub(crate) fn words(store: &Store, o: Obj) -> Words {
    let package = archforge_uml::commands::package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
    Words {
        kind: fmt(&tr("Object · in package {package} · model"), &[("package", &package)]),
        word: tr("Object"),
        this: tr("This object"),
        on_this: tr("On this object · {n}"),
        name: objects::header(store, o),
    }
}

/// How Properties names the slot `s`, its title its row's text.
pub(crate) fn slot_words(store: &Store, s: Obj) -> Words {
    Words {
        kind: tr("Slot · model"), word: tr("Slot"), this: tr("This slot"), on_this: tr("On this slot · {n}"), name: objects::slot_text(store, s)
    }
}

/// What goes with `objects` that the delete dialog says: their slots, counted; `one` when a single
/// element goes, which is what the slot goes with.
pub(crate) fn slots_going(store: &Store, objects: &[Obj], one: bool) -> Option<String> {
    let n = objects.iter().map(|o| objects::slots(store, *o).len()).sum::<usize>();
    let count = u64::try_from(n).unwrap_or(u64::MAX);
    (n > 0).then(|| match one {
        true => trn("{n} slot goes with it.", "{n} slots go with it.", count),
        false => trn("{n} slot goes with them.", "{n} slots go with them.", count),
    })
}

/// Why a slot is not removed from Models: it goes with its object, or when its attribute is cleared,
/// as `uml.slot.clear` does (AR-952).
pub(crate) fn slot_refusal(store: &Store, s: Obj) -> Option<String> {
    objects::object_of(store, s).map(|_| tr("A slot goes with its object, or when its attribute is cleared."))
}

/// The classifiers the object `o` may take besides those it has, each with its label and the note
/// after it in the menu: its kind, and where two share a name, whatever the case, its package's
/// path too, so they are told apart. A template parameter's classifier and UML's own metaclasses
/// are none of the model's; sorted by name.
pub(crate) fn classifier_choices(store: &Store, o: Obj) -> Vec<(Obj, String, String)> {
    let has = objects::classifiers_of(store, o);
    let mut out: Vec<(Obj, String, String)> = store
        .alive()
        .filter(|c| store.class_of(*c).is_ok_and(archforge_uml::is_classifier) && !has.contains(c))
        .filter(|c| !archforge_uml::templates::is_parameter_element(store, *c) && !archforge_uml::profiles::in_library(store, *c))
        .filter_map(|c| Some((c, name(store, c), Classifier::of(store, c)?.word())))
        .filter(|(_, label, _)| !label.is_empty())
        .collect();
    out.sort_by_key(|(_, label, _)| label.to_lowercase());
    let shared = |i: usize| {
        let at = |j: usize| out.get(j).map(|(_, l, _)| l.to_lowercase());
        let here = at(i);
        (i > 0 && at(i - 1) == here) || at(i + 1) == here
    };
    let clashing: Vec<bool> = (0..out.len()).map(shared).collect();
    for ((c, _, note), clash) in out.iter_mut().zip(clashing) {
        if clash {
            let home = archforge_uml::nesting::home_package(store, *c).map(|p| crate::uml_panel::package_parts(store, p)).unwrap_or_default();
            *note = format!("{note} · {}", home.join(PATH_SEP));
        }
    }
    out
}

/// Writes `classifiers` as the object's, in their order, one undo step; a refusal is the panel's
/// notice.
fn set_classifiers(cx: &mut Ctx, object: Uuid, classifiers: Vec<Uuid>) {
    let ids: Vec<String> = classifiers.iter().map(Uuid::to_string).collect();
    match run_cx(cx, "uml.object.set", json!({ "object": object.to_string(), "classifiers": ids })) {
        Ok(_) => cx.panels.notice = None,
        Err(e) => cx.panels.notice = Some(e),
    }
}

/// The Object tool: an object of no name and no classifier in the diagram's package, as Models' `+`
/// adds one, and its card, sized by its header but no narrower than [`TOOL_CARD_WIDTH`] and centred
/// under the click, as one undo step; then its name is open for typing, empty. A refusal is the
/// canvas's notice and leaves neither.
pub(crate) fn place_object(cx: &mut Ctx, d: Obj, x: f64, y: f64) {
    cx.canvas.notice = None;
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = archforge_shell_api::editing::owner_of(store, d) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let (Ok(package_id), Ok(diagram_id)) = (store.uuid(package), store.uuid(d)) else { return };
    let out = session.batch(&tr("Add object"), |b| {
        let made = b.execute("uml.object.add", &json!({ "package": package_id.to_string() }))?;
        let id = made.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        let made = Uuid::parse(id).and_then(|id| b.doc().by_uuid(id));
        let (w, h) = made.map_or(archforge_uml::CLASS_SIZE, |o| archforge_uml::figures::object_size(b.doc(), o, d));
        let w = w.max(TOOL_CARD_WIDTH);
        let (px, py) = ((x - w / 2.0).round(), (y - h / 2.0).round());
        b.execute("diagram.place", &json!({ "diagram": diagram_id.to_string(), "element": id, "x": px, "y": py, "width": w, "height": h }))?;
        Ok(())
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            if let (Some(object), Some(node)) = (id_at(0), id_at(1)) {
                archforge_shell_api::editing::select_cx(cx, vec![object]);
                cx.canvas.rename =
                    Some(archforge_shell_api::editing::NodeRename { node, element: object, text: String::new(), opened: true, refused: None });
                cx.canvas.focused = true;
            }
            cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

/// An object dragged from Models onto a UML structure diagram: its card, sized by its header and
/// centred where it was let go, with the lines of its links to the objects the diagram shows, as one
/// undo step, then selected; a link object's card sized once its own line is drawn, without the
/// ends that line says (AR-946). One the diagram shows already is
/// said so and left; one the diagram may not show, as on a profile's, is refused with the reason.
pub(crate) fn drop_object(cx: &mut Ctx, d: Obj, o: Obj, at: (f64, f64)) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    if archforge_shell_api::editing::on_diagram(store, d, o) {
        cx.canvas.notice = Some(tr("Already on this diagram"));
        return;
    }
    let lines = archforge_uml::links::links_of(store, o).into_iter().flat_map(|l| {
        if !archforge_uml::links::is_nary(store, l) {
            return vec![l];
        }
        let at_object = archforge_uml::links::link_ends(store, l).into_iter().map(|(_, at)| at == Some(o));
        archforge_uml::links::end_slots(store, l).into_iter().zip(at_object).filter_map(|(slot, here)| slot.filter(|_| here)).collect()
    });
    let mut lines: Vec<Obj> = lines.collect();
    if archforge_uml::links::is_link_object(store, o) && archforge_diagram::commands::edges_showing(store, d, o).is_empty() {
        lines.push(o);
    }
    // Its size, `figures::object_size`, is UML's for a new node of an object, read once the lines
    // between the cards already there are drawn.
    archforge_shell_api::editing::place_with_lines_cx(cx, d, o, at, None, &lines, &archforge_uml::UmlNotation, &tr("Place object"));
}

/// An object's Properties: its Name, which renames it, empty making it anonymous, beside its
/// Package, a pick moving it there; then its Classifiers in their order, `+` adding one of the
/// model's, each row's edit selecting it and its remove taking it away; then its Value
/// (`value_field`, AR-926); then its Slots ([`crate::uml_slots::section`]).
pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let half = ((width - 8.0) / 2.0).max(0.0);
    let own = name(store, o);
    let here = archforge_uml::commands::package_of(store, o).map(|pk| crate::uml_panel::package_parts(store, pk)).unwrap_or_default();
    let classifiers: Vec<(Uuid, String, Option<Classifier>)> =
        objects::classifiers_of(store, o).into_iter().filter_map(|c| Some((store.uuid(c).ok()?, name(store, c), Classifier::of(store, c)))).collect();
    // The name field edits its own name, never the header the title shows.
    let named = Subject { name: own, ..subject.clone() };
    archforge_shell_api::panels::name_field_cx(cx, ui, p, pos2(left, y), half, &named, "uml.object.rename", "object");
    let package = archforge_shell_api::panels::path_select_field_cx(
        cx,
        ui,
        p,
        pos2(left + half + 8.0, y),
        half,
        PACKAGE_ID,
        &tr("Package"),
        &here,
        menus::OBJECT_PACKAGE,
    );
    y += 17.0 + FIELD + 18.0;
    let title = fmt(&tr("Classifiers · {n}"), &[("n", &classifiers.len().to_string())]);
    let add = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
    match section_cx(cx, ui, p, r, y, &title, Some((CLASSIFIER_ADD_ID, "Add classifier"))) {
        Some(next) => y = next - 6.0,
        None => {
            cx.panels.menu = if cx.panels.menu == Some(menus::OBJECT_CLASSIFIER) { None } else { Some(menus::OBJECT_CLASSIFIER) };
            y += 44.0;
        }
    }
    if classifiers.is_empty() {
        let paint = ui.painter().clone();
        let none = tr("None yet. Add the classifiers it is an instance of with +.");
        let g = ux::galley_rows(&paint, &none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        paint.galley(pos2(left, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let ids: Vec<Uuid> = classifiers.iter().map(|(c, _, _)| *c).collect();
    for (c, label, kind) in &classifiers {
        let row = Rect::from_min_size(pos2(left, y), vec2(width, ROW));
        let text = kind.map_or_else(|| label.clone(), |k| format!("{label} · {}", k.word()));
        let (edit, remove) = crate::uml_sets::list_row(cx, ui, p, row, &format!("{CLASSIFIER_ROW_ID}.{c}"), &text, "Remove classifier");
        if remove {
            set_classifiers(cx, id, ids.iter().copied().filter(|x| x != c).collect());
        } else if edit {
            archforge_shell_api::panels::select_element_cx(cx, *c);
        }
        y += ROW;
    }
    let y = value_field(cx, ui, p, r, y + 10.0, o, id);
    crate::uml_slots::section(cx, ui, p, r, y + 4.0, o, id);
    // The menus last, over what is below them.
    if cx.panels.menu == Some(menus::OBJECT_CLASSIFIER) {
        let choices = cx.session.as_ref().map(|s| classifier_choices(s.doc(), o)).unwrap_or_default();
        let items: Vec<String> = choices.iter().map(|(_, l, _)| l.clone()).collect();
        let notes: Vec<String> = choices.iter().map(|(_, _, n)| n.clone()).collect();
        let picked = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, add, CLASSIFIER_ADD_ID, &items, &notes, &[]);
        let picked = picked.and_then(|i| choices.get(i)).and_then(|(c, _, _)| cx.session.as_ref().and_then(|s| s.doc().uuid(*c).ok()));
        if let Some(c) = picked {
            set_classifiers(cx, id, ids.iter().copied().chain([c]).collect());
        }
    }
    if cx.panels.menu == Some(menus::OBJECT_PACKAGE) {
        let choices: Vec<(Uuid, Vec<String>)> = cx
            .session
            .as_ref()
            .map(|s| {
                let store = s.doc();
                let all = archforge_uml::commands::all_packages(store);
                all.into_iter().filter_map(|pk| Some((store.uuid(pk).ok()?, crate::uml_panel::package_parts(store, pk)))).collect()
            })
            .unwrap_or_default();
        let paths: Vec<Vec<String>> = choices.iter().map(|(_, n)| n.clone()).collect();
        if let Some(i) = archforge_shell_api::panels::menu_paths_cx(cx, ui, p, package, PACKAGE_ID, &paths)
            && let Some((to, _)) = choices.get(i)
        {
            match run_cx(cx, "uml.object.move", json!({ "object": id.to_string(), "package": to.to_string() })) {
                Ok(_) => cx.panels.notice = None,
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    }
}

/// A classifier's Instances at `y` (AR-970), titled `Instances · n`: the objects it classifies
/// itself ([`objects::instances_of`]), a row each, the object's icon and header, then, muted, its
/// package's path below the root when that is not the classifier's own package. A click selects
/// the object, its package's rows opening in Models. Every row is drawn, however many, and the
/// body scrolls to them as it does for any long section; with none, a line says so. Gives the y
/// under it.
pub(crate) fn instances_section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, classifier: Obj) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let home = archforge_uml::nesting::home_package(store, classifier);
    let rows: Vec<(Uuid, String, Option<Vec<String>>)> = objects::instances_of(store, classifier)
        .into_iter()
        .filter_map(|o| {
            let elsewhere = archforge_uml::commands::package_of(store, o).filter(|pk| Some(*pk) != home);
            Some((store.uuid(o).ok()?, objects::header(store, o), elsewhere.map(|pk| crate::uml_panel::path_below_root(store, pk))))
        })
        .collect();
    let none = fmt(&tr("No object is an instance of {name}."), &[("name", &name(store, classifier))]);
    let title = fmt(&tr("Instances · {n}"), &[("n", &rows.len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let g = ux::galley_rows(&paint, &none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        paint.galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    for (id, header, package) in &rows {
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let said = package.as_ref().map_or_else(|| header.clone(), |parts| format!("{header} · {}", parts.join(PATH_SEP)));
        let resp = control_cx(cx, ui, &format!("{INSTANCE_ROW_ID}.{id}"), "row", row, true).accessible_name(said);
        if resp.contains_pointer() {
            paint.rect_filled(row, 6.0, p.page);
        }
        let mid = row.center().y;
        ux::icon_mid(&paint, pos2(row.left() + 17.0, mid), &icons::OBJECT, p.text_secondary);
        // The header takes all the row the package path does not need, and at least 60 % of it,
        // so a short package never cuts a header that fits beside it; the path takes what is left.
        let room = (width - 44.0).max(0.0);
        let header_room = package.as_ref().map_or(room, |parts| {
            let path = ux::galley(&paint, &parts.join(PATH_SEP), types::UI, p.text_muted, None).size().x;
            (room - path - 8.0).max(room * 0.6)
        });
        let shown = ux::text_mid(&paint, row.left() + 34.0, mid, header, types::UI, p.text, Some(header_room));
        if let Some(parts) = package {
            let rest = row.right() - 10.0 - (shown.right() + 8.0);
            if rest > 24.0 {
                ux::text_mid_front(&paint, shown.right() + 8.0, mid, parts, PATH_SEP, types::UI, p.text_muted, rest);
            }
        }
        if resp.clicked() {
            archforge_shell_api::panels::select_element_cx(cx, *id);
        }
        y += ROW;
    }
    // The section's title and its line of none hold no control: the body reaches them all the same.
    cx.registry.reach_past(y);
    y + 10.0
}

/// The words this module hands to `tr` by a name rather than a literal, for the catalogue's
/// coverage test: the Classifiers section's `+` hint and its rows' remove hint.
#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Add classifier", "Remove classifier"].into_iter()
}
