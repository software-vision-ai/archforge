use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::nesting::{self, OwnerProblem};
use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_state::menus;
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::{Ctx, Request};
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::{Inside, NotInside};
use archforge_shell_api::panels::{PAD, PATH_SEP, ROW, control_cx, menu_layer, run_cx, section_cx};
use archforge_shell_api::state::Explorer;

pub const OWNER_ID: &str = "workspace.properties.class.owner";
pub const NESTED_ADD_ID: &str = "workspace.properties.class.nested.add";
pub const NESTED_ROW_ID: &str = "workspace.properties.class.nested";

pub(crate) const KINDS: [Classifier; 4] = [Classifier::Class, Classifier::Interface, Classifier::Enumeration, Classifier::DataType];

fn command_kind(kind: Classifier) -> &'static str {
    match kind {
        Classifier::Interface => "interface",
        Classifier::Enumeration => "enumeration",
        Classifier::DataType => "data-type",
        _ => "class",
    }
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

pub(crate) fn owns(store: &Store, o: Obj) -> bool {
    store.class_of(o).is_ok_and(nesting::can_own)
}

pub(crate) fn owner_parts(store: &Store, o: Obj) -> Vec<String> {
    if store.class_of(o).ok() == Some(archforge_uml::PACKAGE) {
        return crate::uml_panel::package_parts(store, o);
    }
    let mut parts: Vec<String> = nesting::owner_chain(store, o).into_iter().map(|c| name(store, c)).collect();
    parts.push(name(store, o));
    parts
}

fn kind_word(store: &Store, o: Obj) -> String {
    match store.class_of(o).ok() {
        Some(c) if c == archforge_uml::PACKAGE => return tr("package"),
        Some(c) if c == archforge_uml::PROPERTY => return tr("attribute"),
        Some(c) if c == archforge_uml::OPERATION => return tr("operation"),
        Some(c) if c == archforge_uml::CONSTRAINT => return tr("constraint"),
        Some(c) if c == archforge_uml::GENERALIZATION_SET => return tr("generalization set"),
        Some(c) if c == archforge_uml::COMPONENT => return tr("component"),
        Some(c) if !archforge_uml::is_classifier(c) => return tr("element"),
        _ => {}
    }
    match Classifier::of(store, o) {
        Some(Classifier::Interface) => tr("interface"),
        Some(Classifier::Enumeration) => tr("enumeration"),
        Some(Classifier::DataType) => tr("data type"),
        Some(Classifier::PrimitiveType) => tr("primitive type"),
        Some(Classifier::AssociationClass) => tr("association class"),
        _ => tr("class"),
    }
}

