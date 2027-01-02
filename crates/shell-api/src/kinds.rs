use archforge_diagram::ProjectView;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Stroke};

use crate::canvas::{self, Drawing, Tool, View};
use crate::cx::{Ctx, CtxRef};
use crate::editing::{Action, ElementMenu};
use crate::ux::{Icon, Palette};
use crate::widgets::Registry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolUse {
    Place,
    Connect,
}

pub struct KindTool {
    pub key: &'static str,
    pub icon: &'static Icon,
    pub hint: &'static str,
    pub use_: ToolUse,
    pub chevron: Option<(&'static str, &'static str)>,
    pub also: &'static [KindTool],
    pub wide: bool,
}

impl KindTool {
    pub fn arms(&self) -> Tool {
        match self.use_ {
            ToolUse::Place => Tool::Place(self.key),
            ToolUse::Connect => Tool::Connect(self.key),
        }
    }

    pub fn reaches(&self, tool: Tool) -> bool {
        self.arms() == tool || self.also.iter().any(|t| t.arms() == tool)
    }
}

pub struct Press<'a> {
    pub at: Option<Pos2>,
    pub clicked: bool,
    pub double: bool,
    pub store: &'a Store,
    pub notations: &'a ProjectView,
    pub d: Obj,
    pub selection: &'a [Obj],
    pub node_at: &'a dyn Fn(Pos2) -> Option<Obj>,
    pub line_at: &'a dyn Fn(Pos2) -> Option<Obj>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtraLabel {
    pub element: Uuid,
    pub rect: Rect,
    pub node: Option<Uuid>,
    pub hover: String,
}

pub struct LineDrawn<'a> {
    pub line: Obj,
    pub element: Obj,
    pub points: &'a [Pos2],
    pub selected: bool,
    pub figure: &'a archforge_diagram::figure::Line,
}

pub struct LineEnds<'a> {
    pub line: Obj,
    pub element: Obj,
    pub figure: &'a archforge_diagram::figure::Line,
    pub stroke: Stroke,
}

pub struct CardDrawn<'a> {
    pub node: Obj,
    pub element: Obj,
    pub card: &'a archforge_diagram::figure::Card,
    pub rect: Rect,
    pub selected: bool,
}

pub struct MenuRow {
    pub key: &'static str,
    pub label: &'static str,
    pub keys: &'static str,
    pub live: bool,
    pub first: bool,
    pub run: fn(&mut Ctx, &ElementMenu),
}

pub struct ModelRow {
    pub key: &'static str,
    pub word: fn() -> String,
    pub tool: Tool,
    pub choice: Option<fn(&mut crate::notation_ui::NotationStates)>,
}

