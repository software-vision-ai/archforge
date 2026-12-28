//! The New project dialog, over Home or an open project: the design's Proposal 03. The project's name, the folder its
//! file goes in, a line naming the kinds of diagram the shell was given, and what every project holds; Cancel and
//! Create project.
//!
//! The geometry is the design's: a dialog 760 by 640 px, 32 px padding, centred over a veil that
//! covers the window. A smaller window shrinks it to 16 px from its edges; the body between the
//! header and the footer then scrolls, and below 600 px of inner width the strip's three parts
//! stack.
//!
//! Create project, or Enter in the name field, asks the host to create the project; the dialog
//! then waits, taking no other click, and closes on success with the project open, or keeps the
//! name and says what went wrong. The name follows the rules both sides share (`archforge-names`).
//! Change… asks the host's folder picker for the folder the project goes in; a pick shows
//! there and is where the project is made, a cancel keeps the name and the folder as they were,
//! and a picker that cannot appear says why; Create project waits for the pick, and closing the
//! dialog lets it go. Cancel, the close button and Escape close the dialog;
//! the window behind it takes no clicks while it is open.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use archforge_names::Problem;
use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use ux::Colour;

use crate::i18n::{fmt, tr};
use crate::ux::{self, Palette, icons, types};
use crate::{CreateError, Opened, Shell, widgets};

const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 640.0;
const PAD: f32 = 32.0;
/// The least distance from the window's edges when the window is smaller than the dialog.
const EDGE: f32 = 16.0;
/// Where the body starts and how much the footer takes from the bottom.
const BODY_TOP: f32 = 108.0;
const FOOTER: f32 = 84.0;
/// The body's own layout, from its top: the name, the location, the diagrams line, the strip.
const NAME_FIELD: f32 = 26.0;
const NAME_HINT: f32 = 76.0;
const LOCATION: f32 = 112.0;
const LOCATION_FIELD: f32 = 138.0;
const LOCATION_HINT: f32 = 188.0;
const DIAGRAMS: f32 = 232.0;
const DIAGRAMS_LINE: f32 = 254.0;
/// The rows the design leaves the diagrams line before the strip; a longer line moves the strip
/// down by its rows past these.
const DIAGRAMS_ROWS: f32 = 2.0;
const PARTS: f32 = 298.0;
const PARTS_TOP: f32 = 324.0;
const FIELD: f32 = 44.0;
const GAP: f32 = 12.0;
/// Below this inner width the strip's parts stack.
const THREE_UP: f32 = 600.0;
/// The most a name field takes, in characters; the byte rule of `archforge-names` explains more.
const NAME_LIMIT: usize = archforge_names::MAX_BYTES;
/// How often the dialog looks for the host's answer while it waits.
const POLL: Duration = Duration::from_millis(100);

/// The dialog while it is open.
#[derive(Debug, Default)]
pub struct Dialog {
    /// The name as typed.
    pub name: String,
    /// Whether the name field has been given the keyboard yet, which it is once, on opening.
    focused: bool,
    /// The host's answer to come, while a creation runs.
    creating: Option<Receiver<Result<Opened, CreateError>>>,
    /// The last creation's failure, and the name it was for; shown while the name is unchanged.
    failed: Option<(String, CreateError)>,
    /// The folder chosen with Change…, in place of the projects folder.
    pub folder: Option<std::path::PathBuf>,
    /// Why the folder picker could not appear, after a pick that came back empty.
    picker: Option<String>,
}

impl Dialog {
    /// Whether a creation is running.
    pub fn creating(&self) -> bool {
        self.creating.is_some()
    }

    /// Shows `e` as the last creation's failure, for screenshots of the dialog.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn show_failure(&mut self, e: CreateError) {
        self.failed = Some((self.name.clone(), e));
    }

    /// The failure to show for the name as it is now.
    fn failure(&self) -> Option<&CreateError> {
        self.failed.as_ref().filter(|(name, _)| *name == self.name).map(|(_, e)| e)
    }
}

