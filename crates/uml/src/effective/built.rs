//! What the renderer and the scene build, metered by its size (398-M): every card, row, line, map
//! entry, finding, place and line end goes through a [`Built`] as it is built, which spends a unit
//! of the request's budget for it and one more for each whole KiB it holds, and adds its bytes to
//! the scene's running total, refused past [`Limits::canvas_bytes`] as it grows. A string a card or
//! a line shows whole enters it only through [`Built::text`], which checks and pays for it from
//! its parts' lengths before it copies them; what a row shows is cut, and is read only as far as it
//! shows. The bytes are counted here once, by the same functions [`super::scene::Scene::accounted_bytes`] sums, so the
//! running total and the account cannot drift.

use archforge_diagram::figure::{Card, Line, Row, Text};

use super::read::Reader;
use super::render::{CardMap, Shown};
use super::sum;
use crate::findings::Finding;
use crate::limits::{LimitReached, Limits, Resource, Stopped};

/// The bytes one more unit of work is spent for, past an item's own unit.
pub const KIB: usize = 1024;

/// The request's [`Reader`], with the bytes of what has been built over it so far, out of the
/// canvas byte cap.
#[derive(Debug)]
pub struct Built<'s, 'b, 'c> {
    read: Reader<'s, 'b, 'c>,
    bytes: usize,
    cap: u64,
}

impl<'s, 'b, 'c> Built<'s, 'b, 'c> {
    /// Nothing built yet over `read`, out of `limits`' canvas bytes.
    pub fn new(read: Reader<'s, 'b, 'c>, limits: &Limits) -> Built<'s, 'b, 'c> {
        Built { read, bytes: 0, cap: limits.canvas_bytes }
    }

    /// The bytes built so far.
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    /// The reader the build reads the store through and spends from.
    pub(super) fn read(&mut self) -> &mut Reader<'s, 'b, 'c> {
        &mut self.read
    }

    /// Spends a unit for an item of `bytes`, and one for each whole KiB of them, then adds them to
    /// the running total: refused as [`Resource::CanvasBytes`] when that would pass its cap.
    fn item(&mut self, bytes: usize) -> Result<(), Stopped> {
        self.read.spend((bytes / KIB).saturating_add(1))?;
        let total = self.bytes.saturating_add(bytes);
        let attempted = u64::try_from(total).unwrap_or(u64::MAX);
        if attempted > self.cap {
            return Err(Stopped::Limit(LimitReached { resource: Resource::CanvasBytes, attempted, cap: self.cap }));
        }
        self.bytes = total;
        Ok(())
    }

    /// Checks that `bytes` about to be copied fit in what is left of the canvas bytes, refused as
    /// [`Resource::CanvasBytes`] when the bytes built and they would pass the cap, then spends a
    /// unit for copying them and one for each whole KiB: checked and paid before the copy. They
    /// join the running total with what holds them, when it is built.
    pub(super) fn room(&mut self, bytes: usize) -> Result<(), Stopped> {
        let attempted = u64::try_from(self.bytes.saturating_add(bytes)).unwrap_or(u64::MAX);
        if attempted > self.cap {
            return Err(Stopped::Limit(LimitReached { resource: Resource::CanvasBytes, attempted, cap: self.cap }));
        }
        self.read.spend((bytes / KIB).saturating_add(1))
    }

    /// `parts` written as one string, paid for from their lengths before any is copied ([`room`]):
    /// how a string of the model, or of the result, a card or a line shows whole enters it, so
    /// none is copied before the canvas has room for it.
    ///
    /// [`room`]: Built::room
    pub(super) fn text(&mut self, parts: &[&str]) -> Result<String, Stopped> {
        self.room(parts.iter().map(|p| p.len()).fold(0, usize::saturating_add))?;
        Ok(parts.concat())
    }

