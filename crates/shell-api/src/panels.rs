use std::borrow::Cow;
use std::cell::RefCell;

pub use archforge_diagram::figure::PATH_SEP;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::cx::{Ctx, CtxRef, Request};
use crate::i18n::{fmt, tr, tr_ctx};
use crate::menu_filter::input_method_at;
use crate::notation_ui::{Editor, MenuId, NotationUi, OpenEditor, Subject};
use crate::state::Panel;
use crate::ux::{self, Palette, icons, types};
use crate::widgets;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReachedRows {
    pub menu: String,
    pub row: (String, String),
    pub above: Option<(String, String)>,
    pub below: Option<(String, String)>,
    pub drawn: Option<egui::Id>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuOrdinals {
    pub menu: String,
    pub rows: u64,
    pub nth: Vec<usize>,
    pub twins: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuKept {
    pub menu: Option<MenuId>,
    pub scroll: Option<(String, f32)>,
    pub reached: Option<(String, usize)>,
    pub reached_rows: Option<ReachedRows>,
    pub ordinals: Option<MenuOrdinals>,
    pub unsure: Option<(String, Vec<(String, String)>, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub name: Option<NameEdit>,
    pub menu: Option<MenuId>,
    menu_at_start: bool,
    menu_drawn: bool,
    menu_out_of_sight: bool,
    pub menu_unanswered: Option<MenuId>,
    pub escape_elsewhere: bool,
    pub open_elsewhere: bool,
    pub menu_scroll: Option<(String, f32)>,
    pub menu_reached: Option<(String, usize)>,
    pub menu_reached_rows: Option<ReachedRows>,
    pub menu_ordinals: Option<MenuOrdinals>,
    pub menu_unsure: Option<(String, Vec<(String, String)>, f64)>,
    pub highlight: Option<usize>,
    pub picker: Option<crate::appearance::Picker>,
    pub notice: Option<String>,
    pub notice_for: Option<Uuid>,
    pub editors_for: Option<Uuid>,
    pub description: Option<DescriptionDraft>,
    pub scroll: f32,
    pub content: f32,
    pub scrolled_for: Option<(Panel, Option<Uuid>)>,
    pub open_editors: Vec<(Editor, OpenEditor)>,
    pub reveal: Vec<(Editor, bool)>,
    pub drawn: f32,
    pub body: Option<Rect>,
    pub held: Option<egui::Id>,
    pub put_down: Option<PutDown>,
    pub sources: Option<(Uuid, crate::effective::Key, usize)>,
    pub inspected: Option<crate::effective::Inspected>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PutDown {
    pub control: egui::Id,
    pub on: (Panel, Option<Uuid>, u64),
    pub selected: Option<egui::text::CCursorRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEdit {
    pub target: Uuid,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionDraft {
    pub target: Uuid,
    pub text: String,
    pub refused: bool,
}

pub fn run_cx(cx: &mut Ctx, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let Some(session) = cx.session.as_mut() else { return Err(tr("The model could not be opened")) };
    session.execute(id, &params).map(|o| o.value).map_err(|e| refusal(cx.notation_uis, &e))
}

pub fn string_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> String {
    store.get(o, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn refusal(uis: &[&'static dyn NotationUi], e: &archforge_engine::EngineError) -> String {
    let reason = match e {
        archforge_engine::EngineError::Failed { error, .. } => match error.reason.as_ref().and_then(|r| said(uis, r)) {
            Some(words) => return words,
            None => error.message.clone(),
        },
        archforge_engine::EngineError::Disabled { reason, .. } => match crate::engine_said::disabled(uis, reason) {
            Some(words) => return words,
            None => (*reason).to_string(),
        },
        archforge_engine::EngineError::ReadOnly => return tr("The model cannot be changed at the moment; nothing was changed."),
        other => return crate::engine_said::said(other),
    };
    let mut chars = reason.chars();
    let first: String = chars.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    format!("{first}{}{}", chars.as_str(), if reason.ends_with(['.', '!', '?']) { "" } else { "." })
}

pub fn said(uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_engine::{DefaultKind, Reason};
    Some(match reason {
        Reason::NameTaken { kind, name } => fmt(&tr("There is {what} named {name} already."), &[("what", &a_kind(uis, kind)?), ("name", name)]),
        Reason::NameEmpty => tr("A name can't be empty."),
        Reason::TextEmpty => tr("The text can't be empty."),
        Reason::TooLong { max } => fmt(&tr("It can't be longer than {max} characters."), &[("max", &max.to_string())]),
        Reason::ControlCharacter => tr("It can't hold a control or hidden character."),
        Reason::EdgeSpace => tr("It can't start or end with a space."),
        Reason::TooDeep { kind: archforge_mof::rows::NESTED, max } => {
            fmt(&tr("Elements nest at most {max} levels deep."), &[("max", &max.to_string())])
        }
        Reason::IdEmpty { kind: archforge_diagram::project::ELEMENT } => tr("No element is given. Give its id."),
        Reason::NoElement { id } => fmt(&tr("There is no element with the id {id}."), &[("id", id)]),
        Reason::UnknownKey { key, takes } => {
            let template = if key.is_empty() {
                tr("An item holds a key without a name. It takes {takes}.")
            } else {
                tr("An item takes no {key}. It takes {takes}.")
            };
            fmt(&template, &[("key", key), ("takes", &takes.join(", "))])
        }
        Reason::NoExpression => tr("Type an expression. A constraint without one states no rule."),
        Reason::TakesNoDescription => tr("This element takes no description."),
        Reason::CoordinateNotANumber { axis } => fmt(&tr("The {axis} is not a number."), &[("axis", axis)]),
        Reason::CoordinateTooFar { axis } => {
            let max = archforge_diagram::rules::MAX_COORD.to_string();
            fmt(&tr("The {axis} is farther than {max} from the origin."), &[("axis", axis), ("max", &max)])
        }
        Reason::DefaultUnread { value, kind: DefaultKind::Literal(en) } => {
            fmt(&tr("{value} is not a literal of {enumeration}."), &[("value", value), ("enumeration", en)])
        }
        other => {
            return diagram_said(other).or_else(|| crate::engine_said::reason(other)).or_else(|| uis.iter().find_map(|ui| ui.said(uis, other)));
        }
    })
}

fn diagram_said(reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_diagram::commands::{ARRANGED, DIAGRAM_ELEMENT, NOTE, NOTE_LINK, STYLED};
    use archforge_diagram::project::{ELEMENT, NOTATION_ELEMENT};
    use archforge_diagram::rules::{MAX_COORD, MAX_SIZE, MIN_SIZE};
    use archforge_engine::{End, Reason};
    let between = |template: String| fmt(&template, &[("min", &MIN_SIZE.to_string()), ("max", &MAX_SIZE.to_string())]);
    Some(match reason {
        Reason::IdEmpty { kind: "diagram" } => tr("No diagram is given. Give its id."),
        Reason::IdEmpty { kind: "node" } => tr("No box is given. Give its id."),
        Reason::IdEmpty { kind: "edge" } => tr("No line is given. Give its id."),
        Reason::IdEmpty { kind: "label" } => tr("No label is given. Give its id."),
        Reason::IdEmpty { kind: STYLED } => tr("No diagram, box or line is given. Give its id."),
        Reason::NotA { kind: "diagram", name } => fmt(&tr("{name} is not a diagram."), &[("name", name)]),
        Reason::NotA { kind: "node", name } => fmt(&tr("{name} is not a box on a diagram."), &[("name", name)]),
        Reason::NotA { kind: "edge", name } => fmt(&tr("{name} is not a line on a diagram."), &[("name", name)]),
        Reason::NotA { kind: "label", name } => fmt(&tr("{name} is not a label on a line."), &[("name", name)]),
        Reason::NotA { kind: STYLED, name } => fmt(&tr("{name} is not a diagram, a box or a line."), &[("name", name)]),
        Reason::NotA { kind: DIAGRAM_ELEMENT, name } => fmt(&tr("{name} cannot have a diagram of this kind."), &[("name", name)]),
        Reason::SizeOutOfRange { side: "width" } => between(tr("The width is not between {min} and {max}.")),
        Reason::SizeOutOfRange { side: "height" } => between(tr("The height is not between {min} and {max}.")),
        Reason::NotShown { name } => fmt(&tr("A diagram of this kind does not show {name}."), &[("name", name)]),
        Reason::NotOnDiagram { name, diagram } => fmt(&tr("The diagram {diagram} does not show {name}."), &[("name", name), ("diagram", diagram)]),
        Reason::OutsideDiagram { name } => fmt(&tr("{name} is outside what this diagram shows."), &[("name", name)]),
        Reason::ShownAlready { name } => fmt(&tr("This diagram shows {name} already."), &[("name", name)]),
        Reason::OtherDiagram => tr("That box is on another diagram."),
        Reason::TooFew { kind: "node", min: 1 } => tr("Give at least one box."),
        Reason::TooFew { kind: STYLED, min: 1 } => tr("Give at least one diagram, box or line."),
        Reason::IdsExpected { kind: "node" } => tr("Give the boxes as a list of ids."),
        Reason::IdsExpected { kind: STYLED } => tr("Give the diagrams, boxes and lines as a list of ids."),
        Reason::NamedTwice { kind: "node" | STYLED, .. } => tr("An element is named twice. Name each element once."),
        Reason::TooMany { kind: "nesting level", max } => fmt(&tr("Boxes nest at most {max} deep."), &[("max", &max.to_string())]),
        Reason::ShowsElement => tr("This box shows an element and draws its text. Only a note takes a text of its own."),
        Reason::StraightLink => tr("A note's link is a straight line and does not bend."),
        Reason::NoRelationship => tr("A line between two elements shows a relationship. Name the relationship."),
        Reason::LacksEnd => tr("This element lacks an end, so no line shows it."),
        Reason::NotAtEnd { end: End::Source } => tr("The first box does not show the relationship's first end."),
        Reason::NotAtEnd { end: End::Target } => tr("The second box does not show the relationship's second end."),
        Reason::NotA { kind: NOTE, name } => fmt(&tr("This box shows {name}. Only a note links to a box or a line."), &[("name", name)]),
        Reason::Itself { relationship: NOTE_LINK, .. } => tr("A note does not link to itself."),
        Reason::NotLinkable => tr("A note links to a box that shows an element or to a relationship's line."),
        Reason::TargetOtherDiagram => tr("What the note links to is on another diagram."),
        Reason::Again { relationship: NOTE_LINK } => tr("The note is linked to it already."),
        Reason::LinkUnlabelled => tr("A note's link shows no element, so it takes no label."),
        Reason::Labelled { slot } => fmt(&tr("This line has the label text {slot} already."), &[("slot", slot)]),
        Reason::NotAColour { part: "fill" } => tr("Give the fill colour as #rrggbb, such as #3366cc."),
        Reason::NotAColour { part: "stroke" } => tr("Give the border or line colour as #rrggbb, such as #3366cc."),
        Reason::NotAColour { part: "text" } => tr("Give the text colour as #rrggbb, such as #3366cc."),
        Reason::TooFew { kind: ARRANGED, min: 1 } => tr("This diagram shows no box to arrange."),
        Reason::ArrangedTooFar => {
            let far = tr("Arranged, a box would land farther than {max} from the origin. Move the boxes nearer to it first.");
            fmt(&far, &[("max", &MAX_COORD.to_string())])
        }
        Reason::TooMany { kind: "waypoint", max } => fmt(&tr("A line bends at most {max} times."), &[("max", &max.to_string())]),
        Reason::NotRemovable { notation } => fmt(&tr("{notation} elements cannot be removed yet."), &[("notation", notation)]),
        Reason::ElementNotRemovable { name } => fmt(&tr("{name} cannot be removed yet."), &[("name", name)]),
        Reason::NotDescribable { notation } => fmt(&tr("{notation} elements cannot be described yet."), &[("notation", notation)]),
        Reason::TooFew { kind: ELEMENT, min: 1 } => tr("Give at least one element."),
        Reason::IdsExpected { kind: ELEMENT } => tr("Give the elements as a list of ids."),
        Reason::NamedTwice { kind: ELEMENT, .. } => tr("An element is named twice. Name each element once."),
        Reason::NotA { kind: NOTATION_ELEMENT, name } => fmt(&tr("{name} is not an element of any notation in this project."), &[("name", name)]),
        Reason::NotAPlainWord => tr("Use a plain word: lower case letters, digits, _, - and ., starting with a letter."),
        Reason::NotOneOf(no) => return not_one_of_said(no),
        _ => return None,
    })
}

fn not_one_of_said(no: &archforge_engine::NotOneOf) -> Option<String> {
    use archforge_engine::WordPlace;
    let known = no.known.join(", ");
    let args = [("word", no.word.as_str()), ("kinds", known.as_str()), ("slots", known.as_str())];
    Some(match (no.what, no.known.is_empty()) {
        (WordPlace::DiagramKind, false) => fmt(&tr("{word} is not a diagram kind. The kinds are {kinds}."), &args),
        (WordPlace::DiagramKind, true) => tr("This project holds no notation, so it knows no diagram kind."),
        (WordPlace::TextSlot, false) => fmt(&tr("This line has no label text {word}. It has {slots}."), &args),
        (WordPlace::TextSlot, true) => fmt(&tr("This line has no label text {word}. It has none."), &args),
        _ => return None,
    })
}

pub fn a_kind(uis: &[&'static dyn NotationUi], kind: &str) -> Option<String> {
    Some(match kind {
        "element" => tr_ctx("refusal", "an element"),
        "constraint" => tr_ctx("refusal", "a constraint"),
        "skill" => tr_ctx("refusal", "a skill"),
        _ => return uis.iter().find_map(|ui| ui.a_kind(kind)),
    })
}

pub const PAD: f32 = 16.0;
pub const FIELD: f32 = 28.0;
pub const ROW: f32 = 36.0;

pub fn reveal_cx(cx: &mut Ctx, ui: &egui::Ui, editor: Editor, card: Rect) {
    widgets::record_edit(ui, cx.registry, card);
    let Some(body) = cx.panels.body else { return };
    let Some(at) = cx.panels.reveal.iter().position(|(e, _)| *e == editor) else { return };
    let (_, refused) = cx.panels.reveal.remove(at);
    let part = if refused { Rect::from_min_max(pos2(card.left(), card.top().max(card.bottom() - body.height() + 16.0)), card.max) } else { card };
    cx.panels.scroll += into_view(body, part.translate(vec2(0.0, cx.panels.drawn - cx.panels.scroll)));
    ui.ctx().request_repaint();
}

pub fn into_view(body: Rect, part: Rect) -> f32 {
    let down = (part.bottom() + 8.0 - body.bottom()).min(part.top() - 8.0 - body.top());
    let up = body.top() + 8.0 - part.top();
    if down > 0.0 { down } else { -up.max(0.0) }
}

pub fn section_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, title: &str, add: Option<(&str, &str)>) -> Option<f32> {
    let paint = ui.painter();
    paint.rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 1.0)), 0.0, p.border);
    ux::text(paint, pos2(r.left() + PAD, y + 17.0), title, types::UI, p.text, Some((r.width() - 2.0 * PAD - 40.0).max(0.0)));
    if let Some((id, hint)) = add {
        let b = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
        ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(16.0)), &icons::PLUS, p.text_secondary);
        let resp = control_cx(cx, ui, id, "button", b, true).on_hover_text(tr(hint));
        focus_ring(paint, p, b, 6.0, &resp);
        if resp.clicked() {
            return None;
        }
    }
    Some(y + 50.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldOut {
    Idle,
    Commit,
    Cancel,
}

pub fn text_field_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    text: &mut String,
    limit: usize,
    take_focus: bool,
    commit_on_blur: bool,
) -> bool {
    edit_field_cx(cx, ui, p, at, width, id, label, text, limit, take_focus, commit_on_blur) == FieldOut::Commit
}

struct KeysAtStart;

impl egui::Plugin for KeysAtStart {
    fn debug_name(&self) -> &'static str {
        "archforge.keys-at-start"
    }

    fn input_hook(&mut self, ctx: &egui::Context, _input: &mut egui::RawInput) {
        let held = ctx.memory(|m| m.focused());
        ctx.data_mut(|d| d.insert_temp(widgets::egui_id("archforge.keys-at-start"), held));
    }
}

pub fn keys_at_start(ui: &egui::Ui) -> Option<egui::Id> {
    ui.ctx().add_plugin(KeysAtStart);
    ui.data(|d| d.get_temp::<Option<egui::Id>>(widgets::egui_id("archforge.keys-at-start"))).flatten()
}

impl State {
    pub fn begin_frame(&mut self) {
        if self.menu_unanswered.take().is_some_and(|menu| self.menu == Some(menu)) {
            self.close_menu();
        }
        self.menu_out_of_sight = self.menu_at_start && !std::mem::take(&mut self.menu_drawn);
        self.menu_at_start = self.menu.is_some() || self.picker.is_some();
        self.escape_elsewhere = false;
        self.open_elsewhere = false;
    }

    pub fn menu_open(&self) -> bool {
        !self.menu_out_of_sight && (self.menu.is_some() || self.picker.is_some())
    }

    pub fn menu_open_this_frame(&self) -> bool {
        self.menu_open() || (self.menu_at_start && !self.menu_out_of_sight)
    }

    pub fn open_this_frame(&self) -> bool {
        self.menu_open_this_frame() || self.open_elsewhere
    }

    pub fn keys_free(&self, ui: &egui::Ui) -> bool {
        !self.open_this_frame() && keys_at_start(ui).is_none()
    }

    pub fn draws_menu(&mut self) {
        self.menu_drawn = true;
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
        self.menu_reached = None;
        self.menu_reached_rows = None;
        self.menu_unsure = None;
    }

    pub fn swap_menu(&mut self, other: &mut MenuKept) {
        std::mem::swap(&mut self.menu, &mut other.menu);
        std::mem::swap(&mut self.menu_scroll, &mut other.scroll);
        std::mem::swap(&mut self.menu_reached, &mut other.reached);
        std::mem::swap(&mut self.menu_reached_rows, &mut other.reached_rows);
        std::mem::swap(&mut self.menu_ordinals, &mut other.ordinals);
        std::mem::swap(&mut self.menu_unsure, &mut other.unsure);
    }
}

pub fn escape_gives_up(cx: &mut Ctx, ui: &egui::Ui, own: usize) -> bool {
    let held = keys_at_start(ui);
    let pressed: Vec<egui::Modifiers> = ui.input(|i| {
        let escape = |e: &egui::Event| match e {
            egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, modifiers, .. } => Some(*modifiers),
            _ => None,
        };
        i.events.iter().filter_map(escape).collect()
    });
    if pressed.is_empty() {
        return false;
    }
    if pressed.iter().any(|held| held.is_none()) {
        cx.panels.menu_unanswered = cx.panels.menu;
    }
    let free = !cx.panels.escape_elsewhere && !cx.panels.menu_open_this_frame();
    free && held.is_none_or(|id| cx.registry.drew_since(own, id)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

pub fn edit_field_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    text: &mut String,
    limit: usize,
    take_focus: bool,
    commit_on_blur: bool,
) -> FieldOut {
    let paint = ui.painter().clone();
    ux::text(&paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, cx.registry, id, "field", field);
    let inner = field_inner(ui, field);
    let eid = widgets::egui_id(id);
    let cancel = commit_on_blur && ui.memory(|m| m.has_focus(eid)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let just_cancelled = ui.data_mut(|d| d.remove_temp::<bool>(eid.with("cancelled"))).unwrap_or(false);
    if cancel {
        ui.memory_mut(|m| m.surrender_focus(eid));
        ui.data_mut(|d| d.insert_temp(eid.with("cancelled"), true));
    }
    widgets::typing_for(ui.ctx(), eid, cx.panels.notice_for.filter(|_| commit_on_blur));
    if take_focus {
        widgets::forget_typing(ui.ctx(), eid);
    }
    let filter = egui::EventFilter { escape: commit_on_blur, horizontal_arrows: true, vertical_arrows: true, tab: false };
    let edit = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .event_filter(filter)
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(label);
    if take_focus {
        out.response.request_focus();
    }
    if out.response.has_focus() {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
    }
    let enter = (out.response.has_focus() || out.response.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if cancel {
        FieldOut::Cancel
    } else if enter || (commit_on_blur && out.response.lost_focus() && !just_cancelled) {
        FieldOut::Commit
    } else {
        FieldOut::Idle
    }
}

#[allow(clippy::too_many_arguments, reason = "a field is drawn at its place with its words and what is typed into it")]
pub fn filter_field_in(
    registry: &mut widgets::Registry,
    ui: &mut egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    hint: &str,
    text: &mut String,
    limit: usize,
) -> Response {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 8.0, p.page);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    widgets::record_visible(ui, registry, id, "field", field);
    let inner = field_inner(ui, field.with_min_x(field.left() + 22.0));
    let edit = egui::TextEdit::singleline(text)
        .id(widgets::egui_id(id))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(hint).color(p.text_secondary).font(types::SMALL.font()))
        .char_limit(limit)
        .desired_width(inner.width());
    ui.put(inner, edit).accessible_name(hint)
}

pub fn field_inner(ui: &egui::Ui, field: Rect) -> Rect {
    let row = ui.fonts_mut(|f| f.row_height(&types::SMALL.font()));
    Rect::from_min_max(
        pos2(field.left() + 8.0, field.center().y - row / 2.0),
        pos2((field.right() - 8.0).max(field.left() + 8.0), field.center().y + row / 2.0),
    )
}

pub fn select_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    value: &str,
    menu: MenuId,
) -> Rect {
    let paint = ui.painter();
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid(paint, field.left() + 8.0, field.center().y, value, types::SMALL, p.text, Some((width - 36.0).max(0.0)));
    ux::icon_mid(paint, pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(format!("{label}: {value}"));
    focus_ring(paint, p, field, 6.0, &resp);
    select_pressed(cx, ui, &resp, menu);
    field
}

pub fn select_pressed(cx: &mut Ctx, ui: &egui::Ui, resp: &egui::Response, menu: MenuId) {
    let open = cx.panels.menu == Some(menu);
    if resp.clicked() && !(open && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        cx.panels.menu = if open { None } else { Some(menu) };
    }
    let filter = egui::EventFilter { escape: open, horizontal_arrows: open, vertical_arrows: open, tab: false };
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
}

pub fn path_select_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    parts: &[String],
    menu: MenuId,
) -> Rect {
    owner_select_field_cx(cx, ui, p, at, width, id, label, parts, "", menu)
}

#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub fn owner_select_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    parts: &[String],
    kind: &str,
    menu: MenuId,
) -> Rect {
    let paint = ui.painter();
    let whole = widgets::row_name([parts.join(PATH_SEP).as_str(), kind]);
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    let room = (width - 36.0).max(0.0);
    let after = (!kind.is_empty()).then(|| ux::galley(paint, &format!(" · {kind}"), types::SMALL, p.text, Some(room / 2.0)));
    let (x, y) = (field.left() + 8.0, field.center().y);
    let left = room - after.as_ref().map_or(0.0, |after| after.size().x);
    let (path, _) = ux::text_mid_front(paint, x, y, parts, PATH_SEP, types::SMALL, p.text, left);
    if let Some(after) = after {
        paint.galley(pos2(path.right(), path.top()), after, p.text.into());
    }
    ux::icon_mid(paint, pos2(field.right() - 14.0, y), &icons::CHEVRON_DOWN, p.text_secondary);
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(format!("{label}: {whole}"));
    let resp = if whole.is_empty() { resp } else { resp.on_hover_text(&whole) };
    focus_ring(paint, p, field, 6.0, &resp);
    select_pressed(cx, ui, &resp, menu);
    field
}

pub fn path_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    kind: &str,
    parts: &[String],
) -> Rect {
    let paint = ui.painter();
    let width = width.max(0.0);
    let path = parts.join(PATH_SEP);
    let what = |name: &str| if kind.is_empty() { name.to_string() } else { fmt(&tr("{kind} · {name}"), &[("kind", kind), ("name", name)]) };
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width, 2.0 * PATH_LINE));
    let name = parts.last().map(String::as_str).unwrap_or_default();
    ux::text_mid(paint, field.left(), field.top() + PATH_LINE / 2.0, &what(name), types::SMALL, p.text, Some(width));
    ux::text_mid_front(paint, field.left(), field.bottom() - PATH_LINE / 2.0, parts, PATH_SEP, types::SMALL, p.text_secondary, width);
    widgets::record_visible(ui, cx.registry, id, "field", field);
    let resp = ui.interact(field, widgets::egui_id(id), Sense::hover()).accessible_name(format!("{label}: {}", what(&path)));
    if !path.is_empty() {
        let _ = resp.on_hover_text(&path);
    }
    field
}

