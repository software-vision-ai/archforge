//! An effective result as the shared cards and lines (398-L2; design, "Adapter and shared renderer
//! boundary"): each element record a [`Card`], its member records its rows, each drawn relationship
//! a [`Line`], all written by the same formatter as the authored cards ([`crate::figures`]), so
//! identical values give identical rows. A record's names and type are its own; what it does not
//! hold (visibility, multiplicity, modifiers, stereotypes, parameters, a line's marks and ends) is
//! read from its first contribution's source in the store the result was resolved over.
//!
//! A [`RenderMap`] beside the descriptions names the result each card, row and line shows and
//! every source of it, never by text or [`Row::linked`]. A metatype with no card here, and a
//! relationship the package owns with an end outside (a generic member, 398-F), is a generic
//! read-only card of its metatype, name and path, listing its members as any card does, and a
//! member with no row a generic row, each with an [`UNSUPPORTED_RENDERING`] finding: nothing
//! disappears. A relationship with an end outside that
//! the package does not own is listed on the records it touches, not drawn. An unresolved type
//! reads [`TYPE_UNRESOLVED`] in the shell's words, never as no type; an absent one shows none.

use std::collections::HashMap;
use std::sync::Arc;

use archforge_diagram::figure::{Card, Line, Row, Text, Tone};
use archforge_mof::{ClassId, Obj, Store};

use super::{EffectiveResult, End, LocalKey, Record, Relationship, ResultKey, Role, SourceRef};
use crate::figures::{MAX_CARD_ROWS, OperationValues, PropertyValues, draws_line, flag, is_static, kind_keywords, line, row_text, stereotypes};
use crate::findings::{Finding, FindingStatus};
use crate::limits::{Budget, Stopped};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;
use crate::{
    ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, INTERFACE, OPERATION, PACKAGE, PRIMITIVE_TYPE, PROPERTY,
    behavioral_feature, class,
};

/// What a row says for a type no rule gives (398-E2), looked up in the shell's words.
pub const TYPE_UNRESOLVED: &str = "Type unresolved";

/// The rule of the finding about a result shown generically, as agents read it.
pub const UNSUPPORTED_RENDERING: &str = "unsupportedRendering";

/// The result a card, a row or a line shows, and every source that contributes to it, in
/// provenance order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub key: ResultKey,
    pub sources: Box<[SourceRef]>,
}

/// A card's result, and its rows' by compartment, as [`Card::compartments`] lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardMap {
    pub card: Shown,
    pub rows: Vec<Vec<Shown>>,
}

/// The results the rendered cards and lines show, each by the place of what shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderMap {
    pub cards: Vec<CardMap>,
    pub lines: Vec<Shown>,
}

/// An effective result's cards and lines, the map of what each shows, and the findings about the
/// results shown generically.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rendered {
    pub cards: Vec<Card>,
    pub lines: Vec<Line>,
    pub map: RenderMap,
    pub findings: Vec<Finding>,
}

/// Which compartment a member's row goes in, by its metatype.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Attribute,
    Operation,
    Literal,
    /// A member with no row of its own: a generic one.
    Other,
}

/// A card's kind: its eyebrow, tone and `+ n more` words, and the compartments it lists.
struct Kind {
    eyebrow: &'static str,
    tone: Tone,
    more: (&'static str, &'static str),
    lists: &'static [Slot],
}

/// The kind of an element of the metatype `class`, as the authored cards draw it; none for one
/// with no card here.
fn kind(class: ClassId) -> Option<Kind> {
    let members = ("+ {n} more member", "+ {n} more members");
    let (eyebrow, tone, more, lists): (_, _, _, &'static [Slot]) = match class {
        c if c == CLASS => ("Class", Tone::Plain, members, &[Slot::Attribute, Slot::Operation]),
        c if c == INTERFACE => ("«interface»", Tone::Plain, members, &[Slot::Attribute, Slot::Operation]),
        c if c == DATA_TYPE => ("«dataType»", Tone::Plain, members, &[Slot::Attribute, Slot::Operation]),
        c if c == ASSOCIATION_CLASS => ("Association class", Tone::Plain, members, &[Slot::Attribute, Slot::Operation]),
        c if c == ENUMERATION => ("«enumeration»", Tone::Plain, ("+ {n} more literal", "+ {n} more literals"), &[Slot::Literal]),
        c if c == PRIMITIVE_TYPE => ("«primitive»", Tone::Plain, members, &[]),
        c if c == PACKAGE => ("Package", Tone::Tabbed, ("+ {n} more element", "+ {n} more elements"), &[]),
        _ => return None,
    };
    Some(Kind { eyebrow, tone, more, lists })
}

