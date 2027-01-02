use archforge_diagram::figure::Tone;
use archforge_diagram::grid::Shape;
use archforge_diagram::node;
use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::defaults::{BindingProblem, DefaultDiagram};
use egui::{Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::ux::{self, Palette, types};
use archforge_shell_api::canvas::{
    CARD_FIRST_ROW, CARD_HEADER, CARD_INSET, CARD_ROW, COMPARTMENT_GAP, CardLabel, CardPart, DETAIL_ZOOM, Drawing, PACKAGE_TAB_EMPTY,
    PACKAGE_TAB_HEIGHT, PACKAGE_TAB_PAD, card_palette, element_of, name_from_afar, package_frame, package_tab,
};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::CardDrawn;
use archforge_shell_api::panels::PATH_SEP;
use archforge_shell_api::widgets::{self, Registry};

fn is_package(store: &Store, e: Obj) -> bool {
    store.class_of(e).ok() == Some(archforge_uml::PACKAGE)
}

pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    if !is_package(d.store, c.element) {
        return false;
    }
    let (card, rect, z) = (c.card, c.rect, d.view.zoom);
    let id = d.store.uuid(c.node).ok();
    let renaming = id.is_some() && id == d.renaming;
    let inner = paint.with_clip_rect(rect.intersect(paint.clip_rect()));
    let (p, border) = card_palette(d.p, d.store, c.node, card.elsewhere, true, z);
    let p = &p;
    let area = if z >= DETAIL_ZOOM { preview_area(paint, d.p, rect, z) } else { None };
    let figures = d.boxes().map(|(n, _)| d.node_rect(n));
    let enclosed = area.is_some_and(|area| preview_enclosed(area, figures));
    let preview_at = area.filter(|_| !enclosed);
    let title = card.title.text();
    let name = if renaming { d.rename_text.unwrap_or(&title) } else { &*title };
    let (mut tab, shown, cut) = package_tab(paint, rect, name, z, p.text);
    if preview_at.is_none() && !renaming {
        tab.set_width((PACKAGE_TAB_EMPTY * z).min(tab.width()));
    }
    package_frame(paint, p, rect, tab, z, border, if c.selected { p.accent } else { p.card_edge }, card.elsewhere);
    let in_body = match (renaming, preview_at) {
        (false, Some(_)) => {
            paint.galley(tab.min + vec2(PACKAGE_TAB_PAD * z, (tab.height() - shown.size().y) / 2.0), shown, p.text.into());
            None
        }
        (false, None) if enclosed => Some(name_at_top(&inner, &title, rect, z, p.text)),
        (false, None) => Some(name_from_afar(&inner, &card.title, rect, z, p)),
        (true, _) => None,
    };
    if let Some(id) = id {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.node.{id}.tab"), "tab", tab);
        let mut parts = d.parts.borrow_mut();
        let in_tab = preview_at.is_some() && !renaming;
        parts.push(CardPart { rect: tab, shape: Shape::Box, node: id, hover: (cut && in_tab).then(|| title.to_string()) });
        if let Some((at, true)) = in_body {
            parts.push(CardPart { rect: at, shape: Shape::Box, node: id, hover: Some(title.to_string()) });
        }
    }
    if z >= DETAIL_ZOOM
        && !card.owner_path.is_empty()
        && let Some(id) = id
    {
        let badge = path_badge(paint, rect, &card.owner_path, z, d.p.text_secondary, id);
        widgets::record_visible(ui, registry, &badge.id, "label", badge.rect);
        d.labels.borrow_mut().push(badge);
    }
    if let Some(area) = preview_at {
        let default = archforge_uml::defaults::resolve(d.store, c.element);
        draw_preview(&inner, d, &default, area, z);
        if let Some(id) = id {
            let preview = format!("workspace.canvas.node.{id}.preview");
            widgets::record_visible(ui, registry, &preview, "image", area);
            let whole = preview_said(d.store, &default, &card.owner_path, &title, || archforge_uml::defaults::has_eligible(d.store, c.element));
            d.labels.borrow_mut().push(CardLabel { rect: area, node: id, id: preview, shown: tr("Diagram preview"), whole, hovers: true });
        }
    }
    true
}

pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, ux::Type)> {
    element_of(store, n, node::ELEMENT).filter(|e| is_package(store, *e))?;
    let (tab, _, _) = package_tab(paint, rect, text, z, ux::CLEAR);
    Some((tab.shrink2(vec2(4.0, 3.0) * z), types::SMALL_STRONG.scaled(z)))
}

fn name_at_top(inner: &egui::Painter, name: &str, rect: Rect, z: f32, ink: ux::Colour) -> (Rect, bool) {
    let (ty, pad) = (types::SMALL_STRONG.scaled(z), PACKAGE_TAB_PAD * z);
    let room = (rect.width() - 2.0 * pad).max(0.0);
    let cut = ux::galley(inner, name, ty, ink, None).size().x > room;
    let g = ux::galley(inner, name, ty, ink, Some(room));
    let at = Rect::from_min_size(rect.min + vec2(pad, PACKAGE_NAME_TOP * z), g.size());
    inner.galley(at.min, g, ink.into());
    (at, cut)
}

const PACKAGE_NAME_TOP: f32 = 4.0;
const PREVIEW_MARGIN: f32 = 10.0;
const PREVIEW_INSET: f32 = 8.0;
const PREVIEW_MOST: f32 = 0.5;
const PREVIEW_LABEL_BAND: f32 = 16.0;
const PREVIEW_LABEL_IN: f32 = 6.0;

fn preview_said(store: &Store, default: &Result<DefaultDiagram, BindingProblem>, owners: &[String], package: &str, own: impl Fn() -> bool) -> String {
    let path: Vec<&str> = owners.iter().map(String::as_str).chain([package]).collect();
    let path = path.join(PATH_SEP);
    let problem = match default {
        Ok(DefaultDiagram::Bound(g)) => {
            return fmt(&tr("Diagram preview of {diagram}, owned by {path}"), &[("diagram", &archforge_core::name_of(store, *g)), ("path", &path)]);
        }
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => crate::uml_said::no_structure_diagram(),
        Err(problem) => crate::uml_said::binding_fault(archforge_uml::defaults::fault_of(problem), own()),
    };
    fmt(&tr("Diagram preview, owned by {path}: {problem}"), &[("path", &path), ("problem", &problem)])
}

fn preview_instead(default: &Result<DefaultDiagram, BindingProblem>) -> (String, bool) {
    match default {
        Ok(DefaultDiagram::Bound(_)) => (tr("Empty diagram"), false),
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => (crate::uml_said::no_structure_diagram(), false),
        Err(BindingProblem::Missing) => (tr("No default diagram"), true),
        Err(_) => (tr("No valid default diagram"), true),
    }
}

const PATH_BADGE_GAP: f32 = 6.0;