    /// A card's row and its map entry.
    pub(super) fn row(&mut self, row: &Row, shown: &Shown) -> Result<(), Stopped> {
        self.item(sum(&[row_bytes(row), shown_bytes(shown)]))
    }

    /// A card and its map entry, their rows charged as each was built.
    pub(super) fn card(&mut self, card: &Card, map: &CardMap) -> Result<(), Stopped> {
        self.item(sum(&[card_bytes(card), card_map_bytes(map)]))
    }

    /// A line and its map entry.
    pub(super) fn line(&mut self, line: &Line, shown: &Shown) -> Result<(), Stopped> {
        self.item(sum(&[line_bytes(line), shown_bytes(shown)]))
    }

    /// A finding about a result shown generically.
    pub(super) fn finding(&mut self, finding: &Finding) -> Result<(), Stopped> {
        self.item(finding_bytes(finding))
    }

    /// A value of the scene's own of `bytes`: a place, a line's ends, the scene itself.
    pub(super) fn geometry(&mut self, bytes: usize) -> Result<(), Stopped> {
        self.item(bytes)
    }
}

/// A row's bytes: itself and its text.
pub(super) fn row_bytes(row: &Row) -> usize {
    sum(&[size_of::<Row>(), row.text.len()])
}

/// A map entry's bytes: itself and its sources.
pub(super) fn shown_bytes(shown: &Shown) -> usize {
    sum(&[size_of::<Shown>(), sources(shown)])
}

/// A card's bytes but its rows': itself, its strings and its compartments' lists.
pub(super) fn card_bytes(c: &Card) -> usize {
    let compartments = c.compartments.len().saturating_mul(size_of::<Vec<Row>>());
    let braces = c.braces.as_ref().map_or(0, String::len);
    sum(&[size_of::<Card>(), text(&c.eyebrow), c.name.len(), compartments, braces, strings(&c.template), strings(&c.owner_path)])
}

/// A card's map entry's bytes but its rows': itself, the card's sources and its rows' lists.
pub(super) fn card_map_bytes(c: &CardMap) -> usize {
    sum(&[size_of::<CardMap>(), sources(&c.card), c.rows.len().saturating_mul(size_of::<Vec<Shown>>())])
}

/// A line's bytes: itself, its keyword, its ends' strings and its note.
pub(super) fn line_bytes(l: &Line) -> usize {
    let ends = l.ends.iter().map(|e| sum(&[optional(&e.text), optional(&e.role), strings(&e.qualifiers)]));
    let note = l.note.iter().flatten().map(|t| sum(&[size_of::<Text>(), text(t)]));
    ends.chain(note).fold(sum(&[size_of::<Line>(), optional(&l.keyword)]), usize::saturating_add)
}

/// A finding's bytes: itself, its subjects and its paths.
pub(super) fn finding_bytes(f: &Finding) -> usize {
    let paths = f.paths.iter().map(|p| p.len()).fold(size_of_val(&*f.paths), usize::saturating_add);
    sum(&[size_of::<Finding>(), size_of_val(&*f.subjects), paths])
}

/// What a map entry holds beyond itself: its sources and their paths.
fn sources(s: &Shown) -> usize {
    s.sources.iter().map(|r| r.path.len()).fold(size_of_val(&*s.sources), usize::saturating_add)
}

/// The bytes of a text's own strings.
fn text(text: &Text) -> usize {
    match text {
        Text::Plain(s) => s.len(),
        Text::Said(_, args) => args.iter().map(|(_, v)| sum(&[size_of::<(&str, String)>(), v.len()])).fold(0, usize::saturating_add),
    }
}

/// The bytes of a list of strings.
fn strings(all: &[String]) -> usize {
    all.iter().map(|s| sum(&[size_of::<String>(), s.len()])).fold(0, usize::saturating_add)
}

/// The bytes of a string there may be none of.
fn optional(s: &Option<String>) -> usize {
    s.as_ref().map_or(0, String::len)
}
