//! UML's package card on the canvas (AR-113, AR-565), which UML's diagram kind draws itself
//! (`DiagramKind::draw_card`): a card with a tab over its top left, as a folder's, that holds its
//! name, and the name typed in place there, the tab growing with it (`DiagramKind::name_field`);
//! the path of the packages that own it under the card, which a screen reader and the pointer read
//! whole; and inside the card its Diagram preview (AR-558): a labelled thumbnail of the package's
//! default diagram, its cards and lines scaled into it, or Empty diagram, which says to a screen
//! reader and the pointer the diagram it shows and the path of the package that owns it. Every
//! appearance of a package previews the one diagram its binding names, as entry opens it, never the
//! first found; with none, it says No UML structure diagram yet, and with an unsound binding what is
//! wrong with it in place of the thumbnail (AR-583). Where no preview shows, the name is in the
//! card's body under a short empty tab (AR-559); while another figure lies wholly inside the preview, the preview
//! gives way to the name at the body's top left (AR-571).

use archforge_diagram::figure::Tone;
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

/// Whether the element `e` is a package, whose card UML draws itself.
fn is_package(store: &Store, e: Obj) -> bool {
    store.class_of(e).ok() == Some(archforge_uml::PACKAGE)
}

/// Draws a package's card at `c.rect` (AR-113): its tab, its card joined to the tab, dimmed and
/// dashed for a package of another scope, in the node's own look; the path of its owners under it
/// (AR-565); and the thumbnail of its default diagram inside it, labelled Diagram preview (AR-558),
/// or why it has none (AR-583).
/// Its name is in the tab while the preview shows; where there is none, below [`DETAIL_ZOOM`] or on
/// a card with no room for it, the name is in the card's body and the tab is the short empty one of
/// a package shown by its name alone (AR-559); while another figure lies wholly inside the preview
/// ([`preview_enclosed`]), so too, the name at the body's top left, clear of the figure (AR-571).
/// The tab holds the name as it is typed while it is renamed. Records the tab, the path and the
/// preview in `registry`; the tab, and a name cut in the body, as parts of the card that take a
/// press and say the whole name where it is shown cut; and the path and the preview as labels, the
/// preview saying the diagram it shows and where it lives. False for any other card, which the
/// canvas draws.
pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    if !is_package(d.store, c.element) {
        return false;
    }
    let (card, rect, z) = (c.card, c.rect, d.view.zoom);
    let id = d.store.uuid(c.node).ok();
    let renaming = id.is_some() && id == d.renaming;
    // Clipped to the card as drawn.
    let inner = paint.with_clip_rect(rect.intersect(paint.clip_rect()));
    let (p, border) = card_palette(d.p, d.store, c.node, card.elsewhere, true, z);
    let p = &p;
    // Where the preview goes: none from afar, on a card with no room for it or while another
    // figure lies wholly inside it, and then the name is in the body.
    let area = if z >= DETAIL_ZOOM { preview_area(paint, d.p, rect, z) } else { None };
    // Every figure on the diagram, nested ones among them, as drawn.
    let figures = d.boxes().map(|(n, _)| d.node_rect(n));
    let enclosed = area.is_some_and(|area| preview_enclosed(area, figures));
    let preview_at = area.filter(|_| !enclosed);
    // Its tab, over its top left, holding its name: the name as it is typed while it is renamed.
    let title = card.title.text();
    let name = if renaming { d.rename_text.unwrap_or(&title) } else { &*title };
    let (mut tab, shown, cut) = package_tab(paint, rect, name, z, p.text);
    if preview_at.is_none() && !renaming {
        tab.set_width((PACKAGE_TAB_EMPTY * z).min(tab.width()));
    }
    package_frame(paint, p, rect, tab, z, border, if c.selected { p.accent } else { p.card_edge }, card.elsewhere);
    // The name, in the tab over a preview, else in the body, at its top left clear of a figure
    // lying inside it, which shows it whole on hover where it is cut; none but the field's while it
    // is renamed.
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
        parts.push(CardPart { rect: tab, node: id, hover: (cut && in_tab).then(|| title.to_string()) });
        if let Some((at, true)) = in_body {
            parts.push(CardPart { rect: at, node: id, hover: Some(title.to_string()) });
        }
    }
    // Where the package lives, under its card; the root, which no package owns, has none.
    if z >= DETAIL_ZOOM
        && !card.owner_path.is_empty()
        && let Some(id) = id
    {
        let badge = path_badge(paint, rect, &card.owner_path, z, d.p.text_secondary, id);
        widgets::record_visible(ui, registry, &badge.id, "label", badge.rect);
        d.labels.borrow_mut().push(badge);
    }
    if let Some(area) = preview_at {
        // The package's default diagram, as its one binding names it, scaled into its card under
        // its label; read from the store's index of references for each card that shows it.
        let default = archforge_uml::defaults::resolve(d.store, c.element);
        draw_preview(&inner, d, &default, area, z);
        if let Some(id) = id {
            let preview = format!("workspace.canvas.node.{id}.preview");
            widgets::record_visible(ui, registry, &preview, "image", area);
            let whole = preview_said(d.store, &default, &card.owner_path, &title, || archforge_uml::defaults::has_eligible(d.store, c.element));
            d.labels.borrow_mut().push(CardLabel { rect: area, node: id, id: preview, shown: tr("Diagram preview"), whole, hover: true });
        }
    }
    true
}

