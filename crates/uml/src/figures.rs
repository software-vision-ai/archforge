use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::sync::Arc;

use archforge_diagram::figure::{CARD_INSET, Card, CardTitle, End, EndMark, Lead, Line, Row, STICK_NAME_LINE, Text, Tone, stick_name_lines};
use archforge_diagram::rules::MAX_SIZE;
use archforge_mof::{Obj, Store, Value};

use crate::{
    ACTOR, ACTOR_SIZE, ASSOCIATION, ASSOCIATION_CLASS, AggregationKind, CLASS, COMPONENT, DATA_TYPE, DEPENDENCY, ENUMERATION, GENERALIZATION,
    INSTANCE_SPECIFICATION, INTERFACE, INTERFACE_REALIZATION, OBJECT_MIN_WIDTH, OBJECT_SPARE, PACKAGE_IMPORT, PACKAGE_MERGE, PRIMITIVE_TYPE,
    ParameterDirectionKind, TEMPLATE_BINDING, VisibilityKind, association, behavioral_feature, class, classifier, dependency, generalization,
    interface_realization, literal_integer, literal_unlimited_natural, multiplicity_element, named_element, operation, package_import, package_merge,
    parameter, property, typed_element,
};

pub const MAX_PARAMETERS: usize = 8;
pub(crate) const MAX_ROW: usize = 200;
pub const MAX_CARD_ROWS: usize = 500;

fn capped(items: Vec<Obj>, room: &mut usize, hidden: &mut usize, row: impl Fn(Obj) -> Row) -> Vec<Row> {
    let shown = items.len().min(*room);
    *hidden = hidden.saturating_add(items.len().saturating_sub(shown));
    *room = room.saturating_sub(shown);
    items.into_iter().take(shown).map(row).collect()
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

fn cut(text: String) -> String {
    if text.chars().count() <= MAX_ROW { text } else { text.chars().take(MAX_ROW - 1).chain(['…']).collect() }
}

pub fn clip(part: &str) -> String {
    part.chars().take(MAX_ROW.saturating_add(1)).collect()
}

pub fn shared_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<Arc<str>> {
    let prop = store.universe().info(store.class_of(o).ok()?).and_then(|i| i.name_prop)?;
    match store.get(o, prop).ok()? {
        Value::Str(name) => Some(name),
        _ => None,
    }
}

pub fn clipped_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> String {
    shared_name(store, o).map(|n| clip(&n)).unwrap_or_default()
}

fn list<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

pub(crate) fn flag<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> bool {
    store.get(o, prop).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn is_abstract<S: crate::reads::Reads + ?Sized>(store: &S, c: Obj) -> bool {
    flag(store, c, class::IS_ABSTRACT) || flag(store, c, classifier::IS_ABSTRACT)
}

pub fn is_static<S: crate::reads::Reads + ?Sized>(store: &S, feature: Obj) -> bool {
    flag(store, feature, crate::feature::IS_STATIC)
}

pub fn visibility_mark(v: VisibilityKind) -> &'static str {
    match v {
        VisibilityKind::Public => "+",
        VisibilityKind::Private => "-",
        VisibilityKind::Protected => "#",
        VisibilityKind::Package => "~",
    }
}

pub(crate) fn visibility_kind<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<VisibilityKind> {
    match store.get(o, named_element::VISIBILITY).ok()? {
        Value::Enum(i) => VisibilityKind::from_index(i),
        _ => None,
    }
}

pub fn visibility(store: &Store, o: Obj) -> Option<&'static str> {
    visibility_kind(store, o).map(visibility_mark)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub lower: Option<i64>,
    pub upper: Option<Option<u64>>,
}

pub fn multiplicity<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> String {
    multiplicity_text(bounds(store, o))
}

pub fn bounds<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Bounds {
    let lower = one(store, o, multiplicity_element::LOWER_VALUE).and_then(|v| match store.get(v, literal_integer::VALUE).ok()? {
        Value::Int(n) => Some(n),
        _ => None,
    });
    let upper = one(store, o, multiplicity_element::UPPER_VALUE).and_then(|v| match store.get(v, literal_unlimited_natural::VALUE).ok()? {
        Value::Unlimited(None) => Some(None),
        Value::Unlimited(Some(n)) => Some(Some(n)),
        _ => None,
    });
    Bounds { lower, upper }
}

pub fn multiplicity_text(Bounds { lower, upper }: Bounds) -> String {
    if lower.is_none() && upper.is_none() {
        return String::new();
    }
    let lower = lower.unwrap_or(1);
    let upper = match upper {
        Some(None) => "*".to_string(),
        Some(Some(n)) => n.to_string(),
        None => "1".to_string(),
    };
    if lower == 0 && upper == "*" {
        "*".into()
    } else if lower.to_string() == upper {
        upper
    } else {
        format!("{lower}..{upper}")
    }
}

pub(crate) fn type_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<String> {
    one(store, o, typed_element::TYPE).map(|t| clipped_name(store, t)).filter(|n| !n.is_empty())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PropertyValues {
    pub visibility: Option<VisibilityKind>,
    pub derived: bool,
    pub name: String,
    pub type_name: Option<String>,
    pub bounds: Bounds,
    pub default: Option<String>,
    pub braces: Vec<String>,
}

impl PropertyValues {
    pub fn of(store: &Store, p: Obj) -> Self {
        Self { name: name(store, p), type_name: type_name(store, p), ..Self::modifiers(store, p) }
    }

    pub fn modifiers<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj) -> Self {
        let shown = MAX_ROW.saturating_add(1);
        Self {
            visibility: visibility_kind(store, p),
            derived: crate::modifiers::is_derived(store, p),
            bounds: bounds(store, p),
            default: crate::modifiers::default_within(store, p, shown),
            braces: crate::modifiers::braces_within(store, p, shown),
            ..Self::default()
        }
    }

    pub fn attribute_text(&self) -> String {
        let mut text = self.visibility.map(|v| format!("{} ", visibility_mark(v))).unwrap_or_default();
        if self.derived {
            text.push_str("/ ");
        }
        text.push_str(&self.name);
        if let Some(ty) = &self.type_name {
            text.push_str(&format!(" : {ty}"));
        }
        let m = multiplicity_text(self.bounds);
        if !m.is_empty() && m != "1" {
            text.push_str(&format!(" [{m}]"));
        }
        text.push_str(&modifier_text(self.default.as_deref(), &self.braces));
        cut(text)
    }

    pub fn end_role(&self) -> String {
        if self.derived { cut(format!("/{}", self.name)) } else { self.name.clone() }
    }

    pub fn end_text(&self) -> String {
        cut(format!("{}{}", multiplicity_text(self.bounds), modifier_text(self.default.as_deref(), &self.braces)).trim_start().to_string())
    }
}

