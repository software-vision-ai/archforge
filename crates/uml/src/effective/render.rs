use std::collections::HashMap;
use std::sync::Arc;

use archforge_diagram::figure::{Card, CardTitle, Line, PATH_SEP, Row, Text, Tone};
use archforge_mof::{ClassId, Obj, Store};

use super::built::Built;
use super::read::{Metered, Reader};
use super::{EffectiveResult, End, LocalKey, Origins, Path, Record, Relationship, ResultKey, Role, SourceRef, sum};
use crate::figures::{
    LineKind, MAX_CARD_ROWS, OperationValues, PropertyValues, clip, clipped_name, clipped_stereotypes, draws_line, flag, is_static, keyword_parts,
    line_words, row_text, shared_name, shared_stereotypes,
};
use crate::findings::{Finding, FindingStatus};
use crate::limits::{Budget, Limits, Stopped};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;
use crate::{
    ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, INTERFACE, OPERATION, PACKAGE, PRIMITIVE_TYPE, PROPERTY,
    behavioral_feature, class, operation,
};

pub const TYPE_UNRESOLVED: &str = "Type unresolved";

pub const UNSUPPORTED_RENDERING: &str = "unsupportedRendering";

const SOURCES_HELD: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub key: ResultKey,
    pub sources: Box<[SourceRef]>,
    pub origins: Origins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardMap {
    pub card: Shown,
    pub rows: Vec<Vec<Shown>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderMap {
    pub cards: Vec<CardMap>,
    pub lines: Vec<Shown>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rendered {
    pub cards: Vec<Card>,
    pub lines: Vec<NamedLine>,
    pub map: RenderMap,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedLine {
    pub line: Line,
    pub name: Option<String>,
    pub kind: LineKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Attribute,
    Operation,
    Literal,
    Other,
}

struct Kind {
    eyebrow: &'static str,
    tone: Tone,
    more: (&'static str, &'static str),
    lists: &'static [Slot],
}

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

pub fn has_kind(key: &LocalKey) -> bool {
    key.role() == Role::Element && kind(key.metatype()).is_some()
}

pub fn has_row(key: &LocalKey) -> bool {
    slot(key.metatype()) != Slot::Other
}

fn slot(class: ClassId) -> Slot {
    match class {
        c if c == PROPERTY => Slot::Attribute,
        c if c == OPERATION => Slot::Operation,
        c if c == ENUMERATION_LITERAL => Slot::Literal,
        _ => Slot::Other,
    }
}

pub fn render(store: &Store, result: &EffectiveResult, budget: &mut Budget<'_>, said: &dyn Fn(&'static str) -> String) -> Result<Rendered, Stopped> {
    let built = &mut Built::new(Reader::new(store, budget), &Limits::DESIGN);
    Plan::new(built, result, said)?.render(built)
}

type Sources<'a> = HashMap<&'a LocalKey, Vec<&'a SourceRef>>;

pub struct Plan<'a> {
    result: &'a EffectiveResult,
    said: &'a dyn Fn(&'static str) -> String,
    sources: Sources<'a>,
    drawn: Vec<(&'a Relationship, Option<Obj>)>,
}

impl<'a> Plan<'a> {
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
            read.spend(1)?;
            let mut whole = true;
            for end in &*relationship.ends {
                read.spend(1)?;
                whole &= matches!(end, End::Result(_));
            }
            if !whole {
                continue;
            }
            let source = if relationship.ends.len() == 2 { source(read, &sources, &relationship.key)? } else { None };
            let line = match source {
                Some(r) if read.values(r, |m, s| draws_line(m, s))? => Some(r),
                _ => None,
            };
            drawn.push((relationship, line));
        }
        Ok(Plan { result, said, sources, drawn })
    }

    pub fn cards(&self) -> usize {
        let diamonds = self.drawn.iter().filter(|(_, line)| line.is_none()).count();
        self.result.elements.len().saturating_add(diamonds)
    }

    pub fn lines(&self) -> usize {
        self.drawn.iter().filter(|(_, line)| line.is_some()).count()
    }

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
                    let kind = words.kind;
                    let line = words.written(|parts| built.text(parts))?;
                    let name = name.filter(|n| !n.is_empty()).map(|n| built.text(&[&n])).transpose()?;
                    let line = NamedLine { line, name, kind };
                    let shown = renderer.shown(built, &relationship.key, relationship.origins)?;
                    built.line(&line, &shown)?;
                    out.lines.push(line);
                    out.map.lines.push(shown);
                }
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