/// Whether the result `key` is drawn as the card of its kind, not a generic one.
pub(super) fn has_kind(key: &LocalKey) -> bool {
    key.role() == Role::Element && kind(key.metatype()).is_some()
}

/// The slot of a member of the metatype `class`.
fn slot(class: ClassId) -> Slot {
    match class {
        c if c == PROPERTY => Slot::Attribute,
        c if c == OPERATION => Slot::Operation,
        c if c == ENUMERATION_LITERAL => Slot::Literal,
        _ => Slot::Other,
    }
}

/// `result`'s cards and lines, resolved over `store`, the words the rows say looked up by `said`,
/// spending from `budget` as [`Plan`] and [`Plan::render`] do; stopped when the budget is.
pub fn render(store: &Store, result: &EffectiveResult, budget: &mut Budget<'_>, said: &dyn Fn(&'static str) -> String) -> Result<Rendered, Stopped> {
    Plan::new(store, result, budget, said)?.render(budget)
}

/// What `result` renders to, decided before any card or line is built: each drawn relationship a
/// line, or a card, as an n-ary association's diamond is; so the cards and lines are counted, a
/// unit of the request's budget spent for each relationship read, before they are rendered.
pub struct Plan<'a> {
    renderer: Renderer<'a>,
    members: HashMap<&'a LocalKey, Vec<&'a Record>>,
    /// Each relationship with every end a result, with the authored element its line is drawn
    /// from; none for one drawn as a card.
    drawn: Vec<(&'a Relationship, Option<Obj>)>,
}

impl<'a> Plan<'a> {
    /// The plan of `result`, resolved over `store`, spending a unit of `budget` for each
    /// relationship it reads whether a line draws.
    pub fn new(
        store: &'a Store,
        result: &'a EffectiveResult,
        budget: &mut Budget<'_>,
        said: &'a dyn Fn(&'static str) -> String,
    ) -> Result<Plan<'a>, Stopped> {
        let mut sources: HashMap<&LocalKey, Vec<&SourceRef>> = HashMap::new();
        for c in &result.provenance.contributions {
            sources.entry(&*c.result).or_default().push(&c.source);
        }
        let mut members: HashMap<&LocalKey, Vec<&Record>> = HashMap::new();
        for m in &result.members {
            if let Some(parent) = m.key.parent() {
                members.entry(&**parent).or_default().push(m);
            }
        }
        let names = result.elements.iter().map(|e| (&*e.key, first_name(e))).collect();
        let renderer = Renderer { store, result, said, sources, names };
        let mut drawn = Vec::new();
        for relationship in result.relationships.iter().filter(|r| r.ends.iter().all(|end| matches!(end, End::Result(_)))) {
            budget.tick(1)?;
            // A line joins two ends: one with more, as a dependency of two suppliers, is a card.
            let source = renderer.source(&relationship.key).filter(|&r| relationship.ends.len() == 2 && draws_line(store, r));
            drawn.push((relationship, source));
        }
        Ok(Plan { renderer, members, drawn })
    }

    /// The cards it renders: one for each element, and for each relationship no line draws.
    pub fn cards(&self) -> usize {
        let diamonds = self.drawn.iter().filter(|(_, line)| line.is_none()).count();
        self.renderer.result.elements.len().saturating_add(diamonds)
    }

    /// The lines it renders.
    pub fn lines(&self) -> usize {
        self.drawn.iter().filter(|(_, line)| line.is_some()).count()
    }

    /// The cards and lines, a unit of `budget` spent for each card, member and line built.
    pub fn render(self, budget: &mut Budget<'_>) -> Result<Rendered, Stopped> {
        let Plan { renderer, members, drawn } = self;
        let (store, result) = (renderer.store, renderer.result);
        let mut out = Rendered::default();
        for element in &result.elements {
            let held = members.get(&*element.key).map_or(&[][..], Vec::as_slice);
            renderer.card(&element.key, (first_name(element), &element.path), held, budget, &mut out)?;
        }
        for (relationship, source) in drawn {
            match source.and_then(|r| line(store, r)) {
                Some(drawn) => {
                    budget.tick(1)?;
                    out.lines.push(drawn);
                    out.map.lines.push(renderer.shown(&relationship.key));
                }
                // An n-ary association, whose diamond is no line, or a relationship of more than
                // two ends, a generic card.
                None => {
                    let name = renderer.source(&relationship.key).map(|r| archforge_core::name_of(store, r)).unwrap_or_default();
                    renderer.card(&relationship.key, (&name, &result.header.path), &[], budget, &mut out)?;
                }
            }
        }
        Ok(out)
    }
}