pub fn modifier_text(default: Option<&str>, braces: &[String]) -> String {
    let mut text = default.map(|d| format!(" = {d}")).unwrap_or_default();
    if !braces.is_empty() {
        text.push_str(&format!(" {{{}}}", braces.join(", ")));
    }
    text
}

pub fn attribute_text(store: &Store, a: Obj) -> String {
    PropertyValues::of(store, a).attribute_text()
}

pub fn end_role(store: &Store, end: Obj) -> String {
    PropertyValues { derived: crate::modifiers::is_derived(store, end), name: name(store, end), ..PropertyValues::default() }.end_role()
}

pub fn end_text(store: &Store, end: Obj) -> String {
    let (default, braces) = (crate::modifiers::default_shown(store, end), crate::modifiers::braces(store, end));
    PropertyValues { bounds: bounds(store, end), default, braces, ..PropertyValues::default() }.end_text()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OperationValues {
    pub visibility: Option<VisibilityKind>,
    pub name: String,
    pub inputs: Vec<(String, Option<String>)>,
    pub returns: Option<String>,
    pub leaf: bool,
}

impl OperationValues {
    pub fn of(store: &Store, op: Obj) -> Self {
        Self::with(store, op, &list(store, op, operation::OWNED_PARAMETER))
    }

    pub fn with<S: crate::reads::Reads + ?Sized>(store: &S, op: Obj, params: &[Obj]) -> Self {
        let direction = |p: Obj| match store.get(p, parameter::DIRECTION).ok() {
            Some(Value::Enum(i)) => ParameterDirectionKind::from_index(i),
            _ => None,
        };
        let type_name = |p: Obj| type_name(store, p);
        let inputs = params
            .iter()
            .filter(|p| direction(**p) != Some(ParameterDirectionKind::Return))
            .take(MAX_PARAMETERS.saturating_add(1))
            .map(|p| (clipped_name(store, *p), type_name(*p)))
            .collect();
        let returns = params.iter().find(|p| direction(**p) == Some(ParameterDirectionKind::Return)).and_then(|p| type_name(*p));
        let (visibility, leaf) = (visibility_kind(store, op), crate::relations::is_leaf(store, op));
        Self { visibility, name: clipped_name(store, op), inputs, returns, leaf }
    }

    pub fn text(&self) -> String {
        let mut inputs: Vec<String> = self
            .inputs
            .iter()
            .take(MAX_PARAMETERS)
            .map(|(name, ty)| match ty {
                Some(ty) => format!("{name} : {ty}"),
                None => name.clone(),
            })
            .collect();
        if self.inputs.len() > MAX_PARAMETERS {
            inputs.push("…".into());
        }
        let mut text = self.visibility.map(|v| format!("{} ", visibility_mark(v))).unwrap_or_default();
        text.push_str(&format!("{}({})", self.name, inputs.join(", ")));
        if let Some(ty) = &self.returns {
            text.push_str(&format!(" : {ty}"));
        }
        if self.leaf {
            text.push_str(" {leaf}");
        }
        cut(text)
    }
}

pub fn operation_text(store: &Store, op: Obj) -> String {
    OperationValues::of(store, op).text()
}

pub fn card(store: &Store, c: Obj, diagram: Obj) -> Option<Card> {
    card_on(store, c, diagram, true)
}

pub fn is_boundary(store: &Store, element: Obj, diagram: Obj) -> bool {
    boundary_word(store, element).is_some() && crate::contexts::is_use_case_diagram(store, diagram)
}

pub(crate) fn boundary_word(store: &Store, element: Obj) -> Option<&'static str> {
    match store.class_of(element).ok()? {
        c if c == CLASS => Some("«class»"),
        c if c == COMPONENT => Some("«component»"),
        _ => None,
    }
}

pub fn card_on(store: &Store, c: Obj, diagram: Obj, row_lines: bool) -> Option<Card> {
    if let Some(word) = boundary_word(store, c).filter(|_| crate::contexts::is_use_case_diagram(store, diagram)) {
        return Some(figure_card(store, c, word, Tone::Boundary));
    }
    let (here, away, is_class) = match store.class_of(c).ok()? {
        k if k == crate::PACKAGE => return Some(package_card(store, c)),
        k if k == ACTOR => return Some(figure_card(store, c, "Actor", Tone::Stick)),
        k if k == crate::USE_CASE => return Some(figure_card(store, c, "Use case", Tone::Ellipse)),
        k if k == crate::STEREOTYPE => return Some(stereotype_card(store, c)),
        k if k == CLASS && crate::profiles::is_metaclass(store, c) => return Some(metaclass_card(store, c)),
        k if k == ENUMERATION => return Some(enumeration_card(store, c, diagram)),
        k if k == PRIMITIVE_TYPE => return Some(primitive_type_card(store, c, diagram)),
        k if k == CLASS => ("Class", "Class · {package}", true),
        k if k == INTERFACE => ("«interface»", "«interface» · {package}", false),
        k if k == DATA_TYPE => ("«dataType»", "«dataType» · {package}", false),
        k if k == ASSOCIATION_CLASS => ("Association class", "Association class · {package}", false),
        k if k == INSTANCE_SPECIFICATION && crate::links::is_nary(store, c) => return Some(link_diamond(store, c, diagram)),
        k if k == INSTANCE_SPECIFICATION => return crate::objects::is_object(store, c).then(|| object_card(store, c, diagram, row_lines)),
        k if k == crate::CONSTRAINT => return Some(constraint_card(store, c, diagram)),
        k if k == ASSOCIATION => {
            return crate::nary::is_nary(store, c).then(|| diamond_card(store, c, "N-ary association", CardTitle::Named(name(store, c))));
        }
        _ => return None,
    };
    let elsewhere = elsewhere(store, c, diagram);
    let eyebrow = eyebrow(store, c, here, away, elsewhere);
    let row = |text, member, slanted| Row { slanted, underlined: is_static(store, member), ..Row::plain(text) };
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    let attributes = capped(crate::members::attributes(store, c), &mut room, &mut hidden, |a| row(member_text(store, a), a, false));
    let operations = capped(crate::members::operations(store, c), &mut room, &mut hidden, |op| {
        row(member_text(store, op), op, flag(store, op, behavioral_feature::IS_ABSTRACT))
    });
    let mut compartments = vec![attributes, operations];
    compartments.extend(value_compartments(store, c, diagram, &mut room, &mut hidden));
    Some(Card {
        eyebrow,
        title: CardTitle::Named(card_name(store, c, diagram)),
        compartments,
        more: ("+ {n} more member", "+ {n} more members"),
        hidden,
        elsewhere: elsewhere.is_some(),
        tone: Tone::Plain,
        slanted: is_class && flag(store, c, class::IS_ABSTRACT),
        braces: braces(store, c),
        template: crate::templates::signature_rows(store, c),
        owner_path: Vec::new(),
    })
}