const PATH_LINE: f32 = 16.0;

pub struct Combo<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub name: &'a str,
    pub placeholder: &'a str,
    pub options: &'a [&'a str],
    pub current: Option<usize>,
    pub pick: &'a str,
    pub pick_name: &'a str,
    pub hint: &'a str,
    pub clear: &'a str,
    pub refused: Option<&'a str>,
    pub menu: MenuId,
    pub limit: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComboOut {
    Idle,
    Commit,
    Pick(usize),
    Cancel,
}

const COMBO_W: f32 = 160.0;
const COMBO_MAX_W: f32 = 264.0;
fn combo_height(n: usize) -> f32 {
    n as f32 * 30.0 + 78.0
}

pub fn editable_select_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, text: &mut String, c: &Combo) -> ComboOut {
    let paint = ui.painter().clone();
    ux::text(&paint, at, c.label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, cx.registry, c.id, "field", field);
    let eid = widgets::egui_id(c.id);
    let rows = c.options.len() + 1;
    let hint_w = ux::galley(&paint, c.hint, types::CAPTION, p.text_secondary, None).size().x;
    let list_w = (hint_w + 24.0).clamp(COMBO_W, COMBO_MAX_W);
    let list = ux::drop_rect(ui, field, field.right() - list_w, vec2(list_w, combo_height(c.options.len())));
    let was_open = cx.panels.menu == Some(c.menu);
    let focused = ui.memory(|m| m.has_focus(eid));
    let mut out = ComboOut::Idle;
    if was_open {
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::ArrowDown)) {
            cx.panels.highlight = Some(cx.panels.highlight.map_or(0, |h| (h + 1).min(rows - 1)));
        }
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::ArrowUp)) {
            cx.panels.highlight = Some(cx.panels.highlight.map_or(0, |h| h.saturating_sub(1)));
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            out = cx.panels.highlight.map_or(ComboOut::Commit, ComboOut::Pick);
            cx.panels.menu = None;
        }
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape)) {
            cx.panels.menu = None;
        }
    } else if focused {
        let open = crate::actions::Keys { modifiers: egui::Modifiers::ALT, key: egui::Key::ArrowDown };
        if ui.input_mut(|i| crate::actions::take(i, &open)) {
            cx.panels.menu = Some(c.menu);
            cx.panels.highlight = c.current;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            out = ComboOut::Cancel;
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
    }
    let chevron = Rect::from_min_size(pos2(field.right() - 28.0, field.top()), vec2(28.0, FIELD));
    let inner = field_inner(ui, field);
    let inner = Rect::from_min_max(inner.min, pos2((chevron.left() - 2.0).max(inner.left()), inner.bottom()));
    let filter = egui::EventFilter { escape: true, horizontal_arrows: true, vertical_arrows: true, tab: false };
    let edit = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .char_limit(c.limit)
        .hint_text(egui::RichText::new(c.placeholder).color(p.text_muted).font(types::SMALL.font()))
        .event_filter(filter)
        .desired_width(inner.width());
    let resp = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner))).response;
    if resp.changed() && cx.panels.menu == Some(c.menu) {
        cx.panels.highlight = None;
    }
    let open = cx.panels.menu == Some(c.menu);
    let reached = cx.panels.highlight.filter(|_| open).map(|h| {
        let row = if h < c.options.len() { format!("{}.menu.{h}", c.id) } else { format!("{}.menu.clear", c.id) };
        widgets::egui_id(&row).accesskit_id()
    });
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_label(c.name);
        node.set_expanded(open);
        if let Some(row) = reached {
            node.set_active_descendant(row);
        }
        if let Some(why) = c.refused {
            node.set_description(why);
            node.set_invalid(egui::accesskit::Invalid::True);
        }
    });
    let pressed_in =
        |r: Rect| ui.input(|i| (i.pointer.any_pressed() || i.pointer.any_released()) && i.pointer.interact_pos().is_some_and(|o| r.contains(o)));
    let own = pressed_in(chevron) || (was_open && pressed_in(list));
    if out == ComboOut::Idle && resp.lost_focus() {
        if own {
            ui.memory_mut(|m| m.request_focus(eid));
        } else {
            out = ComboOut::Commit;
            if cx.panels.menu == Some(c.menu) {
                cx.panels.menu = None;
            }
        }
    }
    let ring = if c.refused.is_some() { Some(p.danger) } else { (resp.has_focus() || cx.panels.menu == Some(c.menu)).then_some(p.focus) };
    if let Some(ink) = ring {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, ink), StrokeKind::Inside);
    }
    ux::icon_mid(&paint, pos2(field.right() - 16.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    if control_cx(cx, ui, &format!("{}.menu", c.id), "button", chevron, true).on_hover_text(c.pick).accessible_name(c.pick_name).clicked() {
        if cx.panels.menu == Some(c.menu) {
            cx.panels.menu = None;
        } else {
            cx.panels.menu = Some(c.menu);
            cx.panels.highlight = c.current;
            ui.memory_mut(|m| m.request_focus(eid));
        }
    }
    if cx.panels.menu == Some(c.menu)
        && let Some(k) = menu_layer(cx, ui, &format!("{}.menu", c.id), list, |cx, ui| combo_menu(cx, ui, p, field, list, c))
    {
        out = ComboOut::Pick(k);
    }
    out
}

fn combo_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, r: Rect, c: &Combo) -> Option<usize> {
    let paint = ui.painter();
    ux::shadow(paint, r, 8.0, p.shadow);
    paint.rect_filled(r, 8.0, p.surface);
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let n = c.options.len();
    let rows = c.options.iter().copied().enumerate().map(|(i, o)| (i, o.to_string(), 4.0 + i as f32 * 30.0, format!("{}.menu.{i}", c.id)));
    let clear = (n, c.clear.to_string(), 4.0 + n as f32 * 30.0 + 40.0, format!("{}.menu.clear", c.id));
    let mut picked = None;
    for (i, word, top, id) in rows.chain([clear]) {
        let row = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + top), vec2(r.width() - 8.0, 30.0));
        let resp = control_cx(cx, ui, &id, "menu-item", row, true).accessible_name(word.as_str());
        let on = c.current == Some(i);
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_selected(on));
        if on {
            paint.rect_filled(row, 5.0, p.accent_tint);
        } else if resp.hovered() || cx.panels.highlight == Some(i) {
            paint.rect_filled(row, 5.0, p.page);
        }
        if on && cx.panels.highlight == Some(i) {
            paint.rect_stroke(row, 5.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
        }
        ux::text(paint, row.min + vec2(10.0, 7.5), &word, types::SMALL, p.text, Some((row.width() - 40.0).max(0.0)));
        if on {
            ux::icon_in(paint, Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), Vec2::splat(14.0)), &icons::TICK, p.accent);
        }
        if resp.clicked() {
            picked = Some(i);
        }
    }
    ux::text(paint, pos2(r.left() + 12.0, r.top() + 4.0 + n as f32 * 30.0 + 10.0), c.hint, types::CAPTION, p.text_secondary, Some(r.width() - 24.0));
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| r.contains(pos) || anchor.contains(pos)));
    if picked.is_some() || outside {
        cx.panels.menu = None;
    }
    picked
}