fn path_badge(paint: &egui::Painter, card: Rect, owners: &[String], z: f32, ink: ux::Colour, node: Uuid) -> CardLabel {
    let ty = types::CAPTION.scaled(z);
    let template = tr("Owner: {path}");
    let say = |path: &str| fmt(&template, &[("path", path)]);
    let width = card.width().max(0.0);
    let (shown, _) = ux::cut_front(owners, PATH_SEP, |t| ux::galley(paint, &say(t), ty, ink, None).size().x <= width);
    let shown = say(&shown);
    let rect = ux::text(paint, pos2(card.left(), card.bottom() + PATH_BADGE_GAP * z), &shown, ty, ink, Some(width));
    CardLabel { rect, node, id: format!("workspace.canvas.node.{node}.path"), shown, whole: say(&owners.join(PATH_SEP)), hovers: true }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniLook {
    Plain,
    Tinted,
    Tabbed,
    Note,
    Constraint,
    Braces,
    Diamond,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MiniCard {
    pub rect: Rect,
    pub look: MiniLook,
    pub rows: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub cards: Vec<MiniCard>,
    pub lines: Vec<Vec<Pos2>>,
    pub scale: f32,
}

pub fn preview(store: &Store, notations: &archforge_diagram::ProjectView, d: Obj, area: Rect) -> Option<Preview> {
    let grid = archforge_shell_api::canvas::grid(store, notations, d);
    let all = grid.visible(archforge_diagram::Rect::new(-1.0e9, -1.0e9, 2.0e9, 2.0e9));
    let mut boxes: Vec<(Rect, MiniLook, Vec<usize>)> = Vec::new();
    for n in &all.nodes {
        let b = grid.rect(*n).unwrap_or_else(|| archforge_diagram::grid::drawn_bounds(store, notations, *n));
        let r = Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.width as f32, b.height as f32));
        if !r.is_finite() || r.width() <= 0.0 || r.height() <= 0.0 {
            continue;
        }
        let (look, rows) = match element_of(store, *n, node::ELEMENT) {
            None => (MiniLook::Note, Vec::new()),
            Some(e) => match notations.of_element(store, e).and_then(|nt| nt.card(store, e, d)) {
                Some(card) => {
                    let look = match card.tone {
                        Tone::Tabbed => MiniLook::Tabbed,
                        Tone::Plain | Tone::Stick | Tone::Ellipse | Tone::Boundary => MiniLook::Plain,
                        Tone::Tinted => MiniLook::Tinted,
                        Tone::Constraint => MiniLook::Constraint,
                        Tone::Braces => MiniLook::Braces,
                        Tone::Diamond => MiniLook::Diamond,
                    };
                    (look, card.compartments.iter().map(Vec::len).collect())
                }
                None => (MiniLook::Plain, Vec::new()),
            },
        };
        boxes.push((r, look, rows));
    }
    let lines: Vec<Vec<Pos2>> = grid
        .lines()
        .map(|(_, points)| points.iter().map(|(x, y)| pos2(*x as f32, *y as f32)).collect::<Vec<_>>())
        .filter(|points| points.len() >= 2 && points.iter().all(|q| q.is_finite()))
        .collect();
    let mut bounds = boxes
        .iter()
        .map(|(r, look, _)| if *look == MiniLook::Tabbed { r.with_min_y(r.top() - PACKAGE_TAB_HEIGHT) } else { *r })
        .reduce(|a, b| a.union(b))?;
    for q in lines.iter().flatten() {
        bounds.extend_with(*q);
    }
    let scale = (area.width() / bounds.width().max(1.0)).min(area.height() / bounds.height().max(1.0)).min(PREVIEW_MOST);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let origin = area.center() - bounds.size() * scale / 2.0;
    let map = |q: Pos2| origin + (q - bounds.min) * scale;
    let cards = boxes.into_iter().map(|(r, look, rows)| MiniCard { rect: Rect::from_min_max(map(r.min), map(r.max)), look, rows }).collect();
    let lines = lines.into_iter().map(|l| l.into_iter().map(map).collect()).collect();
    Some(Preview { cards, lines, scale })
}

fn preview_area(paint: &egui::Painter, p: &Palette, rect: Rect, z: f32) -> Option<Rect> {
    let area = rect.shrink(PREVIEW_MARGIN * z);
    let label = ux::galley(paint, &tr("Diagram preview"), types::TINY.scaled(z), p.text_secondary, None);
    let inside = preview_inside(area, z);
    (label.size().x + 2.0 * PREVIEW_LABEL_IN * z <= area.width() && inside.width() > 0.0 && inside.height() > 0.0).then_some(area)
}

pub(crate) fn preview_enclosed(area: Rect, figures: impl IntoIterator<Item = Rect>) -> bool {
    figures.into_iter().any(|r| r.is_positive() && area.contains_rect(r))
}

fn preview_inside(area: Rect, z: f32) -> Rect {
    Rect::from_min_max(area.min + vec2(PREVIEW_INSET, PREVIEW_LABEL_BAND) * z, area.max - vec2(PREVIEW_INSET, PREVIEW_INSET) * z)
}