/// Where the name typed in place on the node `n`'s card at `rect` goes while it reads `text`: in
/// a package's tab, which grows with it, in the tab's style (AR-113); none for any other card.
pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, ux::Type)> {
    element_of(store, n, node::ELEMENT).filter(|e| is_package(store, *e))?;
    // Laid out for its size alone: the field draws the text itself.
    let (tab, _, _) = package_tab(paint, rect, text, z, ux::CLEAR);
    Some((tab.shrink2(vec2(4.0, 3.0) * z), types::SMALL_STRONG.scaled(z)))
}

/// A package's name in its card's body at `rect` while a figure lies wholly inside its preview
/// (AR-571; FigCraft P3 128110): at the body's top left, under the empty tab and clear of the
/// middle the figure covers, in the tab's style and `ink`, cut to the card's width. Where it was
/// drawn, and whether it was cut, for the card to show it whole on hover.
fn name_at_top(inner: &egui::Painter, name: &str, rect: Rect, z: f32, ink: ux::Colour) -> (Rect, bool) {
    let (ty, pad) = (types::SMALL_STRONG.scaled(z), PACKAGE_TAB_PAD * z);
    let room = (rect.width() - 2.0 * pad).max(0.0);
    let cut = ux::galley(inner, name, ty, ink, None).size().x > room;
    let g = ux::galley(inner, name, ty, ink, Some(room));
    let at = Rect::from_min_size(rect.min + vec2(pad, PACKAGE_NAME_TOP * z), g.size());
    inner.galley(at.min, g, ink.into());
    (at, cut)
}

/// How far under the top of a package's body its name is while a figure lies inside its preview
/// (FigCraft P3 128110).
const PACKAGE_NAME_TOP: f32 = 4.0;
/// The margin between a package's card and the thumbnail of its diagram, and the room inside the
/// thumbnail around what it shows.
const PREVIEW_MARGIN: f32 = 10.0;
const PREVIEW_INSET: f32 = 8.0;
/// The most a thumbnail enlarges its diagram, so a few small cards still read as a thumbnail.
const PREVIEW_MOST: f32 = 0.5;
/// The band at the top of a preview that holds its Diagram preview label, and how far the label is
/// in from the preview's left edge (FigCraft 128058).
const PREVIEW_LABEL_BAND: f32 = 16.0;
const PREVIEW_LABEL_IN: f32 = 6.0;