pub fn menu_layer<R>(cx: &mut Ctx, ui: &egui::Ui, id: &str, r: Rect, add: impl FnOnce(&mut Ctx, &mut egui::Ui) -> R) -> R {
    cx.panels.draws_menu();
    ux::overlay(ui, widgets::egui_id(&format!("{id}.layer")), r, |ui| add(cx, ui))
}

pub fn menu_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, items: &[String]) -> Option<usize> {
    menu_frame(cx, ui, p, anchor, id, MenuRows { items, ..MenuRows::default() }, 0.0)
}

pub fn menu_noted_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    anchor: Rect,
    id: &str,
    items: &[String],
    notes: &[String],
    note_parts: &[Vec<String>],
) -> Option<usize> {
    let width = noted_width(ui, p, items, notes);
    menu_frame(cx, ui, p, anchor, id, MenuRows { items, notes, note_parts, ..MenuRows::default() }, width)
}

#[allow(clippy::too_many_arguments, reason = "a menu is drawn under its field with its id, its rows and what they are of")]
pub fn menu_paths_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, paths: &[Vec<String>], of: &[Uuid]) -> Option<usize> {
    let items: Vec<String> = paths.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let ids: Vec<String> = of.iter().map(Uuid::to_string).collect();
    let width = widest(ui, p, items.iter());
    menu_frame(cx, ui, p, anchor, id, MenuRows { items: &items, item_parts: paths, ids: &ids, ..MenuRows::default() }, width)
}