pub fn grow_cards(store: &mut Store, element: Obj) -> Result<(), archforge_mof::Invalid> {
    for n in archforge_diagram::views_of(store, element).2 {
        grow_node(store, element, n)?;
    }
    Ok(())
}

pub fn grow_node(store: &mut Store, element: Obj, n: Obj) -> Result<(), archforge_mof::Invalid> {
    let Some(d) = archforge_diagram::diagram_of(store, n) else { return Ok(()) };
    if fitted_size(store, element, d).is_some() {
        return Ok(());
    }
    let Some(card) = card(store, element, d).filter(|c| c.tone == Tone::Plain) else { return Ok(()) };
    let needed = f64::from(card.height()).min(archforge_diagram::rules::MAX_SIZE);
    if archforge_diagram::grid::bounds_of(store, n).height < needed {
        store.set(n, archforge_diagram::node::HEIGHT, Value::Real(needed))?;
    }
    Ok(())
}

pub fn member_text(store: &Store, m: Obj) -> String {
    let text = if store.class_of(m).ok() == Some(crate::OPERATION) { operation_text(store, m) } else { attribute_text(store, m) };
    row_text(&stereotypes(store, m), &text)
}

pub fn stereotypes(store: &Store, element: Obj) -> Vec<String> {
    crate::applications::applied_to(store, element).into_iter().map(|(s, _)| name(store, s)).collect()
}

pub fn clipped_stereotypes<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Vec<String> {
    let mut written = 0usize;
    let applied = crate::applications::applied_to(store, element).into_iter();
    applied
        .map_while(|(s, _)| {
            (written <= MAX_ROW).then(|| {
                let name = clipped_name(store, s);
                written = written.saturating_add(name.chars().count()).saturating_add(2);
                name
            })
        })
        .collect()
}

pub fn shared_stereotypes<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Vec<Arc<str>> {
    crate::applications::applied_to(store, element).into_iter().map(|(s, _)| shared_name(store, s).unwrap_or_default()).collect()
}

pub fn keyword_parts<'a, S: AsRef<str>>(kind: &'a str, stereotypes: &'a [S]) -> Option<Vec<&'a str>> {
    if stereotypes.is_empty() {
        return None;
    }
    let mut parts = vec!["«"];
    if let Some(kind) = kind.strip_prefix('«').and_then(|k| k.strip_suffix('»')) {
        parts.extend([kind, ", "]);
    }
    for (i, name) in stereotypes.iter().enumerate() {
        if i > 0 {
            parts.push(", ");
        }
        parts.push(name.as_ref());
    }
    parts.push("»");
    Some(parts)
}

pub fn stereotype_keywords(stereotypes: &[String]) -> Option<String> {
    keyword_parts("", stereotypes).map(|parts| parts.concat())
}

pub fn row_text(stereotypes: &[String], text: &str) -> String {
    match stereotype_keywords(stereotypes) {
        Some(k) => cut(format!("{k} {text}")),
        None => cut(text.to_string()),
    }
}

pub fn kind_keywords(kind: &str, stereotypes: &[String]) -> Option<String> {
    keyword_parts(kind, stereotypes).map(|parts| parts.concat())
}

fn eyebrow(store: &Store, c: Obj, here: &'static str, away: &'static str, elsewhere: Option<Obj>) -> Text {
    let Some(keywords) = kind_keywords(here, &stereotypes(store, c)) else {
        return match elsewhere {
            Some(p) => Text::Said(away, vec![("package", name(store, p))]),
            None => Text::said(here),
        };
    };
    match elsewhere {
        Some(p) => Text::Said("{keywords} · {package}", vec![("keywords", keywords), ("package", name(store, p))]),
        None => Text::Plain(keywords),
    }
}

fn value_compartments(store: &Store, c: Obj, diagram: Obj, room: &mut usize, hidden: &mut usize) -> Vec<Vec<Row>> {
    if !crate::applications::values_shown(store, diagram) {
        return Vec::new();
    }
    let plain = |text: String| Row::plain(cut(text));
    crate::applications::value_rows(store, c)
        .into_iter()
        .map(|(heading, rows)| {
            let all: Vec<String> = std::iter::once(heading).chain(rows).collect();
            let shown = all.len().min(*room);
            *hidden = hidden.saturating_add(all.len().saturating_sub(shown));
            *room = room.saturating_sub(shown);
            all.into_iter().take(shown).map(plain).collect::<Vec<Row>>()
        })
        .filter(|rows| !rows.is_empty())
        .collect()
}

fn braces(store: &Store, c: Obj) -> Option<String> {
    let words: Vec<&str> = [(crate::relations::is_final(store, c), "final"), (crate::relations::is_leaf(store, c), "leaf")]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, w)| w)
        .collect();
    (!words.is_empty()).then(|| format!("{{{}}}", words.join(", ")))
}

fn elsewhere(store: &Store, c: Obj, diagram: Obj) -> Option<Obj> {
    let here = store.get(diagram, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|o| store.is_alive(*o));
    crate::nesting::home_package(store, c).filter(|p| here.is_some_and(|h| h != *p))
}

