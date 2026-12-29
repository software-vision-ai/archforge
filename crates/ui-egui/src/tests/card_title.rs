//! An instance's title as its card draws it (AR-942): one line in two inks with one underline
//! under all of it, its name cut before what it is an instance of, the same from afar, and its
//! value after it, small and not underlined, the name cut before it (AR-926). Beside it,
//! the line under a card's header, which a card of no compartment goes without, and a new card's
//! width, worked out without a font, against the title set in the real one.

use std::sync::Arc;

use archforge_diagram::figure::{Card, CardTitle, Lead, Row, Text, TitleClassifier, Tone};
use archforge_shell_api::canvas::{Look, look_palette};

use super::*;
use crate::canvas::{CARD_HEADER, CARD_INSET, CARD_TEXT, DETAIL_ZOOM, paint_card, title_line};
use crate::ux::{Palette, palette};

/// A classifier by its name, slanted when the name ends in `*`.
fn classifier(name: &str) -> TitleClassifier {
    TitleClassifier { name: name.trim_end_matches('*').into(), slanted: name.ends_with('*') }
}

fn instance(name: &str, classifiers: &[&str]) -> CardTitle {
    CardTitle::Instance { name: name.into(), classifiers: classifiers.iter().map(|c| classifier(c)).collect(), value: None }
}

/// UML 2.5.1 Fig 9.28's instance: `streetName : String = "S. Crown Street"`.
fn street() -> CardTitle {
    instance("streetName", &["String"]).with_value(Some("\"S. Crown Street\"".into()))
}