pub fn widest<T: AsRef<str>>(ui: &egui::Ui, p: &Palette, texts: impl Iterator<Item = T>) -> f32 {
    let measure = |t: T| 8.0 + 10.0 + ux::galley(ui.painter(), t.as_ref(), types::SMALL, p.text, None).size().x + 10.0;
    texts.take(MAX_MEASURED).map(measure).fold(0.0, f32::max)
}

#[derive(Default)]
pub struct Filtered<'a> {
    pub line: &'a str,
    pub typed: bool,
    pub items: &'a [String],
    pub notes: &'a [String],
    pub note_parts: &'a [Vec<String>],
    pub keys: &'a [&'a str],
    pub ids: &'a [String],
    pub icons: &'a [Option<&'static ux::Icon>],
    pub item_parts: &'a [Vec<String>],
    pub notes_kept: bool,
    pub refused: &'a [bool],
    pub current: Option<usize>,
    pub widest: f32,
    pub none: &'a str,
}

pub fn menu_filtered_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>) -> Option<usize> {
    filtered(cx, ui, p, anchor, id, menu, false).0
}

pub fn menu_held_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>) -> Headed {
    let (picked, card) = filtered(cx, ui, p, anchor, id, menu, true);
    if let Some(row) = menu_active(cx.panels, id) {
        ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| node.set_active_descendant(row.accesskit_id()));
    }
    menu_did(ui, picked, false, &[anchor, card])
}

pub fn menu_active(panels: &State, id: &str) -> Option<egui::Id> {
    panels.menu_reached_rows.as_ref().filter(|reached| reached.menu == id)?.drawn
}

pub fn menu_reach(panels: &mut State, id: &str, reached: Option<usize>) {
    panels.menu_reached = reached.map(|i| (id.to_string(), i));
    (panels.menu_reached_rows, panels.menu_scroll) = (None, None);
}

fn filtered(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>, unseen: bool) -> (Option<usize>, Rect) {
    let width = menu_width(ui, anchor, menu.widest + TICK + if menu.icons.iter().all(Option::is_none) { 0.0 } else { ROW_ICON });
    let head = if menu.line.is_empty() { 0.0 } else { FILTER_LINE };
    let none = (menu.items.is_empty() && !menu.none.is_empty())
        .then(|| ux::galley_rows(ui.painter(), menu.none, types::SMALL, p.text_muted, Some((width - 28.0).max(0.0)), 4));
    let body = none.as_ref().map_or(menu.items.len() as f32 * MENU_ROW, |g| g.size().y + 12.0);
    let m = menu_rect(ui, anchor, vec2(width, head + 8.0 + body), head + 8.0 + none.as_ref().map_or(MENU_ROW, |_| body));
    let rows = MenuRows {
        items: menu.items,
        notes: menu.notes,
        notes_at: if menu.notes_kept { NotesAt::EndKept } else { NotesAt::Text },
        icons: menu.icons,
        item_parts: menu.item_parts,
        note_parts: menu.note_parts,
        keys: menu.keys,
        ids: menu.ids,
        refused: menu.refused,
        current: menu.current,
        unseen,
        ..MenuRows::default()
    };
    let picked = menu_layer(cx, ui, id, m, |cx, ui| {
        let paint = ui.painter().clone();
        menu_card(&paint, p, m);
        let under = Rect::from_min_max(pos2(m.left(), m.top() + head), m.max);
        if head > 0.0 {
            let line = Rect::from_min_max(m.min, pos2(m.right(), under.top()));
            let ink = if menu.typed { p.text_secondary } else { p.text_muted };
            let shown =
                ux::text_mid(&paint, line.left() + 14.0, line.center().y + 3.0, menu.line, types::CAPTION, ink, Some((width - 28.0).max(0.0)));
            input_method_at(ui, line, if menu.typed { shown.right() } else { shown.left() });
            widgets::record_visible(ui, cx.registry, &format!("{id}.filter"), "label", line);
            let _ = ui.interact(line, widgets::egui_id(&format!("{id}.filter")), Sense::hover()).accessible_name(menu.line);
        }
        if let Some(g) = none {
            paint.galley(under.min + vec2(14.0, 10.0), g, p.text_muted.into());
            widgets::announce(ui, cx.registry, &format!("{id}.none"), under, menu.none);
        }
        menu_body(cx, ui, p, &[anchor, m], under, id, rows)
    });
    (picked, m)
}

#[derive(Default)]
pub struct ListRow {
    pub icon: Option<&'static ux::Icon>,
    pub parts: Vec<String>,
    pub owner: Vec<String>,
    pub note: String,
    pub refused: bool,
}

impl ListRow {
    fn said(&self) -> String {
        let name = self.parts.join(PATH_SEP);
        match self.owner.as_slice() {
            [] => name,
            owner => fmt(&tr("{name} · {where}"), &[("name", &name), ("where", &owner.join(PATH_SEP))]),
        }
    }
}

#[derive(Clone, Copy)]
pub struct MenuList<'a> {
    pub ids: &'a [Uuid],
    pub row: &'a dyn Fn(usize) -> Option<ListRow>,
    pub telling: &'a dyn Fn(usize) -> Vec<usize>,
    pub beside: &'a dyn Fn(usize, usize) -> Vec<&'a str>,
    pub none: &'a str,
    pub off: bool,
}

pub fn menu_list_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, id: &str, list: MenuList<'_>) -> Option<usize> {
    let window = ui.ctx().content_rect();
    let rows = MenuRows { notes_at: NotesAt::EndKept, off: list.off, unseen: true, list: Some(list), ..MenuRows::default() };
    let picked = menu_body(cx, ui, p, &[window], r, id, rows);
    if list.ids.is_empty() {
        let within = r.shrink2(vec2(20.0, 0.0));
        let none = ux::galley_rows(ui.painter(), list.none, types::SMALL, p.text_secondary, Some(within.width()), 4);
        widgets::announce(ui, cx.registry, &format!("{id}.none"), Rect::from_min_size(within.min, none.size()), list.none);
        ui.painter().galley(within.min, none, p.text_secondary.into());
    }
    picked
}

pub fn menu_list_height(rows: usize) -> f32 {
    LIST_ROWS.whole(rows)
}