/// Opens the dialog with an empty name, unless a folder pick waits: its answer, an Open or a
/// Change…, would find the dialog in its way, or another dialog in place of its own (AR-737).
pub fn open(shell: &mut Shell) {
    if shell.picking.is_some() {
        return;
    }
    shell.new_project = Some(Dialog::default());
}

/// Why `name` cannot name a project's file, on any platform; `None` when it can, and for an empty
/// name, which only keeps Create project off.
pub fn name_problem(name: &str) -> Option<String> {
    Some(match archforge_names::problem(name)? {
        Problem::Empty => return None,
        Problem::ControlCharacter => tr("A project name cannot contain control characters."),
        Problem::Forbidden(c) => fmt(&tr("A project name cannot contain {char}."), &[("char", &c.to_string())]),
        Problem::TooLong { .. } => tr("This name is too long for a file name."),
        Problem::EdgeSpace => tr("A project name cannot start or end with a space."),
        Problem::LeadingDot => tr("A project name cannot start with a dot."),
        Problem::TrailingDot => tr("A project name cannot end with a dot."),
        Problem::Reserved => tr("Windows keeps this name for itself; choose another."),
    })
}

/// The name of the folder a project called `name` is kept in.
pub fn file_name(name: &str) -> String {
    format!("{name}.{}", archforge_names::EXTENSION)
}

/// Whether `name` can be created.
fn creatable(name: &str) -> bool {
    archforge_names::problem(name).is_none()
}

/// The folder the project goes in: the one chosen with Change…, else the projects folder.
fn folder_of(shell: &Shell, dialog: &Dialog) -> Option<std::path::PathBuf> {
    dialog.folder.clone().or_else(|| shell.services.projects_folder.as_ref().map(|f| f.path.clone()))
}

/// The folder as the field shows it: the projects folder by the names the host gives it, a chosen one
/// by its last two names.
fn folder_label(shell: &Shell, dialog: &Dialog) -> Option<String> {
    match &dialog.folder {
        Some(path) => {
            let names: Vec<String> = path.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            Some(names.into_iter().rev().collect::<Vec<_>>().join(crate::FOLDER_SEP))
        }
        None => shell.services.projects_folder.as_ref().map(|f| f.names.join(crate::FOLDER_SEP)),
    }
}

/// Whether Create project can start now: a name that can be created, a folder, a host, no
/// creation running, and no Change… pick waiting, whose answer would change the folder.
fn can_create(shell: &Shell, dialog: &Dialog) -> bool {
    let free = !dialog.creating() && shell.picking.is_none();
    creatable(&dialog.name) && folder_of(shell, dialog).is_some() && shell.services.projects.is_some() && free
}

/// Asks the host to create the project in its folder.
fn start(shell: &Shell, dialog: &mut Dialog) {
    if let (Some(host), Some(folder)) = (&shell.services.projects, folder_of(shell, dialog)) {
        dialog.creating = Some(host.create(&folder, &dialog.name));
        dialog.failed = None;
        // What the picker said is past: the creation's own outcome shows from here.
        dialog.picker = None;
    }
}

/// Whether Change… acts: the host has a folder picker, no creation runs (`creating`) and no opening
/// waits for the hold, which a pick would turn away (AR-737). A folder pick waiting, its own
/// included, leaves it on: Change… asks anew in its place (AR-760).
pub(crate) fn can_change(shell: &Shell, creating: bool) -> bool {
    shell.services.pick_folder.is_some() && !creating && !shell.open_waits()
}

/// Change…: asks the host's folder picker for the project's folder; [`take_location`] takes the
/// answer.
fn change_folder(shell: &mut Shell) {
    let Some(pick) = shell.services.pick_folder.clone() else { return };
    // The picker says what the folder is for: where the project goes, not a folder to pin.
    shell.ask_pick(crate::Pick::Location, || pick(&tr("Choose project location")));
}

/// Change…'s answer, on a later frame: a folder chosen becomes the project's folder; otherwise
/// the folder stays, and why the picker could not appear, if it could not, shows under the field.
/// A dialog closed meanwhile takes nothing, and a creation running keeps the folder it was given.
pub(crate) fn take_location(shell: &mut Shell, chosen: Result<std::path::PathBuf, Option<String>>) {
    let Some(dialog) = shell.new_project.as_mut().filter(|d| !d.creating()) else { return };
    match chosen {
        Ok(path) => {
            dialog.folder = Some(path);
            dialog.picker = None;
            dialog.failed = None;
        }
        Err(why) => dialog.picker = why,
    }
}