/// A card under `title` with `compartments`, the eyebrow Object.
fn card(title: CardTitle, compartments: Vec<Vec<Row>>) -> Card {
    Card {
        eyebrow: Text::Plain("Object".into()),
        title,
        compartments,
        more: ("", ""),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Plain,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

/// A stretch of a text as drawn: its characters, ink and slant.
type Stretch = (String, egui::Color32, bool);

/// What a card draws: its texts, each with the box of its line and its stretches, and each one's
/// size and baseline, its level lines, and its filled rectangles.
struct Drawn {
    texts: Vec<(egui::Rect, Vec<Stretch>)>,
    set: Vec<(f32, f32)>,
    lines: Vec<(f32, f32, f32, f32, egui::Color32)>,
    fills: Vec<(egui::Rect, egui::Color32)>,
}

impl Drawn {
    /// The title: the last text drawn, its line from its first glyph to the end of its last.
    fn title(&self) -> &(egui::Rect, Vec<Stretch>) {
        self.texts.last().unwrap()
    }
    /// The title's characters, the ellipsis of a cut one among them.
    fn said(&self) -> String {
        self.title().1.iter().map(|s| s.0.as_str()).collect()
    }
    /// The value after the title, drawn just before it: its text, its line's box, its stretches, and
    /// its size and baseline; none when none is drawn.
    fn value(&self) -> Option<(String, egui::Rect, &[Stretch], (f32, f32))> {
        let at = self.texts.len().checked_sub(2)?;
        let (line, stretches) = &self.texts[at];
        let text: String = stretches.iter().map(|s| s.0.as_str()).collect();
        text.starts_with("= ").then(|| (text, *line, stretches.as_slice(), self.set[at]))
    }
    /// The title and its value as one line of text, as [`CardTitle::text`] writes them.
    fn said_whole(&self) -> String {
        self.value().map_or_else(|| self.said(), |(value, ..)| format!("{} {value}", self.said()))
    }
    /// How wide the title is drawn with its value, from its first glyph to the end of the last.
    fn width_whole(&self) -> f32 {
        self.value().map_or(self.title().0.right(), |v| v.1.right()) - self.title().0.left()
    }
}

/// Draws `card` at `rect` and zoom `z` in `p`, and gives what it painted. A glyph's stretch is the
/// section its character falls in, the ellipsis being its neighbour's.
fn drawn(h: &Harness<'static, Shell>, card: &Card, rect: egui::Rect, z: f32, p: &Palette) -> Drawn {
    let mut out = h.ctx.run_ui(egui::RawInput::default(), |ui| {
        let (p, border) = look_palette(p, Look::default(), card.elsewhere, true, z);
        paint_card(ui.painter(), &p, border, card, rect, z, true, false);
    });
    out.textures_delta.clear();
    let mut all = Drawn { texts: Vec::new(), set: Vec::new(), lines: Vec::new(), fills: Vec::new() };
    for c in out.shapes {
        match c.shape {
            egui::Shape::Text(t) => {
                let row = &t.galley.rows[0];
                let Some(last) = row.glyphs.last() else { continue };
                let line = egui::Rect::from_min_max(t.pos, egui::pos2(t.pos.x + row.pos.x + last.max_x(), t.pos.y + t.galley.size().y));
                let sections = &t.galley.job.sections;
                let mut stretches: Vec<Stretch> = sections.iter().map(|s| (String::new(), s.format.color, s.format.italics)).collect();
                let mut at = 0;
                for glyph in &row.glyphs {
                    let of = sections.iter().position(|s| (s.byte_range.start.0..s.byte_range.end.0).contains(&at));
                    let cut = glyph.chr == '…' && t.galley.elided;
                    let of = if cut { stretches.iter().rposition(|s| !s.0.is_empty()).unwrap_or(0) } else { of.unwrap() };
                    stretches[of].0.push(glyph.chr);
                    at += glyph.chr.len_utf8();
                }
                stretches.retain(|s| !s.0.is_empty());
                all.texts.push((line, stretches));
                all.set.push((sections[0].format.font_id.size, t.pos.y + row.pos.y + row.glyphs[0].pos.y));
            }
            // Not a dash of its outline.
            egui::Shape::LineSegment { points: [a, b], stroke } if a.y == b.y && (!card.elsewhere || rect.shrink(2.0).y_range().contains(a.y)) => {
                all.lines.push((a.x, b.x, a.y, stroke.width, stroke.color));
            }
            egui::Shape::Rect(r) if r.fill.a() > 0 => all.fills.push((r.rect, r.fill)),
            _ => {}
        }
    }
    all
}

/// The box of a card whose title has `room` units between its insets.
fn boxed(room: f32, z: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(room + 2.0 * CARD_INSET, CARD_HEADER) * z)
}

const ZOOMS: [f32; 8] = [0.1, 0.33, 0.45, 0.5, 0.6, 1.0, 2.0, 4.0];

/// An instance's title is its name in the text's ink and the rest in the secondary one, an abstract
/// classifier alone slanted, in all four of its forms and at every zoom, from afar too.
#[test]
fn an_instances_title_is_in_two_inks_and_slants_its_abstract_classifiers_alone() {
    in_both_appearances(|theme| {
        let (h, p) = (harness(theme), palette(theme == ThemeKind::Dark));
        let (own, rest): (egui::Color32, egui::Color32) = (p.text.into(), p.text_secondary.into());
        for z in ZOOMS {
            let stretches = |title: CardTitle| drawn(&h, &card(title, vec![]), boxed(2000.0, z), z, p).title().1.clone();
            let part = |text: &str, ink, slanted| (text.to_string(), ink, slanted);
            assert_eq!(
                stretches(instance("acme", &["Person", "Party*", "Employee"])),
                [part("acme", own, false), part(" : Person, ", rest, false), part("Party", rest, true), part(", Employee", rest, false)],
                "{theme:?} at {z}"
            );
            assert_eq!(stretches(instance("", &["Party*"])), [part(": ", rest, false), part("Party", rest, true)], "{theme:?} at {z}");
            assert_eq!(stretches(instance("don", &[])), [part("don", own, false)], "{theme:?} at {z}");
            assert_eq!(stretches(instance("", &[])), [part(":", rest, false)], "{theme:?} at {z}");
        }
    });
}

/// A title too wide for its card gives up its name first, cut to what its classifiers leave; only
/// where they leave no room for an ellipsis is the whole line cut at its end. It never runs past
/// its room, but for the ellipsis alone.
#[test]
fn a_title_too_wide_is_cut_in_its_name_before_its_classifiers() {
    let h = harness(ThemeKind::Light);
    let long = instance("theCustomerAccountOfTheYear", &["Person", "Employee"]);
    let cases = [
        (long.clone(), 294.0, "theCusto… : Person, Employee"),
        (long.clone(), 208.0, "… : Person, Employee"),
        (long, 150.0, "theCustomer…"),
        (instance("don", &["Person", "Employee"]), 175.0, "don : Person, E…"),
        (instance("", &["Person", "Employee"]), 135.0, ": Person, E…"),
        (instance("theCustomerAccount", &[]), 110.0, "theCusto…"),
        (instance("the customer of the year", &["Person"]), 200.0, "the custo… : Person"),
        (instance("W", &["Person", "Employee"]), 300.0, "W : Person, Employee"),
        (instance("W", &["Person", "Employee"]), 206.0, "… : Person, Employee"),
        (instance("don", &["Person"]), 5.0, "…"),
    ];
    for (title, room, said) in cases {
        let d = drawn(&h, &card(title.clone(), vec![]), boxed(room, 1.0), 1.0, palette(false));
        assert_eq!(d.said(), said, "{title:?} in {room}");
        assert!(d.title().0.width() <= room.max(20.0), "{said}: {} in {room}", d.title().0);
    }
    // A card a letter too narrow loses a letter or two, never the whole name.
    for room in 110_u8..=130 {
        let d = drawn(&h, &card(instance("josh", &["Person"]), vec![]), boxed(room.into(), 1.0), 1.0, palette(false));
        assert!(d.said().starts_with('j') && d.said().ends_with(" : Person"), "{} in {room}", d.said());
        assert!(d.title().0.width() <= f32::from(room) + 1.0, "{} in {room}", d.title().0.width());
    }
    // At any zoom the cut is made by the same rule, from afar too, where the text stops shrinking.
    let rest = " : Person, Employee";
    for z in ZOOMS {
        let d = drawn(&h, &card(instance("theCustomerAccountOfTheYear", &["Person", "Employee"]), vec![]), boxed(294.0, z), z, palette(false));
        let said = d.said();
        assert!(if z < 0.45 { said.ends_with('…') } else { said.ends_with(&format!("…{rest}")) }, "{said} at {z}");
        // To the pixel its glyphs are set on.
        assert!(d.title().0.width() <= 294.0 * z + 1.0, "{said} at {z}: {}", d.title().0.width());
    }
}

/// One underline runs under the whole title, from its first glyph to the end of its last, at one
/// height and one thickness, in the ink of the part over it; whole or cut, at every zoom, and a
/// point thick at least.
#[test]
fn one_underline_runs_under_the_whole_title_in_the_ink_over_it() {
    in_both_appearances(|theme| {
        let (h, p) = (harness(theme), palette(theme == ThemeKind::Dark));
        for (title, own, rest) in [
            (instance("don", &["Person"]), true, true),
            (instance("jimothy_ÿ", &["Person", "Party*"]), true, true),
            (instance("", &["Person"]), false, true),
            (instance("", &[]), false, true),
            (instance("don", &[]), true, false),
        ] {
            for (z, room) in ZOOMS.into_iter().flat_map(|z| [(z, 900.0), (z, 150.0), (z, 90.0)]) {
                let d = drawn(&h, &card(title.clone(), vec![]), boxed(room, z), z, p);
                let (line, stretches) = d.title();
                let what = format!("{theme:?} {:?} in {room} at {z}", d.said());
                let (first, last) = (d.lines.first().unwrap(), d.lines.last().unwrap());
                assert!((first.0 - line.left()).abs() < 0.01 && (last.1 - line.right()).abs() < 0.01, "{what}: {:?} under {line}", d.lines);
                let size = 20.0 * z.max(DETAIL_ZOOM);
                for l in &d.lines {
                    assert_eq!((l.2, l.3), (first.2, (0.075 * size).max(1.0)), "{what}: one height, one thickness");
                }
                assert!(d.lines.windows(2).all(|l| l[0].1 == l[1].0), "{what}: no gap: {:?}", d.lines);
                // Its inks are those of the text over it, turning where the name ends.
                let mut inks: Vec<egui::Color32> = stretches.iter().map(|s| s.1).collect();
                inks.dedup();
                assert_eq!(d.lines.iter().map(|l| l.4).collect::<Vec<_>>(), inks, "{what}");
                if room == 900.0 {
                    let expected: Vec<egui::Color32> =
                        [(own, p.text), (rest, p.text_secondary)].into_iter().filter(|(on, _)| *on).map(|(_, c)| c.into()).collect();
                    assert_eq!(inks, expected, "{what}");
                }
            }
        }
        // The turn is under the end of the name, to the pixel.
        let d = drawn(&h, &card(instance("don", &["Person"]), vec![]), boxed(900.0, 1.0), 1.0, p);
        let alone = drawn(&h, &card(instance("don", &[]), vec![]), boxed(900.0, 1.0), 1.0, p);
        assert!((d.lines[0].1 - alone.title().0.right()).abs() <= 1.0, "{:?} {:?}", d.lines, alone.title().0);
    });
}

/// An element's own name keeps its plain form: no underline, and cut between words as before.
#[test]
fn a_named_title_has_no_underline() {
    let h = harness(ThemeKind::Light);
    for z in ZOOMS {
        let d = drawn(&h, &card(CardTitle::Named("Commerce platform".into()), vec![]), boxed(120.0, z), z, palette(false));
        assert!(d.lines.is_empty(), "at {z}: {:?}", d.lines);
    }
    let d = drawn(&h, &card(CardTitle::Named("Commerce platform".into()), vec![]), boxed(160.0, 1.0), 1.0, palette(false));
    assert_eq!(d.said(), "Commerce …");
}

/// The line between a card's header and its rows is drawn where there are rows, or a compartment to
/// hold them, and never on a card that is its header alone, however tall it was made.
#[test]
fn a_card_of_no_compartment_draws_no_line_under_its_header() {
    let h = harness(ThemeKind::Light);
    let row = Row::plain("name".into());
    let levels = |compartments: Vec<Vec<Row>>, height: f32| {
        let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(200.0, height));
        let d = drawn(&h, &card(instance("don", &["Person"]), compartments), rect, 1.0, palette(false));
        d.fills.iter().filter(|(r, _)| r.height() == 1.0).map(|(r, _)| r.top() - rect.top()).collect::<Vec<_>>()
    };
    for height in [CARD_HEADER, CARD_HEADER + 1.0, 120.0] {
        assert_eq!(levels(vec![], height), [] as [f32; 0], "{height} tall");
    }
    assert_eq!(levels(vec![vec![row]], 120.0), [CARD_HEADER]);
    assert_eq!(levels(vec![vec![]], 120.0), [CARD_HEADER]);
}

