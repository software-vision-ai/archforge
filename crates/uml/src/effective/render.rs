//! An effective result as the shared cards and lines (398-L2; design, "Adapter and shared renderer
//! boundary"): each element record a [`Card`], its member records its rows, each drawn relationship
//! a [`Line`], all written by the same formatter as the authored cards ([`crate::figures`]), so
//! identical values give identical rows. A record's names and type are its own; what it does not
//! hold (visibility, multiplicity, modifiers, stereotypes, parameters, a line's marks, ends and
//! name) is read from its first contribution's source in the store the result was resolved over.
//!
//! A [`RenderMap`] beside the descriptions names the result each card, row and line shows and
//! every source of it, never by text or [`Row::linked`]. A metatype with no card here, and a
//! relationship the package owns with an end outside (a generic member, 398-F), is a generic
//! read-only card of its metatype, name and path, listing its members as any card does, and a
//! member with no row a generic row of its metatype, name and owner's path, each with an
//! [`UNSUPPORTED_RENDERING`] finding: nothing disappears. Their paths join their names as every
//! path the window shows does ([`PATH_SEP`]); the finding's, which agents read, by `::`. A
//! relationship with an end outside that the package does not own is listed on the records it
//! touches, not drawn. An unresolved type reads [`TYPE_UNRESOLVED`] in the shell's words, never as
//! no type; an absent one shows none.

use std::collections::HashMap;
use std::sync::Arc;

use archforge_diagram::figure::{Card, Line, PATH_SEP, Row, Text, Tone};
use archforge_mof::{ClassId, Obj, Store};

use super::built::Built;
use super::read::{Metered, Reader};
use super::{EffectiveResult, End, LocalKey, Origins, Path, Record, Relationship, ResultKey, Role, SourceRef, sum};
use crate::figures::{
    MAX_CARD_ROWS, OperationValues, PropertyValues, clip, clipped_name, clipped_stereotypes, draws_line, flag, is_static, keyword_parts, line_words,
    row_text, shared_name, shared_stereotypes,
};
use crate::findings::{Finding, FindingStatus};
use crate::limits::{Budget, Limits, Stopped};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;
use crate::{
    ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, INTERFACE, OPERATION, PACKAGE, PRIMITIVE_TYPE, PROPERTY,
    behavioral_feature, class, operation,
};

/// What a row says for a type no rule gives (398-E2), looked up in the shell's words.
pub const TYPE_UNRESOLVED: &str = "Type unresolved";

/// The rule of the finding about a result shown generically, as agents read it.
pub const UNSUPPORTED_RENDERING: &str = "unsupportedRendering";

/// The most sources of one map entry summed before their bytes are held ([`Built::room`]).
const SOURCES_HELD: usize = 256;

/// The result a card, a row or a line shows, every source that contributes to it, in provenance
/// order, and where it comes from, as its record says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub key: ResultKey,
    pub sources: Box<[SourceRef]>,
    pub origins: Origins,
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
    pub lines: Vec<NamedLine>,
    pub map: RenderMap,
    pub findings: Vec<Finding>,
}

/// A drawn relationship's line, as the authored line of its source is described, its keywords and
/// its ends' qualifiers among it, and the name it writes at its middle, which an authored line takes
/// from its diagram's name label; none when it has none. `kind` is the keyword its kind generates,
/// first among its keywords: a package import's `«import»`, or `«access»` when private, and a
/// merge's `«merge»`; none for a line of any other kind.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedLine {
    pub line: Line,
    pub name: Option<String>,
    pub kind: Option<&'static str>,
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
pub fn has_kind(key: &LocalKey) -> bool {
    key.role() == Role::Element && kind(key.metatype()).is_some()
}

/// Whether the member result `key` is the row of its kind, not a generic one, which ends with the
/// path of what owns it.
pub fn has_row(key: &LocalKey) -> bool {
    slot(key.metatype()) != Slot::Other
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
/// spending from `budget` as [`Plan`] and [`Plan::render`] do, within the design's canvas bytes;
/// stopped when the budget is or they are passed.
pub fn render(store: &Store, result: &EffectiveResult, budget: &mut Budget<'_>, said: &dyn Fn(&'static str) -> String) -> Result<Rendered, Stopped> {
    let built = &mut Built::new(Reader::new(store, budget), &Limits::DESIGN);
    Plan::new(built, result, said)?.render(built)
}