pub fn card_name(store: &Store, c: Obj, diagram: Obj) -> String {
    match crate::nesting::classifier_owner(store, c) {
        Some(owner) if !shows(store, diagram, owner) => crate::nesting::qualified_name(store, c),
        _ => name(store, c),
    }
}

pub fn shows(store: &Store, diagram: Obj, element: Obj) -> bool {
    archforge_diagram::views_of(store, element).2.into_iter().any(|n| archforge_diagram::diagram_of(store, n) == Some(diagram))
}

fn primitive_type_card(store: &Store, t: Obj, diagram: Obj) -> Card {
    let elsewhere = elsewhere(store, t, diagram);
    let eyebrow = eyebrow(store, t, "«primitive»", "«primitive» · {package}", elsewhere);
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    Card {
        eyebrow,
        title: CardTitle::Named(card_name(store, t, diagram)),
        compartments: value_compartments(store, t, diagram, &mut room, &mut hidden),
        more: ("+ {n} more member", "+ {n} more members"),
        hidden,
        elsewhere: elsewhere.is_some(),
        tone: Tone::Plain,
        slanted: false,
        braces: braces(store, t),
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn object_card(store: &Store, o: Obj, diagram: Obj, row_lines: bool) -> Card {
    object_card_leaving(store, o, diagram, &ends_drawn_as_line(store, o, diagram), row_lines)
}

fn object_card_leaving(store: &Store, o: Obj, diagram: Obj, lined: &[Obj], row_lines: bool) -> Card {
    let elsewhere = elsewhere(store, o, diagram);
    let (here, away) =
        if crate::links::is_link_object(store, o) { ("Link object", "Link object · {package}") } else { ("Object", "Object · {package}") };
    let eyebrow = eyebrow(store, o, here, away, elsewhere);
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    let slots = slot_rows(store, o, diagram, (lined, row_lines), &mut room, &mut hidden);
    let mut compartments = if slots.is_empty() { Vec::new() } else { vec![slots] };
    let unlisted = hidden;
    let values = value_compartments(store, o, diagram, &mut room, &mut hidden);
    let slots_alone = values.is_empty() && hidden == unlisted;
    compartments.extend(values);
    Card {
        eyebrow,
        title: crate::objects::title(store, o).with_value(crate::objects::value_words(store, o, MAX_ROW.saturating_add(1)).map(cut)),
        compartments,
        more: if slots_alone { ("+ {n} more slot", "+ {n} more slots") } else { ("+ {n} more line", "+ {n} more lines") },
        hidden,
        elsewhere: elsewhere.is_some(),
        tone: Tone::Plain,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn slot_rows(store: &Store, o: Obj, diagram: Obj, (left_out, row_lines): (&[Obj], bool), room: &mut usize, hidden: &mut usize) -> Vec<Row> {
    let held = crate::objects::slots(store, o);
    let feature_of = |s: Obj| crate::slots::feature_of(store, s);
    let said = |s: &&Obj| {
        let left = !left_out.is_empty() && feature_of(**s).is_some_and(|f| left_out.contains(&f));
        !(left || row_lines && crate::slot_paths::all_drawn(store, diagram, **s))
    };
    let mut listed: Vec<Obj> = held.iter().filter(said).copied().collect();
    *hidden = hidden.saturating_add(listed.len().saturating_sub(*room));
    listed.truncate(*room);
    let features = listed.iter().filter_map(|s| feature_of(*s)).collect();
    let inherited = crate::slots::inherited_among(store, &crate::objects::classifiers_of(store, o), &features);
    let typed = crate::slot_types::shown_among(store, diagram, &listed);
    let apart = if listed.is_empty() { BTreeMap::new() } else { crate::objects::row_names(store, o, &held) };
    let drawn = |v: Obj| row_lines && crate::slot_paths::is_drawn(store, diagram, v);
    let row = |s: Obj, named: Option<&str>| {
        let inherits = feature_of(s).is_some_and(|f| inherited.contains(&f));
        let (text, value_at) = crate::objects::slot_words(store, s, named, inherits, typed.contains(&s), crate::objects::ROW_CHARS, &drawn);
        Row { lead: Lead::Flush, value_at: Some(value_at), ..Row::plain(cut(text)) }
    };
    let mut rows = capped(listed.clone(), room, hidden, |s| row(s, apart.get(&s).map(String::as_str)));
    let mut alike: BTreeSet<Obj> = BTreeSet::new();
    let mut read: HashMap<(bool, &str), Obj> = HashMap::new();
    for (row, f) in rows.iter().zip(&listed).filter_map(|(row, s)| Some((row, feature_of(*s)?))) {
        let label = row.value_at.and_then(|at| row.text.get(..at)).unwrap_or_default();
        for said in [(true, label), (false, row.text.as_str())] {
            alike.extend(read.insert(said, f).filter(|other| *other != f).into_iter().flat_map(|other| [other, f]));
        }
    }
    for (shown, s) in rows.iter_mut().zip(&listed) {
        if let Some(f) = feature_of(*s).filter(|f| alike.contains(f)) {
            let name = apart.get(s).cloned().unwrap_or_else(|| crate::objects::in_row(&name(store, f), MAX_ROW / 2).into_owned());
            *shown = row(*s, Some(&format!("{name} {}", store.uuid(f).map(|id| id.to_string()).unwrap_or_default())));
        }
    }
    rows
}

fn ends_drawn_as_line(store: &Store, o: Obj, diagram: Obj) -> Vec<Obj> {
    use crate::links::{drawn_showing, end_object};
    let Some((lines, ends)) = lines_and_ends(store, o, diagram) else { return Vec::new() };
    let drawn = |end: Obj, side| end_object(store, o, end).is_ok_and(|x| lines.iter().all(|l| drawn_showing(store, *l, side) == Some(x)));
    let sides = [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET];
    ends.into_iter().zip(sides).filter(|(end, side)| drawn(*end, *side)).map(|(end, _)| end).collect()
}

fn lines_and_ends(store: &Store, o: Obj, diagram: Obj) -> Option<(Vec<Obj>, Vec<Obj>)> {
    let a = crate::links::association_of(store, o)?;
    let lines = archforge_diagram::commands::edges_showing(store, diagram, o);
    (!lines.is_empty()).then(|| (lines, crate::nary::ends(store, a)))
}

pub fn rows_given_back(store: &Store, o: Obj, diagram: Obj) -> f32 {
    let Some(features) = left_to_card(store, o, diagram) else { return 0.0 };
    (object_card(store, o, diagram, true).height() - object_card_leaving(store, o, diagram, &features, true).height()).max(0.0)
}

pub fn own_card(store: &Store, c: Obj, diagram: Obj) -> Option<Card> {
    match left_to_card(store, c, diagram) {
        Some(features) => Some(object_card_leaving(store, c, diagram, &features, true)),
        None => card(store, c, diagram),
    }
}

fn left_to_card(store: &Store, o: Obj, diagram: Obj) -> Option<Vec<Obj>> {
    if store.class_of(o).ok() != Some(INSTANCE_SPECIFICATION) || !crate::objects::is_object(store, o) {
        return None;
    }
    let ends = lines_and_ends(store, o, diagram).map(|(_, ends)| ends).unwrap_or_default();
    let ends_left = !ends.is_empty() && ends_drawn_as_line(store, o, diagram).len() != ends.len();
    let slots = store.listed(o, crate::instance_specification::SLOT).unwrap_or_default().iter().filter_map(Value::as_ref);
    let left: Vec<Obj> =
        slots.filter(|s| crate::slot_paths::left_to_card(store, diagram, *s)).filter_map(|s| crate::slots::feature_of(store, s)).collect();
    (ends_left || !left.is_empty()).then(|| ends.into_iter().chain(left).collect())
}

fn figure_card(store: &Store, e: Obj, word: &'static str, tone: Tone) -> Card {
    Card {
        eyebrow: Text::said(word),
        title: CardTitle::Named(name(store, e)),
        compartments: Vec::new(),
        more: ("+ {n} more member", "+ {n} more members"),
        hidden: 0,
        elsewhere: false,
        tone,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

pub fn actor_size(store: &Store, a: Obj) -> (f64, f64) {
    let (width, height) = ACTOR_SIZE;
    let more = stick_name_lines(&name(store, a), width as f32).saturating_sub(1);
    (width, (0..more).fold(height, |tall, _| tall + f64::from(STICK_NAME_LINE)))
}

pub fn object_size(store: &Store, o: Obj, diagram: Obj) -> (f64, f64) {
    if let Some(size) = fitted_size(store, o, diagram) {
        return size;
    }
    let card = object_card(store, o, diagram, true);
    (title_width(&card), f64::from(card.height()).min(MAX_SIZE))
}

pub fn fitted_size(store: &Store, o: Obj, diagram: Obj) -> Option<(f64, f64)> {
    if store.class_of(o).ok() != Some(crate::INSTANCE_SPECIFICATION) || !crate::links::is_link_object(store, o) {
        return None;
    }
    #[cfg(feature = "testing")]
    crate::testing::size();
    let card = match left_to_card(store, o, diagram) {
        Some(features) => object_card_leaving(store, o, diagram, &features, true),
        None => object_card(store, o, diagram, true),
    };
    let rows = f64::from(card.rows_width()).ceil().min(MAX_SIZE);
    Some((title_width(&card).max(rows), f64::from(card.height()).min(MAX_SIZE)))
}

fn title_width(card: &Card) -> f64 {
    f64::from(card.title.width() * OBJECT_SPARE + 2.0 * CARD_INSET).ceil().clamp(OBJECT_MIN_WIDTH, MAX_SIZE)
}

pub fn link_object_reach(store: &Store, l: Obj, diagram: Obj) -> f64 {
    let mut card = object_card(store, l, diagram, true);
    let held: BTreeSet<Obj> = crate::objects::slots(store, l).into_iter().filter_map(|s| crate::slots::feature_of(store, s)).collect();
    let features = crate::slots::slottable_features(store, &crate::objects::classifiers_of(store, l));
    let unset = features.into_iter().filter(|f| !held.contains(f) && !crate::links::is_end_of(store, l, *f)).count();
    let listed = card.compartments.first().map_or(0, Vec::len);
    let more = unset.min(MAX_CARD_ROWS.saturating_sub(listed));
    if more > 0 {
        if card.compartments.is_empty() {
            card.compartments.push(Vec::new());
        }
        if let Some(rows) = card.compartments.first_mut() {
            rows.extend(std::iter::repeat_with(|| Row::plain(String::new())).take(more));
        }
    }
    f64::from(card.height()).min(MAX_SIZE)
}

fn stereotype_card(store: &Store, s: Obj) -> Card {
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    let row = |text, member| Row { underlined: is_static(store, member), ..Row::plain(text) };
    let properties = capped(crate::profiles::properties(store, s), &mut room, &mut hidden, |a| row(attribute_text(store, a), a));
    Card {
        eyebrow: Text::said("«stereotype»"),
        title: CardTitle::Named(name(store, s)),
        compartments: vec![properties],
        more: ("+ {n} more member", "+ {n} more members"),
        hidden,
        elsewhere: false,
        tone: Tone::Plain,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn metaclass_card(store: &Store, m: Obj) -> Card {
    Card {
        eyebrow: Text::said("«metaclass»"),
        title: CardTitle::Named(name(store, m)),
        compartments: Vec::new(),
        more: ("+ {n} more member", "+ {n} more members"),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Plain,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn enumeration_card(store: &Store, e: Obj, diagram: Obj) -> Card {
    let elsewhere = elsewhere(store, e, diagram);
    let eyebrow = eyebrow(store, e, "«enumeration»", "«enumeration» · {package}", elsewhere);
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    let literals = capped(crate::commands::literals(store, e), &mut room, &mut hidden, |l| Row::plain(cut(name(store, l))));
    let mut compartments = vec![literals];
    compartments.extend(value_compartments(store, e, diagram, &mut room, &mut hidden));
    Card {
        eyebrow,
        title: CardTitle::Named(card_name(store, e, diagram)),
        compartments,
        more: ("+ {n} more literal", "+ {n} more literals"),
        hidden,
        elsewhere: elsewhere.is_some(),
        tone: Tone::Plain,
        slanted: false,
        braces: braces(store, e),
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

pub fn member_ends<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj) -> Option<[Obj; 2]> {
    match list(store, a, association::MEMBER_END).as_slice() {
        [first, second] => Some([*first, *second]),
        _ => None,
    }
}

fn diamond_card(store: &Store, o: Obj, kind: &'static str, title: CardTitle) -> Card {
    Card {
        eyebrow: crate::applications::keywords(store, o).map_or_else(|| Text::said(kind), Text::Plain),
        title,
        compartments: Vec::new(),
        more: ("+ {n} more member", "+ {n} more members"),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Diamond,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn link_diamond(store: &Store, l: Obj, diagram: Obj) -> Card {
    let shown = |s: &Obj| archforge_diagram::views_of(store, *s).1.into_iter().any(|e| archforge_diagram::diagram_of(store, e) == Some(diagram));
    let legs: Vec<Line> = crate::objects::slots(store, l).into_iter().filter(shown).filter_map(|s| line(store, s)).collect();
    let named = shows_name(legs.iter().map(|leg| &leg.ends[1]));
    diamond_card(store, l, "Link", if named { crate::objects::title(store, l) } else { CardTitle::Named(String::new()) })
}

fn shows_name<'a>(shown: impl IntoIterator<Item = &'a End>) -> bool {
    shown.into_iter().filter(|end| end.mark != EndMark::None || end.text.is_some()).count() == 1
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Association,
    Link,
}

fn drawn_end<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj, drawn: Drawn, mark: EndMark, slot: &'static str) -> End {
    let text = match drawn {
        Drawn::Association => PropertyValues::modifiers(store, end).end_text(),
        Drawn::Link => link_end_name(store, end),
    };
    End { mark, text: (!text.is_empty()).then_some(text), slot, role: None, qualifiers: Vec::new() }
}

fn link_end_name<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> String {
    cut(clipped_name(store, end))
}

fn binary_ends<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj, ends: [Obj; 2], drawn: Drawn) -> [End; 2] {
    let type_of = |end: Obj| store.get(end, typed_element::TYPE).ok().and_then(|v| v.as_ref());
    let plain = ends.into_iter().filter_map(type_of).any(|o| crate::participations::takes_part(store, o));
    let end = |i: usize, slot| {
        let (here, there) = (ends[i], ends[1 - i]);
        let mark = match aggregation(store, there) {
            _ if plain => EndMark::None,
            AggregationKind::Composite => EndMark::FilledDiamond,
            AggregationKind::Shared => EndMark::HollowDiamond,
            AggregationKind::NoneKind if navigable(store, a, here) => EndMark::OpenArrow,
            AggregationKind::NoneKind => EndMark::None,
        };
        let mut made = drawn_end(store, here, drawn, mark, slot);
        if drawn == Drawn::Association {
            made.qualifiers = store
                .walk(here, property::QUALIFIER)
                .filter_map(|q| q.as_ref())
                .filter(|q| store.is_alive(*q))
                .take(crate::qualifiers::MAX_QUALIFIERS)
                .map(|q| crate::qualifiers::qualifier_text(store, q))
                .collect();
        }
        made
    };
    [end(0, "from_end"), end(1, "to_end")]
}

fn leg_line<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj, end: Obj, drawn: Drawn) -> Line {
    let mark = if navigable(store, a, end) { EndMark::OpenArrow } else { EndMark::None };
    Line {
        ends: [End::marked(EndMark::None), drawn_end(store, end, drawn, mark, "to_end")],
        styled: true,
        dashed: false,
        status: None,
        note: None,
        badge: false,
        resolvable: false,
        keyword: None,
        title: None,
    }
}

pub fn navigable<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj, end: Obj) -> bool {
    let owned_by_class = store
        .container(end)
        .ok()
        .flatten()
        .is_some_and(|(c, prop)| prop != association::OWNED_END && store.class_of(c).is_ok_and(crate::is_classifier));
    owned_by_class || list(store, a, association::NAVIGABLE_OWNED_END).contains(&end)
}

fn aggregation<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> AggregationKind {
    match store.get(end, property::AGGREGATION).ok() {
        Some(Value::Enum(i)) => AggregationKind::from_index(i).unwrap_or(AggregationKind::NoneKind),
        _ => AggregationKind::NoneKind,
    }
}

pub fn ends(store: &Store, element: Obj) -> Option<(Obj, Obj)> {
    match store.class_of(element).ok()? {
        c if crate::is_association(c) => {
            let [a, b] = member_ends(store, element)?;
            Some((one(store, a, typed_element::TYPE)?, one(store, b, typed_element::TYPE)?))
        }
        c if c == GENERALIZATION => {
            let specific = store.container(element).ok()??.0;
            Some((specific, one(store, element, generalization::GENERAL)?))
        }
        c if c == DEPENDENCY => Some((*list(store, element, dependency::CLIENT).first()?, *list(store, element, dependency::SUPPLIER).first()?)),
        c if c == INTERFACE_REALIZATION => {
            Some((one(store, element, interface_realization::IMPLEMENTING_CLASSIFIER)?, one(store, element, interface_realization::CONTRACT)?))
        }
        c if c == crate::EXTENSION => crate::profiles::extension_ends(store, element),
        c if c == TEMPLATE_BINDING => Some((crate::templates::bound_element(store, element)?, crate::bindings::template_of(store, element)?)),
        c if c == PACKAGE_IMPORT => {
            Some((one(store, element, package_import::IMPORTING_NAMESPACE)?, one(store, element, package_import::IMPORTED_PACKAGE)?))
        }
        c if c == PACKAGE_MERGE => {
            Some((one(store, element, package_merge::RECEIVING_PACKAGE)?, one(store, element, package_merge::MERGED_PACKAGE)?))
        }
        c if c == crate::INCLUDE => {
            let (including, included) = crate::inclusions::ends(store, element);
            Some((including?, included?))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Leg,
    Association,
    AssociationClass,
    Extension,
    Generalization,
    Dependency,
    InterfaceRealization,
    TemplateBinding,
    Link,
    LinkLeg,
    PackageImport,
    PackageAccess,
    PackageMerge,
    Include,
}

impl LineKind {
    pub fn keyword(self) -> Option<&'static str> {
        match self {
            LineKind::PackageImport => Some("«import»"),
            LineKind::PackageAccess => Some("«access»"),
            LineKind::PackageMerge => Some("«merge»"),
            LineKind::Include => Some("«include»"),
            LineKind::Leg
            | LineKind::Association
            | LineKind::AssociationClass
            | LineKind::Extension
            | LineKind::Generalization
            | LineKind::Dependency
            | LineKind::InterfaceRealization
            | LineKind::TemplateBinding
            | LineKind::Link
            | LineKind::LinkLeg => None,
        }
    }
}

fn package_kind<S: crate::reads::Reads + ?Sized>(store: &S, r: Obj) -> LineKind {
    let private =
        || matches!(store.get(r, package_import::VISIBILITY), Ok(Value::Enum(v)) if VisibilityKind::from_index(v) == Some(VisibilityKind::Private));
    match store.class_of(r) {
        Ok(c) if c == PACKAGE_MERGE => LineKind::PackageMerge,
        _ if private() => LineKind::PackageAccess,
        _ => LineKind::PackageImport,
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Leg(Obj),
    Binary([Obj; 2]),
    Link(Obj, [Obj; 2]),
    LinkLeg(crate::links::Leg),
    SlotPath,
    Extension,
    Generalization,
    Dependency,
    Realization,
    Binding,
    Package,
    Include,
}

fn shape<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Option<Shape> {
    Some(match store.class_of(element).ok()? {
        c if c == crate::PROPERTY => Shape::Leg(crate::nary::association_of_end(store, element)?),
        c if crate::is_association(c) => Shape::Binary(member_ends(store, element)?),
        c if c == INSTANCE_SPECIFICATION => {
            let a = crate::links::association_of(store, element).filter(|_| crate::links::is_link(store, element))?;
            Shape::Link(a, member_ends(store, a)?)
        }
        c if c == crate::SLOT => Shape::LinkLeg(crate::links::leg_of(store, element)?),
        c if c == crate::INSTANCE_VALUE => crate::slot_paths::ends(store, element).map(|_| Shape::SlotPath)?,
        c if c == crate::EXTENSION => Shape::Extension,
        c if c == GENERALIZATION => Shape::Generalization,
        c if c == DEPENDENCY => Shape::Dependency,
        c if c == INTERFACE_REALIZATION => Shape::Realization,
        c if c == TEMPLATE_BINDING => Shape::Binding,
        c if crate::PACKAGE_RELATIONSHIPS.contains(&c) => Shape::Package,
        c if c == crate::INCLUDE => Shape::Include,
        _ => return None,
    })
}

pub fn is_line_with_card<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> bool {
    store.class_of(element).ok() == Some(ASSOCIATION_CLASS) || crate::links::is_link_object(store, element)
}

pub fn link_title(store: &Store, l: Obj) -> Option<CardTitle> {
    let Some(Shape::Link(a, ends)) = shape(store, l) else { return None };
    shows_name(&binary_ends(store, a, ends, Drawn::Link)).then(|| crate::objects::title(store, l))
}

pub fn line_on(store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
    let Some(words) = line_words(store, element) else { return slot_path_line(store, element) };
    let link = words.kind == LineKind::Link;
    let mut line = words.copied();
    let named = shows_name(&line.ends);
    if !link || line.title.is_some() || !(named || row_lines) {
        return Some(line);
    }
    if crate::links::is_link_object(store, element) && crate::nary::node_in(store, diagram, element).is_some() {
        return Some(line);
    }
    let joined = || crate::links::line_ends(store, element).is_some_and(|(a, b)| crate::slot_paths::joins(store, diagram, a, b));
    line.title = (named || joined()).then(|| crate::objects::title(store, element));
    Some(line)
}

pub fn draws_line<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> bool {
    shape(store, element).is_some()
}

pub fn line(store: &Store, element: Obj) -> Option<Line> {
    line_words(store, element).map(LineWords::copied).or_else(|| slot_path_line(store, element))
}

fn slot_path_line(store: &Store, v: Obj) -> Option<Line> {
    let name = crate::objects::row_name(store, crate::slot_paths::slot_of(store, v)?);
    let at = End { text: (!name.is_empty()).then_some(name), slot: "to_end", ..End::marked(EndMark::OpenArrow) };
    Some(Line { ends: [End::marked(EndMark::None), at], status: None, ..Line::default() })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    pub derived: bool,
    pub name: Arc<str>,
}

impl Role {
    fn of<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> Option<Role> {
        let role = Role { derived: crate::modifiers::is_derived(store, end), name: shared_name(store, end).unwrap_or_default() };
        (role.derived || !role.name.is_empty()).then_some(role)
    }

    pub fn cut(&self) -> Option<String> {
        self.derived.then(|| cut(format!("/{}", clip(&self.name))))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineWords {
    pub line: Line,
    pub kind: LineKind,
    pub stereotypes: Vec<Arc<str>>,
    pub roles: [Option<Role>; 2],
}

impl LineWords {
    pub fn written<E>(self, mut copy: impl FnMut(&[&str]) -> Result<String, E>) -> Result<Line, E> {
        let LineWords { mut line, kind, stereotypes, roles } = self;
        let keyword = kind.keyword();
        line.keyword = match (keyword_parts(keyword.unwrap_or(""), &stereotypes), keyword) {
            (Some(parts), _) => Some(copy(&parts)?),
            (None, Some(keyword)) => Some(copy(&[keyword])?),
            (None, None) => None,
        };
        for (end, role) in line.ends.iter_mut().zip(roles) {
            end.role = match role {
                Some(role) => Some(match role.cut() {
                    Some(cut) => cut,
                    None => copy(&[&role.name])?,
                }),
                None => None,
            };
        }
        Ok(line)
    }

    pub fn copied(self) -> Line {
        match self.written(|parts| Ok::<_, Infallible>(parts.concat())) {
            Ok(line) => line,
            Err(never) => match never {},
        }
    }
}

pub fn line_words<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Option<LineWords> {
    let shape = shape(store, element)?;
    let kind = match shape {
        Shape::Leg(_) => LineKind::Leg,
        Shape::Binary(_) if store.class_of(element).ok() == Some(ASSOCIATION_CLASS) => LineKind::AssociationClass,
        Shape::Binary(_) => LineKind::Association,
        Shape::Link(..) => LineKind::Link,
        Shape::LinkLeg(..) => LineKind::LinkLeg,
        Shape::SlotPath => return None,
        Shape::Extension => LineKind::Extension,
        Shape::Generalization => LineKind::Generalization,
        Shape::Dependency => LineKind::Dependency,
        Shape::Realization => LineKind::InterfaceRealization,
        Shape::Binding => LineKind::TemplateBinding,
        Shape::Package => package_kind(store, element),
        Shape::Include => LineKind::Include,
    };
    let mut roles = [None, None];
    let line = match shape {
        Shape::Leg(a) => {
            roles[1] = Role::of(store, element);
            leg_line(store, a, element, Drawn::Association)
        }
        Shape::LinkLeg(leg) => leg_line(store, leg.association, leg.end, Drawn::Link),
        Shape::SlotPath => return None,
        Shape::Binary(ends) => {
            roles = [Role::of(store, ends[0]), Role::of(store, ends[1])];
            Line { ends: binary_ends(store, element, ends, Drawn::Association), status: None, ..Line::default() }
        }
        Shape::Link(a, ends) => {
            let ends = binary_ends(store, a, ends, Drawn::Link);
            let title = (shows_name(&ends) && !is_line_with_card(store, element)).then(|| crate::objects::title(store, element));
            Line { ends, status: None, title, ..Line::default() }
        }
        Shape::Extension => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::FilledTriangle)],
            styled: true,
            dashed: false,
            status: None,
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        },
        Shape::Generalization => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::Triangle)],
            styled: false,
            dashed: false,
            status: None,
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        },
        Shape::Dependency | Shape::Include => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::OpenArrow)],
            styled: true,
            dashed: true,
            status: None,
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        },
        Shape::Realization => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::Triangle)],
            styled: false,
            dashed: true,
            status: None,
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        },
        Shape::Binding => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::OpenArrow)],
            styled: true,
            dashed: true,
            status: None,
            note: None,
            badge: false,
            resolvable: false,
            keyword: None,
            title: None,
        },
        Shape::Package => Line {
            ends: [End::marked(EndMark::None), End::marked(EndMark::OpenArrow)],
            styled: true,
            dashed: true,
            status: None,
            note: None,
            badge: true,
            resolvable: false,
            keyword: None,
            title: None,
        },
    };
    Some(LineWords { line, kind, stereotypes: shared_stereotypes(store, element), roles })
}

