//! An actor on a UML use case diagram (AR-1073; FigCraft component Canvas / Use case actor, 128324):
//! a stick figure with the actor's name below it, both in the node's rectangle, which UML's kind draws
//! itself (`DiagramKind::draw_card`), and where the name is typed in place, below the figure
//! (`DiagramKind::name_field`). The node's size sizes the figure, in its own proportions; the name keeps
//! its size and takes up to three lines, the last cut with an ellipsis, which the pointer and a screen
//! reader read whole.

use archforge_diagram::figure::{STICK_LINE, STICK_NAME_LINE, STICK_NAME_SIZE, STICK_SIZE, stick};
use archforge_diagram::node;
use archforge_mof::{Obj, Store};
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::ux::{self, Type, types};
use archforge_shell_api::canvas::{CardLabel, CardPart, DETAIL_ZOOM, Drawing, element_of, look_of};
use archforge_shell_api::kinds::CardDrawn;
use archforge_shell_api::widgets::{self, Registry};

/// Whether the element `e` is an actor.
pub(crate) fn is_actor(store: &Store, e: Obj) -> bool {
    store.class_of(e).ok() == Some(archforge_uml::ACTOR)
}

/// An actor as it stands in its node's rectangle, on screen.
struct Placed {
    /// The figure's box, in the design's proportions.
    figure: Rect,
    /// The lines of the name as shown, each with its box, and the box around them all.
    rows: Vec<(String, Rect)>,
    name: Rect,
    /// The style of the name.
    ty: Type,
    /// Whether the lines leave some of the name out.
    cut: bool,
}

/// Places the actor named `name` in its node's `rect` at zoom `z`, where the notation says the figure and each
/// line of the name stand ([`stick`]), which a press and a note's link go by too. The font says how wide a line
/// is, and where a name breaks that holds letters whose widths are not known there. All of it is worked out in
/// diagram units and then zoomed, so neither a line of the name nor the figure jumps while the canvas zooms.
fn place(paint: &egui::Painter, name: &str, rect: Rect, z: f32) -> Placed {
    let z = if z.is_finite() { z.max(0.001) } else { 1.0 };
    let node = archforge_diagram::Rect::new(0.0, 0.0, f64::from(rect.width() / z), f64::from(rect.height() / z));
    let at = stick(name, &node);
    let ty = types::FIGURE_NAME.scaled(at.scale);
    let on_screen =
        |r: archforge_diagram::Rect| Rect::from_min_size(rect.min + vec2(r.x as f32, r.y as f32) * z, vec2(r.width as f32, r.height as f32) * z);
    let (rows, cut): (Vec<(String, f32)>, bool) = if at.sure {
        let width = |text: &str| ux::galley(paint, text, ty, ux::CLEAR, None).size().x;
        (at.name.iter().map(|line| (line.text.clone(), width(&line.text))).collect(), at.cut)
    } else {
        let set = ux::galley_rows(paint, name, ty, ux::CLEAR, Some(node.width.max(1.0) as f32), at.name.len());
        (set.rows.iter().map(|r| (r.text().trim().to_string(), r.size.x)).collect(), set.elided)
    };
    let top = at.name.first().map_or(rect.center(), |line| on_screen(line.at).center_top());
    let rows: Vec<(String, Rect)> = rows
        .into_iter()
        .enumerate()
        .map(|(i, (text, width))| {
            let size = vec2(width, ty.line) * z;
            (text, Rect::from_min_size(pos2(top.x - size.x / 2.0, top.y + size.y * i as f32), size))
        })
        .collect();
    let name = rows.iter().map(|(_, r)| *r).reduce(Rect::union).unwrap_or(Rect::from_min_size(top, Vec2::ZERO));
    Placed { figure: on_screen(at.figure), rows, name, ty: types::FIGURE_NAME.scaled(at.scale * z), cut }
}