/// Each result's sources, in provenance order.
type Sources<'a> = HashMap<&'a LocalKey, Vec<&'a SourceRef>>;

/// What `result` renders to, decided before any card or line is built: each drawn relationship a
/// line, or a card, as an n-ary association's diamond is; so the cards and lines are counted before
/// they are rendered. Planning and rendering read the store only through a [`Reader`], spending a
/// unit for each entry and relationship they visit, and build only through a [`Built`], which
/// spends for each card, row, line, map entry and finding by its size, so every pass is metered.
pub struct Plan<'a> {
    result: &'a EffectiveResult,
    said: &'a dyn Fn(&'static str) -> String,
    sources: Sources<'a>,
    /// Each relationship with every end a result, with the authored element its line is drawn
    /// from; none for one drawn as a card.
    drawn: Vec<(&'a Relationship, Option<Obj>)>,
}

impl<'a> Plan<'a> {
    /// The plan of `result`, read through `read`: a unit for each contribution, for each
    /// relationship and each of its ends, and for each read of a relationship's source; a request
    /// cancelled already stops before any ([`Budget::check`]).
    pub fn new(built: &mut Built<'_, '_, '_>, result: &'a EffectiveResult, said: &'a dyn Fn(&'static str) -> String) -> Result<Plan<'a>, Stopped> {
        let read = built.read();
        read.check()?;
        let mut sources: Sources<'a> = HashMap::new();
        for c in &result.provenance.contributions {
            read.spend(1)?;
            sources.entry(&*c.result).or_default().push(&c.source);
        }
        let mut drawn = Vec::new();
        for relationship in &result.relationships {
            // A unit for it, then one for each end as it is looked at.
            read.spend(1)?;
            let mut whole = true;
            for end in &*relationship.ends {
                read.spend(1)?;
                whole &= matches!(end, End::Result(_));
            }
            if !whole {
                continue;
            }
            // A line joins two ends: one with more, as a dependency of two suppliers, is a card.
            let source = if relationship.ends.len() == 2 { source(read, &sources, &relationship.key)? } else { None };
            let line = match source {
                Some(r) if read.values(r, |m, s| draws_line(m, s))? => Some(r),
                _ => None,
            };
            drawn.push((relationship, line));
        }
        Ok(Plan { result, said, sources, drawn })
    }

    /// The cards it renders: one for each element, and for each relationship no line draws.
    pub fn cards(&self) -> usize {
        let diamonds = self.drawn.iter().filter(|(_, line)| line.is_none()).count();
        self.result.elements.len().saturating_add(diamonds)
    }

    /// The lines it renders.
    pub fn lines(&self) -> usize {
        self.drawn.iter().filter(|(_, line)| line.is_some()).count()
    }

    /// The cards and lines, built through `built`: a unit for each member and element entered in the
    /// tables only a render needs and for each source read, and each card, row, line and finding
    /// charged as it is built.
    pub fn render(self, built: &mut Built<'_, '_, '_>) -> Result<Rendered, Stopped> {
        let Plan { result, said, sources, drawn } = self;
        let read = built.read();
        let mut members: HashMap<&LocalKey, Vec<&Record>> = HashMap::new();
        for m in &result.members {
            read.spend(1)?;
            if let Some(parent) = m.key.parent() {
                members.entry(&**parent).or_default().push(m);
            }
        }
        let mut names = HashMap::new();
        for e in &result.elements {
            read.spend(1)?;
            names.insert(&*e.key, first_name(e));
        }
        let renderer = Renderer { result, said, sources, names };
        let mut out = Rendered::default();
        for element in &result.elements {
            let held = members.get(&*element.key).map_or(&[][..], Vec::as_slice);
            renderer.card(built, (&element.key, element.origins), (first_name(element), &element.path), held, &mut out)?;
        }
        for (relationship, source) in drawn {
            let words = match source {
                Some(r) => built.read().values(r, |m, s| line_words(m, s).map(|words| (words, shared_name(m, s))))?,
                None => None,
            };
            match words {
                Some((words, name)) => {
                    // Its keyword, roles and name, which no cut bounds, are paid for before they are copied.
                    let kind = words.kind;
                    let line = words.written(|parts| built.text(parts))?;
                    let name = name.filter(|n| !n.is_empty()).map(|n| built.text(&[&n])).transpose()?;
                    let line = NamedLine { line, name, kind };
                    let shown = renderer.shown(built, &relationship.key, relationship.origins)?;
                    built.line(&line, &shown)?;
                    out.lines.push(line);
                    out.map.lines.push(shown);
                }
                // An n-ary association, whose diamond is no line, or a relationship of more than
                // two ends, a generic card.
                None => {
                    let named = renderer.source(built.read(), &relationship.key)?;
                    let name = values(built.read(), named, |m, s| shared_name(m, s))?.unwrap_or_default();
                    renderer.card(built, (&relationship.key, relationship.origins), (&name, &result.header.path), &[], &mut out)?;
                }
            }
        }
        Ok(out)
    }
}

