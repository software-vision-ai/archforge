//! What the renderer and the scene build, metered by its size (398-M): every card, row, line, map
//! entry, finding, place and line end goes through a [`Built`] as it is built, which spends a unit
//! of the request's budget for it and one more for each whole KiB it holds, and adds its bytes to
//! the scene's running total, refused past [`Limits::canvas_bytes`] as it grows. A string a card or
//! a line shows whole enters it only through `Built::text`, which checks and pays for it from
//! its parts' lengths before it copies them; what a row shows is cut, and is read only as far as it
//! shows. The bytes are counted here once, by the same functions [`super::scene::Scene::accounted_bytes`] sums, so the
//! running total and the account cannot drift.

use archforge_diagram::figure::{Card, CardTitle, Row, Text, TitleClassifier};

use super::read::Reader;
use super::render::{CardMap, NamedLine, Shown};
use super::sum;
use crate::findings::{Finding, Site};
use crate::limits::{LimitReached, Limits, Resource, Stopped};

/// The bytes one more unit of work is spent for, past an item's own unit.
pub const KIB: usize = 1024;

/// The request's [`Reader`], with the bytes of what has been built over it so far, out of the
/// canvas byte cap.
#[derive(Debug)]
pub struct Built<'s, 'b, 'c> {
    read: Reader<'s, 'b, 'c>,
    bytes: usize,
    /// The bytes copied since the last item was charged, held against the cap for the next one.
    held: usize,
    cap: u64,
}

