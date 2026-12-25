//! The types of a UML structure diagram as the shell shows them (AR-957): a class, package or
//! object diagram (UML Annex A, B.3.2), each with its words and a sketch for its card on the New
//! diagram dialog's type step, in the order and with the keys of `archforge_uml::STRUCTURE_TYPES`.

use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::DiagramType;
use egui::{Painter, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::ux::{self, Palette, types};

/// The types of a UML structure diagram, the default first: `archforge_uml::STRUCTURE_TYPES`, each
/// with its words and sketch.
pub(crate) static TYPES: [DiagramType; 3] = [
    DiagramType {
        key: archforge_uml::CLASS_DIAGRAM_TYPE,
        word: || tr("Class diagram"),
        description: || tr("Classes, interfaces and the relationships between them."),
        new_word: || tr("New class diagram"),
        sketch: classes,
    },
    DiagramType {
        key: archforge_uml::PACKAGE_DIAGRAM_TYPE,
        word: || tr("Package diagram"),
        description: || tr("Packages and their imports, merges and dependencies."),
        new_word: || tr("New package diagram"),
        sketch: packages,
    },
    DiagramType {
        key: archforge_uml::OBJECT_DIAGRAM_TYPE,
        word: || tr("Object diagram"),
        description: || tr("Objects of your classes and the links between them, at one moment."),
        new_word: || tr("New object diagram"),
        sketch: objects,
    },
];

/// A point of a sketch 190 px wide and 100 px tall, centred in `r`.
fn at(r: Rect, x: f32, y: f32) -> egui::Pos2 {
    r.center() + vec2(x - 95.0, y - 50.0)
}

/// A card of a sketch: filled, edged, its name at its top left, a rule under the name; gives where
/// the name went.
fn card(paint: &Painter, p: &Palette, card: Rect, name: &str, rule: f32) -> Rect {
    paint.rect_filled(card, 5.0, p.surface);
    paint.rect_stroke(card, 5.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let named = ux::text(paint, card.min + vec2(8.0, 4.0), name, types::TINY, p.text, Some(card.width() - 12.0));
    paint.line_segment([pos2(card.left(), card.top() + rule), pos2(card.right(), card.top() + rule)], Stroke::new(1.0, p.border));
    named
}

/// A muted bar standing for a row of text, `w` wide, at `x`, `y` of `card`.
fn bar(paint: &Painter, p: &Palette, card: Rect, x: f32, y: f32, w: f32) {
    paint.rect_filled(Rect::from_min_size(card.min + vec2(x, y), vec2(w, 3.0)), 1.5, p.text_muted);
}

/// Two classes joined by an association: Order with its attributes and operations, and Customer.
fn classes(paint: &Painter, p: &Palette, r: Rect) {
    let order = Rect::from_min_size(at(r, 8.0, 15.0), vec2(84.0, 70.0));
    let customer = Rect::from_min_size(at(r, 122.0, 27.0), vec2(62.0, 46.0));
    card(paint, p, order, &tr("Order"), 22.0);
    card(paint, p, customer, &tr("Customer"), 20.0);
    paint.line_segment([pos2(order.left(), order.top() + 44.0), pos2(order.right(), order.top() + 44.0)], Stroke::new(1.0, p.border));
    for (y, w) in [(28.0, 46.0), (35.0, 34.0), (51.0, 40.0)] {
        bar(paint, p, order, 8.0, y, w);
    }
    bar(paint, p, customer, 8.0, 28.0, 36.0);
    let y = r.center().y;
    paint.line_segment([pos2(order.right(), y), pos2(customer.left(), y)], Stroke::new(1.2, p.text_secondary));
}

/// Two packages, each a tab over its body, Sales importing Billing: a dashed arrow with an open
/// head.
fn packages(paint: &Painter, p: &Palette, r: Rect) {
    let mut bodies = [Rect::NOTHING; 2];
    for (i, (x, name)) in [(8.0, tr("Sales")), (110.0, tr("Billing"))].into_iter().enumerate() {
        let tab = Rect::from_min_size(at(r, x, 24.0), vec2(30.0, 11.0));
        let body = Rect::from_min_size(at(r, x, 34.0), vec2(72.0, 44.0));
        for b in [tab, body] {
            paint.rect_filled(b, 2.0, p.surface);
            paint.rect_stroke(b, 2.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
        ux::text(paint, body.min + vec2(8.0, 6.0), &name, types::TINY, p.text, Some(body.width() - 12.0));
        bar(paint, p, body, 8.0, 27.0, 34.0);
        bodies[i] = body;
    }
    let y = bodies[0].center().y;
    let (from, to) = (bodies[0].right() + 3.0, bodies[1].left() - 2.0);
    let ink = Stroke::new(1.2, p.text_secondary);
    let mut x = from;
    while x < to - 1.0 {
        paint.line_segment([pos2(x, y), pos2((x + 4.0).min(to), y)], ink);
        x += 7.0;
    }
    paint.line_segment([pos2(to - 6.0, y - 4.0), pos2(to, y)], ink);
    paint.line_segment([pos2(to - 6.0, y + 4.0), pos2(to, y)], ink);
}

/// Two objects joined by a link, drawn as the object card is (H3): each name underlined with its
/// class, the class in lighter ink, and one compartment of slots written `feature = value`, never
/// the bars a class sketch shows for its members, so the card cannot be taken for a class.
fn objects(paint: &Painter, p: &Palette, r: Rect) {
    let mut cards = [Rect::NOTHING; 2];
    let shop =
        [(0.0, 88.0, "ada", tr("Customer"), format!("{} = \"Ada\"", tr("name"))), (104.0, 86.0, "o1", tr("Order"), format!("{} = 120", tr("total")))];
    for (i, (x, w, name, class, slot)) in shop.into_iter().enumerate() {
        let c = Rect::from_min_size(at(r, x, 28.0), vec2(w, 44.0));
        paint.rect_filled(c, 5.0, p.surface);
        paint.rect_stroke(c, 5.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let room = c.width() - 12.0;
        let named = ux::text(paint, c.min + vec2(6.0, 4.0), name, types::TINY, p.text, Some(room));
        let typed = ux::text(
            paint,
            pos2(named.right(), named.top()),
            &format!(" : {class}"),
            types::TINY,
            p.text_secondary,
            Some((c.right() - 6.0 - named.right()).max(0.0)),
        );
        let under = named.bottom() - 1.0;
        paint.line_segment([pos2(named.left(), under), pos2(typed.right(), under)], Stroke::new(1.0, p.text));
        let rule = c.top() + 23.0;
        paint.line_segment([pos2(c.left(), rule), pos2(c.right(), rule)], Stroke::new(1.0, p.border));
        ux::text(paint, pos2(c.left() + 6.0, rule + 3.0), &slot, types::TINY, p.text_secondary, Some(room));
        cards[i] = c;
    }
    let y = r.center().y;
    paint.line_segment([pos2(cards[0].right(), y), pos2(cards[1].left(), y)], Stroke::new(1.2, p.text_secondary));
}