fn source(read: &mut Reader<'_, '_, '_>, sources: &Sources<'_>, key: &LocalKey) -> Result<Option<Obj>, Stopped> {
    let first = sources.get(key).and_then(|all| all.first()).map(|s| s.source);
    match first.or_else(|| key.sources().first().copied()) {
        Some(uuid) => read.by_uuid(uuid),
        None => Ok(None),
    }
}

fn values<'c, T: Default>(read: &mut Reader<'_, '_, 'c>, source: Option<Obj>, of: impl FnOnce(&Metered<'_, '_, 'c>, Obj) -> T) -> Result<T, Stopped> {
    source.map_or_else(|| Ok(T::default()), |s| read.values(s, of))
}

fn first_name(record: &Record) -> &str {
    record.names.first().map_or("", |n| n)
}

struct Renderer<'a> {
    result: &'a EffectiveResult,
    said: &'a dyn Fn(&'static str) -> String,
    sources: Sources<'a>,
    names: HashMap<&'a LocalKey, &'a str>,
}

impl Renderer<'_> {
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

    fn source(&self, read: &mut Reader<'_, '_, '_>, key: &LocalKey) -> Result<Option<Obj>, Stopped> {
        source(read, &self.sources, key)
    }

    fn unsupported(&self, built: &mut Built<'_, '_, '_>, key: &LocalKey, path: &Path, out: &mut Rendered) -> Result<(), Stopped> {
        built.room(sum(&[size_of_val(key.sources()), path.bytes()]))?;
        let (subjects, paths) = (key.sources().into(), Box::new([path.clone().into()]));
        let inspected = self.result.header.context.inspected.clone();
        let finding = Finding { rule: UNSUPPORTED_RENDERING, status: FindingStatus::Diagnostic, subjects, paths, inspected };
        built.finding(&finding)?;
        out.findings.push(finding);
        Ok(())
    }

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
        let (marks, slanted) = values(built.read(), source, |m, s| {
            let marks = if generic { Vec::new() } else { shared_stereotypes(m, s) };
            (marks, a_class && flag(m, s, class::IS_ABSTRACT))
        })?;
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
            let (row, shown) = (Row::plain(built.text(&path)?), self.shown(built, key, origins)?);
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
            title: CardTitle::Named(built.text(&[name])?),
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

    fn row(&self, built: &mut Built<'_, '_, '_>, member: &Record, slot: Slot) -> Result<Row, Stopped> {
        let name = first_name(member);
        if slot == Slot::Other {
            let metaclass = built.read().metaclass_name(member.key.metatype());
            let parts: Vec<&str> = [&*metaclass, " · ", name, " · "].into_iter().chain(member.path.joined(PATH_SEP)).collect();
            return Ok(Row::plain(built.text(&parts)?));
        }
        let read = built.read();
        let (source, name) = (self.source(read, &member.key)?, clip(name));
        Ok(match slot {
            Slot::Attribute => {
                let type_name = self.type_name(read, member.ty.as_ref())?;
                let (marks, underlined, mut values) =
                    values(read, source, |m, s| (clipped_stereotypes(m, s), is_static(m, s), PropertyValues::modifiers(m, s)))?;
                (values.name, values.type_name) = (name, type_name);
                Row { underlined, ..Row::plain(row_text(&marks, &values.attribute_text())) }
            }
            Slot::Operation => {
                let params = match source {
                    Some(s) => read.held(s, operation::OWNED_PARAMETER)?,
                    None => Vec::new(),
                };
                let (marks, underlined, slanted, mut values) = values(read, source, |m, s| {
                    let values = OperationValues::with(m, s, &params);
                    (clipped_stereotypes(m, s), is_static(m, s), flag(m, s, behavioral_feature::IS_ABSTRACT), values)
                })?;
                values.name = name;
                Row { slanted, underlined, ..Row::plain(row_text(&marks, &values.text())) }
            }
            Slot::Literal | Slot::Other => Row::plain(row_text(&values(read, source, |m, s| clipped_stereotypes(m, s))?, &name)),
        })
    }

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