impl<'s, 'b, 'c> Built<'s, 'b, 'c> {
    /// Nothing built yet over `read`, out of `limits`' canvas bytes.
    pub fn new(read: Reader<'s, 'b, 'c>, limits: &Limits) -> Built<'s, 'b, 'c> {
        Built { read, bytes: 0, held: 0, cap: limits.canvas_bytes }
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
    /// the running total: refused as [`Resource::CanvasBytes`] when that would pass its cap. The
    /// copies held for it ([`Built::room`]) are among its bytes, so their hold ends.
    fn item(&mut self, bytes: usize) -> Result<(), Stopped> {
        self.read.spend((bytes / KIB).saturating_add(1))?;
        let total = self.bytes.saturating_add(bytes);
        let attempted = u64::try_from(total).unwrap_or(u64::MAX);
        if attempted > self.cap {
            return Err(Stopped::Limit(LimitReached { resource: Resource::CanvasBytes, attempted, cap: self.cap }));
        }
        (self.bytes, self.held) = (total, 0);
        Ok(())
    }

    /// Checks that `bytes` about to be copied fit in what is left of the canvas bytes, refused as
    /// [`Resource::CanvasBytes`] when the bytes built, those copied for the next item already and
    /// they would pass the cap, then holds them and spends a unit for copying them and one for
    /// each whole KiB: checked, held and paid before the copy. What is copied is the next item's,
    /// built before anything else is: they join the running total with it.
    pub(super) fn room(&mut self, bytes: usize) -> Result<(), Stopped> {
        let held = self.held.saturating_add(bytes);
        let attempted = u64::try_from(self.bytes.saturating_add(held)).unwrap_or(u64::MAX);
        if attempted > self.cap {
            return Err(Stopped::Limit(LimitReached { resource: Resource::CanvasBytes, attempted, cap: self.cap }));
        }
        self.held = held;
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
    pub(super) fn line(&mut self, line: &NamedLine, shown: &Shown) -> Result<(), Stopped> {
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
    sum(&[size_of::<Card>(), text(&c.eyebrow), title(&c.title), compartments, braces, strings(&c.template), strings(&c.owner_path)])
}

/// The bytes a card's title holds beyond itself.
fn title(title: &CardTitle) -> usize {
    match title {
        CardTitle::Named(name) => name.len(),
        CardTitle::Instance { name, classifiers, value } => classifiers
            .iter()
            .map(|c| sum(&[size_of::<TitleClassifier>(), c.name.len()]))
            .fold(sum(&[name.len(), value.as_ref().map_or(0, String::len)]), usize::saturating_add),
    }
}

/// A card's map entry's bytes but its rows': itself, the card's sources and its rows' lists.
pub(super) fn card_map_bytes(c: &CardMap) -> usize {
    sum(&[size_of::<CardMap>(), sources(&c.card), c.rows.len().saturating_mul(size_of::<Vec<Shown>>())])
}

/// A line's bytes: itself, its keyword, its name, its title, its ends' strings and its note.
pub(super) fn line_bytes(NamedLine { line: l, name, .. }: &NamedLine) -> usize {
    let ends = l.ends.iter().map(|e| sum(&[optional(&e.text), optional(&e.role), strings(&e.qualifiers)]));
    let note = l.note.iter().flatten().map(|t| sum(&[size_of::<Text>(), text(t)]));
    let titled = l.title.as_ref().map_or(0, title);
    ends.chain(note).chain([titled]).fold(sum(&[size_of::<NamedLine>(), optional(&l.keyword), optional(name)]), usize::saturating_add)
}

/// A finding's bytes: itself, its subjects and its paths.
pub(super) fn finding_bytes(f: &Finding) -> usize {
    let paths = f.paths.iter().map(Site::bytes).fold(size_of_val(&*f.paths), usize::saturating_add);
    sum(&[size_of::<Finding>(), size_of_val(&*f.subjects), paths])
}

/// What a map entry holds beyond itself: its sources and their paths.
fn sources(s: &Shown) -> usize {
    s.sources.iter().map(|r| r.path.bytes()).fold(size_of_val(&*s.sources), usize::saturating_add)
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

#[cfg(test)]
mod tests {
    use archforge_mof::{CompositeSlabs, Store, Uuid};

    use super::*;
    use crate::limits::Budget;

    fn store() -> Store {
        let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), crate::metamodel().unwrap()]).unwrap();
        let slabs = CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .and_then(|s| s.with(crate::INDEX, Box::new(crate::UmlSlabs::default())))
            .and_then(archforge_diagram::with_slabs)
            .unwrap();
        Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
    }

    /// Two strings copied for one item, as a line's two roles are, are held against the canvas
    /// bytes together: each fits alone, but the second is refused before it is copied when both
    /// would pass the cap; once an item is charged, what was held for it is its own.
    #[test]
    fn the_copies_for_one_item_are_held_against_the_cap_together() {
        let (st, mut budget) = (store(), Budget::new());
        let mut built = Built::new(Reader::new(&st, &mut budget), &Limits { canvas_bytes: 150, ..Limits::DESIGN });
        assert_eq!(built.room(100), Ok(()));
        match built.room(100) {
            Err(Stopped::Limit(limit)) => assert_eq!((limit.resource, limit.attempted, limit.cap), (Resource::CanvasBytes, 200, 150)),
            other => panic!("{other:?}"),
        }
        assert_eq!(built.geometry(40), Ok(()));
        assert_eq!((built.bytes(), built.room(100)), (40, Ok(())), "the item took its copies: 40 built and 100 held fit");
    }

    /// An instance's title holds its name, its classifiers' names and their entries in the list,
    /// and its value.
    #[test]
    fn a_titles_bytes_are_those_of_every_name_it_holds() {
        let classifiers = ["Person", "Employee"].map(|name| TitleClassifier { name: name.into(), slanted: false }).to_vec();
        let instance = CardTitle::Instance { name: "jim".into(), classifiers, value: None };
        assert_eq!(title(&instance), "jimPersonEmployee".len() + 2 * size_of::<TitleClassifier>());
        assert_eq!(title(&instance.with_value(Some("42".into()))), "jimPersonEmployee42".len() + 2 * size_of::<TitleClassifier>());
        assert_eq!(title(&CardTitle::Named("Order".into())), "Order".len());
    }
}