pub(crate) fn reason(store: &Store, c: Obj, owner: Obj, problem: &OwnerProblem) -> (String, String) {
    let (own, to) = (name(store, c), name(store, owner));
    match problem {
        OwnerProblem::Itself => (tr("itself"), fmt(&tr("{name} cannot own itself."), &[("name", &own)])),
        OwnerProblem::Inside => {
            (tr("inside it"), fmt(&tr("{owner} is inside {name}: owning {name} would make a cycle."), &[("owner", &to), ("name", &own)]))
        }
        OwnerProblem::OwnsNone => (
            tr("owns none"),
            fmt(&tr("{owner} owns no classifiers: only a package, a class, an interface or an association class does."), &[("owner", &to)]),
        ),
        OwnerProblem::NotNestable => (
            tr("not inside a class"),
            fmt(&tr("{name} stays in a package: a primitive type or an association class is never nested in a classifier."), &[("name", &own)]),
        ),
        OwnerProblem::NameTaken(s) => {
            let taken = name(store, *s);
            let short = fmt(&tr("{kind} {name} already holds that name"), &[("kind", &kind_word(store, *s)), ("name", &taken)]);
            (short, fmt(&tr("{owner} already owns a member named {name}."), &[("owner", &to), ("name", &taken)]))
        }
        OwnerProblem::Reserved => (
            tr("kept for a built-in type"),
            fmt(&tr("The package {owner} keeps the name {name} for a built-in type."), &[("owner", &to), ("name", &own)]),
        ),
        OwnerProblem::BuiltIn => (tr("built-in type"), fmt(&tr("{name} is a built-in type and stays in Types."), &[("name", &own)])),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnerRow {
    pub owner: Obj,
    pub id: Uuid,
    pub parts: Vec<String>,
    pub kind: String,
    pub current: bool,
    pub why: Option<(String, String)>,
}

pub fn owner_rows(store: &Store, c: Obj) -> Vec<OwnerRow> {
    let current = nesting::owner_of(store, c);
    let rows: Vec<OwnerRow> = nesting::candidates(store, c)
        .into_iter()
        .filter_map(|(o, problem)| {
            Some(OwnerRow {
                owner: o,
                id: store.uuid(o).ok()?,
                parts: owner_parts(store, o),
                kind: kind_word(store, o),
                current: Some(o) == current,
                why: problem.as_ref().map(|p| reason(store, c, o, p)),
            })
        })
        .collect();
    let (open, shut): (Vec<OwnerRow>, Vec<OwnerRow>) = rows.into_iter().partition(|r| r.why.is_none());
    open.into_iter().chain(shut).collect()
}

pub(crate) fn owner_field(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, class: Obj) -> Rect {
    let here = cx.session.as_ref().and_then(|s| nesting::owner_of(s.doc(), class).map(|o| owner_parts(s.doc(), o))).unwrap_or_default();
    archforge_shell_api::panels::path_select_field_cx(cx, ui, p, at, width, OWNER_ID, &tr("Owner"), &here, menus::CLASS_OWNER)
}

pub(crate) fn owner_help(store: &Store, class: Obj) -> Option<String> {
    nesting::is_nested(store, class).then(|| {
        fmt(
            &tr("Owner is a package or a classifier. Changing it keeps {name}'s identity, members, relationships and every type that uses it."),
            &[("name", &name(store, class))],
        )
    })
}

pub(crate) fn owner_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, class: Obj, class_id: Uuid) {
    if cx.panels.menu != Some(menus::CLASS_OWNER) {
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let rows = owner_rows(store, class);
    let open = rows.iter().filter(|r| r.why.is_none()).count();
    let heading = 28.0;
    let gap = if open < rows.len() && open > 0 { 9.0 } else { 0.0 };
    let window = ui.ctx().content_rect();
    let width = {
        let paint = ui.painter();
        let measure = |t: &str| ux::galley(paint, t, types::SMALL, p.text, None).size().x;
        rows.iter()
            .take(256)
            .map(|r| 20.0 + measure(&r.parts.join(PATH_SEP)) + 16.0 + measure(r.why.as_ref().map_or(&r.kind, |w| &w.0)) + 30.0)
            .fold(field.width(), f32::max)
    }
    .min((window.width() - 16.0).max(field.width()));
    let full = 8.0 + heading + rows.len() as f32 * 30.0 + gap;
    let below = window.bottom() - 8.0 - (field.bottom() + 4.0);
    let height = full.min(below.max(8.0 + heading + 30.0));
    let left = field.left().min(window.right() - 8.0 - width).max(window.left() + 8.0);
    let m = Rect::from_min_size(pos2(left, field.bottom() + 4.0), vec2(width, height));
    let picked = menu_layer(cx, ui, OWNER_ID, m, |cx, ui| owner_menu_body(cx, ui, p, m, &rows, open, heading));
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos) || field.contains(pos)));
    if picked.is_some() || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.panels.menu = None;
        cx.panels.menu_reached = None;
    }
    let Some(row) = picked.and_then(|i| rows.get(i)) else { return };
    if row.current {
        return;
    }
    match run_cx(cx, "uml.classifier.set-owner", json!({ "classifier": class_id.to_string(), "owner": row.id.to_string() })) {
        Ok(_) => cx.panels.notice = None,
        Err(e) => cx.panels.notice = Some(e),
    }
}

