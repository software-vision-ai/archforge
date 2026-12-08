//! An effective result's temporary scene (398-M; design, "Effective result identity, caching and
//! limits"): its cards and lines ([`render`](super::render)), each card as large as an authored
//! node of its kind, [`Notation::default_size`], grown to its rows
//! ([`Card::height`](archforge_diagram::figure::Card::height)), and placed by the pure arrangement
//! the authored diagrams use ([`arrange`](archforge_diagram::arrange)). The worker arranges it from
//! the store it resolved over, which it only reads: no authored node, waypoint or revision
//! changes, and no command runs. More cards or lines than one view draws ([`Limits::canvas_cards`],
//! [`Limits::canvas_lines`]) give no scene but their counts, [`Scene::CanvasLimit`], counted before
//! any is rendered ([`Plan`]); more bytes ([`Limits::canvas_bytes`]) give it as soon as what is
//! built passes them. The result itself stays whole, its members and findings paged. Planning,
//! rendering and placing read the store only through the request's [`Reader`], and build only
//! through a [`Built`], which spends its budget for each item by its size and keeps the bytes
//! built, and arranging spends as it visits each card and line, so a cancelled request stops within
//! [`crate::limits::CANCEL_EVERY`] units of any of them, and one cancelled before the scene starts
//! stops there (`Budget::check`, in [`Plan::new`]).

use std::collections::HashMap;

use archforge_diagram::Notation;
use archforge_diagram::arrange::arrange_until;
use archforge_mof::Store;

use super::built::{Built, card_bytes, card_map_bytes, finding_bytes, line_bytes, row_bytes, shown_bytes};
use super::read::Reader;
use super::render::{Plan, Rendered, has_kind};
use super::{EffectiveResult, End, LocalKey, sum};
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
    /// More cards, lines or bytes than one view draws, or more work or time than the request has
    /// left to draw it ([`Resource::Deadline`]): the cap passed, how many cards and lines there are (none before they are counted),
    /// and the bytes built when it was passed. The result stays whole and is still given.
    CanvasLimit {
        resource: Resource,
        cards: usize,
        lines: usize,
        bytes: u64,
    },
}