/// Takes the host's answer when it has come: the project, or the failure to show. `None` while it
/// is still to come.
fn answer(dialog: &mut Dialog) -> Option<Result<Opened, CreateError>> {
    let rx = dialog.creating.as_ref()?;
    let got = match rx.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err(CreateError::Failed { detail: tr("The work stopped without an answer.") }),
    };
    dialog.creating = None;
    Some(got)
}

/// Draws the dialog over everything when it is open, and closes it on Cancel, the close button or
/// Escape.
pub fn show(shell: &mut Shell, ui: &mut egui::Ui) {
    // As Home, the dialog waits for the design's faces, which arrive at the end of the first frame.
    if shell.new_project.is_none() || !ux::ready(ui.ctx()) {
        return;
    }
    let Some(mut dialog) = shell.new_project.take() else { return };
    match answer(&mut dialog) {
        Some(Ok(opened)) => {
            let_go_of_change(shell);
            shell.open_project(opened);
            return;
        }
        Some(Err(e)) => dialog.failed = Some((dialog.name.clone(), e)),
        None if dialog.creating() => ui.ctx().request_repaint_after(POLL),
        None => {}
    }
    let p = *ux::palette(shell.state.theme.is_dark());
    let window = ui.max_rect();
    // While a creation runs nothing closes the dialog; Escape closes it pressed alone.
    let escape = ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape));
    let mut close = escape && !dialog.creating();
    let area = egui::Area::new(egui::Id::unique("new-project")).role(egui::accesskit::Role::Dialog).accessible_name(tr("New project"));
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_min_size(window.size());
        // The veil takes every click behind the dialog; on macOS its title strip still moves the window.
        ui.painter().rect_filled(window, 0.0, p.scrim);
        let veil = widgets::veil(ui, window, ui.scope_id().with("new-project.veil"));
        let size = vec2(WIDTH.min(window.width() - 2.0 * EDGE).max(0.0), HEIGHT.min(window.height() - 2.0 * EDGE).max(0.0));
        let frame = Rect::from_center_size(window.center(), size);
        let paint = ui.painter();
        paint.add(egui::epaint::Shadow { offset: [0, 16], blur: 48, spread: 0, color: p.shadow.into() }.as_shape(frame, 16.0));
        paint.rect_filled(frame, 16.0, p.surface);
        paint.rect_stroke(frame, 16.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
        // The dialog's own area takes its clicks, so none reaches the veil.
        let card = widgets::catch(ui, frame, ui.scope_id().with("new-project.frame"));
        // In a low window the dialog reaches into the strip, which moves the window there too.
        let strip = Rect::from_min_size(window.min, vec2(window.width(), crate::home::STRIP));
        let dragged = |r: &egui::Response| r.drag_started() && r.interact_pointer_pos().is_some_and(|at| strip.contains(at));
        if shell.top_inset > 0.0 && (dragged(&veil) || dragged(&card)) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if header(shell, ui, &p, frame, !dialog.creating()) {
            close = true;
        }
        // A dialog shorter than designed gives its body the room the gap above the footer had.
        let gap = if size.y < HEIGHT { GAP } else { PAD };
        let body = Rect::from_min_max(pos2(frame.left(), frame.top() + BODY_TOP), pos2(frame.right(), frame.bottom() - FOOTER - gap));
        body_scroll(shell, ui, &p, body, &mut dialog);
        if footer(shell, ui, &p, frame, &mut dialog) {
            close = true;
        }
    });
    if close {
        let_go_of_change(shell);
    } else {
        shell.new_project = Some(dialog);
    }
}

/// The dialog has closed: a Change… pick still waiting goes with it, withdrawn from the host, so
/// its answer reaches no later dialog, and New project and Open are free again at once.
fn let_go_of_change(shell: &mut Shell) {
    if matches!(shell.picking, Some((crate::Pick::Location, _))) {
        shell.let_go_of_pick();
    }
}