fn owner_menu_body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, m: Rect, rows: &[OwnerRow], open: usize, heading: f32) -> Option<usize> {
    let paint = ui.painter().clone();
    ux::shadow(&paint, m, 8.0, p.shadow);
    paint.rect_filled(m, 8.0, p.surface);
    paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::text(
        &paint,
        pos2(m.left() + 14.0, m.top() + 12.0),
        &archforge_shell_api::canvas::eyebrow_case(&tr("Owner")),
        types::EYEBROW,
        p.text_muted,
        Some(m.width() - 28.0),
    );
    let mut reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == OWNER_ID).map(|(_, i)| *i);
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            reached.is_some() && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if open > 0 && (down || up) {
        reached = Some(match reached {
            None => 0,
            Some(i) if down => (i + 1).min(open - 1),
            Some(i) => i.saturating_sub(1),
        });
    }
    cx.panels.menu_reached = reached.map(|i| (OWNER_ID.to_string(), i));
    let list = Rect::from_min_max(pos2(m.left(), m.top() + 4.0 + heading), pos2(m.right(), m.bottom() - 4.0));
    let gap = |i: usize| if i >= open && open > 0 && open < rows.len() { 9.0 } else { 0.0 };
    let total = rows.len() as f32 * 30.0 + gap(rows.len());
    let most = (total - list.height()).max(0.0);
    let mut offset = cx.panels.menu_scroll.as_ref().filter(|(of, _)| of == OWNER_ID).map_or(0.0, |(_, o)| *o);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|at| m.contains(at))) {
        offset -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    if let Some(i) = reached.filter(|_| down || up) {
        let top = i as f32 * 30.0 + gap(i);
        if top < offset {
            offset = top;
        } else if top + 30.0 > offset + list.height() {
            offset = top + 30.0 - list.height();
        }
    }
    let offset = offset.clamp(0.0, most);
    cx.panels.menu_scroll = Some((OWNER_ID.to_string(), offset));
    let clipped = paint.with_clip_rect(list);
    let mut picked = None;
    let mut y = list.top() - offset;
    for (i, row) in rows.iter().enumerate() {
        if i == open && i > 0 {
            clipped.rect_filled(Rect::from_min_size(pos2(m.left() + 12.0, y + 4.0), vec2(m.width() - 24.0, 1.0)), 0.0, p.border);
            y += 9.0;
        }
        let r = Rect::from_min_size(pos2(m.left() + 4.0, y), vec2(m.width() - 8.0, 30.0));
        y += 30.0;
        if !list.intersects(r) {
            continue;
        }
        let id = format!("{OWNER_ID}.{i}");
        let path = row.parts.join(PATH_SEP);
        let resp = match &row.why {
            None => control_cx(cx, ui, &id, "menu-item", r.intersect(list), true).accessible_name(format!("{path} · {}", row.kind)),
            Some((_, whole)) => {
                archforge_shell_api::widgets::record_visible(ui, cx.registry, &id, "menu-item", r.intersect(list));
                let resp = ui.interact(r.intersect(list), archforge_shell_api::widgets::egui_id(&id), Sense::hover());
                ui.ctx().accesskit_node_builder(archforge_shell_api::widgets::egui_id(&id), |node| {
                    node.set_role(egui::accesskit::Role::MenuItem);
                    node.set_disabled();
                    node.set_description(whole.clone());
                });
                resp.on_hover_text(whole.as_str()).accessible_name(path.as_str())
            }
        };
        let live = row.why.is_none();
        if live && (resp.hovered() || reached == Some(i)) || row.current {
            clipped.rect_filled(r, 5.0, if row.current { p.accent_tint } else { p.page });
        }
        let ink = if !live {
            p.text_muted
        } else if row.current {
            p.accent
        } else {
            p.text
        };
        let detail = row.why.as_ref().map_or(row.kind.as_str(), |w| w.0.as_str());
        let tick = if row.current { 22.0 } else { 0.0 };
        let detail_g = ux::galley(&clipped, detail, types::CAPTION, p.text_muted, Some(m.width() / 2.0));
        let dw = detail_g.size().x;
        clipped.galley(pos2(r.right() - 10.0 - tick - dw, r.center().y - detail_g.size().y / 2.0), detail_g, p.text_muted.into());
        if row.current {
            ux::icon_mid(&clipped, pos2(r.right() - 18.0, r.center().y), &icons::TICK, p.accent);
        }
        let room = (r.width() - 36.0 - tick - dw).max(0.0);
        let fits = |t: &str| ux::galley(&clipped, t, types::SMALL, ink, None).size().x <= room;
        let (shown, folded) = ux::cut_front(&row.parts, PATH_SEP, fits);
        ux::text_mid(&clipped, r.left() + 10.0, r.center().y, &shown, types::SMALL, ink, Some(room));
        let resp = if folded && live { resp.on_hover_text(path.as_str()) } else { resp };
        if live && (resp.clicked() || (enter && reached == Some(i))) {
            picked = Some(i);
        }
    }
    picked
}

pub fn add_nested(cx: &mut Ctx, owner: Uuid, kind: Classifier) -> Result<Uuid, String> {
    let store = cx.session.as_ref().map(|s| s.doc()).ok_or_else(|| tr("The model could not be opened"))?;
    let o = store.by_uuid(owner).ok_or_else(|| tr("The model could not be opened"))?;
    let taken = nesting::names_under(store, o).into_iter().map(|c| name(store, c));
    let fresh = fresh_name(kind.stem(), taken, false).ok_or_else(|| tr("No free name is left"))?;
    let out = run_cx(cx, "uml.nested.add", json!({ "owner": owner.to_string(), "kind": command_kind(kind), "name": fresh }))?;
    let id = out.get("id").and_then(|v| v.as_str()).and_then(Uuid::parse).ok_or_else(|| tr("The model could not be opened"))?;
    if let Some(store) = cx.session.as_ref().map(|s| s.doc())
        && let Some(c) = store.by_uuid(id)
        && let Some(ui) = archforge_shell_api::notation_ui::of(cx.notation_uis, store, c)
    {
        let parents: Vec<Uuid> = ui.parents(store, c).into_iter().filter_map(|p| store.uuid(p).ok()).collect();
        cx.requests.push(Request::ExpandRows(parents));
    }
    cx.requests.push(Request::NameInModels(id, fresh));
    cx.requests.push(Request::ShowExplorer(Explorer::Models));
    Ok(id)
}

