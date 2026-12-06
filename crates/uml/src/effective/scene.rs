//! An effective result's temporary scene (398-M; design, "Effective result identity, caching and
//! limits"): its cards and lines ([`render`]), each card as large as an authored node of its kind,
//! [`Notation::default_size`], grown to its rows ([`Card::height`]), and placed by the pure
//! arrangement the authored diagrams use ([`arrange`]). The worker arranges it from the store it
//! resolved over, which it only reads: no authored node, waypoint or revision changes, and no
//! command runs. More cards or lines than one view draws ([`Limits::canvas_cards`],
//! [`Limits::canvas_lines`]) give no scene but their counts, [`Scene::CanvasLimit`]; the result
//! itself stays whole, its members and findings paged.

use std::collections::HashMap;

use archforge_diagram::Notation;
use archforge_diagram::arrange::arrange;
#[cfg(doc)]
use archforge_diagram::figure::Card;
use archforge_mof::Store;

use super::render::{Rendered, has_kind, render};
use super::{EffectiveResult, End, LocalKey};
use crate::limits::{Limits, Resource};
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

/// The scene of `result`, resolved over `store`, within `limits`' canvas caps, the words its rows
/// say looked up by `said`.
pub fn scene(store: &Store, result: &EffectiveResult, limits: &Limits, said: &dyn Fn(&'static str) -> String) -> Scene {
    let rendered = render(store, result, said);
    let (cards, lines) = (rendered.cards.len(), rendered.lines.len());
    let past = |resource, n: usize| limits.check(resource, u64::try_from(n).unwrap_or(u64::MAX)).is_err();
    if past(Resource::CanvasCards, cards) || past(Resource::CanvasLines, lines) {
        return Scene::CanvasLimit { cards, lines };
    }
    let at: HashMap<&LocalKey, usize> = rendered.map.cards.iter().enumerate().map(|(i, c)| (&*c.card.key.local, i)).collect();
    let relationships: HashMap<&LocalKey, &[End]> = result.relationships.iter().map(|r| (&*r.key, &*r.ends)).collect();
    let card = |end: Option<&End>| match end? {
        End::Result(key) => at.get(&**key).copied(),
        End::Outside(_) => None,
    };
    let ends: Vec<Option<(usize, usize)>> = rendered
        .map
        .lines
        .iter()
        .map(|line| relationships.get(&*line.key.local).and_then(|ends| card(ends.first()).zip(card(ends.last()))))
        .collect();
    let sizes: Vec<(f64, f64)> = rendered
        .cards
        .iter()
        .zip(&rendered.map.cards)
        .map(|(card, map)| {
            let key = &map.card.key.local;
            let (width, height) = UmlNotation.default_size(if has_kind(key) { key.metatype() } else { CLASS });
            (width, height.max(f64::from(card.height())))
        })
        .collect();
    let places = arrange(&sizes, &ends.iter().flatten().copied().collect::<Vec<_>>());
    let places = places.into_iter().zip(&sizes).map(|((x, y), &(width, height))| Place { x, y, width, height }).collect();
    Scene::Arranged(Arranged { rendered, places, ends })
}
