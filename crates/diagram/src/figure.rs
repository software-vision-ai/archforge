//! What a notation draws, described without a toolkit: a node of an element is
//! a [`Card`] (an eyebrow, a title and compartments of rows), and an edge of an element a [`Line`]
//! (marks and texts at its ends, its dashes, its status, a note). The notation describes; the
//! canvas draws every description alike, with the routing, the hover, the labels, the drags, the
//! notes and the links, which stay shared.

use unicode_segmentation::UnicodeSegmentation;

use crate::grid::Rect;

/// A text on the canvas: words the shell translates, an English template with named arguments, or
/// the model's own text, shown as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Said(&'static str, Vec<(&'static str, String)>),
    Plain(String),
}

impl Text {
    /// Words without arguments.
    pub fn said(template: &'static str) -> Text {
        Text::Said(template, Vec::new())
    }
}

/// What joins the names of a path of nested elements wherever the window shows one, on a figure or
/// beside it: `Commerce platform › Orders`. Agents read paths joined by `::`.
pub const PATH_SEP: &str = " › ";

/// A node's card: its eyebrow (what kind of element it is), its title and its compartments, each a
/// run of rows under a dividing line.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub eyebrow: Text,
    pub title: CardTitle,
    pub compartments: Vec<Vec<Row>>,
    /// The words for the rows past the card's height, one and many, each with `{n}`.
    pub more: (&'static str, &'static str),
    /// Rows the notation left out of its compartments, past the most it lists (a package holding
    /// many elements): counted with those past the card's height.
    pub hidden: usize,
    /// An element of another scope than the diagram's (a table of another schema): drawn dimmed,
    /// its outline dashed.
    pub elsewhere: bool,
    pub tone: Tone,
    /// Its name slanted: an abstract class.
    pub slanted: bool,
    /// What its name row says in braces after the name, as notation, never translated: `{final}`
    /// for a classifier nothing may specialize. None for nothing.
    pub braces: Option<String>,
    /// The rows of its template signature, drawn in a dashed box over its top-right corner, one
    /// parameter each in their order: a UML template (AR-130). Empty for none.
    pub template: Vec<String>,
    /// The names of the packages that own the element, from the model's root down to its owner: a
    /// package appearance says where it lives (AR-564). Empty for the root and for a card that
    /// tells no path.
    pub owner_path: Vec<String>,
}

/// What a card's header says under its eyebrow.
#[derive(Debug, Clone, PartialEq)]
pub enum CardTitle {
    /// The element's name.
    Named(String),
    /// An instance: its name, empty for an anonymous one, what it is an instance of, in order,
    /// and the value its specification gives, as a card writes it, none for none (AR-926). Drawn
    /// underlined, the name stronger than the rest, `don : Person`, then the value after
    /// [`VALUE_LEAD`], smaller, in the secondary ink and not underlined:
    /// `streetName : String = "S. Crown Street"`.
    Instance { name: String, classifiers: Vec<TitleClassifier>, value: Option<String> },
}

/// A classifier an instance's title names.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleClassifier {
    pub name: String,
    /// Slanted: an abstract classifier.
    pub slanted: bool,
}

/// A piece of a title set in one style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitlePart<'a> {
    pub text: &'a str,
    /// The element's own name, stronger than what says its kind.
    pub own: bool,
    pub slanted: bool,
}

impl CardTitle {
    /// The title in pieces, in order, which are its text joined: the one spelling of a title, for
    /// what reads it, what measures it and what draws it. An instance's is its name, ` : ` and its
    /// classifiers joined by `, `; `: Person` when it is anonymous, `don` when nothing with a name
    /// classifies it, and `:` with neither, as a link of an association without a name.
    pub fn parts(&self) -> Vec<TitlePart<'_>> {
        let own = |text| TitlePart { text, own: true, slanted: false };
        let rest = |text| TitlePart { text, own: false, slanted: false };
        let (name, classifiers) = match self {
            CardTitle::Named(name) => return vec![own(name)],
            CardTitle::Instance { name, classifiers, .. } => (name.as_str(), classifiers),
        };
        let mut parts = Vec::with_capacity(classifiers.len().saturating_mul(2).saturating_add(1));
        if !name.is_empty() {
            parts.push(own(name));
        }
        for (i, c) in classifiers.iter().filter(|c| !c.name.is_empty()).enumerate() {
            parts.push(rest(match (i, name.is_empty()) {
                (0, true) => ": ",
                (0, false) => " : ",
                _ => ", ",
            }));
            parts.push(TitlePart { text: &c.name, own: false, slanted: c.slanted });
        }
        if parts.is_empty() {
            parts.push(rest(":"));
        }
        parts
    }

    /// The value an instance's title writes after its parts and [`VALUE_LEAD`]; none for a name.
    pub fn value(&self) -> Option<&str> {
        match self {
            CardTitle::Instance { value, .. } => value.as_deref(),
            CardTitle::Named(_) => None,
        }
    }

    /// The title with `value` after it, an instance's; a name's as it is.
    pub fn with_value(self, value: Option<String>) -> CardTitle {
        match self {
            CardTitle::Instance { name, classifiers, .. } => CardTitle::Instance { name, classifiers, value },
            named => named,
        }
    }

    /// The title as one line of text: its parts joined, then ` = ` and its value when it has one.
    pub fn text(&self) -> std::borrow::Cow<'_, str> {
        match self {
            CardTitle::Named(name) => name.into(),
            CardTitle::Instance { value, .. } => {
                let parts = self.parts().iter().map(|p| p.text).collect::<String>();
                match value {
                    Some(v) => format!("{parts} {VALUE_LEAD}{v}").into(),
                    None => parts.into(),
                }
            }
        }
    }

    /// How wide the title is drawn on one line, in diagram units, worked out without a font: that
    /// width or a little more, so a card this wide between its insets ([`CARD_INSET`]) shows it
    /// whole, its value and the gap before it ([`VALUE_GAP`]) among it.
    pub fn width(&self) -> f32 {
        let title: f32 = self.parts().iter().map(|p| crate::advances::width(p.text, p.own, CARD_TITLE_SIZE)).sum();
        let value = |v: &str| {
            VALUE_GAP * CARD_TITLE_SIZE
                + crate::advances::width(VALUE_LEAD, false, CARD_VALUE_SIZE)
                + crate::advances::width(v, false, CARD_VALUE_SIZE)
        };
        title + self.value().map_or(0.0, value)
    }
}