/// The authored element the values `key`'s record does not hold are read from: its first
/// contribution's source, or its first source; a unit when there is one.
fn source(read: &mut Reader<'_, '_, '_>, sources: &Sources<'_>, key: &LocalKey) -> Result<Option<Obj>, Stopped> {
    let first = sources.get(key).and_then(|all| all.first()).map(|s| s.source);
    match first.or_else(|| key.sources().first().copied()) {
        Some(uuid) => read.by_uuid(uuid),
        None => Ok(None),
    }
}

/// What `of` reads of `source`, a unit; its default, for nothing, when there is no source.
fn values<'c, T: Default>(read: &mut Reader<'_, '_, 'c>, source: Option<Obj>, of: impl FnOnce(&Metered<'_, '_, 'c>, Obj) -> T) -> Result<T, Stopped> {
    source.map_or_else(|| Ok(T::default()), |s| read.values(s, of))
}

/// A record's first name, empty when it has none.
fn first_name(record: &Record) -> &str {
    record.names.first().map_or("", |n| n)
}

/// A plain row of `text`, whose copy was paid for, or is cut to a row's length.
fn plain(text: String) -> Row {
    Row { mark: None, text, linked: false, slanted: false, underlined: false }
}

/// What renders one result: the words, each result's sources and each element record's name. It
/// holds no store: it reads one through the [`Reader`] each of its passes is given.
struct Renderer<'a> {
    result: &'a EffectiveResult,
    said: &'a dyn Fn(&'static str) -> String,
    sources: Sources<'a>,
    names: HashMap<&'a LocalKey, &'a str>,
}