pub fn menu_list_changed(panels: &mut State, id: &str, height: f32, before: &[Uuid], now: &[Uuid]) {
    let Some(was) = panels.menu_scroll.as_ref().filter(|(of, _)| of == id).map(|(_, offset)| *offset) else { return };
    let place: std::collections::HashMap<Uuid, usize> = now.iter().enumerate().map(|(i, row)| (*row, i)).collect();
    let still = |i: usize| before.get(i).and_then(|row| place.get(row)).copied();
    let top = (LIST_ROWS.first(was)..before.len()).find_map(|i| Some(still(i)? as f32 - i as f32));
    let mut offset = was + top.unwrap_or_default() * LIST_ROWS.step;
    if let Some((_, reached)) = panels.menu_reached.as_ref().filter(|(of, _)| of == id) {
        let seen = LIST_ROWS.into_sight(*reached, was, height) == was;
        let now = still(*reached);
        if let Some(row) = now.filter(|_| seen) {
            offset = LIST_ROWS.into_sight(row, offset, height);
        }
        panels.menu_reached = now.map(|row| (id.to_string(), row));
    }
    panels.menu_scroll = Some((id.to_string(), offset));
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum NotesAt {
    #[default]
    Text,
    End,
    EndKept,
}

#[derive(Clone, Copy, Default)]
struct MenuRows<'a> {
    items: &'a [String],
    icons: &'a [Option<&'static ux::Icon>],
    notes: &'a [String],
    notes_at: NotesAt,
    item_parts: &'a [Vec<String>],
    note_parts: &'a [Vec<String>],
    marks: &'a [Option<String>],
    keys: &'a [&'a str],
    ids: &'a [String],
    refused: &'a [bool],
    current: Option<usize>,
    off: bool,
    unseen: bool,
    list: Option<MenuList<'a>>,
}

#[derive(Clone, Copy)]
struct RowSizes {
    step: f32,
    tall: f32,
    above: f32,
    beside: f32,
    icon: f32,
    text: f32,
}

const MENU_ROWS: RowSizes = RowSizes { step: MENU_ROW, tall: MENU_ROW, above: 4.0, beside: 4.0, icon: 18.0, text: 10.0 + ROW_ICON };
const LIST_ROWS: RowSizes = RowSizes { step: 36.0, tall: 32.0, above: 0.0, beside: 8.0, icon: 15.0, text: 28.0 };

impl RowSizes {
    fn whole(self, rows: usize) -> f32 {
        2.0 * self.above + (rows as f32 * self.step - (self.step - self.tall)).max(0.0)
    }

    fn top(self, row: usize) -> f32 {
        self.above + row as f32 * self.step
    }

    fn first(self, offset: f32) -> usize {
        (offset / self.step).floor().max(0.0) as usize
    }

    fn into_sight(self, row: usize, offset: f32, height: f32) -> f32 {
        menu_into_sight(offset, height, self.above, (self.top(row), self.top(row) + self.tall))
    }
}

fn menu_frame(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, rows: MenuRows<'_>, wanted: f32) -> Option<usize> {
    let r = menu_rect(ui, anchor, vec2(menu_width(ui, anchor, wanted), 8.0 + rows.items.len() as f32 * MENU_ROW), 8.0 + MENU_ROW);
    menu_layer(cx, ui, id, r, |cx, ui| {
        menu_card(ui.painter(), p, r);
        menu_body(cx, ui, p, &[anchor, r], r, id, rows)
    })
}

fn menu_width(ui: &egui::Ui, anchor: Rect, wanted: f32) -> f32 {
    wanted.max(anchor.width()).min((ui.ctx().content_rect().width() - 16.0).max(anchor.width()))
}

fn menu_rect(ui: &egui::Ui, anchor: Rect, size: Vec2, least: f32) -> Rect {
    let window = ui.ctx().content_rect();
    let (below, above) = (window.bottom() - 8.0 - (anchor.bottom() + 4.0), anchor.top() - 4.0 - (window.top() + 8.0));
    let left = anchor.left().min(window.right() - 8.0 - size.x).max(window.left() + 8.0);
    if size.y <= below.max(0.0) || (size.y > above && below >= above) {
        Rect::from_min_size(pos2(left, anchor.bottom() + 4.0), vec2(size.x, size.y.min(below.max(least))))
    } else {
        let height = size.y.min(above.max(least));
        Rect::from_min_size(pos2(left, anchor.top() - 4.0 - height), vec2(size.x, height))
    }
}

fn menu_card(paint: &egui::Painter, p: &Palette, r: Rect) {
    ux::shadow(paint, r, 8.0, p.shadow);
    paint.rect_filled(r, 8.0, p.surface);
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
}

pub struct MenuHead<'a> {
    pub title: &'a str,
    pub line: &'a str,
    pub line_id: &'a str,
    pub parts: &'a [String],
    pub note: Option<&'a str>,
    pub refusal: Option<&'a str>,
    pub cancel: Option<&'a str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowDetail {
    pub path: Vec<String>,
    pub mark: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Headed {
    Open,
    Picked(usize),
    Closed { outside: bool },
}

#[allow(clippy::too_many_arguments, reason = "a menu is drawn at its point, inside its bounds, for its heading and rows")]
pub fn menu_headed_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    bounds: Rect,
    at: Pos2,
    id: &str,
    head: &MenuHead<'_>,
    items: &[String],
    keys: &[&str],
    details: &[RowDetail],
) -> (Headed, Rect) {
    let width = 380.0_f32.min((bounds.width() - 16.0).max(0.0));
    let note = head.note.map(|n| ux::galley_rows(ui.painter(), n, types::SMALL, p.text_secondary, Some((width - 32.0).max(0.0)), 3));
    let head_height = note.as_ref().map_or(72.0, |g| 67.0 + g.size().y + 13.0);
    let refusal = head.refusal.map(|why| ux::galley_rows(ui.painter(), why, types::SMALL, p.text, Some((width - 74.0).max(0.0)), 6));
    let refusal_height = refusal.as_ref().map_or(0.0, |g| 11.0 + g.size().y + 16.0 + 16.0);
    let below = refusal_height + if head.cancel.is_some() { 8.0 + FIELD + 12.0 } else { 0.0 };
    let height = (head_height + 8.0 + items.len() as f32 * MENU_ROW + below).min((bounds.height() - 16.0).max(0.0));
    let x = at.x.min(bounds.right() - 8.0 - width).max(bounds.left() + 8.0);
    let y = at.y.min(bounds.bottom() - 8.0 - height).max(bounds.top() + 8.0);
    let m = Rect::from_min_size(pos2(x, y), vec2(width, height));
    let headed = height >= head_height + 8.0 + MENU_ROW + below;
    let paths: Vec<Vec<String>> = details.iter().map(|d| d.path.clone()).collect();
    let notes: Vec<String> = paths.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let marks: Vec<Option<String>> = details.iter().map(|d| d.mark.clone()).collect();
    let rows = MenuRows {
        items,
        notes: &notes,
        notes_at: NotesAt::End,
        note_parts: &paths,
        marks: &marks,
        keys,
        off: head.refusal.is_some(),
        ..MenuRows::default()
    };
    let mut cancelled = false;
    let picked = ux::overlay(ui, crate::widgets::egui_id(&format!("{id}.layer")), m, |ui| {
        let paint = ui.painter().clone();
        menu_card(&paint, p, m);
        let said = |path: &str| fmt(head.line, &[("path", path)]);
        let whole = said(&head.parts.join(PATH_SEP));
        if !headed {
            let mut both = fmt(&tr("{name} · {where}"), &[("name", head.title), ("where", &whole)]);
            if let Some(why) = head.refusal {
                both = fmt(&tr("{name} · {where}"), &[("name", &both), ("where", why)]);
            }
            widgets::name_text(ui.interact(m, widgets::egui_id(head.line_id), Sense::hover()), &both);
            return menu_body(cx, ui, p, &[m], m, id, rows);
        }
        let room = (width - 32.0).max(0.0);
        ux::text(&paint, m.min + vec2(16.0, 16.0), head.title, types::BODY, p.text, Some(room));
        let fits = |t: &str| ux::galley(&paint, &said(t), types::SMALL, p.text, None).size().x <= room;
        let (shown, _) = ux::cut_front(head.parts, PATH_SEP, fits);
        let line = ux::text(&paint, m.min + vec2(16.0, 43.0), &said(&shown), types::SMALL, p.text, Some(room));
        widgets::record_visible(ui, cx.registry, head.line_id, "label", line);
        let _ = ui.interact(line, widgets::egui_id(head.line_id), Sense::hover()).accessible_name(whole.as_str()).on_hover_text(whole);
        if let (Some(g), Some(said)) = (note, head.note) {
            let at = m.min + vec2(16.0, 67.0);
            let area = Rect::from_min_size(at, g.size());
            paint.galley(at, g, p.text_secondary.into());
            widgets::record_visible(ui, cx.registry, &format!("{id}.note"), "text", area);
            let _ = ui.interact(area, widgets::egui_id(&format!("{id}.note")), Sense::hover()).accessible_name(said);
        }
        if let Some(words) = head.cancel {
            let b = Rect::from_min_size(pos2(m.right() - 16.0 - FIELD, m.bottom() - 12.0 - FIELD), Vec2::splat(FIELD));
            let resp = control_cx(cx, ui, &format!("{id}.cancel"), "button", b, true).accessible_name(words).on_hover_text(words);
            paint.rect_filled(b, 6.0, if resp.hovered() { p.page } else { p.surface });
            paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
            ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::CLOSE, p.text_secondary);
            focus_ring(&paint, p, b, 6.0, &resp);
            cancelled = resp.clicked();
        }
        let foot = m.bottom() - below;
        if let (Some(g), Some(why)) = (refusal, head.refusal) {
            let card = Rect::from_min_size(pos2(m.left() + 16.0, foot + 11.0), vec2(width - 32.0, g.size().y + 16.0));
            paint.rect_filled(card, 6.0, p.danger_tint);
            ux::icon_in(&paint, Rect::from_min_size(card.min + vec2(10.0, 9.0), Vec2::splat(14.0)), &icons::WARNING, p.danger);
            paint.galley(card.min + vec2(32.0, 8.0), g, p.text.into());
            widgets::record_visible(ui, cx.registry, &format!("{id}.refusal"), "text", card);
            let _ = ui.interact(card, widgets::egui_id(&format!("{id}.refusal")), Sense::hover()).accessible_name(why);
        }
        menu_body(cx, ui, p, &[m], Rect::from_min_max(pos2(m.left(), m.top() + head_height), pos2(m.right(), foot)), id, rows)
    });
    if cancelled {
        (cx.panels.menu_reached, cx.panels.menu_reached_rows, cx.panels.menu_unsure) = (None, None, None);
    }
    (menu_did(ui, picked, cancelled, &[m]), m)
}