/// `over` laid on `under`, in gamma space as the canvas blends.
fn blend(over: egui::Color32, under: egui::Color32) -> egui::Color32 {
    let a = f32::from(over.a()) / 255.0;
    let mix = |o: u8, u: u8| (f32::from(o) + f32::from(u) * (1.0 - a)).round() as u8;
    egui::Color32::from_rgb(mix(over.r(), under.r()), mix(over.g(), under.g()), mix(over.b(), under.b()))
}

/// The contrast between two opaque colours, as WCAG 2 measures it.
fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |c: egui::Color32| {
        let linear = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every ink of an instance's card, its eyebrow, both inks of its title and its underline, stands
/// out 4.5 to 1 from the card in both appearances, measured on the colours painted. The card of an
/// element of another package is dimmed whole, as every card is, and is held to no bar here.
#[test]
fn every_ink_of_an_instances_card_stands_out_from_it() {
    in_both_appearances(|theme| {
        let (h, p) = (harness(theme), palette(theme == ThemeKind::Dark));
        for (elsewhere, z) in [(false, 1.0), (false, 0.45), (true, 1.0)] {
            let c = Card { elsewhere, ..card(instance("don", &["Person", "Party*"]), vec![]) };
            let d = drawn(&h, &c, boxed(400.0, z), z, p);
            let fill = blend(d.fills.first().unwrap().1, p.canvas.into());
            let inks = d.texts.iter().flat_map(|(_, s)| s.iter().map(|(text, ink, _)| (text.clone(), *ink)));
            let lines = d.lines.iter().map(|l| ("underline".to_string(), l.4));
            for (what, ink) in inks.chain(lines) {
                let ratio = contrast(blend(ink, fill), fill);
                assert!(elsewhere || ratio >= 4.5, "{theme:?} at {z}: {what:?} {ratio:.2}");
            }
        }
    });
}

/// A new card is as wide as its title needs, worked out without a font ([`CardTitle::width`]): set
/// in the real one, no title is cut, at every zoom that shows a card's details, and a title in
/// Latin letters leaves at most a few hundredths of its card empty.
#[test]
fn a_new_cards_width_shows_its_title_whole_in_the_real_font() {
    let h = harness(ThemeKind::Light);
    // The face behind Inter that draws Chinese and Japanese, where the fonts input has it.
    let cjk = std::env::var_os("CRAFT_FONTS_DIR")
        .and_then(|dir| std::fs::read(std::path::Path::new(&dir).join("fonts/noto-sans-cjk-sc/NotoSansCJKsc-Regular.otf")).ok());
    if let Some(face) = &cjk {
        let mut fonts = crate::fonts::definitions();
        fonts.font_data.insert("cjk".into(), Arc::new(egui::FontData::from_owned(face.clone())));
        fonts.families.values_mut().for_each(|family| family.push("cjk".into()));
        h.ctx.set_fonts(fonts);
    }
    let latin = [
        instance("don", &["Person"]),
        instance("jim", &["Person", "Employee"]),
        instance("acme", &["Party*"]),
        instance("", &["Person"]),
        instance("theCustomerAccountOfTheYear", &["AbstractParty*", "Employee"]),
        instance("illilli", &["Illit", "lift"]),
        instance("WWMMWW", &["WMWM", "MAWAWAV"]),
        instance("order_2_jim", &["Order_Item", "V2"]),
        instance("grüßGott", &["Größenänderung", "Übergang*"]),
        instance("façadeÉlève", &["Señorío", "Łódź", "Žluťoučký"]),
        instance("a_b_c_1_2_3", &["Order_Item_2", "X9"]),
        instance("the customer", &["Order line"]),
        instance("the reader’s “own” desk", &["Café – bar…"]),
        street(),
        instance("", &["Integer"]).with_value(Some("-42".into())),
        instance("open", &["Boolean"]).with_value(Some("true".into())),
        instance("c", &["Colour"]).with_value(Some("Colour::red".into())),
    ];
    let mut others =
        vec![instance("AVAVAV_To_y_j", &["Ty_Wa_Yo", "P.F,T;"]), instance("клиент", &["Человек", "Работник"]), instance("πελάτης", &["Άνθρωπος"])];
    if cjk.is_some() {
        others.push(instance("顧客・カスタマー", &["人物", "従業員*", "客户"]));
    }
    let mut widest = 0.0_f32;
    for (i, title) in latin.iter().chain(&others).enumerate() {
        let room = (title.width() + 2.0 * CARD_INSET).ceil() - 2.0 * CARD_INSET;
        for z in [0.5, 0.51, 0.6, 0.64, 0.8, 1.0, 1.25, 1.5625, 2.0, 3.3, 4.0] {
            let d = drawn(&h, &card(title.clone(), vec![]), boxed(room, z), z, palette(false));
            assert_eq!(d.said_whole(), title.text(), "cut at {z} in {room}");
            if i < latin.len() && z == 1.0 {
                let spare = (room - d.width_whole()) / room;
                widest = widest.max(spare);
            }
        }
    }
    assert!(widest < 0.05, "{widest}");
}

/// The advances a title is measured by without a font are those of the faces it is set in, letter by
/// letter: never less, and no more but for the slack for the pairs a font sets apart.
#[test]
fn a_titles_letters_are_as_wide_as_the_real_fonts() {
    let h = harness(ThemeKind::Light);
    let mut out = h.ctx.run_ui(egui::RawInput::default(), |ui| {
        // The soft hyphen is drawn as nothing, and Inter has no ŉ of one glyph.
        // A value of an ellipsis alone is taken for one cut away and is not drawn; a new card's title has one.
        let signs = "‘’‚‛“”„‟‐‑‹›–—•€".chars();
        for c in ('!'..='~').chain('\u{a1}'..='\u{17f}').chain('\u{400}'..='\u{45f}').chain(signs).filter(|c| !matches!(c, '\u{ad}' | 'ŉ')) {
            let value = instance("", &[]).with_value(Some(c.to_string()));
            for title in [instance(&c.to_string(), &[]), instance("", &[&c.to_string()]), value] {
                let line = title_line(ui.painter(), &title, crate::ux::types::SECTION, palette(false), false, 1000.0);
                let (set, measured) = (line.paint(ui.painter(), egui::Pos2::ZERO).width(), title.width());
                assert!((measured / 1.03 - 0.1..=measured).contains(&set), "{:?}: {set} set, {measured} measured", title.text());
            }
        }
    });
    out.textures_delta.clear();
}

/// An instance's value follows its title on its line, after a gap: small, regular, in the secondary
/// ink, not underlined and on the title's baseline (AR-926), at every zoom that shows a
/// card's details and in both appearances. From afar the title is shown alone.
#[test]
fn an_instances_value_follows_its_title_small_in_the_secondary_ink() {
    in_both_appearances(|theme| {
        let (h, p) = (harness(theme), palette(theme == ThemeKind::Dark));
        for z in ZOOMS {
            let d = drawn(&h, &card(street(), vec![]), boxed(2000.0, z), z, p);
            if z < DETAIL_ZOOM {
                assert_eq!((d.said(), d.value().map(|v| v.0)), ("streetName : String".into(), None), "{theme:?} at {z}");
                continue;
            }
            let what = format!("{theme:?} at {z}");
            let (text, line, stretches, (size, baseline)) = d.value().unwrap_or_else(|| panic!("{what}: no value"));
            assert_eq!(text, "= \"S. Crown Street\"", "{what}");
            assert_eq!(stretches, [(text.clone(), p.text_secondary.into(), false)], "{what}");
            let (title_size, title_baseline) = d.set[d.set.len() - 1];
            assert_eq!((size, title_size), (12.0 * z, 20.0 * z), "{what}: the small text beside the section text");
            assert!((baseline - title_baseline).abs() < 0.5, "{what}: {baseline} on {title_baseline}");
            let gap = line.left() - d.title().0.right();
            assert!((gap - 5.0 * z).abs() <= 1.0, "{what}: {gap} apart");
            let under = d.lines.iter().map(|l| l.1).fold(f32::MIN, f32::max);
            assert!((under - d.title().0.right()).abs() < 0.01, "{what}: the underline ends with the title, at {under}");
        }
    });
}

/// A title with a value too wide for its card gives up its name first, then its value, cut at its
/// end; what it is an instance of stays whole while any of the value shows, and where not even the
/// value's first letter has room, the value is left out and the title cut as it would be alone. It
/// never runs past its room, but for the ellipsis alone.
#[test]
fn a_title_with_a_value_is_cut_in_its_name_before_its_value() {
    let h = harness(ThemeKind::Light);
    let full = street().width();
    let mut seen = std::collections::BTreeSet::new();
    for room in (5..=(full.ceil() as u16 + 20)).step_by(3).map(f32::from) {
        for z in [0.6, 1.0, 2.0] {
            let d = drawn(&h, &card(street(), vec![]), boxed(room, z), z, palette(false));
            let (said, what) = (d.said(), format!("in {room} at {z}"));
            assert!(d.width_whole() <= (room * z).max(20.0 * z) + 1.0, "{what}: {} runs over", d.said_whole());
            let Some((value, ..)) = d.value() else {
                seen.insert("left out");
                assert!(said.contains('…'), "{what}: {said} with no value");
                continue;
            };
            assert!(said.ends_with(" : String"), "{what}: {said} cut before its value {value}");
            if value != "= \"S. Crown Street\"" {
                seen.insert("value cut");
                assert_eq!((said.as_str(), value.ends_with('…')), ("… : String", true), "{what}: {value}");
            } else if said != "streetName : String" {
                seen.insert("name cut");
                let name = said.trim_end_matches(" : String");
                assert!(name.strip_suffix('…').is_some_and(|kept| "streetName".starts_with(kept)), "{what}: {said}");
            } else {
                seen.insert("whole");
            }
        }
    }
    assert_eq!(seen, ["left out", "name cut", "value cut", "whole"].into(), "every step of the cut seen");
}

/// A row that keeps no room for a mark starts at the card's inset, where its header's texts do, and
/// any other past that room, at every zoom that draws rows. The row that counts those that do not
/// fit starts where the rows above it do.
#[test]
fn a_flush_row_starts_at_the_cards_inset() {
    let h = harness(ThemeKind::Light);
    let flush = || Row { lead: Lead::Flush, ..Row::plain("age = 30".into()) };
    let starts = |rows: Vec<Row>, z: f32, height: f32| {
        let c = Card { more: ("+ {n} more", "+ {n} more"), ..card(instance("don", &["Person"]), vec![rows]) };
        let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(200.0, height) * z);
        let d = drawn(&h, &c, rect, z, palette(false));
        let rows = d.texts.iter().filter(|(_, s)| s[0].0.contains("age") || s[0].0.contains("more"));
        rows.map(|(line, s)| (s[0].0.clone(), ((line.left() - rect.left()) / z).round())).collect::<Vec<_>>()
    };
    let at = |text: &str, x: f32| (text.to_string(), x);
    for z in [0.6, 1.0, 2.0] {
        assert_eq!(starts(vec![flush(), Row::plain("age : Integer".into())], z, 200.0), [at("age = 30", CARD_INSET), at("age : Integer", CARD_TEXT)]);
    }
    assert_eq!(starts(vec![flush(), flush(), flush()], 1.0, 120.0), [at("age = 30", CARD_INSET), at("+ 2 more", CARD_INSET)]);
    assert_eq!(starts(vec![Row::plain("age".into()), Row::plain("age".into())], 1.0, 98.0), [at("+ 2 more", CARD_TEXT)]);
}