/// What a package's preview says to a screen reader and the pointer (AR-558): the path of the
/// package, `owners` down to `package` itself, and its `default` diagram it shows; that it has no
/// UML structure diagram yet; or what is wrong with its binding and the choice that mends it (AR-583),
/// of a diagram to make first when `own` finds none of its own.
fn preview_said(store: &Store, default: &Result<DefaultDiagram, BindingProblem>, owners: &[String], package: &str, own: impl Fn() -> bool) -> String {
    let path: Vec<&str> = owners.iter().map(String::as_str).chain([package]).collect();
    let path = path.join(PATH_SEP);
    let problem = match default {
        Ok(DefaultDiagram::Bound(g)) => {
            return fmt(&tr("Diagram preview of {diagram}, owned by {path}"), &[("diagram", &archforge_core::name_of(store, *g)), ("path", &path)]);
        }
        // A package's default always applies: only a profile's does not, whose card is not a package's.
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => crate::uml_said::no_structure_diagram(),
        Err(problem) => crate::uml_said::binding_fault(archforge_uml::defaults::fault_of(problem), own()),
    };
    fmt(&tr("Diagram preview, owned by {path}: {problem}"), &[("path", &path), ("problem", &problem)])
}

/// What a package's preview shows in place of a thumbnail of its `default` diagram (AR-583), and
/// whether it is a problem to read rather than a quiet state: Empty diagram for a default that
/// shows nothing, No UML structure diagram yet, or a missing or unsound binding named, never another
/// diagram.
fn preview_instead(default: &Result<DefaultDiagram, BindingProblem>) -> (String, bool) {
    match default {
        Ok(DefaultDiagram::Bound(_)) => (tr("Empty diagram"), false),
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => (crate::uml_said::no_structure_diagram(), false),
        Err(BindingProblem::Missing) => (tr("No default diagram"), true),
        Err(_) => (tr("No valid default diagram"), true),
    }
}

/// How far a package's owning path is under its card.
const PATH_BADGE_GAP: f32 = 6.0;

/// Draws a package's owning path under its card (AR-565), `Owner: Commerce platform › Operations`, in the
/// caption style and the canvas's secondary ink: its words say what it is, never its colour alone.
/// It is as wide as the card at most: its first owners fold into `…` so the nearest stay, and the
/// nearest alone is cut at its end ([`ux::cut_front`]).
fn path_badge(paint: &egui::Painter, card: Rect, owners: &[String], z: f32, ink: ux::Colour, node: Uuid) -> CardLabel {
    let ty = types::CAPTION.scaled(z);
    let template = tr("Owner: {path}");
    let say = |path: &str| fmt(&template, &[("path", path)]);
    let width = card.width().max(0.0);
    let (shown, _) = ux::cut_front(owners, PATH_SEP, |t| ux::galley(paint, &say(t), ty, ink, None).size().x <= width);
    let shown = say(&shown);
    let rect = ux::text(paint, pos2(card.left(), card.bottom() + PATH_BADGE_GAP * z), &shown, ty, ink, Some(width));
    CardLabel { rect, node, id: format!("workspace.canvas.node.{node}.path"), shown, whole: say(&owners.join(PATH_SEP)), hover: true }
}

/// How a card of a thumbnail is drawn: as the card it stands for is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniLook {
    Plain,
    Tinted,
    Tabbed,
    Note,
    /// A constraint note and a constraint's braces (AR-133).
    Constraint,
    Braces,
    /// An n-ary association's diamond (AR-128).
    Diamond,
}

/// One card of a thumbnail, on screen: its look and how many rows each of its compartments has.
#[derive(Debug, Clone, PartialEq)]
pub struct MiniCard {
    pub rect: Rect,
    pub look: MiniLook,
    pub rows: Vec<usize>,
}

/// A diagram scaled into a thumbnail (AR-113): its cards and its lines as they are laid out, and
/// the scale it was drawn at.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub cards: Vec<MiniCard>,
    pub lines: Vec<Vec<Pos2>>,
    pub scale: f32,
}

