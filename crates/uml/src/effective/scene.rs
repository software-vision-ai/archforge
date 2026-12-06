//! An effective result's temporary scene (398-M; design, "Effective result identity, caching and
//! limits"): its cards and lines ([`render`]), each card as large as an authored node of its kind,
//! [`Notation::default_size`], grown to its rows ([`Card::height`]), and placed by the pure
//! arrangement the authored diagrams use ([`arrange`]). The worker arranges it from the store it
//! resolved over, which it only reads: no authored node, waypoint or revision changes, and no
//! command runs. More cards or lines than one view draws ([`Limits::canvas_cards`],
//! [`Limits::canvas_lines`]) give no scene but their counts, [`Scene::CanvasLimit`]; the result
//! itself stays whole, its members and findings paged; the cards and lines are counted before any
//! is rendered ([`Plan`]). Planning, rendering and placing read the store only through the request's
//! [`Reader`] and spend its budget for each item they visit or build, and arranging as it visits
//! each card and line, so a cancelled request stops within [`crate::limits::CANCEL_EVERY`] units of
//! any of them, and one cancelled before the scene starts stops there ([`Budget::check`]).

use std::collections::HashMap;

use archforge_diagram::Notation;
use archforge_diagram::arrange::arrange_until;
use archforge_diagram::figure::{Card, Line, Row, Text};
use archforge_mof::Store;

use super::read::Reader;
use super::render::{CardMap, Plan, Rendered, Shown, has_kind};
use super::{EffectiveResult, End, LocalKey, sum};
use crate::findings::Finding;
use crate::limits::{Budget, Limits, Resource, Stopped};
use crate::{CLASS, UmlNotation};

/// A card's top-left and size, in diagram units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The cards and lines arranged: each card's place by its place in [`Rendered::cards`], and the
/// cards each line runs between, from its first end to its last, by its place in
/// [`Rendered::lines`]; none for a line with an end that has no card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arranged {
    pub rendered: Rendered,
    pub places: Vec<Place>,
    pub ends: Vec<Option<(usize, usize)>>,
}

/// What a view of an effective result draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Scene {
    Arranged(Arranged),
    /// More cards or lines than one view draws: how many there are.
    CanvasLimit {
        cards: usize,
        lines: usize,
    },
}

/// The scene of `result`, resolved over `store`, within `limits`' canvas caps, spending from the
/// request's `budget`, the words its rows say looked up by `said`; stopped when the budget is.
pub fn scene(
    store: &Store,
    result: &EffectiveResult,
    limits: &Limits,
    budget: &mut Budget<'_>,
    said: &dyn Fn(&'static str) -> String,
) -> Result<Scene, Stopped> {
    let units = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    budget.check()?;
    let read = &mut Reader::new(store, budget);
    let plan = Plan::new(read, result, said)?;
    let (cards, lines) = (plan.cards(), plan.lines());
    let past = |resource, n: usize| limits.check(resource, units(n)).is_err();
    if past(Resource::CanvasCards, cards) || past(Resource::CanvasLines, lines) {
        return Ok(Scene::CanvasLimit { cards, lines });
    }
    let rendered = plan.render(read)?;
    // Each table entry, line end and size below spends a unit, as the render's own do.
    let mut at: HashMap<&LocalKey, usize> = HashMap::new();
    for (i, c) in rendered.map.cards.iter().enumerate() {
        read.spend(1)?;
        at.insert(&*c.card.key.local, i);
    }
    let mut relationships: HashMap<&LocalKey, &[End]> = HashMap::new();
    for r in &result.relationships {
        read.spend(1)?;
        relationships.insert(&*r.key, &*r.ends);
    }
    let card = |end: Option<&End>| match end? {
        End::Result(key) => at.get(&**key).copied(),
        End::Outside(_) => None,
    };
    let mut ends: Vec<Option<(usize, usize)>> = Vec::with_capacity(rendered.map.lines.len());
    for line in &rendered.map.lines {
        read.spend(1)?;
        ends.push(relationships.get(&*line.key.local).and_then(|ends| card(ends.first()).zip(card(ends.last()))));
    }
    let mut sizes: Vec<(f64, f64)> = Vec::with_capacity(rendered.cards.len());
    for (card, map) in rendered.cards.iter().zip(&rendered.map.cards) {
        read.spend(1)?;
        let key = &map.card.key.local;
        let (width, height) = UmlNotation.default_size(if has_kind(key) { key.metatype() } else { CLASS });
        sizes.push((width, height.max(f64::from(card.height()))));
    }
    // Arranging spends as it goes: a cancel or the work cap stops it where it is.
    let mut stopped = Ok(());
    let places = arrange_until(&sizes, &ends.iter().flatten().copied().collect::<Vec<_>>(), |work| {
        stopped = read.spend(work);
        stopped.is_err()
    });
    stopped?;
    let places = places.unwrap_or_default();
    let places = places.into_iter().zip(&sizes).map(|((x, y), &(width, height))| Place { x, y, width, height }).collect();
    Ok(Scene::Arranged(Arranged { rendered, places, ends }))
}

impl Scene {
    /// The bytes the scene holds, for its cache's account: every card, row, line, entry of its map,
    /// finding, place and end, with their strings and the sources each entry names. The keys and
    /// commits it shares with its result are counted with the result.
    pub fn accounted_bytes(&self) -> usize {
        let Scene::Arranged(scene) = self else { return size_of::<Scene>() };
        let Rendered { cards, lines, map, findings } = &scene.rendered;
        let cards = cards.iter().map(|c| {
            let rows = c.compartments.iter().flatten().map(|r| sum(&[size_of::<Row>(), r.text.len()]));
            let compartments = c.compartments.len().saturating_mul(size_of::<Vec<Row>>());
            let braces = c.braces.as_ref().map_or(0, String::len);
            let parts = [size_of::<Card>(), text(&c.eyebrow), c.name.len(), compartments, braces, strings(&c.template), strings(&c.owner_path)];
            rows.fold(sum(&parts), usize::saturating_add)
        });
        let lines = lines.iter().map(|l| {
            let ends = l.ends.iter().map(|e| sum(&[optional(&e.text), optional(&e.role), strings(&e.qualifiers)]));
            let note = l.note.iter().flatten().map(|t| sum(&[size_of::<Text>(), text(t)]));
            ends.chain(note).fold(sum(&[size_of::<Line>(), optional(&l.keyword)]), usize::saturating_add)
        });
        // What a map entry holds beyond itself: its sources and their paths.
        let sources = |s: &Shown| s.sources.iter().map(|r| r.path.len()).fold(size_of_val(&*s.sources), usize::saturating_add);
        let shown = |s: &Shown| sum(&[size_of::<Shown>(), sources(s)]);
        let card_maps = map.cards.iter().map(|c: &CardMap| {
            let rows = c.rows.iter().flatten().map(shown);
            let lists = c.rows.len().saturating_mul(size_of::<Vec<Shown>>());
            rows.fold(sum(&[size_of::<CardMap>(), sources(&c.card), lists]), usize::saturating_add)
        });
        let line_maps = map.lines.iter().map(shown);
        let findings = findings.iter().map(|f| {
            let paths = f.paths.iter().map(|p| p.len()).fold(size_of_val(&*f.paths), usize::saturating_add);
            sum(&[size_of::<Finding>(), size_of_val(&*f.subjects), paths])
        });
        let geometry = sum(&[size_of::<Scene>(), size_of_val(&*scene.places), size_of_val(&*scene.ends)]);
        cards.chain(lines).chain(card_maps).chain(line_maps).chain(findings).fold(geometry, usize::saturating_add)
    }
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
