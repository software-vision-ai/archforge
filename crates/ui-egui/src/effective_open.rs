//! Open editable source from Effective contents, and the way back (399-H, Decisions 22 and 23). A
//! source's button in Properties ([`crate::effective_sources`]) goes where the agreed rule says,
//! read as it is pressed ([`source_destination`]). The tab it is pressed on keeps showing the
//! result. The most recently active tab whose diagram shows the source is focused, back on its
//! authored diagram first when it shows Effective contents itself; otherwise the diagram opens in a
//! tab of its own. The source is selected there, the element or its member's row, and its card is
//! brought to the centre. With no diagram to go to, the source is selected in Models and
//! Properties and nothing is made for it. When only the tab's own diagram shows it, Leave Effective
//! contents is offered as well, which shows it there. A result read in another revision than the
//! window shows goes nowhere and updates first.
//!
//! A source that several diagrams show, none of them open or the default, opens the chooser among
//! them at the canvas's right, under the band (399-I, FigCraft E12): each diagram by its name and
//! the path of what it is of, as the shared menu's rows, which take the arrows, Enter and Escape
//! before the canvas; Cancel, Escape or a press outside closes it, the view and the selection as
//! they were. Its rows are read anew as it is drawn ([`offered`]): a diagram that no longer shows
//! the source goes from them, and the chooser says why, never another diagram in its place; while
//! the result updates after a change, its rows are off. The agreed order focuses an open tab that
//! shows the source before it offers a choice, so the chooser opens saying no suitable diagram is
//! already open. A tab that comes to show the source while it is open, as after Undo or an agent's
//! change, is a row marked Already open, and the sentence goes; picking it focuses the tab.
//!
//! A tab a source went to keeps the way back while the tab it came from shows Effective contents:
//! Return to Effective contents at the canvas's top right, named for that tab, and a sentence under
//! the path that says it is still open (FigCraft E7), and Properties above the source's fields
//! saying that edits here update the authored model ([`note`]). That tab's own header, which says
//! it shows Effective contents after its name, is a way back too.
//! Either shows the result at the pan and zoom it was left with (`canvas::State::views`). Nothing
//! here makes an undo step or changes the revision: diagrams open and the source is selected by
//! `view.open-diagram` and `view.select`. The one exception is a name typed in Models that is still
//! open as a source is shown there: it is written then, as one undo step (`explorer::show`).
//!
//! While a version shows, all of it stays in that version (399-J, FigCraft E11): the tabs a source
//! opens, focuses, returns to or leaves on are the version's, which current work never sees, its
//! sources open read only, and the sentence under a source's path and Properties' caption under its
//! name ([`caption`]) name the version.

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

/// Return to Effective contents' id, the sentence's beside it, and Leave Effective contents' when
/// it is offered.
const RETURN: &str = "workspace.canvas.effective.return";
const RETAINED: &str = "workspace.canvas.effective.retained";
const LEAVE: &str = "workspace.canvas.effective.leave";
/// The chooser's id; each row's is this, `.row.` and its diagram's id, and Cancel's this and
/// `.cancel`.
const CHOOSER: &str = "workspace.canvas.effective.chooser";
/// Return to Effective contents' side, as tall as the toggle beside it.
const SIDE: f32 = 30.0;
/// The widest the offer's words run, so it stays narrower than the band above it.
const OFFER_MAX: f32 = 440.0;

/// Opens the editable source `source` of the result selected on the active tab, which shows a
/// published scene: where the rule says, with that tab never a destination. A source removed since
/// was removed by a change since the result was read, so it goes nowhere.
pub(crate) fn open(shell: &mut Shell, source: Uuid) {
    let Some(tab) = shell.canvas.active else { return };
    let Some(at) = source_at(shell, tab, source) else { return };
    // The notation compares where its result read the source with where the window is now.
    let origin = Origin { tab, read: at.current, shown: true };
    let to = source_destination(&origin, &shell.canvas.tabs_by_recency(), at.default, &at.appearances);
    go(shell, tab, source, to);
}

/// What the notation reads anew of the source `source` of the scene the tab `tab` shows, published
/// or, while it updates, the last ([`archforge_shell_api::effective::Arranged::source_at`]); none
/// while the tab shows no scene.
fn source_at(shell: &Shell, tab: Uuid, source: Uuid) -> Option<SourceAt> {
    let Some(EffectiveView { showing: Showing::Effective { reading, .. }, .. }) = shell.canvas.effective.get(&tab) else { return None };
    let scene = std::sync::Arc::clone(reading.scene()?);
    Some(scene.source_at(&shell.cx_ref(), source))
}

/// Takes the source `source` of the result on `tab`, the active tab, where `to` says. A choice
/// opens the chooser.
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