/// A control's hit area under its accessible name `name`, recorded for automation; one that is not
/// built yet says so on hover, and that it is off to a screen reader.
fn control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool, name: &str) -> egui::Response {
    control_off(shell, ui, id, kind, rect, (!live).then(|| tr("Not available yet")), name)
}

/// [`control`], off while `off` says why, empty for no reason the dialog gives. One that is off takes
/// no click, and Tab passes it by (AR-1014).
fn control_off(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, off: Option<String>, name: &str) -> egui::Response {
    widgets::record_visible(ui, &mut shell.registry, id, kind, rect);
    let resp = ui.interact(rect, widgets::egui_id(id), if off.is_some() { Sense::hover() } else { Sense::click() });
    let resp = match off.as_deref() {
        None => resp.on_hover_cursor(egui::CursorIcon::PointingHand),
        Some("") => resp,
        Some(why) => resp.on_hover_text(why),
    };
    widgets::name_control(resp, name, off.as_deref())
}

/// The icon, the title and its line, and the close button; gives whether it was clicked.
fn header(shell: &mut Shell, ui: &egui::Ui, p: &Palette, frame: Rect, live: bool) -> bool {
    let paint = ui.painter();
    let at = |x: f32, y: f32| frame.min + vec2(x, y);
    let tile = Rect::from_min_size(at(PAD, PAD), Vec2::splat(40.0));
    paint.rect_filled(tile, 10.0, p.accent_tint);
    ux::icon_in_tile(paint, tile, &icons::FOLDER, p.accent);
    let room = (frame.width() - 88.0 - 72.0).max(0.0);
    ux::text(paint, at(88.0, 30.0), &tr("New project"), types::SECTION, p.text, Some(room));
    ux::text(paint, at(88.0, 61.0), &tr("Your models and every view of them, in one project."), types::BODY, p.text_secondary, Some(room));
    let close = Rect::from_min_size(at(frame.width() - 60.0, 28.0), Vec2::splat(32.0));
    let name = tr("Close");
    let resp = control(shell, ui, "new-project.close", "button", close, live, &name);
    let resp = if live { resp.on_hover_text(name) } else { resp };
    if live && resp.hovered() {
        ui.painter().rect_filled(close, 8.0, p.border);
    }
    ux::icon(ui.painter(), close.min + vec2(9.0, 9.0), &icons::CLOSE, 14.0, if live { p.text_secondary } else { p.text_muted });
    live && resp.clicked()
}

/// The body between the header and the footer, scrolling when the window is too small for it.
fn body_scroll(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, body: Rect, dialog: &mut Dialog) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    child.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    egui::ScrollArea::vertical().id_salt("new-project.body").auto_shrink([false, false]).show(&mut child, |ui| {
        let origin = ui.max_rect().min + vec2(PAD, 0.0);
        let inner = (body.width() - 2.0 * PAD).max(0.0);
        let height = content(shell, ui, p, origin, inner, dialog);
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, vec2(body.width(), height)), Sense::hover());
    });
}

