use archforge_diagram::figure::{Card, CardTitle, Row, Text, TitleClassifier};

use super::read::Reader;
use super::render::{CardMap, NamedLine, Shown};
use super::sum;
use crate::findings::{Finding, Site};
use crate::limits::{LimitReached, Limits, Resource, Stopped};

pub const KIB: usize = 1024;

#[derive(Debug)]
pub struct Built<'s, 'b, 'c> {
    read: Reader<'s, 'b, 'c>,
    bytes: usize,
    held: usize,
    cap: u64,
}

impl<'s, 'b, 'c> Built<'s, 'b, 'c> {
    pub fn new(read: Reader<'s, 'b, 'c>, limits: &Limits) -> Built<'s, 'b, 'c> {
        Built { read, bytes: 0, held: 0, cap: limits.canvas_bytes }
    }

    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(super) fn read(&mut self) -> &mut Reader<'s, 'b, 'c> {
        &mut self.read
    }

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

    pub(super) fn room(&mut self, bytes: usize) -> Result<(), Stopped> {
        let held = self.held.saturating_add(bytes);
        let attempted = u64::try_from(self.bytes.saturating_add(held)).unwrap_or(u64::MAX);
        if attempted > self.cap {
            return Err(Stopped::Limit(LimitReached { resource: Resource::CanvasBytes, attempted, cap: self.cap }));
        }
        self.held = held;
        self.read.spend((bytes / KIB).saturating_add(1))
    }

    pub(super) fn text(&mut self, parts: &[&str]) -> Result<String, Stopped> {
        self.room(parts.iter().map(|p| p.len()).fold(0, usize::saturating_add))?;
        Ok(parts.concat())
    }

    pub(super) fn row(&mut self, row: &Row, shown: &Shown) -> Result<(), Stopped> {
        self.item(sum(&[row_bytes(row), shown_bytes(shown)]))
    }

    pub(super) fn card(&mut self, card: &Card, map: &CardMap) -> Result<(), Stopped> {
        self.item(sum(&[card_bytes(card), card_map_bytes(map)]))
    }

    pub(super) fn line(&mut self, line: &NamedLine, shown: &Shown) -> Result<(), Stopped> {
        self.item(sum(&[line_bytes(line), shown_bytes(shown)]))
    }

    pub(super) fn finding(&mut self, finding: &Finding) -> Result<(), Stopped> {
        self.item(finding_bytes(finding))
    }

    pub(super) fn geometry(&mut self, bytes: usize) -> Result<(), Stopped> {
        self.item(bytes)
    }
}

pub(super) fn row_bytes(row: &Row) -> usize {
    sum(&[size_of::<Row>(), row.text.len()])
}

pub(super) fn shown_bytes(shown: &Shown) -> usize {
    sum(&[size_of::<Shown>(), sources(shown)])
}

pub(super) fn card_bytes(c: &Card) -> usize {
    let compartments = c.compartments.len().saturating_mul(size_of::<Vec<Row>>());
    let braces = c.braces.as_ref().map_or(0, String::len);
    sum(&[size_of::<Card>(), text(&c.eyebrow), title(&c.title), compartments, braces, strings(&c.template), strings(&c.owner_path)])
}

fn title(title: &CardTitle) -> usize {
    match title {
        CardTitle::Named(name) => name.len(),
        CardTitle::Instance { name, classifiers, value } => classifiers
            .iter()
            .map(|c| sum(&[size_of::<TitleClassifier>(), c.name.len()]))
            .fold(sum(&[name.len(), value.as_ref().map_or(0, String::len)]), usize::saturating_add),
    }
}

pub(super) fn card_map_bytes(c: &CardMap) -> usize {
    sum(&[size_of::<CardMap>(), sources(&c.card), c.rows.len().saturating_mul(size_of::<Vec<Shown>>())])
}

pub(super) fn line_bytes(NamedLine { line: l, name, .. }: &NamedLine) -> usize {
    let ends = l.ends.iter().map(|e| sum(&[optional(&e.text), optional(&e.role), strings(&e.qualifiers)]));
    let note = l.note.iter().flatten().map(|t| sum(&[size_of::<Text>(), text(t)]));
    let titled = l.title.as_ref().map_or(0, title);
    ends.chain(note).chain([titled]).fold(sum(&[size_of::<NamedLine>(), optional(&l.keyword), optional(name)]), usize::saturating_add)
}

pub(super) fn finding_bytes(f: &Finding) -> usize {
    let paths = f.paths.iter().map(Site::bytes).fold(size_of_val(&*f.paths), usize::saturating_add);
    sum(&[size_of::<Finding>(), size_of_val(&*f.subjects), paths])
}

fn sources(s: &Shown) -> usize {
    s.sources.iter().map(|r| r.path.bytes()).fold(size_of_val(&*s.sources), usize::saturating_add)
}

fn text(text: &Text) -> usize {
    match text {
        Text::Plain(s) => s.len(),
        Text::Said(_, args) => args.iter().map(|(_, v)| sum(&[size_of::<(&str, String)>(), v.len()])).fold(0, usize::saturating_add),
    }
}

fn strings(all: &[String]) -> usize {
    all.iter().map(|s| sum(&[size_of::<String>(), s.len()])).fold(0, usize::saturating_add)
}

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

    #[test]
    fn a_titles_bytes_are_those_of_every_name_it_holds() {
        let classifiers = ["Person", "Employee"].map(|name| TitleClassifier { name: name.into(), slanted: false }).to_vec();
        let instance = CardTitle::Instance { name: "jim".into(), classifiers, value: None };
        assert_eq!(title(&instance), "jimPersonEmployee".len() + 2 * size_of::<TitleClassifier>());
        assert_eq!(title(&instance.with_value(Some("42".into()))), "jimPersonEmployee42".len() + 2 * size_of::<TitleClassifier>());
        assert_eq!(title(&CardTitle::Named("Order".into())), "Order".len());
    }
}