fn menu_did(ui: &egui::Ui, picked: Option<usize>, cancelled: bool, inside: &[Rect]) -> Headed {
    let outside = pressed_outside(ui, inside);
    match picked {
        Some(i) => Headed::Picked(i),
        None if cancelled || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) => Headed::Closed { outside },
        None => Headed::Open,
    }
}

fn pressed_outside(ui: &egui::Ui, inside: &[Rect]) -> bool {
    ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| inside.iter().any(|r| r.contains(pos))))
}

const MENU_ROW: f32 = 30.0;
const READABLE: f32 = 48.0;
const OWNER_LEAST: f32 = 0.4;
const WHOLE_PATH: f32 = 320.0;
const FILTER_LINE: f32 = 24.0;
const TICK: f32 = 22.0;
const ROW_ICON: f32 = 24.0;

pub fn menu_offset(panels: &State, ui: &egui::Ui, id: &str, r: Rect) -> f32 {
    let kept = panels.menu_scroll.as_ref().filter(|(of, _)| of == id).map_or(0.0, |(_, o)| *o);
    let over = ui.input(|i| i.pointer.hover_pos().is_some_and(|at| r.contains(at)));
    if over { kept - ui.input(|i| i.smooth_scroll_delta.y) } else { kept }
}

pub fn menu_into_sight(offset: f32, height: f32, inset: f32, (top, bottom): (f32, f32)) -> f32 {
    if top < offset + inset {
        top - inset
    } else if bottom > offset + height - inset {
        bottom - height + inset
    } else {
        offset
    }
}

const TWIN_HOLD: f64 = 0.5;
const MAX_NOTED: usize = 64;
const MAX_MEASURED: usize = 256;

fn noted_width(ui: &egui::Ui, p: &Palette, items: &[String], notes: &[String]) -> f32 {
    let paint = ui.painter();
    let measure = |t: &str| ux::galley(paint, t, types::SMALL, p.text, None).size().x;
    items
        .iter()
        .zip(notes)
        .filter(|(_, n)| !n.is_empty())
        .take(MAX_NOTED)
        .map(|(item, note)| 8.0 + 10.0 + measure(item) + 6.0 + measure(note) + 10.0)
        .fold(0.0, f32::max)
}

fn menu_body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, inside: &[Rect], r: Rect, id: &str, rows_of: MenuRows<'_>) -> Option<usize> {
    let MenuRows { items, icons, notes, notes_at, item_parts, note_parts, marks, keys, ids, refused, current, off, unseen, list } = rows_of;
    let paint = ui.painter();
    let (sizes, count) = list.map_or((MENU_ROWS, items.len()), |list| (LIST_ROWS, list.ids.len()));
    let most = (sizes.whole(count) - r.height()).max(0.0);
    let mut offset = menu_offset(cx.panels, ui, id, r);
    let key_of = |i: usize| match list.map(|list| list.ids.get(i).map(Uuid::to_string)) {
        Some(id) => Some((Cow::from(id?), "")),
        None => match ids.get(i).map(String::as_str).or_else(|| keys.get(i).copied()) {
            Some(key) => Some((Cow::from(key), "")),
            None => items.get(i).map(|text| (Cow::from(text), notes.get(i).map_or("", String::as_str))),
        },
    };
    fn as_key(k: &(String, String)) -> (Cow<'_, str>, &str) {
        (Cow::from(&k.0), k.1.as_str())
    }
    let drawn = cx.panels.menu_reached_rows.clone().filter(|d| d.menu == id);
    let mut reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == id).map(|(_, i)| *i);
    let fingerprint = list.is_none().then(|| egui::Id::unique((id, items, notes, keys, ids)).value());
    let before = cx.panels.menu_ordinals.as_ref().filter(|o| o.menu == id && fingerprint.is_some_and(|rows| o.rows != rows));
    if let (Some(before), Some(d)) = (before, &drawn) {
        let twin_before = before.twins.iter().any(|twin| as_key(twin) == as_key(&d.row));
        let twin_now = (0..count).filter(|k| key_of(*k) == Some(as_key(&d.row))).nth(1).is_some();
        if twin_before || twin_now {
            reached = None;
        }
    }
    let into_sight = |row: usize, offset: f32| sizes.into_sight(row, offset, r.height());
    if let Some(d) = &drawn
        && reached.is_some_and(|i| key_of(i) != Some(as_key(&d.row)))
    {
        let mut same = (0..count).filter(|k| key_of(*k) == Some(as_key(&d.row)));
        reached = match (same.next(), same.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        };
        if let Some(i) = reached {
            offset = into_sight(i, offset);
        }
    }
    if let Some(i) = reached.filter(|_| drawn.is_none()) {
        offset = into_sight(i, offset);
    }
    let from = reached;
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            reached.is_some() && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    let pages = if list.is_some() { pages_turned(ui) } else { 0 };
    if count > 0 && (down || up || pages != 0) {
        let page = sizes.first(r.height() + sizes.step - sizes.tall).saturating_sub(1).max(1).cast_signed();
        let next = match reached {
            None if list.is_some() => sizes.first(offset + sizes.step - 1.0).min(count - 1),
            None => 0,
            Some(i) if pages != 0 => i.saturating_add_signed(pages * page).min(count - 1),
            Some(i) if down => (i + 1).min(count - 1),
            Some(i) => i.saturating_sub(1),
        };
        reached = Some(next);
        offset = into_sight(next, offset);
    }
    let enter = enter
        && match (from, reached, &drawn) {
            (Some(from), Some(to), Some(d)) if to != from => (if to < from { &d.above } else { &d.below }).as_ref().map(as_key) == key_of(to),
            _ => true,
        };
    let owned = |(text, note): (Cow<'_, str>, &str)| (text.into_owned(), note.to_string());
    cx.panels.menu_reached = reached.map(|i| (id.to_string(), i));
    cx.panels.menu_reached_rows = reached.and_then(|i| {
        let (above, below) = (i.checked_sub(1).and_then(key_of).map(owned), i.checked_add(1).and_then(key_of).map(owned));
        Some(ReachedRows { menu: id.to_string(), row: owned(key_of(i)?), above, below, drawn: None })
    });
    let offset = offset.clamp(0.0, most);
    cx.panels.menu_scroll = Some((id.to_string(), offset));
    let rows = r.shrink2(vec2(0.0, sizes.above));
    let paint = paint.with_clip_rect(rows);
    let first = sizes.first(offset).min(count);
    let in_sight = ((r.height() / sizes.step).ceil().max(0.0) as usize).saturating_add(1);
    let (now, held, released) = ui.input(|i| (i.time, i.pointer.primary_down(), i.pointer.primary_released()));
    let kept = cx.panels.menu_unsure.take().filter(|(of, _, until)| of == id && (held || released || now < *until));
    let mut until = kept.as_ref().map_or(now, |(.., until)| *until);
    let mut unsure: Vec<(String, String)> = kept.map(|(_, twins, _)| twins).unwrap_or_default();
    if let Some(fingerprint) = fingerprint
        && cx.panels.menu_ordinals.as_ref().is_none_or(|o| o.menu != id || o.rows != fingerprint)
    {
        let mut nth_of: std::collections::HashMap<(Cow<'_, str>, &str), usize> = std::collections::HashMap::new();
        let nth = (0..items.len())
            .filter_map(key_of)
            .map(|key| {
                let seen = nth_of.entry(key).or_insert(0);
                *seen += 1;
                *seen - 1
            })
            .collect::<Vec<_>>();
        let twins: Vec<(String, String)> = nth_of.into_iter().filter(|(_, n)| *n > 1).map(|(twin, _)| owned(twin)).collect();
        if let Some(before) = cx.panels.menu_ordinals.take().filter(|o| o.menu == id) {
            unsure.extend(before.twins.into_iter().chain(twins.iter().cloned()));
            until = now + TWIN_HOLD;
        }
        cx.panels.menu_ordinals = Some(MenuOrdinals { menu: id.to_string(), rows: fingerprint, nth, twins });
    }
    if !unsure.is_empty() && (held || now < until) {
        cx.panels.menu_unsure = Some((id.to_string(), unsure.clone(), until));
    }
    let sure = |key: &(Cow<'_, str>, &str)| !unsure.iter().any(|twin| as_key(twin) == *key);
    let mut picked = reached.filter(|i| unseen && enter && !off && key_of(*i).is_some_and(|key| sure(&key)));
    let shown = first..first.saturating_add(in_sight).min(count);
    let nths =
        cx.panels.menu_ordinals.as_ref().filter(|o| o.menu == id).and_then(|o| o.nth.get(shown.clone())).map(<[usize]>::to_vec).unwrap_or_default();
    let measured: RefCell<std::collections::HashMap<String, f32>> = RefCell::default();
    for i in shown {
        let listed = list.and_then(|list| (list.row)(i));
        let item = listed.as_ref().map(ListRow::said).or_else(|| items.get(i).cloned()).unwrap_or_default();
        let key = key_of(i).unwrap_or((Cow::from(&item), ""));
        let nth = nths.get(i.saturating_sub(first)).copied().unwrap_or(0);
        let row =
            Rect::from_min_size(pos2(r.left() + sizes.beside, r.top() + sizes.top(i) - offset), vec2(r.width() - 2.0 * sizes.beside, sizes.tall));
        if rows.intersect(row).height() <= 0.0 {
            continue;
        }
        let note = listed.as_ref().map(|row| &row.note).or_else(|| notes.get(i)).filter(|n| !n.is_empty());
        let place = keys.get(i).map_or_else(|| i.to_string(), |k| (*k).to_string());
        widgets::record_visible(ui, cx.registry, &format!("{id}.{place}"), "menu-item", row.intersect(rows));
        let resp =
            ui.interact(row.intersect(rows), menu_row_id(id, (&key.0, key.1), nth), if off { egui::Sense::hover() } else { egui::Sense::click() });
        let resp = if off { resp } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) };
        let mark = marks.get(i).and_then(Option::as_ref);
        let said = note.into_iter().chain(mark).fold(item.clone(), |said, more| fmt(&tr("{name} · {where}"), &[("name", &said), ("where", more)]));
        let resp = widgets::name_control(resp, &said, off.then_some(""));
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_role(egui::accesskit::Role::MenuItem));
        if let Some(rows) = cx.panels.menu_reached_rows.as_mut().filter(|_| reached == Some(i)) {
            rows.drawn = Some(resp.id);
        }
        let ticked = current == Some(i);
        if list.is_some() && reached == Some(i) {
            paint.rect_filled(row, 5.0, p.accent_tint);
        } else if !off && (resp.hovered() || reached == Some(i)) {
            paint.rect_filled(row, 5.0, p.page);
        }
        if ticked {
            ui.ctx().accesskit_node_builder(resp.id, |node| node.set_selected(true));
            ux::icon_mid(&paint, pos2(row.right() - 16.0, row.center().y), &icons::TICK, p.accent);
        }
        let ink = if off { p.text_muted } else { p.accent };
        let mark = mark.map(|m| ux::galley(&paint, m, types::SMALL_STRONG, ink, Some((row.width() - 20.0).max(0.0) / 2.0)));
        let taken = mark.as_ref().map_or(0.0, |g| g.size().x + 12.0) + if ticked { TICK } else { 0.0 };
        let icon = listed.as_ref().map_or_else(|| icons.get(i).copied().flatten(), |row| row.icon);
        if let Some(icon) = icon {
            ux::icon_mid(&paint, pos2(row.left() + sizes.icon, row.center().y), icon, p.text_secondary);
        }
        let text_at = row.left() + icon.map_or(10.0, |_| sizes.text);
        let whole = (row.right() - 10.0 - taken - text_at).max(0.0);
        let small = if list.is_some() { types::CAPTION } else { types::SMALL };
        let width = |t: &str| {
            let known = measured.borrow().get(t).copied();
            known.unwrap_or_else(|| {
                let wide = ux::galley(&paint, t, types::SMALL, p.text, None).size().x;
                measured.borrow_mut().insert(t.to_owned(), wide);
                wide
            })
        };
        let beside_text = || if list.is_some() { 0.0 } else { whole - 12.0 - width(&item) };
        let kept =
            note.filter(|_| notes_at == NotesAt::EndKept).map(|n| ux::galley(&paint, n, small, p.text_muted, Some(beside_text().max(whole / 2.0))));
        let mut room = kept.as_ref().map_or(whole, |g| (whole - g.size().x - 12.0).max(0.0));
        if let Some(g) = mark {
            paint.galley(pos2(row.right() - 10.0 - g.size().x, row.center().y - g.size().y / 2.0), g, ink.into());
        }
        let fits = |t: &str, room: f32| width(t) <= room;
        let mut folded = false;
        let text_top = row.top() + (sizes.tall - 15.0) / 2.0;
        let cut = |list: MenuList<'_>, parts: &[String], from: usize, room: f32| {
            let telling = || (list.telling)(i).into_iter().filter_map(|part| part.checked_sub(from).filter(|part| *part < parts.len())).collect();
            ux::cut_around(parts, PATH_SEP, telling, |part| (list.beside)(i, from + part), room, READABLE, width)
        };
        if let Some((list, row)) = list.zip(listed.as_ref().filter(|row| !row.owner.is_empty())) {
            let beside = room - 12.0 - width(&row.parts.join(PATH_SEP));
            let (shown, cut) = cut(list, &row.owner, 0, beside.max(room * OWNER_LEAST));
            folded |= cut;
            let set = ux::galley(&paint, &shown, types::SMALL, p.text_muted, None);
            let wide = set.size().x;
            paint.galley(pos2(text_at + room - wide, text_top), set, p.text_muted.into());
            room = (room - wide - 12.0).max(0.0);
        }
        let parts = listed.as_ref().map(|row| row.parts.as_slice()).or_else(|| item_parts.get(i).map(Vec::as_slice));
        let shown = match parts.filter(|parts| !parts.is_empty()) {
            Some(parts) => {
                let (shown, cut) = match list {
                    Some(list) => cut(list, parts, listed.as_ref().map_or(0, |row| row.owner.len()), room),
                    None => ux::cut_front(parts, PATH_SEP, |t| fits(t, room)),
                };
                folded |= cut;
                shown
            }
            None => item.clone(),
        };
        let muted = off || refused.get(i).copied().or(listed.as_ref().map(|row| row.refused)).unwrap_or_default();
        let drawn = ux::text(&paint, pos2(text_at, text_top), &shown, types::SMALL, if muted { p.text_muted } else { p.text }, Some(room));
        if let Some(g) = kept {
            paint.galley(pos2(text_at + whole - g.size().x, text_top), g, p.text_muted.into());
        } else if let Some(n) = note {
            let left = drawn.right() + 6.0;
            let rest = (text_at + room - left).max(0.0);
            let n = match note_parts.get(i).filter(|parts| !parts.is_empty()) {
                Some(parts) => {
                    let (shown, cut) = ux::cut_front(parts, PATH_SEP, |t| fits(t, rest));
                    folded |= cut;
                    shown
                }
                None => n.clone(),
            };
            let width = ux::galley(&paint, &n, types::SMALL, p.text_muted, Some(rest)).size().x;
            let at = if notes_at == NotesAt::End { (text_at + room - width).max(left) } else { left };
            ux::text(&paint, pos2(at, text_top), &n, types::SMALL, p.text_muted, Some(rest));
        }
        let whole = || match note {
            Some(n) => fmt(&tr("{name} · {where}"), &[("name", &item), ("where", n)]),
            None => item.clone(),
        };
        let resp = if folded && list.is_some() && reached == Some(i) {
            let room = (ui.ctx().content_rect().right() - r.right() - 28.0).clamp(MENU_ROW, WHOLE_PATH);
            let hint = egui::Popup::from_response(&resp).kind(egui::PopupKind::Tooltip).align(egui::RectAlign::RIGHT_START);
            hint.align_alternatives(&[egui::RectAlign::RIGHT_END, egui::RectAlign::RIGHT]).width(room).show(|ui| ui.label(whole()));
            resp
        } else if folded {
            resp.on_hover_text(whole())
        } else {
            resp
        };
        if (resp.clicked() || (!off && enter && reached == Some(i))) && sure(&key) {
            picked = Some(i);
        }
    }
    if picked.is_some() || pressed_outside(ui, inside) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.panels.close_menu();
    }
    picked
}