/// Draws the stick figure in its box `at`, its lines `stroke` wide and coloured, its head filled with
/// `fill`: the head, the arms, and the body down to the two legs, each line with round ends.
fn draw_figure(paint: &egui::Painter, at: Rect, stroke: Stroke, fill: ux::Colour) {
    // The design's box holds lines two units wide, whose middles stay within 19 units of its middle
    // to the sides and 35 up and down; wider ones draw the figure in, so they stay in the box.
    let design = at.height() / STICK_SIZE.1;
    let scale = design.min((at.height() - stroke.width) / 70.0).min((at.width() - stroke.width) / 38.0).max(0.0);
    let q = |x: f32, y: f32| at.center() + (vec2(x, y) - vec2(STICK_SIZE.0, STICK_SIZE.1) / 2.0) * scale;
    let (hip, hands, feet) = (q(22.0, 48.0), [q(3.0, 32.0), q(41.0, 32.0)], [q(6.0, 72.0), q(38.0, 72.0)]);
    paint.line_segment([q(22.0, 21.0), hip], stroke);
    paint.line_segment(hands, stroke);
    paint.add(egui::Shape::line(vec![feet[0], hip, feet[1]], stroke));
    for end in hands.into_iter().chain(feet) {
        paint.circle_filled(end, stroke.width / 2.0, stroke.color);
    }
    paint.circle(q(22.0, 12.0), 9.0 * scale, fill, stroke);
}

/// Draws an actor's node at `c.rect`: the figure in the node's own border colour and width, else in
/// the text's, its head in the node's fill, else the surface's, and its name below in the node's text
/// colour. Its name goes while it is typed there. Records the name in `registry`, as a label a screen
/// reader reads whole; the pointer on the figure or its name says the whole name where it is shown cut
/// or too small to read. False for any other card.
pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    if !is_actor(d.store, c.element) {
        return false;
    }
    let (p, z, look) = (d.p, d.view.zoom, look_of(d.store, c.node, node::STYLE));
    let name = c.card.title.text();
    let at = place(paint, &name, c.rect, z);
    // No wider than a tenth of the figure, whose lines would run into each other.
    let width = (look.width.unwrap_or(STICK_LINE) * z).min(at.figure.height() / 10.0).max(1.0);
    draw_figure(paint, at.figure, Stroke::new(width, look.stroke.unwrap_or(p.text)), look.fill.unwrap_or(p.surface));
    let Ok(id) = d.store.uuid(c.node) else { return true };
    if d.renaming == Some(id) {
        return true;
    }
    let ink = look.text.unwrap_or(p.text);
    for (row, r) in &at.rows {
        let g = ux::galley(paint, row, at.ty, ink, None);
        paint.galley(pos2(r.center().x - g.size().x / 2.0, r.top()), g, ink.into());
    }
    let label = format!("workspace.canvas.node.{id}.name");
    widgets::record_visible(ui, registry, &label, "label", at.name);
    let unread = at.cut || z < DETAIL_ZOOM;
    let shown = if at.cut { at.rows.iter().map(|(row, _)| row.as_str()).collect::<Vec<_>>().join(" ") } else { name.to_string() };
    // The figure and each line of the name take a press, and not the empty margin around them.
    let parts = at.rows.iter().map(|(_, r)| *r).chain([at.figure]);
    d.parts.borrow_mut().extend(parts.map(|rect| CardPart { rect, node: id, hover: unread.then(|| name.to_string()) }));
    d.labels.borrow_mut().push(CardLabel { rect: at.name, node: id, id: label, shown, whole: name.to_string(), hover: unread });
    true
}

/// Where the name typed in place on the actor's node `n` at `rect` goes: on one line below the figure,
/// where the name stands, as wide as a new figure's name or the node, in the name's style; none for
/// any other card.
pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, z: f32) -> Option<(Rect, Type)> {
    let actor = element_of(store, n, node::ELEMENT).filter(|e| is_actor(store, *e))?;
    let at = place(paint, &archforge_core::name_of(store, actor), rect, z);
    let size = vec2(rect.width().max(archforge_uml::ACTOR_SIZE.0 as f32 * z), (STICK_NAME_LINE + 4.0) * z);
    let top = Pos2::new(rect.center().x - size.x / 2.0, at.name.top() - 2.0 * z);
    Some((Rect::from_min_size(top, size), types::FIGURE_NAME.scaled(z)))
}

/// The style the name is set in is the one a new node is sized by.
const _: () = assert!(types::FIGURE_NAME.size == STICK_NAME_SIZE && types::FIGURE_NAME.line == STICK_NAME_LINE);