/// The size a card's title is set in, in diagram units.
pub const CARD_TITLE_SIZE: f32 = 20.0;
/// The size an instance's value is set in after its title, in diagram units: the design's small
/// text beside the title's section text (AR-926).
pub const CARD_VALUE_SIZE: f32 = 12.0;
/// What an instance's title writes before its value (UML 2.5.1 §9.8.4).
pub const VALUE_LEAD: &str = "= ";
/// The gap between an instance's title and its value, a share of the title's size.
pub const VALUE_GAP: f32 = 0.25;
/// How far a card's header and its marks are from its sides.
pub const CARD_INSET: f32 = 18.0;
/// Where a row's text starts when the row keeps room for a mark before it ([`Lead`]).
pub const CARD_TEXT: f32 = 42.0;
/// The size a card's row is set in, in diagram units: the design's interface text.
pub const CARD_ROW_SIZE: f32 = 13.0;
/// The room a linked row keeps after its text for the link's mark.
pub const LINK_ROOM: f32 = 18.0;
/// A card's header's height in diagram units: the canvas draws a card by these five measures, and
/// a command grows a node by them ([`Card::height`]).
pub const CARD_HEADER: f32 = 66.0;
/// The top of a card's first row, under the card's top.
pub const CARD_FIRST_ROW: f32 = 77.0;
/// The pitch between two rows.
pub const CARD_ROW: f32 = 20.0;
/// The pitches between the last row of a compartment and the first of the next.
pub const COMPARTMENT_GAP: f32 = 1.0;
/// How far a card's foot is under its last row's end.
pub const CARD_FOOT: f32 = 9.0;

impl Card {
    /// How tall the card is to show every place in its compartments, in diagram units: a row a
    /// pitch, an empty compartment of several still a row, [`COMPARTMENT_GAP`] between two, and
    /// [`CARD_FOOT`] under the last; the header alone when it has no place. Rows the notation left
    /// out ([`Card::hidden`]) take none: the card counts them however tall it is.
    pub fn height(&self) -> f32 {
        let several = self.compartments.len() > 1;
        // Where the next place would sit, in pitches below the first, counted as the canvas lays them.
        let mut at = 0.0_f32;
        let mut any = false;
        for (c, rows) in self.compartments.iter().enumerate() {
            if c > 0 {
                at += COMPARTMENT_GAP;
            }
            if rows.is_empty() && several {
                at += 1.0;
                any = true;
            }
            for _ in rows {
                at += 1.0;
                any = true;
            }
        }
        if any { CARD_FIRST_ROW + at * CARD_ROW + CARD_FOOT } else { CARD_HEADER }
    }

    /// How wide the card is to show each of its rows whole ([`Row::width`]), in diagram units; none
    /// without a row.
    pub fn rows_width(&self) -> f32 {
        self.compartments.iter().flatten().map(Row::width).fold(0.0, f32::max)
    }

    /// Whether a card `height` units tall shows every row: none left out by the notation
    /// ([`Card::hidden`]), and the last ending within it, a unit of slack for rounding, as the canvas
    /// draws them.
    pub fn shows_every_row(&self, height: f32) -> bool {
        self.hidden == 0 && (self.compartments.iter().all(Vec::is_empty) || self.height() - CARD_FOOT <= height + 1.0)
    }