fn draw_preview(paint: &egui::Painter, d: &Drawing<'_>, default: &Result<DefaultDiagram, BindingProblem>, area: Rect, z: f32) {
    let p = d.p;
    let label = ux::galley(paint, &tr("Diagram preview"), types::TINY.scaled(z), p.text_secondary, None);
    let inside = preview_inside(area, z);
    paint.rect_filled(area, 4.0 * z, p.page);
    paint.rect_stroke(area, 4.0 * z, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint.galley(area.min + vec2(PREVIEW_LABEL_IN * z, 0.0), label, p.text_secondary.into());
    let shown = match default {
        Ok(DefaultDiagram::Bound(g)) => preview(d.store, d.notations, *g, inside),
        _ => None,
    };
    let Some(shown) = shown else {
        let (said, problem) = preview_instead(default);
        let ink = if problem { p.text } else { p.text_muted };
        let (ty, top) = (types::CAPTION.scaled(z), area.top() + PREVIEW_LABEL_BAND * z);
        let set = |rows| ux::galley_rows(paint, &said, ty, ink, Some(area.width()), rows);
        let two = set(2);
        let g = if top + two.size().y <= area.bottom() { two } else { set(1) };
        let at = area.center() - g.size() / 2.0;
        paint.galley(pos2(at.x, at.y.max(top)), g, ink.into());
        return;
    };
    let clip = paint.with_clip_rect(area.intersect(paint.clip_rect()));
    for line in &shown.lines {
        clip.add(egui::Shape::line(line.clone(), Stroke::new(1.0, p.text_secondary)));
    }
    for c in &shown.cards {
        mini_card(&clip, p, c, shown.scale);
    }
}

fn mini_card(paint: &egui::Painter, p: &Palette, c: &MiniCard, s: f32) {
    let r = c.rect;
    if c.look == MiniLook::Braces {
        paint.rect_filled(Rect::from_min_size(r.left_top(), vec2(r.width(), (5.0 * s).max(1.0))), 1.0, p.purple);
        return;
    }
    if c.look == MiniLook::Diamond {
        let points = vec![r.left_center(), r.center_top(), r.right_center(), r.center_bottom()];
        paint.add(egui::Shape::convex_polygon(points, p.surface, Stroke::new(1.0, p.text_secondary)));
        return;
    }
    let (fill, edge) = match c.look {
        MiniLook::Tinted => (p.card, p.card_edge),
        MiniLook::Note => (p.amber_tint, p.amber),
        MiniLook::Constraint => (p.surface, p.purple),
        MiniLook::Plain | MiniLook::Tabbed | MiniLook::Braces | MiniLook::Diamond => (p.surface, p.border),
    };
    if c.look == MiniLook::Tabbed {
        let tab =
            Rect::from_min_size(pos2(r.left(), r.top() - (PACKAGE_TAB_HEIGHT - 1.0) * s), vec2((r.width() * 0.4).max(2.0), PACKAGE_TAB_HEIGHT * s));
        paint.rect_filled(tab, 2.0, fill);
        paint.rect_stroke(tab, 2.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    paint.rect_filled(r, 2.0, fill);
    paint.rect_stroke(r, 2.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    if matches!(c.look, MiniLook::Note | MiniLook::Tabbed | MiniLook::Constraint) {
        return;
    }
    let bar = |y: f32, w: f32, h: f32, colour: ux::Colour| {
        if y + h <= r.bottom() - 1.0 {
            paint.rect_filled(Rect::from_min_size(pos2(r.left() + CARD_INSET * s, y), vec2((r.width() * w).max(1.0), h.max(1.0))), 1.0, colour);
        }
    };
    bar(r.top() + 30.0 * s, 0.5, 8.0 * s, p.text_muted);
    let header = r.top() + CARD_HEADER * s;
    if !c.rows.is_empty() && header < r.bottom() {
        paint.rect_filled(Rect::from_min_size(pos2(r.left(), header), vec2(r.width(), 1.0)), 0.0, edge);
    }
    let mut y = r.top() + CARD_FIRST_ROW * s;
    for (i, rows) in c.rows.iter().enumerate() {
        if i > 0 {
            y += COMPARTMENT_GAP * CARD_ROW * s;
        }
        for _ in 0..*rows {
            bar(y + 4.0 * s, 0.45, 5.0 * s, p.border);
            y += CARD_ROW * s;
        }
    }
}

#[cfg(test)]
#[test]
fn a_thumbnails_card_of_no_compartment_has_no_line_under_its_header() {
    let lines = |rows: Vec<usize>| {
        let card = MiniCard { rect: Rect::from_min_size(Pos2::ZERO, vec2(200.0, 120.0)), look: MiniLook::Plain, rows };
        let mut out = egui::Context::default().run_ui(egui::RawInput::default(), |ui| mini_card(ui.painter(), &ux::LIGHT, &card, 1.0));
        out.textures_delta.clear();
        let level = |s: &egui::Shape| matches!(s, egui::Shape::Rect(r) if r.rect.size() == vec2(200.0, 1.0));
        out.shapes.iter().filter(|c| level(&c.shape)).count()
    };
    assert_eq!((lines(vec![]), lines(vec![0]), lines(vec![2, 1])), (0, 1, 1));
}