/// A card as wide as a row needs, worked out without a font ([`Row::width`]), shows the row whole in
/// the real one at every zoom that draws rows, whatever its lead, a value's and a linked row's too, as
/// a link object's card is widened for a value set on it (AR-946).
#[test]
fn a_card_as_wide_as_a_rows_width_shows_it_whole_in_the_real_font() {
    let h = harness(ThemeKind::Light);
    let valued = |text: &str, lead: Lead| Row { lead, value_at: text.find(" = "), ..Row::plain(text.into()) };
    let rows = [
        valued("salary = 52000", Lead::Flush),
        valued("salary = 52000", Lead::Room),
        valued("employee = theLongestNamedEmployeeOfTheYear", Lead::Flush),
        valued("^name = \"Don\"", Lead::Flush),
        valued("WWMMWW = 1234567890", Lead::Room),
        valued("illi = ill", Lead::Flush),
        valued("клиент = Работник", Lead::Flush),
        Row { linked: true, ..valued("owner = jim", Lead::Room) },
        Row::plain("+ id : Integer [0..1]".into()),
    ];
    for row in rows {
        let width = row.width().ceil();
        for z in [0.5, 0.51, 0.6, 0.64, 0.8, 1.0, 1.25, 1.5625, 2.0, 3.3, 4.0] {
            let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, 200.0) * z);
            let d = drawn(&h, &card(instance("", &["Job"]), vec![vec![row.clone()]]), rect, z, palette(false));
            let said: Vec<String> = d.texts.iter().map(|(_, s)| s.iter().map(|s| s.0.as_str()).collect()).collect();
            assert!(said.contains(&row.text), "{:?} cut at {z} in {width}: {said:?}", row.text);
        }
    }
}