    /// How tall the card is drawn on a node `stored` tall whose lines give back `back` of its rows
    /// ([`crate::Notation::card_rows_given_back`]): the node's height, taller by those rows, no taller
    /// than the card asks ([`Card::height`]), in the units `scale` gives a diagram unit. The canvas
    /// draws a card and what ties to it at this height, and a command keeps it once a line is gone.
    pub fn drawn_height(&self, stored: f64, back: f64, scale: f64) -> f64 {
        if back <= 0.0 {
            return stored;
        }
        stored.max((stored + back * scale).min(f64::from(self.height()) * scale))
    }

    /// The height a node is stored at to be drawn `drawn` tall ([`Card::drawn_height`]), its lines
    /// giving back `back` of its rows, in the units `scale` gives a diagram unit: `drawn` itself past
    /// what the card asks, else less those rows. A resize dragged from where the card is drawn writes
    /// it, so the card's foot follows the pointer.
    pub fn stored_height(&self, drawn: f64, back: f64, scale: f64) -> f64 {
        if back <= 0.0 || drawn > f64::from(self.height()) * scale {
            return drawn;
        }
        drawn - back * scale
    }
}

/// The colours a card is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// The warm tint of a table.
    #[default]
    Tinted,
    /// The plain surface with the plain border, its eyebrow muted: a class.
    Plain,
    /// [`Tone::Plain`] with a tab at its top left, as a folder: a package.
    Tabbed,
    /// A constraint note (AR-133): the surface with the purple border and a folded corner, its
    /// eyebrow purple, its name over its expression in braces, linked to what it constrains.
    Constraint,
    /// A constraint's braces beside its element (AR-133): its one row, `{expression}`, in purple,
    /// with no card around it.
    Braces,
    /// An n-ary association's diamond (AR-128): a hollow diamond the size of its node, its name
    /// above it, its legs running from it to the cards of its ends' classes.
    Diamond,
    /// A stick figure with its name below it and no card around the two ([`STICK_SIZE`]): someone or
    /// something outside the system, a UML actor (UML 2.5.1, 18.1.4).
    Stick,
}

/// A stick figure's width and height in diagram units ([`Tone::Stick`]) at the size it is placed: the
/// design's, whose lines are two units wide. On a node of another size it is drawn larger or smaller
/// in these proportions.
pub const STICK_SIZE: (f32, f32) = (44.0, 74.0);
/// How wide a stick figure's lines are, in diagram units, on a node without a border width of its own.
pub const STICK_LINE: f32 = 2.0;
/// The gap between a stick figure and the first line of its name, in diagram units.
pub const STICK_NAME_GAP: f32 = 12.0;
/// The size a stick figure's name is set in, in diagram units.
pub const STICK_NAME_SIZE: f32 = 15.0;
/// The height of a line of a stick figure's name, in diagram units.
pub const STICK_NAME_LINE: f32 = 21.0;
/// The most lines a stick figure's name stands on; a longer one ends in an ellipsis there.
pub const STICK_NAME_LINES: usize = 3;

/// The height of the node a stick figure is placed on at its design's size, over one line of its name.
pub const STICK_HEIGHT: f32 = STICK_SIZE.1 + STICK_NAME_GAP + STICK_NAME_LINE;

/// The least height a stick figure is drawn at, in diagram units, however small its node: it is never
/// gone from sight.
const STICK_LEAST: f32 = 8.0;
/// The most of the node's height a name of several lines takes with the gap over it, so the figure
/// stays the larger of the two shapes at the size it is placed and in sight at every other.
const STICK_NAME_SHARE: f32 = 0.72;
/// The share of the node's height a line of the name takes in a node too low for the design's, and the
/// width in diagram units under which the name shrinks with the node.
const STICK_LINE_SHARE: f32 = 0.4;
const STICK_NARROW: f32 = 30.0;

/// How finely the size of a stick figure's node is read where the lines of its name depend on it, in steps to a unit.
/// A figure that is moved or resized comes back from the screen, off by far less than a step, and a name that fills
/// its node to the last unit, as a Japanese one often does, stays on its lines.
const STICK_STEPS: f64 = 64.0;

/// The room a stick figure and its name have in a node, in diagram units ([`stick`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Stick {
    /// The figure's box, in the design's proportions.
    pub figure: Rect,
    /// A box for each line of the name there is room for, from the top, one right under the other and each in
    /// the middle, as wide as the words reckoned to stand on it; one without width for a name without a character.
    pub name: Vec<Rect>,
    /// How large the name is set, 1 for the design's size, which only a small node goes under.
    pub scale: f32,
    /// The width a line of the name has, which what draws the name breaks it by: the node's, to the nearest 1/64.
    pub width: f32,
}

