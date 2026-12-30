use archforge_diagram::NODE;
use archforge_mof::{Obj, Uuid};
use archforge_shell_api::effective::{Drawing, EffectiveView, Showing, Standing};
use archforge_shell_api::panels::{Headed, MenuHead, RowDetail, menu_headed_cx};
use archforge_shell_api::source_destination::{Choice, Destination, Origin, SourceAt, offered, source_destination};
use egui::{Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::home::control;
use crate::i18n::{fmt, tr};
use crate::settings::{Look, button, focus_ring};
use crate::state::Panel;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const RETURN: &str = "workspace.canvas.effective.return";
const RETAINED: &str = "workspace.canvas.effective.retained";
const LEAVE: &str = "workspace.canvas.effective.leave";
const CHOOSER: &str = "workspace.canvas.effective.chooser";
const SIDE: f32 = 30.0;
const OFFER_MAX: f32 = 440.0;

pub(crate) fn open(shell: &mut Shell, source: Uuid) {
    let Some(tab) = shell.canvas.active else { return };
    let Some(at) = source_at(shell, tab, source) else { return };
    let origin = Origin { tab, read: at.current, shown: true };
    let to = source_destination(&origin, &shell.canvas.tabs_by_recency(), at.default, &at.appearances);
    go(shell, tab, source, to);
}

fn source_at(shell: &Shell, tab: Uuid, source: Uuid) -> Option<SourceAt> {
    let Some(EffectiveView { showing: Showing::Effective { reading, .. }, .. }) = shell.canvas.effective.get(&tab) else { return None };
    let scene = std::sync::Arc::clone(reading.scene()?);
    Some(scene.source_at(&shell.cx_ref(), source))
}

fn go(shell: &mut Shell, tab: Uuid, source: Uuid, to: Destination) {
    (shell.canvas.leave_offer, shell.canvas.source_choice) = (None, None);
    match to {
        Destination::Focus(d) | Destination::Open(d) => {
            crate::canvas::open(shell, d);
            if shell.canvas.active != Some(d) {
                return;
            }
            if shell.canvas.inspecting_effective() {
                crate::effective_view::leave(shell, d);
            }
            show_on(shell, d, source);
            shell.canvas.returns.insert(d, tab);
        }
        Destination::Choose(diagrams) => shell.canvas.source_choice = Some(Choice { tab, source, diagrams, dropped: false, room: false }),
        Destination::Reveal { leave: false } => {
            reveal(shell, source, Some(tr("No diagram shows this source, so it is shown in Models and Properties.")))
        }
        Destination::Reveal { leave: true } => {
            reveal(shell, source, None);
            shell.canvas.leave_offer = Some((tab, source));
        }
        Destination::OtherRevision => {
            if let Some(EffectiveView { showing: Showing::Effective { request, .. }, .. }) = shell.canvas.effective.get_mut(&tab) {
                *request = None;
            }
            shell.canvas.notice =
                Some(tr("This result was worked out before the latest change. It is updating; open the source again once it shows."));
        }
    }
}

pub(crate) fn chooser(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
    let Some(mut choice) = shell.canvas.source_choice.clone() else { return };
    let at = (shell.canvas.active == Some(choice.tab)).then(|| source_at(shell, choice.tab, choice.source)).flatten();
    let Some(at) = at.filter(|_| r.width() > 0.0 && r.height() > 0.0) else {
        shell.canvas.source_choice = None;
        return;
    };
    let origin = Origin { tab: choice.tab, read: at.current, shown: true };
    let now = offered(choice.tab, &at.appearances);
    if now.is_empty() {
        let to = source_destination(&origin, &shell.canvas.tabs_by_recency(), None, &at.appearances);
        go(shell, choice.tab, choice.source, to);
        return;
    }
    choice.dropped |= choice.diagrams.iter().any(|d| !now.contains(d));
    choice.diagrams = now;
    shell.canvas.source_choice = Some(choice.clone());
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let (mut ids, mut items, mut details) = (Vec::new(), Vec::new(), Vec::new());
    for (id, d) in choice.diagrams.iter().filter_map(|id| Some((*id, store.by_uuid(*id).filter(|d| store.is_alive(*d))?))) {
        ids.push(id);
        items.push(crate::notation_ui::diagram_called(&crate::diagrams::diagram_name(store, d)));
        let path = crate::diagrams::owner_of(store, d).map(|of| crate::notation_ui::path_names(store, of)).unwrap_or_default();
        details.push(RowDetail { path, mark: shell.canvas.tabs.contains(&id).then(|| tr("Already open")) });
    }
    let open = details.iter().any(|d| d.mark.is_some());
    let source = store.by_uuid(choice.source).filter(|o| store.is_alive(*o));
    let holder = source.and_then(|o| store.container(o).ok().flatten()).map(|(holder, _)| holder);
    let parts = holder.map(|h| crate::notation_ui::path_names(store, h)).unwrap_or_default();
    let line = fmt(&tr("{source} · {path}"), &[("source", &source.map(|o| archforge_core::name_of(store, o)).unwrap_or_default())]);
    let note = if choice.dropped {
        Some(tr("A diagram no longer shows this source and is no longer offered."))
    } else {
        (!open).then(|| tr("No suitable diagram is already open."))
    };
    let updating = tr("This result is updating. Choose a diagram once it shows.");
    let (title, cancel) = (tr("Choose source diagram"), tr("Cancel source selection"));
    let head = MenuHead {
        title: &title,
        line: &line,
        line_id: &format!("{CHOOSER}.source"),
        parts: &parts,
        note: note.as_deref(),
        refusal: (!at.current).then_some(updating.as_str()),
        cancel: Some(&cancel),
    };
    let keys: Vec<String> = ids.iter().map(|id| format!("row.{id}")).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let bounds = r.shrink2(vec2(8.0, 0.0));
    let arrows = ui.input(|i| {
        [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::ArrowLeft, egui::Key::ArrowRight].iter().any(|k| crate::actions::plain_press(i, *k))
    });
    let at = pos2(bounds.right(), r.top() + below.max(0.0) + 12.0);
    let (headed, card) = shell.cx(|cx| menu_headed_cx(cx, ui, p, bounds, at, CHOOSER, &head, &items, &keys, &details));
    if !choice.room {
        crate::effective_view::clear_of(shell, choice.tab, r, card);
        if let Some(open) = shell.canvas.source_choice.as_mut() {
            open.room = true;
        }
        ui.ctx().request_repaint();
    }
    if arrows {
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    match headed {
        Headed::Open => {}
        Headed::Picked(i) => {
            let to = source_destination(&origin, &shell.canvas.tabs_by_recency(), None, &[ids[i]]);
            go(shell, choice.tab, choice.source, to);
        }
        Headed::Closed { outside } => {
            shell.canvas.source_choice = None;
            shell.canvas.dismissing |= outside;
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
    }
}

fn show_on(shell: &mut Shell, d: Uuid, source: Uuid) {
    crate::editing::select(shell, vec![source]);
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(o) = store.by_uuid(source) else { return };
    let nodes = match crate::notation_ui::of(shell.notation_uis, store, o).map_or(Some(o), |ui| ui.shown(store, o)) {
        Some(n) if store.class_of(n).ok() == Some(NODE) => vec![n],
        Some(card) => archforge_diagram::views_of(store, card).2,
        None => Vec::new(),
    };
    let on_d = |n: &Obj| store.is_alive(*n) && archforge_diagram::diagram_of(store, *n).and_then(|on| store.uuid(on).ok()) == Some(d);
    shell.canvas.centre_on = nodes.into_iter().find(on_d).and_then(|n| store.uuid(n).ok());
}

fn reveal(shell: &mut Shell, source: Uuid, why: Option<String>) {
    crate::explorer::show(shell, source);
    shell.state.show_panel(Panel::Properties);
    shell.canvas.notice = why;
}

fn origin(shell: &Shell) -> Option<(Uuid, String)> {
    let from = *shell.canvas.returns.get(&shell.canvas.active?)?;
    let shows = shell.canvas.effective.get(&from).is_some_and(|v| matches!(v.showing, Showing::Effective { .. }));
    let store = shell.session.as_ref()?.doc();
    let name = crate::diagrams::diagram_name(store, store.by_uuid(from)?);
    (shows && shell.canvas.tabs.contains(&from)).then_some((from, name))
}

pub(crate) fn return_rect(shell: &Shell, r: Rect, right: f32) -> Option<Rect> {
    origin(shell)?;
    let gap = if right < r.right() { 8.0 } else { 16.0 };
    Some(Rect::from_min_size(pos2(right - gap - SIDE, r.top() + 14.0), Vec2::splat(SIDE)))
}

pub(crate) fn return_action(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, right: f32) {
    let (Some((from, name)), Some(b)) = (origin(shell), return_rect(shell, r, right)) else { return };
    let words = fmt(&tr("Return to Effective contents · {diagram}"), &[("diagram", &name)]);
    let resp = control(shell, ui, RETURN, "button", b, true).accessible_name(&words).on_hover_text(&words);
    let paint = ui.painter().with_clip_rect(r);
    paint.rect_filled(b, 8.0, if resp.hovered() { p.accent_tint } else { p.surface });
    paint.rect_stroke(b, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::ARROW, p.text_secondary);
    focus_ring(&paint, p, b, 8.0, &resp);
    if resp.clicked() {
        crate::canvas::open(shell, from);
    }
}

pub(crate) fn note(shell: &Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    let Some((_, name)) = origin(shell).filter(|_| shell.viewing().is_none()) else { return 0.0 };
    let words =
        fmt(&tr("Changes here update the authored model. Return to {diagram} to inspect the refreshed effective contents."), &[("diagram", &name)]);
    let at = pos2(r.left() + crate::panels::PAD, y + 16.0);
    let g = ux::galley_rows(ui.painter(), &words, types::SMALL, p.text_secondary, Some((r.width() - 2.0 * crate::panels::PAD).max(0.0)), usize::MAX);
    let area = Rect::from_min_size(at, g.size());
    ui.painter().galley(at, g, p.text_secondary.into());
    let said = ui.interact(area, ui.scope_id().with(RETAINED).with("note"), egui::Sense::hover());
    said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.as_str()));
    16.0 + area.height() + 16.0
}

pub(crate) fn caption(shell: &Shell, word: &str) -> Option<String> {
    origin(shell)?;
    shell.viewing()?;
    Some(match crate::version_chip::shown(shell) {
        Some(date) => fmt(&tr("{kind} · Version of {date} · Read only"), &[("kind", word), ("date", date)]),
        None => fmt(&tr("{kind} · An earlier version · Read only"), &[("kind", word)]),
    })
}

pub(crate) fn retained(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) -> f32 {
    let Some((_, name)) = origin(shell) else { return 0.0 };
    let diagram = ("diagram", name.as_str());
    let words = match (shell.viewing(), crate::version_chip::shown(shell)) {
        (None, _) => fmt(&tr("Editing the authored source. {diagram} remains open in Effective contents."), &[diagram]),
        (Some(_), Some(date)) => {
            fmt(&tr("Version of {date} · Read only · {diagram} remains open in Effective contents."), &[("date", date), diagram])
        }
        (Some(_), None) => fmt(&tr("An earlier version · Read only · {diagram} remains open in Effective contents."), &[diagram]),
    };
    let at = r.min + vec2(16.0, below.max(0.0) + 12.0);
    let g = ux::galley_rows(ui.painter(), &words, types::SMALL, p.text_secondary, Some((r.width() - 32.0).max(0.0)), 3);
    let area = Rect::from_min_size(at, g.size());
    ui.painter().with_clip_rect(r).galley(at, g, p.text_secondary.into());
    widgets::announce(ui, &mut shell.registry, RETAINED, area, &words);
    12.0 + area.height()
}

pub(crate) fn offer(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) -> f32 {
    let made = egui::Id::unique("workspace.canvas.effective.leave.room");
    let Some((tab, source)) = shell.canvas.leave_offer else {
        ui.ctx().data_mut(|d| d.insert_temp::<Option<(Uuid, Uuid)>>(made, None));
        return 0.0;
    };
    let alone = shell.session.as_ref().is_some_and(|s| s.view().selection.iter().map(|o| s.doc().uuid(*o).ok()).eq([Some(source)]));
    let published = matches!(
        shell.canvas.effective.get(&tab).map(|v| &v.showing),
        Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(_), .. }, .. })
    );
    if shell.canvas.active != Some(tab) || !alone || !published {
        shell.canvas.leave_offer = None;
        ui.ctx().data_mut(|d| d.insert_temp::<Option<(Uuid, Uuid)>>(made, None));
        return 0.0;
    }
    let paint = ui.painter().with_clip_rect(r);
    let words = tr("Only this diagram shows this source, so it is shown in Models and Properties.");
    let room = (r.width() - 2.0 * 16.0 - 24.0).clamp(0.0, OFFER_MAX);
    let g = ux::galley_rows(&paint, &words, types::UI, p.text, Some(room), 3);
    let panel = Rect::from_min_size(r.min + vec2(16.0, below.max(0.0) + 10.0), vec2(g.size().x + 24.0, 12.0 + g.size().y + 10.0 + 28.0 + 12.0));
    if ui.ctx().data(|d| d.get_temp::<Option<(Uuid, Uuid)>>(made)).flatten() != Some((tab, source)) {
        ui.ctx().data_mut(|d| d.insert_temp(made, Some((tab, source))));
        crate::effective_view::make_room(shell, tab, r, panel.bottom());
        ui.ctx().request_repaint();
    }
    ux::shadow(&paint, panel, 8.0, p.shadow);
    paint.rect_filled(panel, 8.0, p.surface);
    paint.rect_stroke(panel, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let said = Rect::from_min_size(panel.min + vec2(12.0, 12.0), g.size());
    paint.galley(said.min, g, p.text.into());
    widgets::announce(ui, &mut shell.registry, "workspace.canvas.effective.leave.said", said, &words);
    let at = pos2(said.left(), said.bottom() + 10.0);
    if button(shell, ui, p, LEAVE, at, &tr("Leave Effective contents"), Look::Secondary, true, None).1.clicked() {
        shell.canvas.leave_offer = None;
        if crate::canvas::active_diagram(shell).is_some() {
            crate::effective_view::leave(shell, tab);
            show_on(shell, tab, source);
        }
    }
    panel.bottom() - r.top() - below.max(0.0)
}
