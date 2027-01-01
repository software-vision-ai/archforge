use unicode_segmentation::UnicodeSegmentation;

use crate::grid::{Rect, chord};

#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Said(&'static str, Vec<(&'static str, String)>),
    Plain(String),
}

impl Text {
    pub fn said(template: &'static str) -> Text {
        Text::Said(template, Vec::new())
    }
}

pub const PATH_SEP: &str = " › ";

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub eyebrow: Text,
    pub title: CardTitle,
    pub compartments: Vec<Vec<Row>>,
    pub more: (&'static str, &'static str),
    pub hidden: usize,
    pub elsewhere: bool,
    pub tone: Tone,
    pub slanted: bool,
    pub braces: Option<String>,
    pub template: Vec<String>,
    pub owner_path: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CardTitle {
    Named(String),
    Instance { name: String, classifiers: Vec<TitleClassifier>, value: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TitleClassifier {
    pub name: String,
    pub slanted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitlePart<'a> {
    pub text: &'a str,
    pub own: bool,
    pub slanted: bool,
}

impl CardTitle {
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

    pub fn value(&self) -> Option<&str> {
        match self {
            CardTitle::Instance { value, .. } => value.as_deref(),
            CardTitle::Named(_) => None,
        }
    }

    pub fn with_value(self, value: Option<String>) -> CardTitle {
        match self {
            CardTitle::Instance { name, classifiers, .. } => CardTitle::Instance { name, classifiers, value },
            named => named,
        }
    }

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

pub const CARD_TITLE_SIZE: f32 = 20.0;
pub const CARD_VALUE_SIZE: f32 = 12.0;
pub const VALUE_LEAD: &str = "= ";
pub const VALUE_GAP: f32 = 0.25;
pub const CARD_INSET: f32 = 18.0;
pub const CARD_TEXT: f32 = 42.0;
pub const CARD_ROW_SIZE: f32 = 13.0;
pub const LINK_ROOM: f32 = 18.0;
pub const CARD_HEADER: f32 = 66.0;
pub const CARD_FIRST_ROW: f32 = 77.0;
pub const CARD_ROW: f32 = 20.0;
pub const COMPARTMENT_GAP: f32 = 1.0;
pub const CARD_FOOT: f32 = 9.0;

impl Card {
    pub fn height(&self) -> f32 {
        let several = self.compartments.len() > 1;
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

    pub fn rows_width(&self) -> f32 {
        self.compartments.iter().flatten().map(Row::width).fold(0.0, f32::max)
    }

    pub fn shows_every_row(&self, height: f32) -> bool {
        self.hidden == 0 && (self.compartments.iter().all(Vec::is_empty) || self.height() - CARD_FOOT <= height + 1.0)
    }

    pub fn drawn_height(&self, stored: f64, back: f64, scale: f64) -> f64 {
        if back <= 0.0 {
            return stored;
        }
        stored.max((stored + back * scale).min(f64::from(self.height()) * scale))
    }

    pub fn stored_height(&self, drawn: f64, back: f64, scale: f64) -> f64 {
        if back <= 0.0 || drawn > f64::from(self.height()) * scale {
            return drawn;
        }
        drawn - back * scale
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Tinted,
    Plain,
    Tabbed,
    Constraint,
    Braces,
    Diamond,
    Stick,
    Ellipse,
    Boundary,
}

pub const STICK_SIZE: (f32, f32) = (44.0, 74.0);
pub const STICK_LINE: f32 = 2.0;
pub const STICK_NAME_GAP: f32 = 12.0;
pub const STICK_NAME_SIZE: f32 = 15.0;
pub const STICK_NAME_LINE: f32 = 21.0;
pub const STICK_NAME_LINES: usize = 3;
const STICK_NAME_AIR: f64 = 1.5;
const CUT_MARK: f32 = 0.864;

pub const STICK_HEIGHT: f32 = STICK_SIZE.1 + STICK_NAME_GAP + STICK_NAME_LINE;

const STICK_LEAST: f32 = 8.0;
const STICK_NAME_SHARE: f32 = 0.72;
const STICK_LINE_SHARE: f32 = 0.4;
const STICK_NARROW: f32 = 30.0;
const STICK_HEAD: f64 = 9.0;

const STEPS: f64 = 64.0;

fn read(size: f64) -> f32 {
    ((size * STEPS).round() / STEPS).max(1.0) as f32
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stick {
    pub figure: Rect,
    pub name: Vec<Rect>,
    likely: Vec<Rect>,
    pub scale: f32,
    pub width: f32,
}

impl Stick {
    pub fn letters(self) -> Vec<Rect> {
        let air = STICK_NAME_AIR * f64::from(self.scale);
        let lines: Vec<Rect> = self.likely.into_iter().filter(|line| line.width > 0.0).collect();
        let bare = lines.iter().map(|line| Rect { y: line.y + air, height: line.height - 2.0 * air, ..*line });
        let seams = lines.windows(2).map(|w| {
            let narrower = if w[0].width < w[1].width { w[0] } else { w[1] };
            Rect { y: w[1].y - air, height: 2.0 * air, ..narrower }
        });
        bare.chain(seams).collect()
    }
}

pub fn stick(name: &str, at: &Rect) -> Stick {
    let (wide, high) = (at.width.max(1.0) as f32, at.height.max(1.0) as f32);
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
    let boxed = |lines: &[String], wide_as: fn(&str) -> f32| -> Vec<Rect> {
        lines.iter().enumerate().map(|(i, text)| centred((wide_as(text) * small).min(wide), under(i), line)).collect()
    };
    let (drawn, _) = stick_lines(name, w / small, lines.len(), likely);
    Stick { figure: centred(fw, top, fh), name: boxed(&lines, reckoned), likely: boxed(&drawn, likely), scale: small, width: w }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limbs {
    pub head: Rect,
    pub neck: (f64, f64),
    pub hip: (f64, f64),
    pub hands: [(f64, f64); 2],
    pub feet: [(f64, f64); 2],
}

pub fn stick_scale(figure: &Rect) -> f64 {
    figure.height / f64::from(STICK_SIZE.1)
}

pub fn limbs(figure: &Rect, scale: f64) -> Limbs {
    let ((x, y), (wide, high)) = (figure.center(), STICK_SIZE);
    let at = |px: f64, py: f64| (x + (px - f64::from(wide) / 2.0) * scale, y + (py - f64::from(high) / 2.0) * scale);
    let ((left, top), across) = (at(22.0 - STICK_HEAD, 12.0 - STICK_HEAD), 2.0 * STICK_HEAD * scale);
    Limbs {
        head: Rect::new(left, top, across, across),
        neck: at(22.0, 21.0),
        hip: at(22.0, 48.0),
        hands: [at(3.0, 32.0), at(41.0, 32.0)],
        feet: [at(6.0, 72.0), at(38.0, 72.0)],
    }
}

pub fn stick_name_lines(name: &str, width: f32) -> usize {
    stick_lines(name, width, STICK_NAME_LINES, reckoned).0.len()
}

fn reckoned(text: &str) -> f32 {
    crate::advances::width(text, false, STICK_NAME_SIZE)
}

fn likely(text: &str) -> f32 {
    let (letters, cut) = text.strip_suffix('…').map_or((text, 0.0), |letters| (letters, CUT_MARK));
    reckoned(letters) / crate::advances::KERNING + cut * STICK_NAME_SIZE
}

pub fn stick_lines(name: &str, width: f32, most: usize, wide: impl Fn(&str) -> f32) -> (Vec<String>, bool) {
    name_lines(name, most, |_| width, wide)
}

fn name_lines(name: &str, most: usize, room: impl Fn(usize) -> f32, wide: impl Fn(&str) -> f32) -> (Vec<String>, bool) {
    let characters: Vec<(usize, &str)> = name.trim_end().grapheme_indices(true).collect();
    let (mut rest, mut lines) = (characters.as_slice(), Vec::new());
    loop {
        let start = rest.iter().position(|(_, c)| !c.trim().is_empty()).unwrap_or(rest.len());
        rest = rest.get(start..).unwrap_or_default();
        let from = rest.first().map_or(name.len(), |(at, _)| *at);
        let up_to = |(at, c): &(usize, &str)| name.get(from..at.saturating_add(c.len())).unwrap_or_default().trim_end();
        let all = rest.last().map(up_to).unwrap_or_default();
        let width = room(lines.len());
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

pub const BOUNDARY_LINE: f32 = 1.6;
pub const ELLIPSE_LINE: f32 = 1.5;

const ELLIPSE_NAME_GAP: f32 = 4.0;
const ELLIPSE_NARROW: f32 = 60.0;
const ELLIPSE_LOW: f32 = 44.0;
const ELLIPSE_NAME_LEAST: f64 = 36.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Inscribed {
    pub lines: Vec<String>,
    pub cut: bool,
    pub top: f32,
    pub scale: f32,
}

pub fn inscribed(name: &str, at: &Rect, border: f32, wide: impl Fn(&str) -> f32) -> Inscribed {
    let (w, h) = (read(at.width), read(at.height));
    let scale = (w / ELLIPSE_NARROW).min(h / ELLIPSE_LOW).min(1.0);
    let kept = |size: f32| f64::from((size - 2.0 * border) / scale - 2.0 * ELLIPSE_NAME_GAP).max(1.0);
    let inner = Rect::new(0.0, 0.0, kept(w), kept(h));
    let line = f64::from(STICK_NAME_LINE);
    let ends = (ELLIPSE_NAME_LEAST / inner.width).clamp(0.5, 1.0);
    let most = ((inner.height * (1.0 - ends * ends).sqrt() / line) as usize).max(1);
    let within = |lines: usize| {
        let room = |i: usize| {
            let above = (lines as f64 / 2.0 - i as f64) * line;
            chord(&inner, inner.height / 2.0 + above.abs().max((above - line).abs())).unwrap_or_default() as f32
        };
        (lines, name_lines(name, lines, room, &wide))
    };
    let least = ((f64::from(wide(name)) / inner.width).ceil() as usize).clamp(1, most);
    let whole = (least..most).map(within).find(|(_, (_, cut))| !cut);
    let (tall, (lines, cut)) = whole.unwrap_or_else(|| within(most));
    Inscribed { lines, cut, top: -(tall as f32) / 2.0 * STICK_NAME_LINE * scale, scale }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    Mark(&'static str),
    Room,
    Flush,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub lead: Lead,
    pub text: String,
    pub linked: bool,
    pub slanted: bool,
    pub underlined: bool,
    pub value_at: Option<usize>,
}

impl Row {
    pub fn plain(text: String) -> Row {
        Row { lead: Lead::Room, text, linked: false, slanted: false, underlined: false, value_at: None }
    }

    pub fn width(&self) -> f32 {
        let start = match self.lead {
            Lead::Flush => CARD_INSET,
            Lead::Mark(_) | Lead::Room => CARD_TEXT,
        };
        let link = if self.linked { LINK_ROOM } else { 0.0 };
        start + crate::advances::width(&self.text, false, CARD_ROW_SIZE) + link + CARD_INSET
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndMark {
    None,
    ExactlyOne,
    ZeroOrOne,
    ZeroOrMore,
    OneOrMore,
    Triangle,
    FilledTriangle,
    OpenArrow,
    HollowDiamond,
    FilledDiamond,
}

impl EndMark {
    pub fn set_back(self) -> f32 {
        match self {
            EndMark::Triangle | EndMark::FilledTriangle => 12.0,
            EndMark::HollowDiamond | EndMark::FilledDiamond => 20.0,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct End {
    pub mark: EndMark,
    pub text: Option<String>,
    pub slot: &'static str,
    pub role: Option<String>,
    pub qualifiers: Vec<String>,
}

impl End {
    pub fn marked(mark: EndMark) -> End {
        End { mark, text: None, slot: "", role: None, qualifiers: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub ends: [End; 2],
    pub styled: bool,
    pub dashed: bool,
    pub status: Option<bool>,
    pub note: Option<Vec<Text>>,
    pub badge: bool,
    pub resolvable: bool,
    pub keyword: Option<String>,
    pub title: Option<CardTitle>,
}

impl Default for Line {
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

    #[test]
    fn a_title_sets_its_name_and_its_abstract_classifiers_apart() {
        let title = instance("acme", &[("Company", false), ("Party", true)]);
        let parts: Vec<(&str, bool, bool)> = title.parts().iter().map(|p| (p.text, p.own, p.slanted)).collect();
        assert_eq!(parts, [("acme", true, false), (" : ", false, false), ("Company", false, false), (", ", false, false), ("Party", false, true)]);
    }

    #[test]
    fn a_title_is_measured_without_a_font() {
        let width = |name: &str| instance(name, &[]).width();
        assert!(width("W") > width("i") && width("i") > 0.0);
        assert_eq!(width("e\u{301}"), width("e"));
        assert_eq!(width("顧"), width("客"));
        assert!(width("\u{1f600}") > width("顧"));
        assert!(instance("", &[("don", false)]).width() > CardTitle::Named("don".into()).width(), "the colon counts");
    }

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

    #[test]
    fn a_size_that_comes_back_from_the_screen_a_hair_off_is_the_same_size() {
        let name = "図書館の会員サービス担当者";
        for (width, height) in [(76.5, 149.0), (107.1, 149.0), (122.4, 128.0), (153.0, 107.0), (172.0, 149.0), (122.4, 42.0), (45.9, 31.5)] {
            let on = stick(name, &Rect::new(0.0, 0.0, width, height));
            assert!((f64::from(on.width) - width).abs() <= 0.5 / STEPS, "{width}: {on:?}");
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

    fn ruler(text: &str) -> f32 {
        text.graphemes(true).count() as f32 * 10.0
    }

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

    #[test]
    fn a_name_stands_right_at_any_width() {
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

    fn bare(text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn strays(name: &str, at: &Rect, border: f32) -> Option<String> {
        let said = inscribed(name, at, border, reckoned);
        let (x, y) = at.center();
        let inner =
            Rect::new(at.x + f64::from(border), at.y + f64::from(border), at.width - f64::from(2.0 * border), at.height - f64::from(2.0 * border));
        for (i, line) in said.lines.iter().enumerate() {
            let top = y + f64::from(said.top + STICK_NAME_LINE * said.scale * i as f32);
            let half = f64::from(reckoned(line) * said.scale / 2.0);
            for (px, py) in
                [(x - half, top), (x + half, top)].into_iter().flat_map(|(px, py)| [(px, py), (px, py + f64::from(STICK_NAME_LINE * said.scale))])
            {
                if !crate::grid::Shape::Ellipse.contains(&inner, px, py) {
                    return Some(format!("{line:?} at {px}, {py} of {at:?}: {said:?}"));
                }
            }
        }
        let shown = bare(&said.lines.concat());
        let kept = if said.cut { bare(name).starts_with(shown.strip_suffix('…')?) } else { bare(name) == shown };
        (!kept).then(|| format!("{name:?}: {said:?}"))
    }

    #[test]
    fn a_name_wraps_inside_an_ellipses_curve() {
        let at = Rect::new(0.0, 0.0, 240.0, 92.0);
        for (name, lines, cut) in [
            ("Lend a book", vec!["Lend a book"], false),
            ("Register a new member of the library", vec!["Register a new member of", "the library"], false),
            (
                "Remind every member of the reading club of a book due back",
                vec!["Remind every", "member of the reading club of", "a book due back"],
                false,
            ),
            (
                "Remind every member of the reading club of the northern district of a book due back",
                vec!["Remind every", "member of the reading club of", "the northern…"],
                true,
            ),
            ("図書館の会員に延滞している本を知らせて返却日を確認する", vec!["図書館の会員に延滞", "している本を知らせて返却日を", "確認する"], false),
            ("", vec![""], false),
        ] {
            let said = inscribed(name, &at, ELLIPSE_LINE, reckoned);
            assert_eq!((said.lines, said.cut), (lines.into_iter().map(String::from).collect(), cut), "{name}");
        }
        let one = inscribed("Lend a book", &at, ELLIPSE_LINE, reckoned);
        assert_eq!((one.top, one.scale), (-STICK_NAME_LINE / 2.0, 1.0), "in the middle");
    }

    #[test]
    fn a_name_stays_inside_an_ellipse_of_any_size() {
        let long = "Remind every member of the reading club for the children of the northern district who has paid the fee ".repeat(3);
        let names = [
            "Lend a book",
            "W",
            "WWWWWWWWWWWWWWWWWWWWWWWWWWW",
            "図書館の会員に延滞している本を知らせて返却日を確認する",
            "Bibliotheksbenutzungsordnung prüfen",
            &long,
        ];
        for (width, height) in [(240.0, 92.0), (20.0, 20.0), (20.0, 10_000.0), (10_000.0, 20.0), (10_000.0, 10_000.0), (60.0, 44.0), (61.0, 300.0)] {
            for name in names {
                for border in [0.0, 1.5, (f64::min(width, height) / 10.0) as f32] {
                    assert_eq!(strays(name, &Rect::new(-31.0, 17.5, width, height), border), None);
                }
            }
        }
        for (i, name) in names.into_iter().cycle().enumerate().take(4000) {
            let at = Rect::new(0.0, 0.0, 20.0 + i as f64 * 0.1471, 20.0 + (i % 97) as f64 * 3.937);
            assert_eq!(strays(name, &at, ELLIPSE_LINE), None);
        }
        let tall = inscribed(&long, &Rect::new(0.0, 0.0, 400.0, 600.0), ELLIPSE_LINE, reckoned);
        assert!(!tall.cut && tall.lines.len() > 3, "more room, more lines: {tall:?}");
    }

    #[test]
    fn an_ellipses_size_a_hair_off_wraps_its_name_the_same() {
        let name = "図書館の会員に延滞している本を知らせて返却日を確認する";
        for i in 0..400 {
            let (width, height) = (24.0 + f64::from(i), 24.0 + f64::from(i * 7 % 160));
            let said = inscribed(name, &Rect::new(0.0, 0.0, width, height), ELLIPSE_LINE, reckoned);
            for hair in [-0.0001, 0.0001] {
                assert_eq!(inscribed(name, &Rect::new(0.0, 0.0, width + hair, height - hair), ELLIPSE_LINE, reckoned), said, "{width} by {height}");
            }
        }
    }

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