pub fn text_slots(class: archforge_mof::ClassId) -> &'static [&'static str] {
    if class == ASSOCIATION {
        &["name", "from_end", "to_end", "from_role", "to_role"]
    } else if class == ASSOCIATION_CLASS {
        &["from_end", "to_end", "from_role", "to_role"]
    } else if class == DEPENDENCY || class == TEMPLATE_BINDING {
        &["name"]
    } else if class == crate::PROPERTY {
        &["to_end", "to_role"]
    } else if class == INSTANCE_SPECIFICATION {
        &["from_end", "to_end"]
    } else if class == crate::SLOT || class == crate::INSTANCE_VALUE {
        &["to_end"]
    } else {
        &[]
    }
}

pub fn slot_text(store: &Store, element: Obj, slot: &str) -> String {
    let end = |i: usize| member_ends(store, element).map(|e| e[i]);
    let ends = store.class_of(element).is_ok_and(crate::is_association);
    if crate::nary::association_of_end(store, element).is_some() {
        return match slot {
            "to_end" => end_text(store, element),
            "to_role" => end_role(store, element),
            _ => String::new(),
        };
    }
    let named = match shape(store, element) {
        Some(Shape::Link(_, ends)) => Some(ends.map(Some)),
        Some(Shape::LinkLeg(leg)) => Some([None, Some(leg.end)]),
        _ => None,
    };
    if let Some(s) = crate::slot_paths::slot_of(store, element).filter(|_| slot == "to_end") {
        return crate::objects::row_name(store, s);
    }
    if let Some([from, to]) = named {
        let end = if slot == "from_end" { from } else { to.filter(|_| slot == "to_end") };
        return end.map(|e| link_end_name(store, e)).unwrap_or_default();
    }
    match slot {
        "name" if store.class_of(element).ok() == Some(TEMPLATE_BINDING) => crate::bindings::label(store, element),
        "name" => name(store, element),
        "from_end" if ends => end(0).map(|e| end_text(store, e)).unwrap_or_default(),
        "to_end" if ends => end(1).map(|e| end_text(store, e)).unwrap_or_default(),
        "from_role" if ends => end(0).map(|e| end_role(store, e)).unwrap_or_default(),
        "to_role" if ends => end(1).map(|e| end_role(store, e)).unwrap_or_default(),
        _ => String::new(),
    }
}