/// The scene of `result`, resolved over `store`, within `limits`' canvas caps, spending from the
/// request's `budget`, the words its rows say looked up by `said`. A cap reached while it is drawn,
/// the work's and the time the budget was given among them, is no scene but
/// [`Scene::CanvasLimit`], so the result it draws is kept; only a cancel stops the request.
pub fn scene(
    store: &Store,
    result: &EffectiveResult,
    limits: &Limits,
    budget: &mut Budget<'_>,
    said: &dyn Fn(&'static str) -> String,
) -> Result<Scene, Stopped> {
    let built = &mut Built::new(Reader::new(store, budget), limits);
    let mut counted = (0, 0);
    let drawn = drawn(built, result, limits, said, &mut counted);
    match drawn {
        Err(Stopped::Limit(limit)) => {
            let ((cards, lines), bytes) = (counted, u64::try_from(built.bytes()).unwrap_or(u64::MAX));
            let bytes = if limit.resource == Resource::CanvasBytes { limit.attempted } else { bytes };
            Ok(Scene::CanvasLimit { resource: limit.resource, cards, lines, bytes })
        }
        drawn => drawn,
    }
}

/// The scene of `result` built through `built`, its cards and lines put in `counted` once planned;
/// a canvas count past its cap stops it there.
fn drawn(
    built: &mut Built<'_, '_, '_>,
    result: &EffectiveResult,
    limits: &Limits,
    said: &dyn Fn(&'static str) -> String,
    counted: &mut (usize, usize),
) -> Result<Scene, Stopped> {
    let plan = Plan::new(built, result, said)?;
    *counted = (plan.cards(), plan.lines());
    let (cards, lines) = *counted;
    let past = |resource, n: usize| limits.check(resource, u64::try_from(n).unwrap_or(u64::MAX));
    past(Resource::CanvasCards, cards)?;
    past(Resource::CanvasLines, lines)?;
    arranged(built, plan, result).map(Scene::Arranged)
}

/// `plan` rendered and arranged through `built`, each place, line end and the scene itself charged
/// as it is built, the scene last.
fn arranged(built: &mut Built<'_, '_, '_>, plan: Plan<'_>, result: &EffectiveResult) -> Result<Arranged, Stopped> {
    let rendered = plan.render(built)?;
    // Each table entry below spends a unit, as the render's own do.
    let mut at: HashMap<&LocalKey, usize> = HashMap::new();
    for (i, c) in rendered.map.cards.iter().enumerate() {
        built.read().spend(1)?;
        at.insert(&*c.card.key.local, i);
    }
    let mut relationships: HashMap<&LocalKey, &[End]> = HashMap::new();
    for r in &result.relationships {
        built.read().spend(1)?;
        relationships.insert(&*r.key, &*r.ends);
    }
    let card = |end: Option<&End>| match end? {
        End::Result(key) => at.get(&**key).copied(),
        End::Outside(_) => None,
    };
    let mut ends: Vec<Option<(usize, usize)>> = Vec::with_capacity(rendered.map.lines.len());
    for line in &rendered.map.lines {
        built.geometry(size_of::<Option<(usize, usize)>>())?;
        ends.push(relationships.get(&*line.key.local).and_then(|ends| card(ends.first()).zip(card(ends.last()))));
    }
    // Each size becomes the card's place: it is charged as the place it is.
    let mut sizes: Vec<(f64, f64)> = Vec::with_capacity(rendered.cards.len());
    for (card, map) in rendered.cards.iter().zip(&rendered.map.cards) {
        built.geometry(size_of::<Place>())?;
        let key = &map.card.key.local;
        let (width, height) = UmlNotation.default_size(if has_kind(key) { key.metatype() } else { CLASS });
        sizes.push((width, height.max(f64::from(card.height()))));
    }
    // Arranging spends as it goes, from a cancel read where it starts: a cancel or the work cap
    // stops it where it is.
    built.read().check()?;
    let mut stopped = Ok(());
    let places = arrange_until(&sizes, &ends.iter().flatten().copied().collect::<Vec<_>>(), || {
        stopped = built.read().spend(1);
        stopped.is_err()
    });
    stopped?;
    let places = places.unwrap_or_default();
    let places = places.into_iter().zip(&sizes).map(|((x, y), &(width, height))| Place { x, y, width, height }).collect();
    built.geometry(size_of::<Scene>())?;
    Ok(Arranged { rendered, places, ends })
}

impl Scene {
    /// The bytes the scene holds, for its cache's account: every card, row, line, entry of its map,
    /// finding, place and end, with their strings and the sources each entry names, counted as
    /// [`Built`] counted them while they were built. The keys and commits it shares with its result
    /// are counted with the result.
    pub fn accounted_bytes(&self) -> usize {
        let Scene::Arranged(scene) = self else { return size_of::<Scene>() };
        let Rendered { cards, lines, map, findings } = &scene.rendered;
        let rows = cards.iter().zip(&map.cards).flat_map(|(c, m)| c.compartments.iter().flatten().zip(m.rows.iter().flatten()));
        let rows = rows.map(|(row, shown)| sum(&[row_bytes(row), shown_bytes(shown)]));
        let cards = cards.iter().zip(&map.cards).map(|(c, m)| sum(&[card_bytes(c), card_map_bytes(m)]));
        let lines = lines.iter().zip(&map.lines).map(|(l, shown)| sum(&[line_bytes(l), shown_bytes(shown)]));
        let findings = findings.iter().map(finding_bytes);
        let geometry = sum(&[size_of::<Scene>(), size_of_val(&*scene.places), size_of_val(&*scene.ends)]);
        rows.chain(cards).chain(lines).chain(findings).fold(geometry, usize::saturating_add)
    }
}