/// Where a stick figure and its `name` stand in the node `at`, worked out without a font, so that a point hits and
/// a line ends at the same place in every window and for an agent, which has no font: the name under the figure, on
/// as many lines as it is reckoned to need ([`stick_name_lines`]) and the node has room for, and the figure over them
/// as large as its proportions let it be, both in the middle.
///
/// The figure is drawn exactly here. The words are the font's: what draws them breaks the name by the widths the
/// letters really have ([`stick_lines`]), on no more lines than there are boxes. The widths known here are those
/// of Latin and Cyrillic letters and of Chinese, Japanese and Korean characters, a little generous, and others
/// count as the widest letter. So a name that just fits may be drawn on a line less than reckoned, one in any other
/// script, such as Arabic, on one or two less, and a line that ends at the lowest box then ends that far under the
/// words.
pub fn stick(name: &str, at: &Rect) -> Stick {
    let (wide, high) = (at.width.max(1.0) as f32, at.height.max(1.0) as f32);
    let read = |size: f64| ((size * STICK_STEPS).round() / STICK_STEPS).max(1.0) as f32;
    let (w, h) = (read(at.width), read(at.height));
    let small = (STICK_LINE_SHARE * h / STICK_NAME_LINE).min(w / STICK_NARROW).min(1.0);
    let line = STICK_NAME_LINE * small;
    let gap = STICK_NAME_GAP * (h / STICK_HEIGHT).min(1.0);
    let most = ((STICK_NAME_SHARE * h - gap) / line).floor().clamp(1.0, STICK_NAME_LINES as f32) as usize;
    let (lines, _) = stick_lines(name, w / small, most, reckoned);
    let tall = line * lines.len() as f32;
    let (fw, fh) = STICK_SIZE;
    let scale = (wide / fw).min((high - gap - tall) / fh).max(STICK_LEAST / fh);
    let (fw, fh) = (fw * scale, fh * scale);
    let (x, y) = at.center();
    let top = y - f64::from(fh + gap + tall) / 2.0;
    let centred = |width: f32, top: f64, height: f32| Rect::new(x - f64::from(width) / 2.0, top, f64::from(width), f64::from(height));
    let under = |i: usize| top + f64::from(fh + gap) + f64::from(line) * i as f64;
    let boxed = |(i, text): (usize, &String)| centred((reckoned(text) * small).min(wide), under(i), line);
    Stick { figure: centred(fw, top, fh), name: lines.iter().enumerate().map(boxed).collect(), scale: small, width: w }
}

/// How many lines a stick figure's name is reckoned to take at `width` diagram units, [`STICK_NAME_LINES`] at most
/// and one for a name without a character: worked out without a font, so a node made this many lines tall has room
/// for the name.
pub fn stick_name_lines(name: &str, width: f32) -> usize {
    stick_lines(name, width, STICK_NAME_LINES, reckoned).0.len()
}

/// How wide `text` is reckoned at the size a stick figure's name is set in, without a font.
fn reckoned(text: &str) -> f32 {
    crate::advances::width(text, false, STICK_NAME_SIZE)
}

/// The lines a stick figure's `name` stands on in `width`, `most` at most, and whether they leave some of it out.
///
/// One rule for every name, in whatever script and mix of them: a line is a start of what is left that `wide` says
/// fits, back to after its last space or hyphen where it has one, and else up to between two characters as a person
/// sees them, a letter with its marks being one. It is the longest such start where each more character makes a text
/// wider; in Arabic, whose letters change their form as they join, a longer one can be narrower and is then not
/// looked for. It holds one character at least, and no spaces at its ends. Where the last line does not hold the
/// rest, it ends in an ellipsis, which counts in its width.
///
/// The lines are pieces of the name in the order it is written, so `wide` can be the reckoning without a font here
/// and the font itself where the name is drawn. Text laid out is never read back: of letters written from right to
/// left, or joined with marks, it is no longer the name.
pub fn stick_lines(name: &str, width: f32, most: usize, wide: impl Fn(&str) -> f32) -> (Vec<String>, bool) {
    let characters: Vec<(usize, &str)> = name.trim_end().grapheme_indices(true).collect();
    let (mut rest, mut lines) = (characters.as_slice(), Vec::new());
    loop {
        let start = rest.iter().position(|(_, c)| !c.trim().is_empty()).unwrap_or(rest.len());
        rest = rest.get(start..).unwrap_or_default();
        let from = rest.first().map_or(name.len(), |(at, _)| *at);
        let up_to = |(at, c): &(usize, &str)| name.get(from..at.saturating_add(c.len())).unwrap_or_default().trim_end();
        let all = rest.last().map(up_to).unwrap_or_default();
        if rest.len() <= 1 || wide(all) <= width {
            lines.push(all.to_string());
            return (lines, false);
        }
        let last = lines.len().saturating_add(1) >= most;
        let line = |end: &(usize, &str)| format!("{}{}", up_to(end), if last { "…" } else { "" });
        let fits = rest.partition_point(|end| wide(&line(end)) <= width).max(1);
        let end = rest.iter().take(fits).rposition(|(_, c)| matches!(*c, " " | "-")).map_or(fits, |i| i.saturating_add(1));
        lines.extend(rest.get(end.saturating_sub(1)).map(line));
        if last {
            return (lines, true);
        }
        rest = rest.get(end..).unwrap_or_default();
    }
}