const MAX_EXPRESSION_LINES: usize = 64;

fn constraint_card(store: &Store, c: Obj, diagram: Obj) -> Card {
    let form = crate::constraints::shown_on(store, diagram, c).map(|(_, f)| f);
    let expression = crate::constraints::expression(store, c);
    let (tone, rows) = if form == Some(crate::constraints::Form::Braces) {
        (Tone::Braces, vec![Row::plain(cut(crate::constraints::braces(store, c)))])
    } else {
        let lines: Vec<&str> = expression.lines().collect();
        let last = lines.len().saturating_sub(1);
        let rows = lines
            .iter()
            .take(MAX_EXPRESSION_LINES)
            .enumerate()
            .map(|(i, l)| {
                let open = if i == 0 { "{ " } else { "  " };
                let close = if i == last { " }" } else { "" };
                Row::plain(cut(format!("{open}{l}{close}")))
            })
            .collect();
        (Tone::Constraint, rows)
    };
    Card {
        eyebrow: Text::said("Constraint · not evaluated"),
        title: CardTitle::Named(name(store, c)),
        compartments: vec![rows],
        more: ("+ {n} more line", "+ {n} more lines"),
        hidden: expression.lines().count().saturating_sub(MAX_EXPRESSION_LINES),
        elsewhere: false,
        tone,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

fn package_card(store: &Store, p: Obj) -> Card {
    Card {
        eyebrow: Text::said("Package"),
        title: CardTitle::Named(name(store, p)),
        compartments: Vec::new(),
        more: ("+ {n} more element", "+ {n} more elements"),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Tabbed,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: owner_path(store, p),
    }
}

pub(crate) fn owner_path(store: &Store, p: Obj) -> Vec<String> {
    crate::nesting::owners(store, p).into_iter().map(|o| name(store, o)).collect()
}