fn pages_turned(ui: &egui::Ui) -> isize {
    let turned = |key| ui.input_mut(|i| i.count_and_consume_key(egui::Modifiers::NONE, key)).cast_signed();
    turned(egui::Key::PageDown) - turned(egui::Key::PageUp)
}

pub fn menu_row_id(id: &str, key: (&str, &str), nth: usize) -> egui::Id {
    widgets::egui_id(id).with(("row", key, nth))
}

pub fn control_cx(cx: &mut Ctx, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> egui::Response {
    widgets::record_visible(ui, cx.registry, id, kind, rect);
    let resp = ui.interact(rect, widgets::egui_id(id), if live { egui::Sense::click() } else { egui::Sense::hover() });
    if live { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(off_words_cx(&cx.cx_ref())) }
}

pub fn named_control_cx(cx: &mut Ctx, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool, name: &str) -> egui::Response {
    let resp = control_cx(cx, ui, id, kind, rect, live);
    let off = (!live).then(|| off_words_cx(&cx.cx_ref()));
    widgets::name_control(resp, name, off.as_deref())
}

pub fn off_words_cx(cx: &CtxRef) -> String {
    if cx.looking_only { tr("Read only while viewing a version") } else { tr("Not available yet") }
}

pub fn check_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, label: &str, on: &mut bool) -> f32 {
    check_mixed_cx(cx, ui, p, at, id, label, on, false)
}

#[allow(clippy::too_many_arguments, reason = "a check is drawn at its place, under its id, with its label and its state")]
pub fn check_mixed_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, label: &str, on: &mut bool, mixed: bool) -> f32 {
    let paint = ui.painter();
    let b = Rect::from_min_size(at, Vec2::splat(16.0));
    let filled = *on || mixed;
    paint.rect_filled(b, 4.0, if filled { p.accent_fill } else { p.surface });
    paint.rect_stroke(b, 4.0, Stroke::new(1.0, if filled { p.accent_fill } else { p.border }), StrokeKind::Inside);
    if mixed {
        ux::icon_in(paint, b.shrink(4.0), &icons::MINUS, p.on_accent);
    } else if *on {
        ux::icon_in(paint, b.shrink(3.0), &icons::TICK, p.on_accent);
    }
    let g = ux::text(paint, at + vec2(24.0, -1.0), label, types::SMALL, p.text, None);
    let hit = Rect::from_min_max(b.min, pos2(g.right(), b.bottom()));
    let resp = control_cx(cx, ui, id, "check", hit, true).accessible_name(label);
    widgets::say_on(&resp, *on);
    if mixed {
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(egui::accesskit::Toggled::Mixed));
    }
    if resp.clicked() {
        *on = mixed || !*on;
    }
    g.right() + 20.0
}

pub fn icon_button_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    id: &str,
    icon: &ux::Icon,
    ink: ux::Colour,
    fill: Option<ux::Colour>,
    hint: &str,
) -> bool {
    let paint = ui.painter();
    let b = Rect::from_min_size(at, Vec2::splat(FIELD));
    match fill {
        Some(f) => {
            paint.rect_filled(b, 6.0, f);
        }
        None => {
            paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
    }
    ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), icon, ink);
    control_cx(cx, ui, id, "button", b, true).on_hover_text(tr(hint)).clicked()
}

