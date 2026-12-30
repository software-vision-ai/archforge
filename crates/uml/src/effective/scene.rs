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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arranged {
    pub rendered: Rendered,
    pub places: Vec<Place>,
    pub ends: Vec<Option<(usize, usize)>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scene {
    Arranged(Arranged),
    CanvasLimit { resource: Resource, cards: usize, lines: usize, bytes: u64 },
}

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

fn arranged(built: &mut Built<'_, '_, '_>, plan: Plan<'_>, result: &EffectiveResult) -> Result<Arranged, Stopped> {
    let rendered = plan.render(built)?;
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
    let mut sizes: Vec<(f64, f64)> = Vec::with_capacity(rendered.cards.len());
    for (card, map) in rendered.cards.iter().zip(&rendered.map.cards) {
        built.geometry(size_of::<Place>())?;
        let key = &map.card.key.local;
        let (width, height) = UmlNotation.default_size(if has_kind(key) { key.metatype() } else { CLASS });
        sizes.push((width, height.max(f64::from(card.height()))));
    }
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