impl Renderer<'_> {
    /// The result `key` and every source of it, their paths paid for before they are copied
    /// ([`Built::room`]), [`SOURCES_HELD`] at a time, so a long list meets the cap as it is summed,
    /// with its record's `origins`.
    fn shown(&self, built: &mut Built<'_, '_, '_>, key: &Arc<LocalKey>, origins: Origins) -> Result<Shown, Stopped> {
        let all = self.sources.get(&**key).map_or(&[][..], Vec::as_slice);
        let bytes = |held: &[&SourceRef]| held.iter().map(|s| size_of::<SourceRef>().saturating_add(s.path.bytes())).fold(0, usize::saturating_add);
        let mut batches = all.chunks(SOURCES_HELD);
        built.room(bytes(batches.next().unwrap_or_default()))?;
        for batch in batches {
            built.room(bytes(batch))?;
        }
        let sources = all.iter().map(|&s| s.clone()).collect();
        Ok(Shown { key: ResultKey { context: self.result.header.context.clone(), local: Arc::clone(key) }, sources, origins })
    }

    /// The authored element the values `key`'s record does not hold are read from ([`source`]).
    fn source(&self, read: &mut Reader<'_, '_, '_>, key: &LocalKey) -> Result<Option<Obj>, Stopped> {
        source(read, &self.sources, key)
    }

    /// The finding that `key`, at `path`, is shown generically, charged as it is built.
    fn unsupported(&self, built: &mut Built<'_, '_, '_>, key: &LocalKey, path: &Path, out: &mut Rendered) -> Result<(), Stopped> {
        // Its subjects and its path are copied only once the canvas has room for both.
        built.room(sum(&[size_of_val(key.sources()), path.bytes()]))?;
        let (subjects, paths) = (key.sources().into(), Box::new([path.to_string().into()]));
        let inspected = self.result.header.context.inspected.clone();
        let finding = Finding { rule: UNSUPPORTED_RENDERING, status: FindingStatus::Diagnostic, subjects, paths, inspected };
        built.finding(&finding)?;
        out.findings.push(finding);
        Ok(())
    }

    /// The card of the result `key`, of `origins`, named `name` at `path`, with its `members`'
    /// rows: in the compartments its kind lists, then one of the rest when there are any; past
    /// [`MAX_CARD_ROWS`] counted. A result with no kind here is a generic read-only card, its
    /// metatype, its name and a first compartment of its path, its members listed as any other's.
    fn card(
        &self,
        built: &mut Built<'_, '_, '_>,
        (key, origins): (&Arc<LocalKey>, Origins),
        (name, path): (&str, &Path),
        members: &[&Record],
        out: &mut Rendered,
    ) -> Result<(), Stopped> {
        let found = kind(key.metatype()).filter(|_| key.role() == Role::Element);
        let source = self.source(built.read(), key)?;
        let a_class = key.metatype() == CLASS;
        let generic = found.is_none();
        // A generic card's eyebrow is its metaclass: its stereotypes are not read for it. A card's
        // shows them whole: their names are held as the store holds them until they are paid for.
        let (marks, slanted) = values(built.read(), source, |m, s| {
            let marks = if generic { Vec::new() } else { shared_stereotypes(m, s) };
            (marks, a_class && flag(m, s, class::IS_ABSTRACT))
        })?;
        // A kind's eyebrow that names stereotypes is copied with the card's name, after its rows,
        // so what it holds of the canvas is held for the card ([`Built::room`]).
        let (eyebrow, kind) = match found {
            Some(kind) => (None, kind),
            None => {
                self.unsupported(built, key, path, out)?;
                let members = ("+ {n} more member", "+ {n} more members");
                let eyebrow = Text::Plain(built.read().metaclass_name(key.metatype()));
                (Some(eyebrow), Kind { eyebrow: "", tone: Tone::Plain, more: members, lists: &[] })
            }
        };
        let mut lists: Vec<(Vec<Row>, Vec<Shown>)> = vec![Default::default(); kind.lists.len().saturating_add(1)];
        let (mut room, mut hidden) = (MAX_CARD_ROWS, 0usize);
        for member in members {
            let slot = slot(member.key.metatype());
            if slot == Slot::Other {
                self.unsupported(built, &member.key, &member.path, out)?;
            }
            if room == 0 {
                // Counted, not built: its unit is for visiting it.
                built.read().spend(1)?;
                hidden = hidden.saturating_add(1);
                continue;
            }
            room -= 1;
            let at = kind.lists.iter().position(|s| *s == slot).unwrap_or(kind.lists.len());
            let (row, shown) = (self.row(built, member, slot)?, self.shown(built, &member.key, member.origins)?);
            built.row(&row, &shown)?;
            lists[at].0.push(row);
            lists[at].1.push(shown);
        }
        if lists.last().is_some_and(|(rows, _)| rows.is_empty()) {
            lists.pop();
        }
        if generic {
            let path: Vec<&str> = path.joined(PATH_SEP).collect();
            let (row, shown) = (plain(built.text(&path)?), self.shown(built, key, origins)?);
            built.row(&row, &shown)?;
            lists.insert(0, (vec![row], vec![shown]));
        }
        let (compartments, rows) = lists.into_iter().unzip();
        let eyebrow = match (eyebrow, keyword_parts(kind.eyebrow, &marks)) {
            (Some(eyebrow), _) => eyebrow,
            (None, Some(parts)) => Text::Plain(built.text(&parts)?),
            (None, None) => Text::said(kind.eyebrow),
        };
        let card = Card {
            eyebrow,
            name: built.text(&[name])?,
            compartments,
            more: kind.more,
            hidden,
            elsewhere: false,
            tone: kind.tone,
            slanted,
            braces: None,
            template: Vec::new(),
            owner_path: Vec::new(),
        };
        let map = CardMap { card: self.shown(built, key, origins)?, rows };
        built.card(&card, &map)?;
        out.cards.push(card);
        out.map.cards.push(map);
        Ok(())
    }

    /// The row of the member record `member` in `slot`, its name and type its own, each [`clip`]ped
    /// where the row is cut, as its stereotypes' names, its default and the names in its braces
    /// are, and no more of a list read than fills the row, so what a row reads is bounded by what
    /// it shows; its authored name and type, which the row does not show, are not read. A generic
    /// row, which is not cut, is paid for before it is copied ([`Built::text`]).
    fn row(&self, built: &mut Built<'_, '_, '_>, member: &Record, slot: Slot) -> Result<Row, Stopped> {
        let name = first_name(member);
        if slot == Slot::Other {
            let metaclass = built.read().metaclass_name(member.key.metatype());
            let parts: Vec<&str> = [&*metaclass, " · ", name, " · "].into_iter().chain(member.path.joined(PATH_SEP)).collect();
            return Ok(plain(built.text(&parts)?));
        }
        let read = built.read();
        let (source, name) = (self.source(read, &member.key)?, clip(name));
        Ok(match slot {
            Slot::Attribute => {
                let type_name = self.type_name(read, member.ty.as_ref())?;
                let (marks, underlined, mut values) =
                    values(read, source, |m, s| (clipped_stereotypes(m, s), is_static(m, s), PropertyValues::modifiers(m, s)))?;
                (values.name, values.type_name) = (name, type_name);
                Row { underlined, ..plain(row_text(&marks, &values.attribute_text())) }
            }
            Slot::Operation => {
                // Its parameters are paid for, a unit each, before any is read.
                let params = match source {
                    Some(s) => read.held(s, operation::OWNED_PARAMETER)?,
                    None => Vec::new(),
                };
                let (marks, underlined, slanted, mut values) = values(read, source, |m, s| {
                    let values = OperationValues::with(m, s, &params);
                    (clipped_stereotypes(m, s), is_static(m, s), flag(m, s, behavioral_feature::IS_ABSTRACT), values)
                })?;
                values.name = name;
                Row { slanted, underlined, ..plain(row_text(&marks, &values.text())) }
            }
            // A generic row was written above.
            Slot::Literal | Slot::Other => plain(row_text(&values(read, source, |m, s| clipped_stereotypes(m, s))?, &name)),
        })
    }

    /// What a row writes for the type `ty`: none when it is absent, [`TYPE_UNRESOLVED`] in the
    /// shell's words when no rule gives one, else its result's name or its authored element's,
    /// [`clip`]ped as it is read.
    fn type_name(&self, read: &mut Reader<'_, '_, '_>, ty: Option<&ResultType>) -> Result<Option<String>, Stopped> {
        let named = match ty {
            None | Some(ResultType::Absent) => return Ok(None),
            Some(ResultType::Unresolved(_)) => return Ok(Some((self.said)(TYPE_UNRESOLVED))),
            Some(ResultType::Resolved(Target::Result(key))) => match self.names.get(&**key) {
                Some(name) => clip(name),
                None => {
                    let authored = self.source(read, key)?;
                    values(read, authored, |m, s| clipped_name(m, s))?
                }
            },
            Some(ResultType::Resolved(Target::Authored(uuid))) => {
                let authored = read.by_uuid(*uuid)?;
                values(read, authored, |m, s| clipped_name(m, s))?
            }
        };
        Ok((!named.is_empty()).then_some(named))
    }
}