/// A row with a value too wide for its card keeps both in sight, at every zoom and down to the narrowest
/// card: the value is cut, inside a word too, filling the card up to its inset, where what is before it
/// leaves it a few characters; else that is shortened to its start and its end, and a short value stays whole.
/// A plain row gives up the whole word.
#[test]
fn a_row_too_wide_keeps_its_value_in_sight() {
    let h = harness(ThemeKind::Light);
    let said = |label: &str, value: &str, marked: bool, width: f32, z: f32| {
        let row = Row { lead: Lead::Flush, value_at: marked.then_some(label.len()), ..Row::plain(format!("{label} = {value}")) };
        let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, 120.0) * z);
        let d = drawn(&h, &card(instance("don", &["Person"]), vec![vec![row]]), rect, z, palette(false));
        let (line, stretches) = d.texts.iter().find(|(_, s)| s[0].0.contains(" = ")).unwrap();
        (stretches[0].0.clone(), (rect.right() - line.right()) / z)
    };
    let (long, crown) = ("emergencyContactAddressOfTheOwner", format!("\"{}\"", "Crown".repeat(30)));
    for z in [0.6, 1.0, 2.0] {
        let (cut, left) = said("streetName : String", &crown, true, 260.0, z);
        assert!(cut.starts_with("streetName : String = \"Cro") && cut.ends_with('…'), "at {z}: {cut}");
        assert!((CARD_INSET - 1.0..CARD_INSET + 14.0).contains(&left), "at {z} it ends {left} before the edge");
        for width in [120.0, 200.0, 260.0] {
            for label in [long.to_string(), format!("{long} : Integer")] {
                let (cut, left) = said(&label, "42", true, width, z);
                assert!(cut.starts_with('e') && cut.contains('…') && cut.ends_with(" = 42"), "{width} at {z}: {cut}");
                assert!((CARD_INSET - 1.0..CARD_INSET + 20.0).contains(&left), "{width} at {z} it ends {left} before the edge: {cut}");
            }
            let (cut, _) = said(long, &crown, true, width, z);
            let (label, value) = cut.split_once(" = ").unwrap();
            assert!(label.starts_with('e') && label.contains('…') && value.starts_with("\"C") && value.ends_with('…'), "{width} at {z}: {cut}");
        }
    }
    assert_eq!(said("age : Integer", "42", true, 260.0, 1.0).0, "age : Integer = 42", "one that fits stays as it is");
    assert_eq!(said("streetName : String", &crown, false, 260.0, 1.0).0, "streetName : String = …");
}