/// What a card's row keeps before its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    /// The room of a mark, with the mark in it, such as `PK`, while the status marks are on.
    Mark(&'static str),
    /// The room of a mark, empty, so the row lines up with those that have one.
    Room,
    /// Nothing: the text starts at the card's inset ([`CARD_INSET`]).
    Flush,
}

/// A row of a compartment: what it keeps before its text, its text, and whether it is linked to
/// another element.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub lead: Lead,
    pub text: String,
    pub linked: bool,
    /// Slanted: an abstract operation.
    pub slanted: bool,
    /// Underlined: a static attribute or operation (UML's notation for a feature of the classifier
    /// itself, not of its instances).
    pub underlined: bool,
    /// The bytes before its value, `age : Integer` of `age : Integer = 42`, for a row that has one. Where
    /// the card is too narrow for the row, they are shortened before the value is, which is cut at any
    /// character, as it may be one long word; any other row is cut at its end, between two words.
    pub value_at: Option<usize>,
}

impl Row {
    /// A row of `text` alone, with the room of a mark before it, cut between words.
    pub fn plain(text: String) -> Row {
        Row { lead: Lead::Room, text, linked: false, slanted: false, underlined: false, value_at: None }
    }

    /// How wide a card is to show the row whole, in diagram units, worked out without a font as a
    /// title's width is ([`CardTitle::width`]): its text from where its [`Lead`] starts it, the room
    /// of a link's mark after it when it is linked ([`LINK_ROOM`]), and the inset at the card's right.
    pub fn width(&self) -> f32 {
        let start = match self.lead {
            Lead::Flush => CARD_INSET,
            Lead::Mark(_) | Lead::Room => CARD_TEXT,
        };
        let link = if self.linked { LINK_ROOM } else { 0.0 };
        start + crate::advances::width(&self.text, false, CARD_ROW_SIZE) + link + CARD_INSET
    }
}

/// A mark at a line's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndMark {
    None,
    /// Crow's foot: a bar and a bar.
    ExactlyOne,
    /// Crow's foot: a bar and a circle.
    ZeroOrOne,
    /// Crow's foot: a crow's foot and a circle.
    ZeroOrMore,
    /// Crow's foot: a crow's foot and a bar.
    OneOrMore,
    /// A hollow triangle, the line stopping at its base: a generalization's general end.
    Triangle,
    /// A filled triangle, the line stopping at its base: a UML extension's metaclass end.
    FilledTriangle,
    /// An open arrowhead at the end: a navigable association end, a dependency's supplier.
    OpenArrow,
    /// A diamond, the line stopping at its far corner: the whole of a shared aggregation
    /// (hollow) or of a composition (filled).
    HollowDiamond,
    FilledDiamond,
}

impl EndMark {
    /// How far from its end the line stops, in diagram units, so the mark draws on its own.
    pub fn set_back(self) -> f32 {
        match self {
            EndMark::Triangle | EndMark::FilledTriangle => 12.0,
            EndMark::HollowDiamond | EndMark::FilledDiamond => 20.0,
            _ => 0.0,
        }
    }
}

/// One end of a line: its mark, the text beside it, which the user may move (kept in a label of
/// the kind `slot`), a role written above the line near it, and a qualifier box at the node.
#[derive(Debug, Clone, PartialEq)]
pub struct End {
    pub mark: EndMark,
    pub text: Option<String>,
    pub slot: &'static str,
    pub role: Option<String>,
    /// The rows of a qualifier box drawn at this end, between the line and its node, in their
    /// order: a UML qualified association end (AR-127). Empty for none.
    pub qualifiers: Vec<String>,
}

impl End {
    /// An end with a mark and nothing written.
    pub fn marked(mark: EndMark) -> End {
        End { mark, text: None, slot: "", role: None, qualifiers: Vec::new() }
    }
}

/// A line of an element: its source end and its target end, and how it draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub ends: [End; 2],
    /// A relationship of the model: its own look (colour, width) applies, its labels show, and
    /// selected it shows handles at its ends. Otherwise it draws thin in the muted ink.
    pub styled: bool,
    pub dashed: bool,
    /// Whether it is complete, while the status marks are on: green when it is, orange when not;
    /// None draws it in its own colour.
    pub status: Option<bool>,
    /// A text beside the target's triangle, such as a generalization set's facts.
    pub note: Option<Vec<Text>>,
    /// Whether the element's problems show as a badge on the line, and whether the badge offers to
    /// resolve it (a many-to-many relationship waiting for its mapping table).
    pub badge: bool,
    pub resolvable: bool,
    /// The keywords written at the line's middle, above its name: a UML element's stereotypes,
    /// `«Reference»` (AR-135), after a keyword its kind generates, `«import, Reference»` (AR-591).
    /// None for none.
    pub keyword: Option<String>,
    /// The underlined title at the line's middle, under its keywords, of an element drawn as a line
    /// though it is an instance: a UML link's `: frames` (AR-965). Worked out each time the line is
    /// drawn, never a label the diagram keeps. None for none.
    pub title: Option<CardTitle>,
}