pub(crate) fn nested_section(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, class: Obj, class_id: Uuid) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let own = name(store, class);
    let rows: Vec<(Uuid, String, Classifier)> =
        nesting::nested(store, class).into_iter().filter_map(|c| Some((store.uuid(c).ok()?, name(store, c), Classifier::of(store, c)?))).collect();
    let title = fmt(&tr("Nested classifiers · {n}"), &[("n", &rows.len().to_string())]);
    let add = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
    match section_cx(cx, ui, p, r, y, &title, Some((NESTED_ADD_ID, "Add nested classifier"))) {
        Some(next) => y = next - 6.0,
        None => {
            cx.panels.menu = if cx.panels.menu == Some(menus::NESTED_KIND) { None } else { Some(menus::NESTED_KIND) };
            y += 44.0;
        }
    }
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let none = fmt(&tr("None yet. Add one here or from Models ▸ New inside {name}."), &[("name", &own)]);
        let g = ux::galley_rows(&paint, &none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        paint.galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let chosen = archforge_shell_api::panels::selected_id_cx(&cx.cx_ref());
    for (id, label, kind) in &rows {
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let resp = control_cx(cx, ui, &format!("{NESTED_ROW_ID}.{id}"), "row", row, true).accessible_name(format!("{label} · {}", kind.word()));
        if Some(*id) == chosen {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.contains_pointer() {
            paint.rect_filled(row, 6.0, p.page);
        }
        ux::icon_mid(&paint, pos2(row.left() + 17.0, row.center().y), kind.icon(), p.text_secondary);
        ux::text_mid(&paint, row.left() + 34.0, row.center().y, label, types::UI, p.text, Some((width - 44.0).max(0.0)));
        if resp.clicked() {
            archforge_shell_api::panels::select_element_cx(cx, *id);
        }
        y += ROW;
    }
    if cx.panels.menu == Some(menus::NESTED_KIND) {
        let words: Vec<String> = KINDS.iter().map(|k| k.word()).collect();
        if let Some(i) = archforge_shell_api::panels::menu_cx(cx, ui, p, add, NESTED_ADD_ID, &words)
            && let Some(kind) = KINDS.get(i)
            && let Err(e) = add_nested(cx, class_id, *kind)
        {
            cx.panels.notice = Some(e);
        }
    }
    y + 10.0
}

pub(crate) fn inside(store: &Store, o: Obj) -> Option<Inside> {
    let kind = Classifier::of(store, o)?;
    if archforge_uml::members::is_built_in(store, o) {
        return None;
    }
    let owner = name(store, o);
    let mut kinds = vec![crate::uml_use_cases::offer()];
    let refused = if owns(store, o) {
        kinds.splice(0..0, KINDS.iter().map(|k| (k.key(), k.word(), k.icon())));
        let note = tr("not inside a class");
        vec![NotInside { key: "package", word: tr("Package"), note: note.clone(), why: note }]
    } else {
        let why = fmt(
            &tr("{name} is {kind}, which owns no classifiers: only a class, an interface or an association class does."),
            &[("name", &owner), ("kind", &a_kind(kind))],
        );
        KINDS.iter().map(|k| NotInside { key: k.key(), word: k.word(), note: String::new(), why: why.clone() }).collect()
    };
    let word = fmt(&tr("New inside {name}"), &[("name", &owner)]);
    Some(Inside { heading: word.clone(), word, kinds, refused, split: None })
}

fn a_kind(kind: Classifier) -> String {
    match kind {
        Classifier::Enumeration => tr("an enumeration"),
        Classifier::DataType => tr("a data type"),
        Classifier::PrimitiveType => tr("a primitive type"),
        Classifier::Interface => tr("an interface"),
        Classifier::AssociationClass => tr("an association class"),
        Classifier::Class => tr("a class"),
    }
}

pub(crate) fn add_inside(cx: &mut Ctx, key: &str, o: Obj) -> Option<Result<Uuid, String>> {
    let kind = KINDS.into_iter().find(|k| k.key() == key)?;
    let id = cx.session.as_ref()?.doc().uuid(o).ok()?;
    Some(add_nested(cx, id, kind))
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Add nested classifier"].into_iter()
}