pub fn ghost_button_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, icon: &ux::Icon, label: &str) -> bool {
    let paint = ui.painter();
    let g = ux::galley(paint, label, types::UI, p.text, None);
    let b = Rect::from_min_size(at, vec2(6.0 + 14.0 + 7.0 + g.size().x + 8.0, 24.0));
    ux::icon_in(paint, Rect::from_min_size(b.min + vec2(6.0, 5.0), Vec2::splat(14.0)), icon, p.text);
    paint.galley(b.min + vec2(27.0, 2.5), g, p.text.into());
    let resp = control_cx(cx, ui, id, "button", b, true).accessible_name(label);
    if resp.hovered() {
        paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    focus_ring(paint, p, b, 6.0, &resp);
    resp.clicked()
}

pub fn control_in(registry: &mut widgets::Registry, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> Response {
    widgets::record_visible(ui, registry, id, kind, rect);
    let resp = ui.interact(rect, widgets::egui_id(id), if live { Sense::click() } else { Sense::hover() });
    if live { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Primary,
    Secondary,
    Danger,
    DangerFill,
}

pub fn button_in(
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
    p: &Palette,
    id: &str,
    at: Pos2,
    label: &str,
    look: Look,
    live: bool,
    hover: Option<&str>,
) -> (Rect, Response) {
    button_least(registry, ui, p, id, at, label, look, live, hover, 0.0)
}

#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place, under its id, with its label, its look and its least width")]
pub fn button_least(
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
    p: &Palette,
    id: &str,
    at: Pos2,
    label: &str,
    look: Look,
    live: bool,
    hover: Option<&str>,
    least: f32,
) -> (Rect, Response) {
    let paint = ui.painter().clone();
    let g = ux::galley(&paint, label, types::UI, p.text, None);
    let r = Rect::from_min_size(at, vec2((g.size().x + 20.0).ceil().max(least), 28.0));
    let mut resp = control_in(registry, ui, id, "button", r, live);
    if let Some(h) = hover {
        resp = resp.on_hover_text(h);
    }
    let resp = widgets::name_control(resp, label, (!live).then(|| hover.unwrap_or_default()));
    let (fill, edge, ink) = match look {
        Look::Primary if live => (if resp.hovered() { p.accent_fill.gamma_multiply(0.9) } else { p.accent_fill }, None, p.on_accent),
        Look::Primary => (p.accent_fill.gamma_multiply(0.45), None, p.on_accent),
        Look::Secondary => (if live && resp.hovered() { p.page } else { p.surface }, Some(p.border), if live { p.text } else { p.text_muted }),
        Look::Danger => (if live && resp.hovered() { p.danger_tint } else { p.surface }, Some(p.border), if live { p.danger } else { p.text_muted }),
        Look::DangerFill if live => (if resp.hovered() { p.danger.gamma_multiply(0.9) } else { p.danger }, None, p.on_accent),
        Look::DangerFill => (p.danger.gamma_multiply(0.45), None, p.on_accent),
    };
    paint.rect_filled(r, 6.0, fill);
    if let Some(edge) = edge {
        paint.rect_stroke(r, 6.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    let g = ux::galley(&paint, label, types::UI, ink, None);
    let inset = ((r.width() - g.size().x) / 2.0).floor();
    paint.galley(pos2(r.left() + inset, r.center().y - g.size().y / 2.0), g, ink.into());
    focus_ring(&paint, p, r, 6.0, &resp);
    (r, resp)
}

fn keyboard_id() -> egui::Id {
    egui::Id::unique("archforge.keyboard-last")
}

pub fn note_keyboard(ctx: &egui::Context) {
    let last = ctx.input(|i| {
        i.events.iter().rev().find_map(|e| match e {
            egui::Event::Key { pressed: true, .. } => Some(true),
            egui::Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    if let Some(keyboard) = last {
        ctx.data_mut(|d| d.insert_temp(keyboard_id(), keyboard));
    }
}

pub fn keyboard_last(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(keyboard_id())).unwrap_or(false)
}

pub fn focus_ring(paint: &egui::Painter, p: &Palette, r: Rect, radius: f32, resp: &Response) {
    if resp.has_focus() && keyboard_last(&resp.ctx) {
        paint.rect_stroke(r.expand(1.0), radius + 1.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
}

pub fn problems_section_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: Obj) -> f32 {
    let problems: Vec<(Option<Uuid>, String)> = match cx.session.as_ref() {
        Some(s) => crate::problems::of(cx.notation_uis, s.doc(), cx.problems, subject)
            .into_iter()
            .map(|pr| (s.doc().uuid(pr.element).ok(), pr.text))
            .collect(),
        None => return y,
    };
    let own = cx.session.as_ref().and_then(|s| s.doc().uuid(subject).ok());
    problems_list_cx(cx, ui, p, r, y, "workspace.properties.problem", &problems, own)
}

#[allow(clippy::too_many_arguments, reason = "the section is drawn at its place with its rows' ids")]
pub fn problems_list_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    mut y: f32,
    stem: &str,
    problems: &[(Option<Uuid>, String)],
    own: Option<Uuid>,
) -> f32 {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if problems.is_empty() {
        return y;
    }
    let title = fmt(&tr("Problems · {n}"), &[("n", &problems.len().to_string())]);
    y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    for (i, (element, text)) in problems.iter().enumerate() {
        let said = ux::galley_rows(&paint, text, types::SMALL, p.text, Some((width - 30.0).max(0.0)), PROBLEM_LINES);
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, (said.size().y + 11.0).max(28.0)));
        let live = element.is_some() && *element != own;
        let resp = control_cx(cx, ui, &format!("{stem}.{i}"), "row", row, live);
        let resp = if live { resp.accessible_name(text.as_str()) } else { widgets::name_text(resp, text) };
        if resp.hovered() && live {
            paint.rect_filled(row, 6.0, p.page);
        }
        paint.circle_stroke(pos2(row.left() + 10.0, row.top() + 14.0), 6.0, Stroke::new(1.2, p.warning));
        ux::text(&paint, pos2(row.left() + 8.0, row.top() + 6.0), "!", types::TINY, p.warning, None);
        paint.galley(row.min + vec2(26.0, 6.0), said, p.text.into());
        if resp.clicked()
            && live
            && let Some(id) = element
            && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id.to_string()] }))
        {
            cx.panels.notice = Some(e);
        }
        y = row.bottom();
    }
    y + 8.0
}

const PROBLEM_LINES: usize = 6;

pub fn refuse_empty_name_cx(cx: &mut Ctx, cmd: &str, name: &str) -> bool {
    let may_be_unnamed = cmd == "diagram.rename" || cx.notation_uis.iter().any(|ui| ui.may_be_unnamed(cmd));
    let refused = name.trim().is_empty() && !may_be_unnamed;
    if refused {
        cx.panels.notice = Some(tr("A name can't be empty."));
    }
    refused
}

pub fn name_field_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, subject: &Subject, cmd: &str, key: &str) {
    name_field_as_cx(cx, ui, p, at, width, subject, cmd, key, "workspace.properties.name");
}

pub fn name_field_as_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    subject: &Subject,
    cmd: &str,
    key: &str,
    field: &str,
) {
    let Some(id) = subject.id else { return };
    let mut text = match &cx.panels.name {
        Some(n) if n.target == id => n.text.clone(),
        _ => subject.name.clone(),
    };
    let limit = crate::notation_ui::name_limit_of_cx(&cx.cx_ref(), id);
    let out = edit_field_cx(cx, ui, p, at, width, field, &tr("Name"), &mut text, limit, false, true);
    if out == FieldOut::Cancel {
        cx.panels.name = None;
    } else if out == FieldOut::Commit {
        cx.panels.name = None;
        if text.trim() != subject.name && !refuse_empty_name_cx(cx, cmd, &text) {
            match run_cx(cx, cmd, json!({ key: id.to_string(), "name": text.trim() })) {
                Ok(_) => cx.panels.notice = None,
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    } else if text != subject.name {
        if cx.panels.name.replace(NameEdit { target: id, text }).is_none() {
            cx.canvas.notice = None;
        }
    } else if cx.panels.name.as_ref().is_some_and(|n| n.target == id) {
        cx.panels.name = None;
    }
    record_name_cx(cx, ui, at, width, id);
}

pub fn record_name_cx(cx: &mut Ctx, ui: &egui::Ui, at: egui::Pos2, width: f32, target: Uuid) {
    if cx.panels.name.as_ref().is_some_and(|n| n.target == target) {
        widgets::record_edit(ui, cx.registry, Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width, FIELD)));
    }
}

pub fn refused_on_cx(cx: &CtxRef, target: Uuid, why: String) -> String {
    let Some(s) = cx.session.as_ref() else { return why };
    let store = s.doc();
    let Some(o) = store.by_uuid(target).filter(|o| s.view().selection.first() != Some(o)) else { return why };
    match archforge_core::name_of(store, o) {
        name if name.is_empty() => fmt(&tr("Not kept on the element selected before: {why}"), &[("why", &why)]),
        name => fmt(&tr("Not kept on {name}: {why}"), &[("name", &name), ("why", &why)]),
    }
}

pub fn selected_id_cx(cx: &CtxRef) -> Option<Uuid> {
    let s = cx.session.as_ref()?;
    s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok())
}

pub fn going(cx: &Ctx, ui: &egui::Ui, id: &str) -> Option<egui::Ui> {
    if !cx.looking_only || ui.is_enabled() {
        return None;
    }
    let own = egui::UiBuilder::new().layer_id(ui.layer_id()).max_rect(ui.max_rect()).accessibility_parent(ui.unique_id());
    let mut live = egui::Ui::new(ui.ctx().clone(), widgets::egui_id(&format!("{id}.going")), own);
    live.set_clip_rect(ui.clip_rect());
    Some(live)
}

pub fn select_element_cx(cx: &mut Ctx, id: Uuid) {
    if let Some(store) = cx.session.as_ref().map(|s| s.doc())
        && let Some(o) = store.by_uuid(id)
        && let Some(ui) = crate::notation_ui::of(cx.notation_uis, store, o)
    {
        cx.requests.push(Request::ExpandRows(ui.parents(store, o).into_iter().filter_map(|p| store.uuid(p).ok()).collect()));
    }
    if let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id.to_string()] })) {
        cx.panels.notice = Some(e);
    }
}

pub fn edit_button_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, row: Rect, id: &str, row_hovered: bool) -> bool {
    let at = Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(24.0, 24.0));
    let resp = control_cx(cx, ui, &format!("{id}.edit"), "button", at, true).on_hover_text(tr("Edit"));
    let paint = ui.painter();
    if resp.hovered() {
        paint.rect_filled(at, 6.0, p.border);
    }
    let ink = if resp.hovered() || row_hovered { p.text_secondary } else { p.text_muted };
    ux::icon_mid(paint, at.center(), &icons::EDIT, ink);
    resp.clicked()
}