impl Default for Line {
    /// A plain solid line of a relationship, without marks.
    fn default() -> Line {
        Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::None)],
            styled: true,
            dashed: false,
            status: Some(true),
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(name: &str, classifiers: &[(&str, bool)]) -> CardTitle {
        let classifiers = classifiers.iter().map(|(n, slanted)| TitleClassifier { name: n.to_string(), slanted: *slanted }).collect();
        CardTitle::Instance { name: name.into(), classifiers, value: None }
    }

    /// An instance's title in each of its four forms, and a plain name's.
    #[test]
    fn a_title_reads_as_uml_writes_an_instance() {
        assert_eq!(CardTitle::Named("Order".into()).text(), "Order");
        assert_eq!(instance("don", &[("Person", false)]).text(), "don : Person");
        assert_eq!(instance("jim", &[("Person", false), ("Employee", false)]).text(), "jim : Person, Employee");
        assert_eq!(instance("", &[("Person", false)]).text(), ": Person");
        assert_eq!(instance("don", &[]).text(), "don");
        assert_eq!(instance("", &[]).text(), ":");
        assert_eq!(instance("", &[("", false)]).text(), ":", "what classifies it has no name");
    }

    /// The name alone is the element's own, and an abstract classifier's name alone is slanted, the
    /// comma before it upright.
    #[test]
    fn a_title_sets_its_name_and_its_abstract_classifiers_apart() {
        let title = instance("acme", &[("Company", false), ("Party", true)]);
        let parts: Vec<(&str, bool, bool)> = title.parts().iter().map(|p| (p.text, p.own, p.slanted)).collect();
        assert_eq!(parts, [("acme", true, false), (" : ", false, false), ("Company", false, false), (", ", false, false), ("Party", false, true)]);
    }

    /// A title's width grows with each character, a square character and one no table holds counted
    /// as wide ones, an accent written apart as nothing.
    #[test]
    fn a_title_is_measured_without_a_font() {
        let width = |name: &str| instance(name, &[]).width();
        assert!(width("W") > width("i") && width("i") > 0.0);
        assert_eq!(width("e\u{301}"), width("e"));
        assert_eq!(width("顧"), width("客"));
        assert!(width("\u{1f600}") > width("顧"));
        assert!(instance("", &[("don", false)]).width() > CardTitle::Named("don".into()).width(), "the colon counts");
    }

    /// An instance's value follows its title after `=`, in the one line of text and in its width,
    /// smaller than the title; a name takes none (AR-926, UML 2.5.1 Fig 9.28).
    #[test]
    fn an_instances_value_follows_its_title() {
        let street = instance("streetName", &[("String", false)]).with_value(Some("\"S. Crown Street\"".into()));
        assert_eq!(street.text(), "streetName : String = \"S. Crown Street\"");
        assert_eq!(street.value(), Some("\"S. Crown Street\""));
        assert_eq!(street.parts().iter().map(|p| p.text).collect::<String>(), "streetName : String", "the value is no part of the title");
        let bare = instance("streetName", &[("String", false)]);
        let value = street.width() - bare.width();
        assert!(value > 0.0 && value < instance("", &[("= \"S. Crown Street\"", false)]).width(), "smaller than the title's text: {value}");
        assert_eq!(street.clone().with_value(None), bare);
        assert_eq!(CardTitle::Named("Order".into()).with_value(Some("1".into())), CardTitle::Named("Order".into()));
    }

    /// A stick figure has the design's size over one line of its name in a node of the design's height, and in one
    /// taller by a line over two; it stands in the middle with the name under it, a gap between the two, both
    /// within the node, whatever its size; a small node makes the name small, and the figure is never gone.
    #[test]
    fn a_stick_figure_stands_over_its_name_in_the_middle_of_its_node() {
        let long = "Member of the reading club for the children of the northern district who has paid the fee";
        let node = |width: f64, height: f64| Rect::new(-40.0, 25.0, width, height);
        for (name, lines) in [("Member", 1), ("Member of the reading club", 2), (long, 3)] {
            let at = node(172.0, f64::from(STICK_HEIGHT + STICK_NAME_LINE * (lines as f32 - 1.0)));
            let s = stick(name, &at);
            assert_eq!((s.name.len(), s.scale), (lines, 1.0), "{name}");
            assert_eq!((s.figure.width as f32, s.figure.height as f32), STICK_SIZE, "{name}");
        }
        for (width, height) in [(172.0, 107.0), (20.0, 20.0), (400.0, 40.0), (30.0, 900.0), (10_000.0, 10_000.0)] {
            for name in ["", "Member", long] {
                let (at, s) = (node(width, height), stick(name, &node(width, height)));
                assert!(s.figure.y + s.figure.height < s.name[0].y && s.figure.height >= 5.0, "{name} {at:?}: {s:?}");
                for pair in s.name.windows(2) {
                    assert!((pair[0].y + pair[0].height - pair[1].y).abs() < 1e-3, "one line right under the other: {s:?}");
                }
                for r in s.name.iter().chain([&s.figure]) {
                    assert!((r.center().0 - at.center().0).abs() < 1e-3 && r.height > 0.0, "{name} {at:?}: {r:?}");
                    let (right, bottom) = (r.x + r.width, r.y + r.height);
                    let within = r.x > at.x - 1e-3 && r.y > at.y - 1e-3 && right < at.x + at.width + 1e-3 && bottom < at.y + at.height + 1e-3;
                    assert!(within, "{name} {at:?}: {r:?}");
                }
            }
        }
    }

    /// Each line a stick figure's name is reckoned to take has a box as wide as its own words: also where the next
    /// word misses its line by a hair, where a word is broken, and where the last line is cut.
    #[test]
    fn each_line_of_a_stick_figures_name_has_a_box_of_its_own() {
        let node = Rect::new(0.0, 0.0, 172.0, 149.0);
        for (name, lines) in [
            ("Notification Coordinator", vec!["Notification", "Coordinator"]),
            ("Member-of-the-reading-club", vec!["Member-of-the-", "reading-club"]),
            ("図書館の会員図書館の会員図書館", vec!["図書館の会員図書館の会", "員図書館"]),
            ("A  B", vec!["A  B"]),
            ("", vec![""]),
            (
                "A member of the reading club for the children of the northern district",
                vec!["A member of the", "reading club for the", "children of the…"],
            ),
        ] {
            assert_eq!(stick_lines(name, 172.0, STICK_NAME_LINES, reckoned).0, lines, "{name}");
            let wide: Vec<f32> = stick(name, &node).name.iter().map(|at| at.width as f32).collect();
            assert_eq!(wide, lines.iter().map(|l| reckoned(l)).collect::<Vec<_>>(), "{name}");
        }
        for name in ["Bibliotheksbenutzungsordnungsbeauftragter", "Μέλος της λέσχης ανάγνωσης", &"W".repeat(400)] {
            let s = stick(name, &node);
            assert!(s.name.len() > 1 && s.name.iter().all(|at| at.width > 0.0 && at.width <= 172.0), "{name}: {s:?}");
        }
    }

    /// A name that fills its node to the last unit has the same lines, for the reckoning and for the window, where
    /// the node's size comes back from the screen a hair smaller or larger, also in a node so low that its name is
    /// set smaller; and what stands in a node of any size stays within it.
    #[test]
    fn a_size_that_comes_back_from_the_screen_a_hair_off_is_the_same_size() {
        let name = "図書館の会員サービス担当者";
        // A character is reckoned 15.3 wide, 0.8 and 0.6 of it in the two low nodes: each width but 172 is a whole
        // number of them. Read in steps of 1/64, 107.1 is a hair too narrow for the seventh and holds six.
        for (width, height) in [(76.5, 149.0), (107.1, 149.0), (122.4, 128.0), (153.0, 107.0), (172.0, 149.0), (122.4, 42.0), (45.9, 31.5)] {
            let on = stick(name, &Rect::new(0.0, 0.0, width, height));
            assert!((f64::from(on.width) - width).abs() <= 0.5 / STICK_STEPS, "{width}: {on:?}");
            assert!(width != 107.1 || (on.name[0].width - 6.0 * 15.3).abs() < 0.001, "six characters: {on:?}");
            for (wider, higher) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, -1.0), (-1.0, 1.0)] {
                for hair in [0.00002, 0.0001] {
                    let off = stick(name, &Rect::new(0.0, 0.0, width + wider * hair, height + higher * hair));
                    let said = format!("{width} by {height}, {wider} and {higher} times {hair}: {off:?}, {on:?}");
                    assert_eq!((off.width, off.scale, off.name.len()), (on.width, on.scale, on.name.len()), "{said}");
                    assert!(off.name.iter().zip(&on.name).all(|(a, b)| (a.width - b.width).abs() < 0.001 && (a.y - b.y).abs() < 0.001), "{said}");
                }
            }
        }
        for i in 0..4000 {
            let at = Rect::new(0.0, 0.0, 30.0 + f64::from(i) * 0.0471, 30.0 + f64::from(i % 61) * 1.937);
            let s = stick(name, &at);
            for r in s.name.iter().chain([&s.figure]) {
                assert!(r.x > -1e-4 && r.y > -1e-4 && r.x + r.width < at.width + 1e-4 && r.y + r.height < at.height + 1e-4, "{r:?} in {at:?}");
            }
        }
    }

    /// A ruler that makes each character, as a person sees it, 10 wide.
    fn ruler(text: &str) -> f32 {
        text.graphemes(true).count() as f32 * 10.0
    }

    /// The one rule a name breaks by, with a ruler for a font: after a space or a hyphen where a line has one, else
    /// between two characters, never between a letter and its mark; no spaces at the ends of a line; what is left
    /// over is cut with an ellipsis, which has room on its line.
    #[test]
    fn a_name_breaks_after_a_space_or_a_hyphen_and_else_between_two_characters() {
        for (name, width, most, lines, cut) in [
            ("Member of the club", 100.0, 3, vec!["Member of", "the club"], false),
            ("Member of the club", 90.0, 3, vec!["Member of", "the club"], false),
            ("Member of the club", 180.0, 1, vec!["Member of the club"], false),
            ("read-only user", 60.0, 3, vec!["read-", "only", "user"], false),
            ("Bibliothek", 40.0, 3, vec!["Bibl", "ioth", "ek"], false),
            ("Bibliothek", 40.0, 2, vec!["Bibl", "iot…"], true),
            ("one two three four", 70.0, 2, vec!["one two", "three…"], true),
            ("one two three", 80.0, 1, vec!["one two…"], true),
            ("a    b", 60.0, 3, vec!["a    b"], false),
            ("a    b", 50.0, 3, vec!["a", "b"], false),
            ("  a b  ", 30.0, 3, vec!["a b"], false),
            ("e\u{301}e\u{301}e\u{301}", 20.0, 3, vec!["e\u{301}e\u{301}", "e\u{301}"], false),
            ("か\u{3099}か\u{3099}か\u{3099}", 20.0, 1, vec!["か\u{3099}…"], true),
            ("القاهرة مصر", 80.0, 3, vec!["القاهرة", "مصر"], false),
            ("abcd", 0.0, 3, vec!["a", "b", "c…"], true),
            ("e\u{301}🇩🇪ผู้", 0.0, 3, vec!["e\u{301}", "🇩🇪", "ผู้"], false),
            ("abc", f32::NAN, 3, vec!["a", "b", "c"], false),
            ("ab", 10.0, 0, vec!["a…"], true),
            ("", 0.0, 3, vec![""], false),
            ("   ", 0.0, 3, vec![""], false),
        ] {
            let lines = lines.into_iter().map(String::from).collect::<Vec<_>>();
            assert_eq!(stick_lines(name, width, most, ruler), (lines, cut), "{name:?} in {width}, {most} lines");
        }
    }

    /// At any width a name keeps its characters in their order, up to where it is cut, on no more lines than it may
    /// take; no line is empty or an ellipsis alone, and none is wider than the room unless it holds one character.
    #[test]
    fn a_name_stands_right_at_any_width() {
        let bare = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        for name in ["Member - of the read-only  club", "図書館の 会員", "q\u{301}ΑΒΓ Δ", "----- -", "\u{301}a \u{301}b"] {
            for (width, most) in (0..=40).flat_map(|w| [(w as f32 * 10.0, 1), (w as f32 * 10.0, 2), (w as f32 * 10.0, 3)]) {
                let (lines, cut) = stick_lines(name, width, most, ruler);
                let said = bare(&lines.concat());
                let kept = if cut { bare(name).starts_with(said.strip_suffix('…').unwrap()) } else { bare(name) == said };
                assert!(kept && lines.len() <= most, "{name:?} in {width}: {lines:?}");
                for line in &lines {
                    let letters = line.trim_end_matches('…');
                    let first = letters.graphemes(true).next().unwrap_or_default();
                    assert!(!first.trim().is_empty() && letters.trim_end() == letters, "{name:?} in {width}: {lines:?}");
                    assert!(ruler(line) <= width || ruler(letters) <= 10.0, "{name:?} in {width}: {lines:?}");
                }
            }
        }
    }

    /// A stick figure's name breaks at its spaces, a long word within it, Japanese at any character and
    /// a compound after its hyphen, on three lines at most; no name takes less than one.
    #[test]
    fn a_stick_figures_name_takes_one_to_three_lines() {
        let lines = |name: &str| stick_name_lines(name, 172.0);
        for name in ["", " ", "A", "Member", "図書館の会員"] {
            assert_eq!(lines(name), 1, "{name}");
        }
        for name in [
            "Member of the reading club",
            "Bibliotheksbenutzungsordnungsbeauftragter",
            "図書館の会員図書館の会員図書館",
            "Member-of-the-reading-club",
        ] {
            assert_eq!(lines(name), 2, "{name}");
        }
        assert_eq!(lines("Member of the reading club for the children of the northern district"), 3);
        assert_eq!(lines(&"W".repeat(400)), STICK_NAME_LINES);
        assert_eq!(stick_name_lines("Member", 0.0), STICK_NAME_LINES, "a line holds one character at least");
        assert_eq!(stick_name_lines("ab", 0.0), 2);
    }
}