/// The name, the location, the diagrams line, whole, and the strip below it; gives their height.
fn content(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, origin: Pos2, inner: f32, dialog: &mut Dialog) -> f32 {
    let at = |y: f32| pos2(origin.x, origin.y + y);
    let paint = ui.painter().clone();
    // The name.
    ux::text(&paint, at(0.0), &tr("Project name"), types::UI_STRONG, p.text, Some(inner));
    let field = Rect::from_min_size(at(NAME_FIELD), vec2(inner, FIELD));
    let font = types::LEAD.font();
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let text_rect = Rect::from_min_size(pos2(field.left() + 14.0, field.center().y - row / 2.0), vec2((field.width() - 28.0).max(0.0), row));
    paint.rect_filled(field, 8.0, p.surface);
    let hint = egui::RichText::new(tr("Name your project")).font(font.clone()).color(p.text_muted);
    let waiting = dialog.creating();
    let edit = egui::TextEdit::singleline(&mut dialog.name)
        .id(widgets::egui_id("new-project.name"))
        .font(font)
        .text_color(p.text.into())
        .hint_text(hint)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .char_limit(NAME_LIMIT)
        .desired_width(text_rect.width());
    let resp = ui.add_enabled_ui(!waiting, |ui| ui.put(text_rect, edit)).inner;
    let _ = resp.clone().accessible_name(tr("Name your project"));
    widgets::record_visible(ui, &mut shell.registry, "new-project.name", "field", field);
    // Enter in the name field creates, as Create project does.
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_create(shell, dialog) {
        start(shell, dialog);
    }
    if !dialog.focused {
        resp.request_focus();
        dialog.focused = true;
    }
    let ring = if resp.has_focus() {
        Stroke::new(2.0, p.focus)
    } else if resp.hovered() {
        Stroke::new(1.0, p.border_hover)
    } else {
        Stroke::new(1.0, p.border)
    };
    paint.rect_stroke(field, 8.0, ring, StrokeKind::Inside);
    // Under the name: why it cannot be used, a creation's failure about the name, or the hint.
    let about_name = match dialog.failure() {
        Some(CreateError::NameTaken) => Some(fmt(&tr("A project called {name} is already in this folder."), &[("name", &dialog.name)])),
        Some(CreateError::Unfinished) => {
            Some(fmt(&tr("An unfinished project called {name} is in this folder; delete it or choose another name."), &[("name", &dialog.name)]))
        }
        Some(CreateError::BadName) => Some(tr("This name cannot be used.")),
        _ => None,
    };
    match name_problem(&dialog.name).or(about_name) {
        Some(why) => ux::text(&paint, at(NAME_HINT), &why, types::SMALL, p.amber, Some(inner)),
        None => ux::text(&paint, at(NAME_HINT), &tr("You can rename it later."), types::SMALL, p.text_muted, Some(inner)),
    };
    // The location.
    ux::text(&paint, at(LOCATION), &tr("Location"), types::UI_STRONG, p.text, Some(inner));
    let field = Rect::from_min_size(at(LOCATION_FIELD), vec2(inner, FIELD));
    paint.rect_filled(field, 8.0, p.surface);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon(&paint, field.min + vec2(14.0, 13.0), &icons::FOLDER, 18.0, p.text_secondary);
    let change = Rect::from_min_size(pos2(field.right() - 98.0, field.top() + 6.0), vec2(92.0, 32.0));
    let room = Some((change.left() - field.left() - 44.0 - 12.0).max(0.0));
    let folder = folder_label(shell, dialog);
    match &folder {
        Some(label) => ux::text(&paint, field.min + vec2(44.0, 12.0), label, types::BODY, p.text, room),
        None => ux::text(&paint, field.min + vec2(44.0, 12.0), &tr("No folder chosen yet"), types::BODY, p.text_muted, room),
    };
    let live = can_change(shell, dialog.creating());
    let label = tr("Change…");
    let resp = control(shell, ui, "new-project.location.change", "button", change, live, &label);
    let paint = ui.painter().clone();
    paint.rect_filled(change, 6.0, if live && resp.hovered() { p.border } else { p.page });
    let ink = if live { p.text } else { p.text_muted };
    let g = ux::galley(&paint, &label, types::UI_STRONG, ink, Some(change.width() - 8.0));
    paint.galley(change.center() - g.size() / 2.0, g, ink.into());
    if live && resp.clicked() {
        change_folder(shell);
    }
    let file_line = if creatable(&dialog.name) && folder.is_some() {
        fmt(&tr("Creates the folder {file} here: the project and every version of it."), &[("file", &file_name(&dialog.name))])
    } else {
        tr("The project is made here as one folder, with every version of it inside.")
    };
    // Under the location: why the picker could not appear, a creation's failure about the folder
    // or the work, or the file line.
    let dolt_missing = matches!(dialog.failure(), Some(CreateError::DoltMissing { .. })) && dialog.picker.is_none();
    let (headline, detail) = match dialog.failure() {
        _ if dialog.picker.is_some() => (Some(tr("The folder picker could not open.")), dialog.picker.as_deref().unwrap_or_default()),
        Some(CreateError::FolderUnusable { detail }) => (Some(tr("The folder cannot hold projects.")), detail.as_str()),
        Some(CreateError::DoltMissing { detail }) => (Some(tr("Archforge cannot find Dolt, which keeps its projects.")), detail.as_str()),
        Some(CreateError::Failed { detail }) => (Some(tr("The project could not be created.")), detail.as_str()),
        _ => (None, ""),
    };
    match headline {
        Some(h) => {
            let said = ux::text(&paint, at(LOCATION_HINT), &h, types::SMALL, p.amber, Some(inner));
            ux::text(&paint, at(LOCATION_HINT + 17.0), detail, types::SMALL, p.text_muted, Some(inner));
            // Without Dolt, the way to install it follows the sentence, as on Home.
            if dolt_missing {
                let label = tr("Install Dolt");
                let link = ux::galley(&paint, &label, types::SMALL, p.accent, None);
                let r = Rect::from_min_size(pos2(said.right() + 8.0, said.top()), link.size());
                let resp = control(shell, ui, "new-project.install-dolt", "link", r, true, &label);
                paint.galley(r.min, link, p.accent.into());
                if resp.hovered() {
                    paint.hline(r.x_range(), r.bottom(), Stroke::new(1.0, p.accent));
                }
                if resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(crate::home::DOLT_INSTALL));
                }
            }
        }
        None => {
            ux::text(&paint, at(LOCATION_HINT), &file_line, types::SMALL, p.text_muted, Some(inner));
        }
    }
    // Diagrams come as the user works: the kinds the shell was given, by their groups' names, the
    // whole line in as many rows as it takes; what follows moves down by those past the design's.
    ux::text(&paint, at(DIAGRAMS), &tr("Diagrams"), types::UI_STRONG, p.text, Some(inner));
    let groups: Vec<String> = shell.kinds.iter().map(|k| k.group_word()).collect();
    let mut past = 0.0;
    if let Some(diagrams) = listed(&groups) {
        let said = fmt(&tr("Add {diagrams} as you go. Every diagram shows the same model."), &[("diagrams", &diagrams)]);
        let line = ux::galley_rows(&paint, &said, types::SMALL, p.text_secondary, Some(inner), usize::MAX);
        past = (line.size().y - DIAGRAMS_ROWS * types::SMALL.line).max(0.0);
        paint.galley(at(DIAGRAMS_LINE), line, p.text_secondary.into());
    }
    let (parts_at, parts_top) = (PARTS + past, PARTS_TOP + past);
    // What every project holds.
    ux::text(&paint, at(parts_at), &tr("In every project"), types::UI_STRONG, p.text, Some(inner));
    let parts = [
        (tr("Skills"), tr("Guidance for agents, written on the elements it applies to."), &icons::SKILL, p.purple, p.purple_tint),
        (tr("Agent access"), tr("Agents work on the open model through MCP; undo covers their changes."), &icons::LINK, p.amber, p.amber_tint),
        (tr("Undo and saves"), tr("Every change can be undone; Save writes the model to the project."), &icons::HISTORY, p.green, p.green_tint),
    ];
    let three = inner >= THREE_UP;
    let (w, h) = if three { ((inner - 2.0 * GAP) / 3.0, 92.0) } else { (inner, 64.0) };
    for (i, (title, body, icon, ink, tint)) in parts.iter().enumerate() {
        let (x, y) = if three { (i as f32 * (w + GAP), parts_top) } else { (0.0, parts_top + i as f32 * (h + GAP)) };
        let r = Rect::from_min_size(at(y) + vec2(x, 0.0), vec2(w, h));
        paint.rect_filled(r, 10.0, p.page);
        let tile = Rect::from_min_size(r.min + vec2(14.0, 14.0), Vec2::splat(32.0));
        paint.rect_filled(tile, 8.0, *tint);
        ux::icon_in_tile(&paint, tile, icon, *ink);
        ux::text(&paint, r.min + vec2(56.0, 14.0), title, types::UI_STRONG, p.text, Some((w - 70.0).max(0.0)));
        let rows = if three { 3 } else { 1 };
        let g = ux::galley_rows(&paint, body, types::SMALL, p.text_secondary, Some((w - 70.0).max(0.0)), rows);
        paint.galley(r.min + vec2(56.0, 36.0), g, p.text_secondary.into());
    }
    if three { parts_top + h } else { parts_top + 3.0 * h + 2.0 * GAP }
}