/// Draws the open choice of `canvas.source_choice` over the canvas `r` at its right, `below` its
/// top, under the band and what it offers, while its tab is the active one and shows a scene of
/// Effective contents, and closes it otherwise: titled for the source as the model has it now, its
/// name and the path of what holds it; each diagram that shows the source a row of the shared menu,
/// by its name and, at the row's end, the path of what it is of, marked Already open where it has a
/// tab, and, with no such row, the sentence that no suitable diagram is already open. Each time it
/// opens, as it first shows, the scene's selected card it would cover moves out from under it
/// ([`crate::effective_view::clear_of`], FigCraft E12). The rows are read anew each
/// frame ([`offered`]), so a
/// pick is checked against the diagrams that show the source as it is made, and goes where
/// [`source_destination`] sends that diagram alone. A diagram offered that no longer shows the
/// source goes from the rows, and the chooser says why; with none left, the source goes where the
/// rule sends it without a choice. While the window shows another revision than the result read,
/// as while it updates after a change, the rows are off and the chooser says so. It takes the
/// arrows, Enter and Escape before the canvas (`editing::canvas_busy`), and the arrows never move
/// the keyboard's focus as well. Cancel, Escape or a press outside closes it and changes nothing,
/// the press then taking nothing on the canvas.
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
    // The scene's selected card it would cover moves out from under it the first frame this choice
    // shows, however the last one closed; the next frame draws it there.
    if !choice.room {
        crate::effective_view::clear_of(shell, choice.tab, r, card);
        if let Some(open) = shell.canvas.source_choice.as_mut() {
            open.room = true;
        }
        ui.ctx().request_repaint();
    }
    // The arrows are the chooser's: the keyboard's focus stays where it was.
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
            // The press that closed it only closes it, and Escape goes no further.
            shell.canvas.dismissing |= outside;
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
    }
}

/// Selects `source` on the active tab, diagram `d`'s, and brings the card that shows it there to
/// the canvas's centre, as the search brings an element (none for a line).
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

/// Shows `source` in Models and Properties with nothing made for it: selected, the rows above it in
/// Models open, both shown; the canvas says `why` no diagram did.
fn reveal(shell: &mut Shell, source: Uuid, why: Option<String>) {
    crate::explorer::show(shell, source);
    shell.state.show_panel(Panel::Properties);
    shell.canvas.notice = why;
}

/// The tab the active one was opened on from, by Open editable source, while it is open and still
/// shows Effective contents, with its diagram's name: where Return to Effective contents goes.
fn origin(shell: &Shell) -> Option<(Uuid, String)> {
    let from = *shell.canvas.returns.get(&shell.canvas.active?)?;
    let shows = shell.canvas.effective.get(&from).is_some_and(|v| matches!(v.showing, Showing::Effective { .. }));
    let store = shell.session.as_ref()?.doc();
    let name = crate::diagrams::diagram_name(store, store.by_uuid(from)?);
    (shows && shell.canvas.tabs.contains(&from)).then_some((from, name))
}

/// Where Return to Effective contents goes at the canvas `r`'s top right, left of `right` (the
/// toggle's left edge, the canvas's right without one), on a tab a source was opened on
/// ([`origin`]); none elsewhere.
pub(crate) fn return_rect(shell: &Shell, r: Rect, right: f32) -> Option<Rect> {
    origin(shell)?;
    let gap = if right < r.right() { 8.0 } else { 16.0 };
    Some(Rect::from_min_size(pos2(right - gap - SIDE, r.top() + 14.0), Vec2::splat(SIDE)))
}

/// Return to Effective contents where [`return_rect`] puts it: an icon, named in its tooltip and for
/// a screen reader by the tab it goes back to, which a press shows.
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

/// What Properties says on a tab a source was opened on ([`origin`]) at the top of its body, at
/// `y` in the panel `r`, while current work shows: that changes here update the authored model and
/// that the tab it came from, named, shows them refreshed (FigCraft E7). A screen reader reads it
/// as text. Gives the room it takes, with the gap under it; none elsewhere, and while a version
/// shows, whose caption says it is read only instead ([`caption`]).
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

/// The caption under Properties' heading on a tab a source was opened on ([`origin`]) while a
/// version shows: what the selection is, `word`, which version, by the date the version chip names
/// it with, and that it is read only (FigCraft E11); none elsewhere.
pub(crate) fn caption(shell: &Shell, word: &str) -> Option<String> {
    origin(shell)?;
    shell.viewing()?;
    Some(match crate::version_chip::shown(shell) {
        Some(date) => fmt(&tr("{kind} · Version of {date} · Read only"), &[("kind", word), ("date", date)]),
        None => fmt(&tr("{kind} · An earlier version · Read only"), &[("kind", word)]),
    })
}

/// Under the path at the canvas `r`'s top left, `below` its top, on a tab a source was opened on:
/// that the authored source is edited here while the tab it came from still shows Effective
/// contents (FigCraft E7); while a version shows, which version, read only, in place of the editing
/// (399-J, FigCraft E11), a polite status a screen reader says as it appears (399-L). Gives the
/// room it takes, with the gap under it.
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

/// Under the band of the active tab, `below` the canvas `r`'s top, while the tab shows its scene
/// published and the source revealed from it, which only its own diagram shows, is still all that
/// is selected: what happened, and Leave Effective contents, which takes the tab back to its
/// authored diagram with the source selected there. The offer goes once any of that changes. When it
/// first shows, the scene whose top it would cover moves down from under it (399-L). Gives the room
/// it takes, with the gap above it.
pub(crate) fn offer(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) -> f32 {
    // The offer that made room in the scene under it, once, when it first showed (399-L).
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
    // The scene it would cover the top of moves down from under it the first frame it shows; the
    // next frame draws it there.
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