/// `d` scaled to fit `area`, centred, enlarged at most [`PREVIEW_MOST`]: none when it shows
/// nothing. Each card is where `d`'s index holds it, measured as the index is built and not again
/// (AR-946).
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
                        // A package's default diagram is a structure diagram, which shows no actor.
                        Tone::Plain | Tone::Stick => MiniLook::Plain,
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
    // Every line's route in one pass over the index, not a lookup per line.
    let lines: Vec<Vec<Pos2>> = grid
        .lines()
        .map(|(_, points)| points.iter().map(|(x, y)| pos2(*x as f32, *y as f32)).collect::<Vec<_>>())
        .filter(|points| points.len() >= 2 && points.iter().all(|q| q.is_finite()))
        .collect();
    // A package's tab stands above its card, so it is in the bounds too.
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

/// Where the Diagram preview goes on a package's card at `rect` (AR-558): inside the card's margin;
/// none where the card has no room for the whole label with a thumbnail under it, so a thumbnail
/// never shows without its label.
fn preview_area(paint: &egui::Painter, p: &Palette, rect: Rect, z: f32) -> Option<Rect> {
    let area = rect.shrink(PREVIEW_MARGIN * z);
    let label = ux::galley(paint, &tr("Diagram preview"), types::TINY.scaled(z), p.text_secondary, None);
    let inside = preview_inside(area, z);
    (label.size().x + 2.0 * PREVIEW_LABEL_IN * z <= area.width() && inside.width() > 0.0 && inside.height() > 0.0).then_some(area)
}

/// Whether one of `figures`, the rectangles of the figures on a diagram as drawn, lies wholly
/// inside a package's Diagram preview at `area` (AR-571; FigCraft P3 128110/128194): drawn over the
/// preview it would read as a member of the package, so the preview gives way to the package's name
/// alone until none does. Stored sizes, positions and owners stay as they are. A figure partly over
/// the preview leaves it, as does one with no area; the package's own card, larger than its preview,
/// never encloses it.
pub(crate) fn preview_enclosed(area: Rect, figures: impl IntoIterator<Item = Rect>) -> bool {
    figures.into_iter().any(|r| r.is_positive() && area.contains_rect(r))
}

/// Where the thumbnail goes in a preview at `area`: under its label, inset.
fn preview_inside(area: Rect, z: f32) -> Rect {
    Rect::from_min_max(area.min + vec2(PREVIEW_INSET, PREVIEW_LABEL_BAND) * z, area.max - vec2(PREVIEW_INSET, PREVIEW_INSET) * z)
}

/// The Diagram preview of a package's card at `area` ([`preview_area`]; AR-113, AR-558): a surface
/// on the page tint with a border, so it reads as a control and not as the package's members,
/// labelled Diagram preview at its top left, with the package's `default` diagram scaled under the
/// label, or what shows instead ([`preview_instead`]). The thumbnail's cards are drawn as outlines
/// and never hold a preview of their own, so a default that shows its own package, or two that show
/// each other, draws one level deep.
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
        // In the middle of the preview, never over its label: a problem in the text's own ink. On a
        // second line where the first does not hold it, while the preview is high enough for two.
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
        // The preview's scale is already the screen's: the area it was fitted to is zoomed.
        mini_card(&clip, p, c, shown.scale);
    }
}

/// One card of a thumbnail drawn at `s` (its diagram's scale on screen): its outline, a bar for
/// its name, a line under its header when it has compartments, and a bar for each row that fits.
fn mini_card(paint: &egui::Painter, p: &Palette, c: &MiniCard, s: f32) {
    let r = c.rect;
    if c.look == MiniLook::Braces {
        paint.rect_filled(Rect::from_min_size(r.left_top(), vec2(r.width(), (5.0 * s).max(1.0))), 1.0, p.purple);
        return;
    }
    // An n-ary association's diamond, hollow in the lines' ink (AR-128).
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

/// A thumbnail's card has the line under its header where the card it stands for has it: not on a
/// card of no compartment (AR-942).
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