/// A record's first name, empty when it has none.
fn first_name(record: &Record) -> &str {
    record.names.first().map_or("", |n| n)
}

/// A plain row of `text`.
fn plain(text: String) -> Row {
    Row { mark: None, text, linked: false, slanted: false, underlined: false }
}

/// What renders one result: the store it was resolved over, the words, each result's sources and
/// each element record's name.
struct Renderer<'a> {
    store: &'a Store,
    result: &'a EffectiveResult,
    said: &'a dyn Fn(&'static str) -> String,
    sources: HashMap<&'a LocalKey, Vec<&'a SourceRef>>,
    names: HashMap<&'a LocalKey, &'a str>,
}

impl Renderer<'_> {
    /// The result `key` and every source of it.
    fn shown(&self, key: &Arc<LocalKey>) -> Shown {
        let sources = self.sources.get(&**key).map(|all| all.iter().map(|&s| s.clone()).collect()).unwrap_or_default();
        Shown { key: ResultKey { context: self.result.header.context.clone(), local: Arc::clone(key) }, sources }
    }

    /// The authored element the values `key`'s record does not hold are read from: its first
    /// contribution's source, or its first source.
    fn source(&self, key: &LocalKey) -> Option<Obj> {
        let first = self.sources.get(key).and_then(|all| all.first()).map(|s| s.source);
        first.or_else(|| key.sources().first().copied()).and_then(|uuid| self.store.by_uuid(uuid))
    }

    /// The name of the metatype of `key`, as UML names it.
    fn metatype(&self, key: &LocalKey) -> String {
        self.store.universe().class(key.metatype()).map(|c| c.name.to_string()).unwrap_or_default()
    }

    /// The finding that `key`, at `path`, is shown generically.
    fn unsupported(&self, key: &LocalKey, path: &str, out: &mut Rendered) {
        let (subjects, paths) = (key.sources().into(), Box::new([path.into()]));
        let inspected = self.result.header.context.inspected.clone();
        out.findings.push(Finding { rule: UNSUPPORTED_RENDERING, status: FindingStatus::Diagnostic, subjects, paths, inspected });
    }

    /// The card of the result `key`, named `name` at `path`, with its `members`' rows: in the
    /// compartments its kind lists, then one of the rest when there are any; past
    /// [`MAX_CARD_ROWS`] counted. A result with no kind here is a generic read-only card, its
    /// metatype, its name and a first compartment of its path, its members listed as any other's.
    fn card(
        &self,
        key: &Arc<LocalKey>,
        (name, path): (&str, &str),
        members: &[&Record],
        budget: &mut Budget<'_>,
        out: &mut Rendered,
    ) -> Result<(), Stopped> {
        budget.tick(1)?;
        let found = kind(key.metatype()).filter(|_| key.role() == Role::Element);
        let source = self.source(key);
        let generic = found.is_none();
        let (eyebrow, kind) = match found {
            Some(kind) => {
                let keywords = kind_keywords(kind.eyebrow, &source.map(|s| stereotypes(self.store, s)).unwrap_or_default());
                (keywords.map_or_else(|| Text::said(kind.eyebrow), Text::Plain), kind)
            }
            None => {
                self.unsupported(key, path, out);
                let members = ("+ {n} more member", "+ {n} more members");
                (Text::Plain(self.metatype(key)), Kind { eyebrow: "", tone: Tone::Plain, more: members, lists: &[] })
            }
        };
        let mut lists: Vec<(Vec<Row>, Vec<Shown>)> = vec![Default::default(); kind.lists.len().saturating_add(1)];
        let (mut room, mut hidden) = (MAX_CARD_ROWS, 0usize);
        for member in members {
            budget.tick(1)?;
            let slot = slot(member.key.metatype());
            if slot == Slot::Other {
                self.unsupported(&member.key, &member.path, out);
            }
            if room == 0 {
                hidden = hidden.saturating_add(1);
                continue;
            }
            room -= 1;
            let at = kind.lists.iter().position(|s| *s == slot).unwrap_or(kind.lists.len());
            lists[at].0.push(self.row(member, slot));
            lists[at].1.push(self.shown(&member.key));
        }
        if lists.last().is_some_and(|(rows, _)| rows.is_empty()) {
            lists.pop();
        }
        if generic {
            lists.insert(0, (vec![plain(path.to_string())], vec![self.shown(key)]));
        }
        let (compartments, rows) = lists.into_iter().unzip();
        out.cards.push(Card {
            eyebrow,
            name: name.to_string(),
            compartments,
            more: kind.more,
            hidden,
            elsewhere: false,
            tone: kind.tone,
            slanted: key.metatype() == CLASS && source.is_some_and(|s| flag(self.store, s, class::IS_ABSTRACT)),
            braces: None,
            template: Vec::new(),
            owner_path: Vec::new(),
        });
        out.map.cards.push(CardMap { card: self.shown(key), rows });
        Ok(())
    }

    /// The row of the member record `member` in `slot`, its name and type its own.
    fn row(&self, member: &Record, slot: Slot) -> Row {
        let (store, source, name) = (self.store, self.source(&member.key), first_name(member).to_string());
        let marks = source.map(|s| stereotypes(store, s)).unwrap_or_default();
        let underlined = source.is_some_and(|s| is_static(store, s));
        match slot {
            Slot::Attribute => {
                let mut values = source.map(|s| PropertyValues::of(store, s)).unwrap_or_default();
                (values.name, values.type_name) = (name, self.type_name(member.ty.as_ref()));
                Row { underlined, ..plain(row_text(&marks, &values.attribute_text())) }
            }
            Slot::Operation => {
                let mut values = source.map(|s| OperationValues::of(store, s)).unwrap_or_default();
                values.name = name;
                let slanted = source.is_some_and(|s| flag(store, s, behavioral_feature::IS_ABSTRACT));
                Row { slanted, underlined, ..plain(row_text(&marks, &values.text())) }
            }
            Slot::Literal => plain(row_text(&marks, &name)),
            Slot::Other => plain(format!("{} · {name} · {}", self.metatype(&member.key), member.path)),
        }
    }

    /// What a row writes for the type `ty`: none when it is absent, [`TYPE_UNRESOLVED`] in the
    /// shell's words when no rule gives one, else its result's name or its authored element's.
    fn type_name(&self, ty: Option<&ResultType>) -> Option<String> {
        let named = match ty? {
            ResultType::Absent => return None,
            ResultType::Unresolved(_) => return Some((self.said)(TYPE_UNRESOLVED)),
            ResultType::Resolved(Target::Result(key)) => match self.names.get(&**key) {
                Some(name) => name.to_string(),
                None => self.source(key).map(|t| archforge_core::name_of(self.store, t)).unwrap_or_default(),
            },
            ResultType::Resolved(Target::Authored(uuid)) => {
                self.store.by_uuid(*uuid).map(|t| archforge_core::name_of(self.store, t)).unwrap_or_default()
            }
        };
        (!named.is_empty()).then_some(named)
    }
}