pub struct DiagramType {
    pub key: &'static str,
    pub word: fn() -> String,
    pub description: fn() -> String,
    pub new_word: fn() -> String,
    pub sketch: fn(&egui::Painter, &Palette, Rect),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    ToMake,
    Made(Obj),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnerFace {
    pub icon: &'static Icon,
    pub word: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerGone {
    pub ask: String,
    pub why: String,
}

pub trait DiagramKind: Sync {
    fn kind(&self) -> &'static str;
    fn types(&self) -> &'static [DiagramType] {
        &[]
    }
    fn tools(&self) -> &'static [KindTool];
    fn tools_for(&self, ty: Option<&DiagramType>) -> &'static [KindTool] {
        let _ = ty;
        self.tools()
    }
    fn menu_rows(&self) -> &'static [&'static [ModelRow]];
    fn word(&self) -> String;
    fn group_word(&self) -> String;
    fn description(&self) -> String;
    fn new_word(&self) -> String;
    fn sketch(&self, paint: &egui::Painter, p: &Palette, r: Rect) {
        let _ = (paint, p, r);
    }
    fn icon(&self) -> &'static Icon {
        &crate::ux::icons::ER_DIAGRAM
    }
    fn owner_word(&self) -> String;
    fn new_owner(&self) -> String;
    fn new_owner_in(&self, _store: &Store) -> String {
        self.new_owner()
    }
    fn home(&self, store: &Store) -> Option<Home> {
        let _ = store;
        None
    }
    fn owners(&self, store: &Store) -> Vec<Obj>;
    fn owner_face(&self) -> Option<fn(&Store, Obj) -> OwnerFace> {
        None
    }
    fn owner_gone(&self, called: &str) -> Option<OwnerGone> {
        let _ = called;
        None
    }
    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj>;
    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String>;
    fn new_owner_command(&self, store: &Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        let _ = (store, name);
        None
    }
    fn name_follows_owner(&self) -> bool {
        false
    }
    fn new_owner_name(&self, store: &Store) -> Option<String> {
        let _ = store;
        None
    }
    fn status_marks(&self) -> Option<String> {
        None
    }
    fn effective(&self) -> Option<&'static dyn crate::effective::EffectiveContents> {
        None
    }
    #[allow(clippy::too_many_arguments, reason = "a face is drawn from the tool, its button, its ink and its state")]
    fn tool_face(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, key: &str, b: Rect, ink: crate::ux::Colour, active: bool) -> bool {
        let _ = (cx, paint, p, key, b, ink, active);
        false
    }
    fn row_face(&self, paint: &egui::Painter, p: &Palette, key: &str, at: Pos2, ink: crate::ux::Colour) -> Option<f32> {
        let _ = (paint, p, key, at, ink);
        None
    }
    fn tool_hint(&self, cx: &CtxRef, key: &str) -> Option<String> {
        let _ = (cx, key);
        None
    }
    fn popover(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, chevron: Rect, key: &str) {
        let _ = (cx, ui, p, r, chevron, key);
    }
    fn takes_part(&self, store: &Store, element: Obj) -> bool;
    fn line_start_problem(&self, cx: &CtxRef, store: &Store, tool: &'static str, element: Option<Obj>) -> Option<String> {
        let _ = (cx, store, tool, element);
        None
    }
    fn place(&self, cx: &mut Ctx, tool: &'static str, d: Obj, x: f64, y: f64);
    fn connect(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, to_node: Uuid);
    fn connect_to_new(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, x: f64, y: f64);
    fn deletes(&self, store: &Store, element: Obj) -> bool {
        self.takes_part(store, element)
    }
    fn renames_in_place(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    fn rename(&self, cx: &mut Ctx, element: Uuid, name: &str) -> Result<(), String>;
    fn opens_on_double_click(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    fn name_field(&self, paint: &egui::Painter, store: &Store, node: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, crate::ux::Type)> {
        let _ = (paint, store, node, rect, text, z);
        None
    }
    fn open(&self, cx: &mut Ctx, element: Uuid, row: Option<usize>);
    fn reconnects(&self, store: &Store, element: Obj) -> Option<String> {
        let _ = (store, element);
        None
    }
    fn reuse(&self, cx: &mut Ctx, chooser: crate::relationship_reuse::Chooser, chosen: Uuid) {
        let _ = (cx, chooser, chosen);
    }
    fn reuse_detail(&self, store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
        let _ = (store, kind, id);
        None
    }
    fn reconnect(&self, cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
        let _ = (cx, element, source, to_node, at);
    }
    fn drop(&self, cx: &mut Ctx, d: Obj, element: Uuid, at: (f64, f64)) {
        let _ = (cx, d, element, at);
    }
    fn adorner(&self, store: &Store, element: Obj) -> Option<(&'static str, &'static str)> {
        let _ = (store, element);
        None
    }
    fn open_second(&self, cx: &mut Ctx, element: Uuid) {
        let _ = (cx, element);
    }
    fn card_controls(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, element: Uuid) {
        let _ = (cx, ui, p, clip, rect, element);
    }
    fn menu(&self, store: &Store, element: Obj, mac: bool) -> Option<Vec<MenuRow>>;
    fn pointer(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        let _ = (cx, press);
        None
    }
    fn secondary_click(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        let _ = (cx, press);
        None
    }
    fn keys(&self, cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
        let _ = (cx, ui, d);
        false
    }
    fn tool_entered(&self, cx: &mut Ctx, d: Obj) -> bool {
        let _ = (cx, d);
        false
    }
    fn popover_takes_keys(&self, key: &str) -> bool {
        let _ = key;
        false
    }
    fn also_selects(&self, store: &Store, lines: &[Obj]) -> Vec<Obj> {
        let _ = (store, lines);
        Vec::new()
    }
    fn before_draw(&self, cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj) {
        let _ = (cx, ui, r, d);
    }
    fn after_draw(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, corner: Option<Rect>) -> f32 {
        let _ = (cx, ui, p, r, d, corner);
        0.0
    }
    fn line_start(&self, d: &Drawing<'_>, source: Obj, tip: Pos2, next: Pos2) -> Option<Pos2> {
        let _ = (d, source, tip, next);
        None
    }
    fn line_ends(
        &self,
        paint: &egui::Painter,
        d: &Drawing<'_>,
        line: &LineEnds<'_>,
        points: &mut [Pos2],
        registry: &mut Registry,
        ui: &egui::Ui,
    ) -> Vec<egui::Shape> {
        let _ = (paint, d, line, points, registry, ui);
        Vec::new()
    }
    fn line_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> Option<Rect> {
        let _ = (paint, d, line, registry, ui);
        None
    }
    fn line_caption(&self, paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, name: Option<Rect>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, line, name, registry, ui);
    }
    fn draw_links(&self, paint: &egui::Painter, d: &Drawing<'_>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, registry, ui);
    }
    fn draw_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, registry: &mut Registry, ui: &egui::Ui) -> Vec<ExtraLabel> {
        let _ = (paint, d, registry, ui);
        Vec::new()
    }
    fn draw_card(&self, paint: &egui::Painter, d: &Drawing<'_>, card: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
        let _ = (paint, d, card, registry, ui);
        false
    }
    fn card_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, card: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, card, registry, ui);
    }
    fn place_label(&self, cx: &mut Ctx, d: Obj, element: Uuid, x: f64, y: f64) {
        let _ = (cx, d, element, x, y);
    }
    fn hint_bar(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
        let _ = (cx, ui, p, r, below);
    }
    #[allow(clippy::too_many_arguments, reason = "a live line is drawn from its node to the pointer over the view")]
    fn live_line(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, view: View, from_node: Uuid, pointer: Pos2, target: Option<Rect>) {
        let Some(rect) = cx
            .session
            .as_ref()
            .and_then(|s| s.doc().by_uuid(from_node).map(|n| view.rect(&archforge_diagram::grid::drawn_bounds(s.doc(), s.view(), n))))
        else {
            return;
        };
        let end = target.map_or(pointer, |t| crate::canvas::exit_point(t, rect.center()));
        let start = crate::canvas::exit_point(rect, end);
        paint.line_segment([start, end], Stroke::new(1.5, p.accent));
        if let Some(t) = target {
            paint.rect_stroke(t.expand(4.0), 4.0, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
        }
    }
}