/// The divider, Cancel and Create project; gives whether Cancel was clicked, and starts a creation
/// when Create project is.
fn footer(shell: &mut Shell, ui: &egui::Ui, p: &Palette, frame: Rect, dialog: &mut Dialog) -> bool {
    let paint = ui.painter();
    paint.rect_filled(Rect::from_min_size(pos2(frame.left(), frame.bottom() - FOOTER), vec2(frame.width(), 1.0)), 0.0, p.border);
    let top = frame.bottom() - 62.0;
    let create = Rect::from_min_size(pos2(frame.right() - PAD - 144.0, top), vec2(144.0, 40.0));
    let cancel = Rect::from_min_size(pos2(create.left() - GAP - 104.0, top), vec2(104.0, 40.0));
    let waiting = dialog.creating();
    let label = tr("Cancel");
    let cancelled = control(shell, ui, "new-project.cancel", "button", cancel, !waiting, &label);
    let paint = ui.painter();
    paint.rect_filled(cancel, 8.0, if cancelled.hovered() && !waiting { p.page } else { p.surface });
    paint.rect_stroke(cancel, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    centred(paint, cancel, &label, if waiting { p.text_muted } else { p.text });
    let live = can_create(shell, dialog);
    // A creation needs a host; without one the button says on hover that it is not available yet.
    let host = shell.services.projects.is_some();
    let label = if waiting { tr("Creating…") } else { tr("Create project") };
    // Faded for want of a name or while a creation runs, it is off as well, for no reason it shows.
    let off = if host { (!live).then(String::new) } else { Some(tr("Not available yet")) };
    let resp = control_off(shell, ui, "new-project.create", "button", create, off, &label);
    if live && resp.clicked() {
        start(shell, dialog);
    }
    // A name that cannot be created, or a running creation, keeps the button faded.
    let fill = if live { p.accent_fill } else { p.accent_fill.gamma_multiply(0.45) };
    let paint = ui.painter();
    paint.rect_filled(create, 8.0, fill);
    centred(paint, create, &label, p.on_accent);
    !waiting && cancelled.clicked()
}

/// `words` as a sentence lists them in the language in use: one alone, two joined by "and", more
/// with commas between them and "and" before the last; none when there are none.
fn listed(words: &[String]) -> Option<String> {
    let (last, before) = words.split_last()?;
    let Some((first, middle)) = before.split_first() else { return Some(last.clone()) };
    let start = middle.iter().fold(first.clone(), |list, next| fmt(&tr("{list}, {next}"), &[("list", &list), ("next", next)]));
    Some(fmt(&tr("{first} and {second}"), &[("first", &start), ("second", last)]))
}

/// Draws `label` in the strong interface style and `color`, centred in `r` and cut to its width.
fn centred(paint: &egui::Painter, r: Rect, label: &str, color: Colour) {
    let g = ux::galley(paint, label, types::UI_STRONG, color, Some(r.width() - 8.0));
    paint.galley(r.center() - g.size() / 2.0, g, color.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_rule_has_its_sentence_and_an_empty_name_none() {
        crate::i18n::set_language("en");
        assert_eq!(name_problem("Commerce platform"), None);
        assert_eq!(name_problem(""), None, "an empty name only keeps Create project off");
        assert!(!creatable(""));
        let says = |n: &str| name_problem(n).unwrap();
        assert!(says("a/b").contains('/'));
        assert!(says("a\tb").contains("control"));
        assert!(says(" lead").contains("space"));
        assert!(says(".hidden").contains("start with a dot"));
        assert!(says("ends.").contains("end with a dot"));
        assert!(says("con").contains("Windows"));
        assert!(says(&"x".repeat(archforge_names::MAX_BYTES + 1)).contains("too long"));
        assert_eq!(file_name("Commerce platform"), "Commerce platform.archforge");
    }
}