/// Two long names that differ only where they would be shortened are shortened before that, so they
/// never read the same; a name that differs where it is kept is shortened in its middle beside them.
#[test]
fn names_alike_are_shortened_where_they_stay_apart() {
    let h = harness(ThemeKind::Light);
    let said = |labels: &[&str], width: f32, z: f32| -> Vec<String> {
        let row = |label: &&str| Row { lead: Lead::Flush, value_at: Some(label.len()), ..Row::plain(format!("{label} = 42")) };
        let rect = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, 240.0) * z);
        let d = drawn(&h, &card(instance("don", &["Person"]), vec![labels.iter().map(row).collect()]), rect, z, palette(false));
        d.texts.iter().map(|(_, s)| s[0].0.clone()).filter(|t| t.contains(" = ")).collect()
    };
    let of = |part: &str| format!("^CustomerAccount{part}ContactDetails::age : Integer");
    let (billing, shipping, other) = (of("Billing"), of("Shipping"), "emergencyContactAddressOfTheOwner");
    for z in [0.6, 1.0, 2.0] {
        for width in [120.0, 200.0, 260.0] {
            let rows = said(&[&billing, &shipping, other], width, z);
            assert!(rows[0].starts_with("^…B") && rows[1].starts_with("^…S") && rows[2].starts_with('e'), "{width} at {z}: {rows:?}");
            assert!(rows.iter().all(|r| r.ends_with(" = 42")), "{width} at {z}: {rows:?}");
        }
    }
    assert!(said(&[&billing, other], 260.0, 1.0)[0].starts_with("^Cust"), "with none like it");
    // Alike in two places at once, no shortening of one tells it from all the others: each has its number.
    let four: Vec<String> = ["Customer", "Supplier"]
        .into_iter()
        .flat_map(|who| ["Billing", "Shipping"].map(|what| format!("{who}Account{what}ContactDetails::age")))
        .collect();
    let four: Vec<&str> = four.iter().map(String::as_str).collect();
    // So has each of two that start with more marks than a narrow card has room for.
    let dashes = ["One", "Two", "Six"].map(|middle| format!("{0}{middle}{0}", "-".repeat(60)));
    let dashes: Vec<&str> = dashes.iter().map(String::as_str).collect();
    // A name may say itself what another's number would.
    let aliases: Vec<&str> = four.iter().copied().chain(["1…::age", "2…ge", "1…LongerThanAnyCardIsWideEverywhere::age"]).collect();
    for z in [0.6, 1.0, 2.0] {
        for width in [120.0, 160.0, 200.0, 260.0] {
            for names in [&four, &dashes, &aliases] {
                let rows = said(names, width, z);
                let apart: std::collections::BTreeSet<&String> = rows.iter().collect();
                assert!(apart.len() == names.len() && rows.iter().all(|r| r.ends_with(" = 42")), "{width} at {z}: {rows:?}");
            }
        }
    }
    assert_eq!(said(&[&billing, &shipping], 600.0, 1.0)[0], format!("{billing} = 42"), "one that fits stays as it is");
}