pub fn kind_of(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> Option<&'static dyn DiagramKind> {
    let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string))?;
    kinds.iter().copied().find(|k| k.kind() == kind)
}

pub fn diagram_type(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> Option<&'static DiagramType> {
    let types = kind_of(kinds, store, d)?.types();
    let keys: Vec<&'static str> = types.iter().map(|t| t.key).collect();
    let key = archforge_diagram::types::type_of(store, d, &keys)?;
    types.iter().find(|t| t.key == key)
}

pub fn more_rows(kind: &dyn DiagramKind, ty: Option<&DiagramType>) -> Vec<Vec<&'static ModelRow>> {
    let shown = kind.tools_for(ty);
    let left_out = |row: &&'static ModelRow| matches!(row.tool, Tool::Place(_) | Tool::Connect(_)) && !shown.iter().any(|t| t.reaches(row.tool));
    kind.menu_rows().iter().map(|section| section.iter().filter(left_out).collect::<Vec<_>>()).filter(|rows| !rows.is_empty()).collect()
}

pub fn diagram_icon(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> &'static Icon {
    let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    kinds.iter().find(|k| k.kind() == kind).map_or(&crate::ux::icons::ER_DIAGRAM, |k| k.icon())
}

pub fn popover_takes_keys(kinds: &[&'static dyn DiagramKind], canvas: &canvas::State) -> bool {
    canvas.popover.is_some_and(|key| kinds.iter().any(|k| k.popover_takes_keys(key)))
}

pub fn active_type(
    kinds: &[&'static dyn DiagramKind],
    canvas: &canvas::State,
    session: Option<&archforge_engine::Session<Store, ProjectView>>,
) -> Option<&'static DiagramType> {
    let session = session?;
    let d = session.doc().by_uuid(canvas.active?)?;
    diagram_type(kinds, session.doc(), d)
}

pub fn active_kind(
    kinds: &[&'static dyn DiagramKind],
    canvas: &canvas::State,
    session: Option<&archforge_engine::Session<Store, ProjectView>>,
) -> Option<&'static dyn DiagramKind> {
    let session = session?;
    let d = session.doc().by_uuid(canvas.active?)?;
    kind_of(kinds, session.doc(), d)
}
