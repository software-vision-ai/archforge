pub mod icons;
mod raster;

use std::borrow::Cow;

use egui::{Color32, FontFamily, FontId, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour(Color32);

impl From<Colour> for Color32 {
    fn from(c: Colour) -> Self {
        c.0
    }
}

impl Colour {
    pub fn gamma_multiply(self, k: f32) -> Self {
        Self(self.0.gamma_multiply(k))
    }

    pub fn r(self) -> u8 {
        self.0.r()
    }

    pub fn g(self) -> u8 {
        self.0.g()
    }

    pub fn b(self) -> u8 {
        self.0.b()
    }

    pub fn a(self) -> u8 {
        self.0.a()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub page: Colour,
    pub surface: Colour,
    pub title_strip: Colour,
    pub border: Colour,
    pub border_hover: Colour,
    pub scroll_thumb: Colour,
    pub text: Colour,
    pub text_secondary: Colour,
    pub text_muted: Colour,
    pub accent: Colour,
    pub accent_tint: Colour,
    pub accent_fill: Colour,
    pub on_accent: Colour,
    pub brand: Colour,
    pub green: Colour,
    pub green_tint: Colour,
    pub purple: Colour,
    pub purple_tint: Colour,
    pub amber: Colour,
    pub amber_tint: Colour,
    pub scrim: Colour,
    pub shadow: Colour,
    pub focus: Colour,
    pub dialog_edge: Colour,
    pub canvas: Colour,
    pub field: Colour,
    pub danger: Colour,
    pub danger_tint: Colour,
    pub control_off: Colour,
    pub card: Colour,
    pub card_edge: Colour,
    pub card_ink: Colour,
    pub card_line: Colour,
    pub warning: Colour,
}

const fn rgb(hex: u32) -> Colour {
    Colour(Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8))
}

pub const LIGHT: Palette = Palette {
    page: rgb(0xF5F7FA),
    surface: rgb(0xFFFFFF),
    title_strip: rgb(0xE9EDF2),
    border: rgb(0xDFE5ED),
    border_hover: rgb(0xB9C9F9),
    scroll_thumb: rgb(0xC5CDD7),
    text: rgb(0x1B2B3C),
    text_secondary: rgb(0x657386),
    text_muted: rgb(0x8A96A7),
    accent: rgb(0x345EDB),
    accent_tint: rgb(0xEBF0FE),
    accent_fill: rgb(0x345EDB),
    on_accent: rgb(0xFFFFFF),
    brand: rgb(0x366A92),
    green: rgb(0x27816D),
    green_tint: rgb(0xEAF5F0),
    purple: rgb(0x7A56B5),
    purple_tint: rgb(0xF2ECFA),
    amber: rgb(0xA47420),
    amber_tint: rgb(0xFBF3E4),
    scrim: Colour(Color32::from_rgba_premultiplied(9, 16, 27, 102)),
    shadow: Colour(Color32::from_rgba_premultiplied(4, 9, 12, 51)),
    focus: rgb(0x7999EF),
    dialog_edge: CLEAR,
    canvas: rgb(0xFBFCFE),
    field: rgb(0xF2F4F7),
    danger: rgb(0xC0392B),
    danger_tint: rgb(0xFBEDEB),
    control_off: rgb(0xD5DCE6),
    card: rgb(0xFFF7EE),
    card_edge: rgb(0xF0B37A),
    card_ink: rgb(0xC25E0A),
    card_line: rgb(0xF6D6B5),
    warning: rgb(0xE07B1A),
};

pub const DARK: Palette = Palette {
    page: rgb(0x12171E),
    surface: rgb(0x1A212B),
    title_strip: rgb(0x0D1117),
    border: rgb(0x2A3441),
    border_hover: rgb(0x3B5498),
    scroll_thumb: rgb(0x4A5466),
    text: rgb(0xE6EBF2),
    text_secondary: rgb(0x9AA7B8),
    text_muted: rgb(0x7F8C9E),
    accent: rgb(0x7C9CF5),
    accent_tint: rgb(0x1F2A45),
    accent_fill: rgb(0x3A64DE),
    on_accent: rgb(0xFFFFFF),
    brand: rgb(0x7FAFD4),
    green: rgb(0x4FC3A1),
    green_tint: rgb(0x15302A),
    purple: rgb(0xB39AF0),
    purple_tint: rgb(0x2A2240),
    amber: rgb(0xE2AE55),
    amber_tint: rgb(0x362B16),
    scrim: Colour(Color32::from_rgba_premultiplied(0, 0, 0, 140)),
    shadow: Colour(Color32::from_rgba_premultiplied(0, 0, 0, 128)),
    focus: rgb(0x5B7EE8),
    dialog_edge: rgb(0x2A3441),
    canvas: rgb(0x151B23),
    field: rgb(0x232C38),
    danger: rgb(0xD9534F),
    danger_tint: rgb(0x3A1F1E),
    control_off: rgb(0x3A4554),
    card: rgb(0x2A2119),
    card_edge: rgb(0x7A5A2E),
    card_ink: rgb(0xE8A05A),
    card_line: rgb(0x4A3A28),
    warning: rgb(0xF0A05A),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub const CLEAR: Colour = Colour(Color32::TRANSPARENT);

pub const UNTINTED: Colour = Colour(Color32::WHITE);

pub const PLACEHOLDER_INK: Colour = Colour(Color32::PLACEHOLDER);

pub const MARK: Colour = Colour(Color32::WHITE);

pub const MARK_EDGE: Colour = Colour(Color32::from_black_alpha(90));

pub fn data_colour(r: u8, g: u8, b: u8) -> Colour {
    Colour(Color32::from_rgb(r, g, b))
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> Colour {
    Colour(egui::ecolor::HsvaGamma { h, s, v, a: 1.0 }.into())
}

pub fn to_hsv(c: Colour) -> [f32; 3] {
    let hsv = egui::ecolor::HsvaGamma::from(c.0);
    [hsv.h, hsv.s, hsv.v]
}

pub fn swatch_hue(t: f32) -> Colour {
    Colour(egui::ecolor::Hsva::new(t, 0.75, 0.95, 1.0).into())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type {
    pub size: f32,
    pub line: f32,
    pub semibold: bool,
    pub spacing: f32,
}

impl Type {
    const fn regular(size: f32, line: f32) -> Self {
        Self { size, line, semibold: false, spacing: 0.0 }
    }
    const fn semibold(size: f32, line: f32) -> Self {
        Self { size, line, semibold: true, spacing: 0.0 }
    }
    pub fn scaled(self, z: f32) -> Self {
        let z = if z.is_finite() { z.clamp(0.05, 20.0) } else { 1.0 };
        Self { size: self.size * z, line: self.line * z, semibold: self.semibold, spacing: self.spacing * z }
    }

    pub fn font(self) -> FontId {
        FontId::new(self.size, if self.semibold { semibold() } else { regular() })
    }
}

pub mod types {
    use super::Type;

    pub const DISPLAY: Type = Type::semibold(36.0, 52.0);
    pub const PAGE_TITLE: Type = Type::semibold(26.0, 31.0);
    pub const SECTION: Type = Type::semibold(20.0, 29.0);
    pub const SUBSECTION: Type = Type::semibold(18.0, 26.0);
    pub const CARD_TITLE: Type = Type::semibold(17.0, 25.0);
    pub const FIGURE_NAME: Type = Type::regular(15.0, 21.0);
    pub const BOUNDARY_NAME: Type = Type::semibold(19.0, 26.0);
    pub const DIALOG_TITLE: Type = Type::semibold(15.0, 18.0);
    pub const LEAD: Type = Type::regular(16.0, 23.0);
    pub const LEAD_STRONG: Type = Type::semibold(16.0, 23.0);
    pub const BODY: Type = Type::regular(14.0, 20.0);
    pub const BODY_STRONG: Type = Type::semibold(14.0, 20.0);
    pub const UI: Type = Type::regular(13.0, 19.0);
    pub const UI_STRONG: Type = Type::semibold(13.0, 19.0);
    pub const SMALL: Type = Type::regular(12.0, 17.0);
    pub const SMALL_STRONG: Type = Type::semibold(12.0, 17.0);
    pub const CAPTION: Type = Type::regular(11.0, 16.0);
    pub const CAPTION_STRONG: Type = Type::semibold(11.0, 16.0);
    pub const EYEBROW: Type = Type { size: 11.0, line: 16.0, semibold: true, spacing: 1.2 };
    pub const EYEBROW_SMALL: Type = Type { size: 10.0, line: 12.0, semibold: true, spacing: 0.4 };
    pub const TINY: Type = Type::regular(10.0, 15.0);
}

pub fn regular() -> FontFamily {
    FontFamily::Name("ux-regular".into())
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("ux-semibold".into())
}

pub fn ready(ctx: &egui::Context) -> bool {
    ctx.fonts(|f| {
        let families = &f.definitions().families;
        families.contains_key(&regular()) && families.contains_key(&semibold())
    })
}

pub fn galley(painter: &egui::Painter, text: &str, ty: Type, color: Colour, width: Option<f32>) -> std::sync::Arc<egui::Galley> {
    galley_rows(painter, text, ty, color, width, 1)
}

pub fn galley_rows(painter: &egui::Painter, text: &str, ty: Type, color: Colour, width: Option<f32>, rows: usize) -> std::sync::Arc<egui::Galley> {
    laid_out(painter, &[Run { text, ty, color, slanted: false }], width, rows, false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Marks<'a> {
    pub slanted: bool,
    pub underlined: bool,
    pub value_at: Option<usize>,
    pub beside: &'a [&'a str],
}

pub fn text_marked(painter: &egui::Painter, at: Pos2, text: &str, ty: Type, color: Colour, width: Option<f32>, marks: Marks<'_>) -> Rect {
    let set = |text: &str, width| laid_out(painter, &[Run { text, ty, color, slanted: marks.slanted }], width, 1, marks.value_at.is_some());
    let mut g = set(text, width);
    if let (true, Some(width), Some((label, value))) = (g.elided, width, marks.value_at.and_then(|at| text.split_at_checked(at)))
        && let Some(shown) = value_in_sight(label, value, marks.beside, ty.size, width, |text| set(text, None))
    {
        g = set(&shown, Some(width));
    }
    let rect = Rect::from_min_size(at, g.size());
    if marks.underlined {
        for row in &g.rows {
            let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) else { continue };
            underline(painter, at, row, first, last, ty, color);
        }
    }
    painter.galley(at, g, color.into());
    rect
}

const VALUE_ROOM: f32 = 3.2;

fn value_in_sight(
    label: &str,
    value: &str,
    beside: &[&str],
    size: f32,
    width: f32,
    set: impl Fn(&str) -> std::sync::Arc<egui::Galley>,
) -> Option<String> {
    let room = width - set(value).size().x.min(size * VALUE_ROOM);
    let both = room - set("…").size().x - width / 100.0;
    let kept = |text: &str, share: f32| {
        let g = set(text);
        let glyphs: Vec<_> = g.rows.iter().flat_map(|row| row.glyphs.iter()).collect();
        let start = glyphs.iter().take_while(|glyph| glyph.max_x() <= both * share).count();
        let end = glyphs.iter().rev().take_while(|glyph| g.size().x - glyph.pos.x <= both * (1.0 - share)).count();
        (g.size().x > room).then_some((start, end))
    };
    let shorten = |text: &str, (start, end): (usize, usize)| -> String {
        let last = text.chars().count().saturating_sub(end);
        text.chars().take(start).chain(['…']).chain(text.chars().skip(last)).collect()
    };
    let (start, end) = kept(label, 0.5)?;
    let alike = beside.iter().filter(|other| **other != label).filter_map(|other| {
        let first = label.chars().zip(other.chars()).take_while(|(a, b)| a == b).count();
        let last = label.chars().rev().zip(other.chars().rev()).take_while(|(a, b)| a == b).count();
        (first >= start && last >= end).then_some(first)
    });
    let mark = || label.chars().take(1).filter(|c| !c.is_alphanumeric());
    let mut shown = match alike.max() {
        None => shorten(label, (start, end)),
        Some(first) => {
            let apart: String = mark().chain(['…']).chain(label.chars().skip(first)).collect();
            kept(&apart, 0.7).map_or_else(|| apart.clone(), |kept| shorten(&apart, kept))
        }
    };
    let alike = |shown: &str| beside.iter().any(|other| *other != label && may_be(shown, other));
    if alike(&shown) {
        let g = set(label);
        let numbered = |number: usize| -> String {
            let start: String = mark().chain(number.to_string().chars()).chain(['…']).collect();
            let left = room - set(&start).size().x - width / 100.0;
            let end = g.rows.iter().flat_map(|row| row.glyphs.iter()).rev().take_while(|glyph| g.size().x - glyph.pos.x <= left).count();
            start.chars().chain(label.chars().skip(label.chars().count().saturating_sub(end))).collect()
        };
        let own = beside.iter().position(|other| *other == label).map_or(0, |at| at + 1);
        let most = beside.iter().map(|other| other.len()).sum::<usize>() + 1;
        shown = (own..).step_by(beside.len().max(1)).take(most).map(numbered).find(|shown| !alike(shown)).unwrap_or(shown);
    }
    Some(shown + value)
}

fn may_be(shown: &str, label: &str) -> bool {
    let mut parts = shown.split('…');
    let Some(mut rest) = parts.next().and_then(|first| label.strip_prefix(first)) else { return false };
    let Some(last) = parts.next_back() else { return rest.is_empty() };
    for part in parts {
        let Some((_, after)) = rest.split_once(part) else { return false };
        rest = after;
    }
    rest.ends_with(last)
}

pub fn underline_char(painter: &egui::Painter, at: Pos2, g: &egui::Galley, index: usize, ty: Type, color: Colour) {
    let mut glyphs = g.rows.iter().flat_map(|row| row.glyphs.iter().map(move |glyph| (row, glyph)));
    if let Some((row, glyph)) = glyphs.nth(index).filter(|(_, glyph)| glyph.chr != '…') {
        underline(painter, at, row, glyph, glyph, ty, color);
    }
}

fn underline(
    painter: &egui::Painter,
    at: Pos2,
    row: &egui::epaint::text::PlacedRow,
    first: &egui::epaint::text::Glyph,
    last: &egui::epaint::text::Glyph,
    ty: Type,
    color: Colour,
) {
    let (left, right) = (at.x + row.pos.x + first.pos.x, at.x + row.pos.x + last.max_x());
    let (y, thickness) = underline_at(painter, at.y + row.pos.y + first.pos.y, ty);
    painter.hline(left..=right, y, egui::Stroke::new(thickness, color));
}

fn underline_at(painter: &egui::Painter, baseline: f32, ty: Type) -> (f32, f32) {
    (painter.round_to_pixel_center(baseline + ty.size * UNDERLINE_DROP), (ty.size * UNDERLINE_WEIGHT).max(1.0))
}

pub(crate) fn underline_split(painter: &egui::Painter, at: Pos2, g: &egui::Galley, ty: Type, split: f32, first: Colour, then: Colour) {
    let Some(row) = g.rows.first() else { return };
    let (Some(start), Some(end)) = (row.glyphs.first(), row.glyphs.last()) else { return };
    let (left, right) = (at.x + row.pos.x + start.pos.x, at.x + row.pos.x + end.max_x());
    let turn = if split > 0.0 { egui::emath::GuiRounding::round_to_pixels(at.x + split, painter.pixels_per_point()) } else { left };
    let turn = turn.clamp(left, right.max(left));
    let (y, thickness) = underline_at(painter, at.y + row.pos.y + start.pos.y, ty);
    for (from, to, color) in [(left, turn, first), (turn, right, then)] {
        if from < to {
            painter.hline(from..=to, y, egui::Stroke::new(thickness, color));
        }
    }
}

const UNDERLINE_WEIGHT: f32 = 0.075;
const UNDERLINE_DROP: f32 = 0.15;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Run<'a> {
    pub text: &'a str,
    pub ty: Type,
    pub color: Colour,
    pub slanted: bool,
}

pub(crate) fn laid_out(painter: &egui::Painter, runs: &[Run<'_>], width: Option<f32>, rows: usize, anywhere: bool) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    for run in runs {
        let format = egui::TextFormat {
            font_id: run.ty.font(),
            color: run.color.into(),
            extra_letter_spacing: run.ty.spacing,
            line_height: Some(run.ty.line),
            valign: egui::Align::Center,
            italics: run.slanted,
            ..Default::default()
        };
        job.append(run.text, 0.0, format);
    }
    job.wrap = egui::text::TextWrapping {
        max_width: width.unwrap_or(f32::INFINITY),
        max_rows: rows.max(1),
        break_anywhere: anywhere,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

pub fn text(painter: &egui::Painter, at: Pos2, text: &str, ty: Type, color: Colour, width: Option<f32>) -> Rect {
    let g = galley(painter, text, ty, color, width);
    let rect = Rect::from_min_size(at, g.size());
    painter.galley(at, g, color.into());
    rect
}

pub fn drop_rect(ui: &egui::Ui, anchor: Rect, left: f32, size: egui::Vec2) -> Rect {
    let window = ui.ctx().content_rect();
    let below = Rect::from_min_size(egui::pos2(left, anchor.bottom() + 4.0), size);
    let above = Rect::from_min_size(egui::pos2(left, anchor.top() - 4.0 - size.y), size);
    if below.bottom() > window.bottom() - 8.0 && above.top() >= window.top() + 8.0 { above } else { below }
}

pub fn overlay<R>(ui: &egui::Ui, id: egui::Id, r: Rect, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let state = egui::AreaState {
        pivot_pos: Some(r.min),
        pivot: egui::Align2::LEFT_TOP,
        size: Some(r.size()),
        interactable: true,
        last_became_visible_at: None,
    };
    ctx.memory_mut(|m| m.areas_mut().set_state(layer, state));
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(r.min)
        .constrain(false)
        .fade_in(false)
        .show(&ctx, |ui| {
            ui.set_clip_rect(ctx.content_rect());
            ui.allocate_rect(r, egui::Sense::hover());
            add(ui)
        })
        .inner
}

pub fn shadow(painter: &egui::Painter, rect: Rect, radius: f32, color: Colour) {
    let shape = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: color.gamma_multiply(0.7).into() }
        .as_shape(rect, egui::CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8));
    painter.add(shape);
}

pub fn code_mid(painter: &egui::Painter, x: f32, y: f32, text: &str, size: f32, color: Colour, width: Option<f32>) -> Rect {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: FontId::new(size, FontFamily::Monospace),
            color: color.into(),
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.wrap =
        egui::text::TextWrapping { max_width: width.unwrap_or(f32::INFINITY), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = painter.layout_job(job);
    let at = Pos2::new(x, y - g.size().y / 2.0);
    let rect = Rect::from_min_size(at, g.size());
    painter.galley(at, g, color.into());
    rect
}

pub fn text_mid(painter: &egui::Painter, x: f32, y: f32, text: &str, ty: Type, color: Colour, width: Option<f32>) -> Rect {
    let g = galley(painter, text, ty, color, width);
    let at = Pos2::new(x, y - g.size().y / 2.0);
    let rect = Rect::from_min_size(at, g.size());
    painter.galley(at, g, color.into());
    rect
}

pub fn cut_front<S: AsRef<str>>(parts: &[S], sep: &str, fits: impl Fn(&str) -> bool) -> (String, bool) {
    let joined = |from: usize| parts.iter().skip(from).map(AsRef::as_ref).collect::<Vec<&str>>().join(sep);
    let whole = joined(0);
    if fits(&whole) {
        return (whole, false);
    }
    for k in 1..parts.len() {
        let folded = format!("…{sep}{}", joined(k));
        if fits(&folded) {
            return (folded, true);
        }
    }
    (parts.last().map(|p| p.as_ref().to_owned()).unwrap_or_default(), true)
}

pub fn cut_around<S: AsRef<str>>(
    parts: &[S],
    sep: &str,
    telling: impl FnOnce() -> Vec<usize>,
    room: f32,
    width: impl Fn(&str) -> f32,
) -> (String, bool) {
    let last = parts.len().saturating_sub(1);
    let read = |shown: &[usize], most: usize| {
        let mut said: Vec<Cow<str>> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if shown.contains(&i) {
                said.push(shortened(part.as_ref(), most));
            } else if i == 0 || shown.contains(&(i - 1)) {
                said.push("…".into());
            }
        }
        said
    };
    let near = |said: &[Cow<str>]| said.iter().map(|part| width(part)).sum::<f32>() + width(sep) * said.len().saturating_sub(1) as f32 <= room;
    let fits = |said: &[Cow<str>]| near(said) && width(&said.join(sep)) <= room;
    let whole = read(&(0..parts.len()).collect::<Vec<usize>>(), usize::MAX);
    if fits(&whole) {
        return (whole.join(sep), false);
    }
    let telling = telling();
    let mut shown: Vec<usize> = telling.iter().copied().chain([last]).collect();
    let mut set = read(&shown, usize::MAX);
    if !fits(&set) {
        let sizes: Vec<usize> = (1..=parts.iter().map(|part| part.as_ref().chars().count()).max().unwrap_or(1)).collect();
        let most = sizes.partition_point(|most| near(&read(&shown, *most)));
        let most = (1..=most).rev().find(|most| fits(&read(&shown, *most))).unwrap_or(1);
        return (read(&shown, most).join(sep), true);
    }
    for i in (0..last).rev().filter(|i| !telling.contains(i)) {
        shown.push(i);
        let more = read(&shown, usize::MAX);
        if !fits(&more) {
            break;
        }
        set = more;
    }
    (set.join(sep), true)
}

fn shortened(name: &str, most: usize) -> Cow<'_, str> {
    let letters: Vec<char> = name.chars().collect();
    if letters.len() <= most {
        return name.into();
    }
    let apart =
        |at: &usize| letters.get(*at).is_none_or(|next| !crate::search::joins(at.checked_sub(1).and_then(|i| letters.get(i)).copied(), *next));
    let kept = most.saturating_sub(1);
    let start = (0..=kept.div_ceil(2)).rev().find(apart).unwrap_or(0);
    let end = (letters.len() - kept / 2..=letters.len()).find(apart).unwrap_or(letters.len());
    letters.iter().take(start).chain(&['…']).chain(letters.iter().skip(end)).copied().collect()
}

#[allow(clippy::too_many_arguments, reason = "a path is drawn as text_mid draws, from its parts and their separator")]
pub fn text_mid_front<S: AsRef<str>>(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    parts: &[S],
    sep: &str,
    ty: Type,
    color: Colour,
    width: f32,
) -> (Rect, bool) {
    let fits = |t: &str| galley(painter, t, ty, color, None).size().x <= width;
    let (shown, cut) = cut_front(parts, sep, fits);
    (text_mid(painter, x, y, &shown, ty, color, Some(width.max(0.0))), cut)
}

pub fn icon_in_tile(painter: &egui::Painter, tile: Rect, icon: &Icon, color: Colour) {
    let side = (tile.width().min(tile.height()) / 2.0).round();
    let k = side / icon.size[0].max(icon.size[1]).max(f32::EPSILON);
    let size = Vec2::new(icon.size[0], icon.size[1]) * k;
    icon_exact(painter, tile.center() - size / 2.0, icon, size.x, STROKE, color);
}

pub fn icon_mid(painter: &egui::Painter, centre: Pos2, icon: &Icon, color: Colour) {
    icon_in(painter, Rect::from_center_size(centre, Vec2::new(icon.size[0], icon.size[1])), icon, color);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    L([f32; 2], [f32; 2]),
    C([f32; 2], [f32; 2], [f32; 2], [f32; 2]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Icon {
    pub size: [f32; 2],
    pub stroke: f32,
    pub standard_size: Option<f32>,
    pub segments: &'static [Seg],
}

pub fn icon(painter: &egui::Painter, at: Pos2, icon: &Icon, width: f32, color: Colour) {
    icon_weighted(painter, at, icon, width, icon.stroke, color);
}

pub fn icon_weighted(painter: &egui::Painter, at: Pos2, icon: &Icon, width: f32, weight: f32, color: Colour) {
    let (at, width, weight) = match icon.standard_size {
        Some(side) => {
            let requested = Vec2::new(width, if icon.size[0] > 0.0 { width * icon.size[1] / icon.size[0] } else { width });
            let k = side / icon.size[0].max(icon.size[1]).max(f32::EPSILON);
            let drawn = Vec2::new(icon.size[0], icon.size[1]) * k;
            (at + requested / 2.0 - drawn / 2.0, drawn.x, STROKE)
        }
        None => (at, width, weight),
    };
    icon_exact(painter, at, icon, width, weight, color);
}

pub const STROKE: f32 = 1.2;

pub fn icon_exact(painter: &egui::Painter, at: Pos2, icon: &Icon, width: f32, weight: f32, color: Colour) {
    let scale = if icon.size[0] > 0.0 { width / icon.size[0] } else { 1.0 };
    if raster::draw(painter, at, icon, scale, weight, color.into()) {
        return;
    }
    let stroke = Stroke::new(weight, color);
    let p = |q: [f32; 2]| at + Vec2::new(q[0], q[1]) * scale;
    for seg in icon.segments {
        let (a, b) = match *seg {
            Seg::L(a, b) => {
                painter.line_segment([p(a), p(b)], stroke);
                (a, b)
            }
            Seg::C(a, c1, c2, b) => {
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke([p(a), p(c1), p(c2), p(b)], false, Color32::TRANSPARENT, stroke));
                (a, b)
            }
        };
        painter.circle_filled(p(a), weight / 2.0, color);
        painter.circle_filled(p(b), weight / 2.0, color);
    }
}

pub fn icon_in(painter: &egui::Painter, rect: Rect, icon_: &Icon, color: Colour) {
    let size = Vec2::new(icon_.size[0], icon_.size[1]);
    icon(painter, rect.center() - size / 2.0, icon_, icon_.size[0], color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(mut draw: impl FnMut(&egui::Painter)) -> Vec<Rect> {
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| draw(&ui.ctx().layer_painter(egui::LayerId::background())));
        output.textures_delta.clear();
        output.shapes.iter().map(|s| s.shape.visual_bounding_rect()).collect()
    }

    #[test]
    fn a_path_cut_around_what_tells_it_apart_keeps_that_and_its_end() {
        let letters = |t: &str| t.chars().count() as f32;
        let cut = |path: &str, telling: &[usize], wide: usize| {
            let parts: Vec<&str> = path.split('/').collect();
            let (shown, cut) = cut_around(&parts, "/", || telling.to_vec(), wide as f32, letters);
            assert!(letters(&shown) <= wide as f32 && cut == (shown != path), "{shown}, {wide} wide");
            shown
        };
        let path = "Shop/North/Services/Front/Kiosk";
        for (telling, wide, shown) in [
            (&[][..], 31, path),
            (&[], 30, "…/North/Services/Front/Kiosk"),
            (&[], 13, "…/Front/Kiosk"),
            (&[], 12, "…/Kiosk"),
            (&[1], 30, "…/North/Services/Front/Kiosk"),
            (&[1], 27, "…/North/…/Front/Kiosk"),
            (&[1], 15, "…/North/…/Kiosk"),
            (&[1], 13, "…/No…h/…/Ki…k"),
            (&[0], 20, "Shop/…/Front/Kiosk"),
            (&[0, 3], 18, "Shop/…/Front/Kiosk"),
            (&[], 5, "…/K…k"),
        ] {
            assert_eq!(cut(path, telling, wide), shown, "{telling:?}, {wide}");
        }
        assert_eq!(cut("Registration of visitors, north", &[], 11), "Regis…north");
        assert_eq!(cut("か\u{3099}か\u{3099}か\u{3099}か\u{3099}", &[], 6), "か\u{3099}…か\u{3099}");
        assert_eq!(cut_around(&["Kiosk"], "/", Vec::new, 0.0, letters), ("…".into(), true));
        assert_eq!(cut_around::<&str>(&[], "/", Vec::new, 0.0, letters), (String::new(), false));
        let joins = |t: &str| letters(t) + if t.contains('/') { 1.0 } else { 0.0 };
        assert_eq!(cut_around(&["Shop", "Kiosk"], "/", || vec![0], 10.0, joins), ("Shop/Ki…k".into(), true), "the whole row is measured");
    }

    #[test]
    fn an_icon_is_drawn_at_its_standard_size_or_as_asked_without_one() {
        assert_eq!(icons::PLUS.standard_size, Some(10.0));
        let asked = painted(|p| icon_weighted(p, Pos2::ZERO, &icons::PLUS, 18.0, 3.0, MARK));
        let standard = painted(|p| icon_exact(p, Pos2::new(4.0, 4.0), &icons::PLUS, 10.0, STROKE, MARK));
        assert_eq!(asked, standard, "ten points wide in the middle of eighteen, at the interface's weight");
        let plain = Icon { standard_size: None, ..icons::PLUS };
        let asked = painted(|p| icon_weighted(p, Pos2::ZERO, &plain, 18.0, 3.0, MARK));
        let as_given = painted(|p| icon_exact(p, Pos2::ZERO, &plain, 18.0, 3.0, MARK));
        assert_eq!(asked, as_given, "eighteen points wide at the weight asked for");
        assert_ne!(asked, standard);
    }
}
