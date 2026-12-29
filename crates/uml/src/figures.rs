//! What a UML diagram draws. A use case diagram draws an actor as a stick figure with its name below
//! (AR-1073). A structure diagram draws a class, an interface or a data type as a plain card, an
//! interface's eyebrow its keyword «interface» and a data type's «dataType»; a primitive type as a
//! plain card with the keyword «primitive» over its name and no compartment; an enumeration as a plain card with the keyword «enumeration» and one
//! compartment of its literals, in their order; a class's, an interface's or a data type's attributes
//! (visibility, name, type, multiplicity) and its operations (visibility, name, parameters, return
//! type), its name slanted when it is abstract, an abstract operation slanted and a static member
//! underlined, and any classifier's name followed by `{final}` when nothing may specialize it
//! (AR-137), `{leaf}` when nothing may redefine it, both as `{final, leaf}`, and a leaf member's
//! row ending in `{leaf}` (AR-138); an association as a line with its name, its ends'
//! roles and multiplicities, an open arrow at every end it navigates to (owner decision), and a
//! diamond, which takes the place of an arrow at its end, at the whole of an aggregation (hollow) or a composition (filled); a
//! generalization as a line to a hollow triangle at the general class; a dependency dashed, with an
//! open arrow at its supplier; an interface realization dashed in the muted ink, with a hollow
//! triangle at its interface; an association class as an association's line and a class's card,
//! its eyebrow Association class (AR-125), which the canvas ties to the line's middle; an object as
//! a plain card with its underlined title, `don : Person` (AR-942), and, when it has slots, one
//! compartment of them, `name = "Don"` (AR-953); a link as its association's line with its ends'
//! names alone, and its underlined name, `: frames`, while one end alone is adorned or a slot's path
//! joins its two objects, an n-ary link as its association's diamond with a leg to each object
//! (AR-965); a slot's value that names an object drawn as a path, a solid line from the object
//! holding the slot to an open arrow at the one it names, the attribute's name there and nothing at
//! its middle, its card's row then left out (AR-951, [`crate::slot_paths`]); a template binding dashed, with
//! an open arrow at its template and its `«bind» <T -> Order>` label at its
//! middle (AR-131). An element's stereotypes (AR-135) take the place of a card's kind word (a
//! keyword kind keeps its keyword first), start a member's row and sit at a line's middle; a diagram
//! that shows them lists the values set in a compartment per stereotype. A package's card names
//! its owners from the model's root down to its parent (AR-564), and is drawn under the diagram's
//! other figures (AR-570). The canvas draws these descriptions; rows, ends and keywords are written
//! from plain values the cards fill from the model, as values from elsewhere can be (AR-669).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::sync::Arc;

use archforge_diagram::figure::{CARD_INSET, Card, CardTitle, End, EndMark, Lead, Line, Row, STICK_NAME_LINE, Text, Tone, stick_name_lines};
use archforge_diagram::rules::MAX_SIZE;
use archforge_mof::{Obj, Store, Value};

use crate::{
    ACTOR, ACTOR_SIZE, ASSOCIATION, ASSOCIATION_CLASS, AggregationKind, CLASS, DATA_TYPE, DEPENDENCY, ENUMERATION, GENERALIZATION,
    INSTANCE_SPECIFICATION, INTERFACE, INTERFACE_REALIZATION, OBJECT_MIN_WIDTH, OBJECT_SPARE, PACKAGE_IMPORT, PACKAGE_MERGE, PRIMITIVE_TYPE,
    ParameterDirectionKind, TEMPLATE_BINDING, VisibilityKind, association, behavioral_feature, class, classifier, dependency, generalization,
    interface_realization, literal_integer, literal_unlimited_natural, multiplicity_element, named_element, operation, package_import, package_merge,
    parameter, property, typed_element,
};

/// The most parameters an operation's row names, and the longest row a card draws: a row is
/// built every frame, so neither grows with what the model holds.
pub const MAX_PARAMETERS: usize = 8;
pub(crate) const MAX_ROW: usize = 200;
/// The most rows a card lists, across its compartments: a card is at most
/// [`archforge_diagram::rules::MAX_SIZE`] tall, which holds no more than this many rows, so the
/// rows built every frame never grow with the model. The rest are counted in `hidden`, which the
/// canvas says in the card's `+ n more` row.
pub const MAX_CARD_ROWS: usize = 500;
/// The most owners a package's card names in its path, the nearest first kept: the path is built
/// every frame, so it never grows with how deep the model nests.
const MAX_OWNERS: usize = 256;

/// The rows of `items` a card lists, made by `row`, at most `room` of them: `room` and `hidden`
/// are counted down and up by what is left out.
fn capped(items: Vec<Obj>, room: &mut usize, hidden: &mut usize, row: impl Fn(Obj) -> Row) -> Vec<Row> {
    let shown = items.len().min(*room);
    *hidden = hidden.saturating_add(items.len().saturating_sub(shown));
    *room = room.saturating_sub(shown);
    items.into_iter().take(shown).map(row).collect()
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

/// A row cut to [`MAX_ROW`] characters.
fn cut(text: String) -> String {
    if text.chars().count() <= MAX_ROW { text } else { text.chars().take(MAX_ROW - 1).chain(['…']).collect() }
}

/// A part of a row as it is read: at most one character more than a row shows, so a row `cut`
/// from it writes the same text as from the whole, and a read never holds more of it than that.
pub fn clip(part: &str) -> String {
    part.chars().take(MAX_ROW.saturating_add(1)).collect()
}

/// The name of `o` as the store holds it, shared, never copied: none when it has no name.
pub fn shared_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<Arc<str>> {
    let prop = store.universe().info(store.class_of(o).ok()?).and_then(|i| i.name_prop)?;
    match store.get(o, prop).ok()? {
        Value::Str(name) => Some(name),
        _ => None,
    }
}

/// The name of `o`, [`clip`]ped as it is read: the store's string is shared, never copied whole.
pub fn clipped_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> String {
    shared_name(store, o).map(|n| clip(&n)).unwrap_or_default()
}

fn list<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// Whether the boolean `prop` of `o` is set.
pub(crate) fn flag<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> bool {
    store.get(o, prop).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Whether the classifier `c` is abstract. A class keeps it in a property of its own, as does an
/// association class, which redefines the one every other classifier keeps it in.
pub fn is_abstract<S: crate::reads::Reads + ?Sized>(store: &S, c: Obj) -> bool {
    flag(store, c, class::IS_ABSTRACT) || flag(store, c, classifier::IS_ABSTRACT)
}

/// Whether a feature (an attribute or an operation) is static, a feature of its classifier rather
/// than of each instance: its card's row is underlined (AR-136).
pub fn is_static<S: crate::reads::Reads + ?Sized>(store: &S, feature: Obj) -> bool {
    flag(store, feature, crate::feature::IS_STATIC)
}

/// The sign of a visibility: `+` public, `-` private, `#` protected, `~` package.
pub fn visibility_mark(v: VisibilityKind) -> &'static str {
    match v {
        VisibilityKind::Public => "+",
        VisibilityKind::Private => "-",
        VisibilityKind::Protected => "#",
        VisibilityKind::Package => "~",
    }
}

/// An element's visibility, when it has one the model knows.
pub(crate) fn visibility_kind<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<VisibilityKind> {
    match store.get(o, named_element::VISIBILITY).ok()? {
        Value::Enum(i) => VisibilityKind::from_index(i),
        _ => None,
    }
}

/// The sign of an element's visibility, when it has one.
pub fn visibility(store: &Store, o: Obj) -> Option<&'static str> {
    visibility_kind(store, o).map(visibility_mark)
}

/// A multiplicity's bounds as plain values (AR-669): `lower` and `upper` None when the element
/// names none, `upper` `Some(None)` when it is unlimited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub lower: Option<i64>,
    pub upper: Option<Option<u64>>,
}

/// A multiplicity's bounds as written: `1`, `0..1`, `*` (none to many), `1..*`; empty when the
/// element names none.
pub fn multiplicity<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> String {
    multiplicity_text(bounds(store, o))
}

/// The bounds of element `o`'s multiplicity, as the model holds them.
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

/// Bounds as a multiplicity writes them: `1`, `0..1`, `*` (none to many), `1..*`, a bound not
/// named read as 1; empty when neither is named.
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

/// The name of an element's type, when it has one, [`clip`]ped as it is read: a type's name is
/// only ever written within a row, which is cut.
pub(crate) fn type_name<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> Option<String> {
    one(store, o, typed_element::TYPE).map(|t| clipped_name(store, t)).filter(|n| !n.is_empty())
}

/// An attribute or an association end as plain values (AR-669), from the model by
/// [`PropertyValues::of`] or from a caller that has them elsewhere, so both write the same text;
/// `default` as a card shows it, `braces` the words between them (`readOnly`, `subsets lines`, …).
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
    /// The values property `p` has in the model.
    pub fn of(store: &Store, p: Obj) -> Self {
        Self { name: name(store, p), type_name: type_name(store, p), ..Self::modifiers(store, p) }
    }

    /// The values of property `p` but its name and its type, for a row that has both elsewhere. Its
    /// default and the names in its braces are read only as far as a row shows them, each
    /// [`clip`]ped, and no more names once they fill a row, which writes the same row as all of
    /// them whole.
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

    /// The property as a card's row writes it: `+ / total : Money [0..1] = 0 {ordered}`, the
    /// multiplicity left out when it is `1` or unnamed.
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

    /// The end's role as its line writes it: its name, `/` before it when the end is derived.
    pub fn end_role(&self) -> String {
        if self.derived { cut(format!("/{}", self.name)) } else { self.name.clone() }
    }

    /// What the end's line writes after the role: its multiplicity, then `= default` and the
    /// braces, as in `0..* = none {ordered}`; empty when it has none of them.
    pub fn end_text(&self) -> String {
        cut(format!("{}{}", multiplicity_text(self.bounds), modifier_text(self.default.as_deref(), &self.braces)).trim_start().to_string())
    }
}

/// What follows a property's multiplicity: ` = default` when it has one, then ` {…}` when
/// `braces` holds any word, as in ` = 0 {readOnly, ordered}`; empty otherwise.
pub fn modifier_text(default: Option<&str>, braces: &[String]) -> String {
    let mut text = default.map(|d| format!(" = {d}")).unwrap_or_default();
    if !braces.is_empty() {
        text.push_str(&format!(" {{{}}}", braces.join(", ")));
    }
    text
}

/// An attribute as a class's card lists it: `+ total : Money [0..1]`; a derived one with `/ `
/// before its name, then its default after `=` and what differs from the usual in braces (AR-126,
/// as the design writes it: `+ / total : Money = 0`, `+ lines : OrderLine [1..*] {ordered}`).
pub fn attribute_text(store: &Store, a: Obj) -> String {
    PropertyValues::of(store, a).attribute_text()
}

/// An association end's role as its line writes it: `/` before it when the end is derived; empty
/// when it has neither. Only the name and the derived flag are read; a line that writes the end's
/// text too reads [`PropertyValues::of`] once for both.
pub fn end_role(store: &Store, end: Obj) -> String {
    PropertyValues { derived: crate::modifiers::is_derived(store, end), name: name(store, end), ..PropertyValues::default() }.end_role()
}

/// What an association end's line writes beside its end after the role: its multiplicity, then
/// `= default` and the braces, as in `0..* = none {ordered}` (AR-126); empty when it has none.
/// Only those are read.
pub fn end_text(store: &Store, end: Obj) -> String {
    let (default, braces) = (crate::modifiers::default_shown(store, end), crate::modifiers::braces(store, end));
    PropertyValues { bounds: bounds(store, end), default, braces, ..PropertyValues::default() }.end_text()
}

/// An operation as plain values (AR-669), from the model by [`OperationValues::of`] or from a
/// caller: `inputs` its parameters but the return one, name and type, past [`MAX_PARAMETERS`]
/// written `…`; `returns` its return type; `leaf` when nothing may redefine it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OperationValues {
    pub visibility: Option<VisibilityKind>,
    pub name: String,
    pub inputs: Vec<(String, Option<String>)>,
    pub returns: Option<String>,
    pub leaf: bool,
}

impl OperationValues {
    /// The values operation `op` has in the model; of its inputs, one more than
    /// [`MAX_PARAMETERS`] at most, which is enough to say there are more.
    pub fn of(store: &Store, op: Obj) -> Self {
        Self::with(store, op, &list(store, op, operation::OWNED_PARAMETER))
    }

    /// The values operation `op` has in the model, its parameters `params` as a caller read them,
    /// paying for each before any is read. Each name and type is kept to [`clip`], so however long
    /// the names it reads, it holds no more than its row shows.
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

    /// The operation as a card's row writes it: `+ total(currency : Currency) : Money`, then
    /// `{leaf}` when nothing may redefine it.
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

/// An operation as a class's card lists it: `+ total(currency : Currency) : Money`, then `{leaf}`
/// when nothing may redefine it (AR-138).
pub fn operation_text(store: &Store, op: Obj) -> String {
    OperationValues::of(store, op).text()
}

/// A class's, an interface's, a data type's or an association class's card on `diagram`: its name,
/// a class's slanted when it is abstract, `{final}` after it when nothing may specialize it and
/// `{leaf}` when nothing may redefine it (`{final, leaf}` for both), its
/// attributes and its operations; one of another package
/// than the diagram's is drawn as an outsider, its package named in the eyebrow. A class's eyebrow
/// says Class, an association class's Association class, an interface's and a data type's their
/// keyword («interface», «dataType»); an enumeration's card is its own, a primitive type's too, and
/// a package's.
pub fn card(store: &Store, c: Obj, diagram: Obj) -> Option<Card> {
    card_on(store, c, diagram, true)
}

/// [`card`] where `row_lines` says whether a line of `diagram` says a card's row, as a slot's path does
/// ([`crate::slot_paths`]): where none does, an object's card looks for no path of its values.
pub fn card_on(store: &Store, c: Obj, diagram: Obj, row_lines: bool) -> Option<Card> {
    // The eyebrow alone, and with the outsider's package beside it.
    let (here, away, is_class) = match store.class_of(c).ok()? {
        k if k == crate::PACKAGE => return Some(package_card(store, c)),
        k if k == ACTOR => return Some(actor_card(store, c)),
        // A stereotype and a metaclass on a profile's diagram (AR-134, F1).
        k if k == crate::STEREOTYPE => return Some(stereotype_card(store, c)),
        k if k == CLASS && crate::profiles::is_metaclass(store, c) => return Some(metaclass_card(store, c)),
        k if k == ENUMERATION => return Some(enumeration_card(store, c, diagram)),
        k if k == PRIMITIVE_TYPE => return Some(primitive_type_card(store, c, diagram)),
        k if k == CLASS => ("Class", "Class · {package}", true),
        k if k == INTERFACE => ("«interface»", "«interface» · {package}", false),
        k if k == DATA_TYPE => ("«dataType»", "«dataType» · {package}", false),
        k if k == ASSOCIATION_CLASS => ("Association class", "Association class · {package}", false),
        // An InstanceSpecification draws a card as an object, or as an n-ary link's diamond: never
        // as a binary link, nor as a stereotype's application.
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
    // A static member underlined, an abstract operation slanted: a static abstract one is both.
    let row = |text, member, slanted| Row { slanted, underlined: is_static(store, member), ..Row::plain(text) };
    let (mut room, mut hidden) = (MAX_CARD_ROWS, 0);
    // An association's end a class owns draws as the line's role, not as a row: the members'
    // attributes leave it out. A member's stereotypes go before its text (AR-135).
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

/// Grows every node of `element`, on every diagram, too short for the rows of the card it draws
/// there, to the card's height (AR-241): its width is kept and no node is ever made shorter, so a
/// card made taller by hand keeps its height. The commands that add or edit a member call it, so
/// the window, the control channel and Chat grow a card alike, in the command's own undo step.
pub fn grow_cards(store: &mut Store, element: Obj) -> Result<(), archforge_mof::Invalid> {
    for n in archforge_diagram::views_of(store, element).2 {
        grow_node(store, element, n)?;
    }
    Ok(())
}

/// Grows node `n`, which shows `element`, to the height of the card it draws on its diagram when
/// it is shorter, its width kept; leaves it as it is otherwise. Only a plain card, a classifier's,
/// which lists rows, ever grows: a package's folder, a note and an n-ary association's diamond keep
/// their size, as does a node that draws no card. A link object's card is left to the one rule its
/// size follows, which every UML command applies once it ran ([`fitted_size`], AR-946), so it is never
/// sized twice; an object's keeps its width, a long value cut, as its card was sized for it when it was
/// placed.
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

/// A member's row as a card or Properties lists it: its stereotypes, then its text, `«Id» + id :
/// Integer` (AR-135, F3).
pub fn member_text(store: &Store, m: Obj) -> String {
    let text = if store.class_of(m).ok() == Some(crate::OPERATION) { operation_text(store, m) } else { attribute_text(store, m) };
    row_text(&stereotypes(store, m), &text)
}

/// The names of the stereotypes applied to `element`, in the order its keywords list them.
pub fn stereotypes(store: &Store, element: Obj) -> Vec<String> {
    crate::applications::applied_to(store, element).into_iter().map(|(s, _)| name(store, s)).collect()
}

/// The names of the stereotypes applied to `element` that a row shows, each [`clip`]ped as it is
/// read, and none read once those read fill a row: it writes the same text as from all the whole
/// names.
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

/// The names of the stereotypes applied to `element`, as the store holds them, shared, never
/// copied: for an eyebrow or a keyword, which shows them whole, written once they are paid for
/// ([`keyword_parts`]).
pub fn shared_stereotypes<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Vec<Arc<str>> {
    crate::applications::applied_to(store, element).into_iter().map(|(s, _)| shared_name(store, s).unwrap_or_default()).collect()
}

/// The parts the keywords of `stereotypes` are written from, in order, in place of the kind's word
/// `kind`: `«`, the kind's own keyword first when it is written as a UML keyword (`interface` of
/// `«interface»`), each name with `, ` between them, and `»`; none when there is no stereotype, so
/// the kind's word stays. Written whole by [`kind_keywords`], or paid for by their lengths before
/// they are copied.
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

/// Stereotypes' names as an element shows them, `«Entity»` or `«Entity, Auditable»`; None for
/// none. A stereotype's name is the model's, never translated.
pub fn stereotype_keywords(stereotypes: &[String]) -> Option<String> {
    keyword_parts("", stereotypes).map(|parts| parts.concat())
}

/// A member's row from its stereotypes' names and its text: `«Id» + id : Integer`, the text alone
/// when it has none (AR-135, F3).
pub fn row_text(stereotypes: &[String], text: &str) -> String {
    match stereotype_keywords(stereotypes) {
        Some(k) => cut(format!("{k} {text}")),
        None => cut(text.to_string()),
    }
}

/// What a classifier's eyebrow says for its stereotypes: their keywords in place of its kind's
/// word `kind` (`«Entity»` for `Class`), a kind written as a UML keyword kept first in the same
/// guillemets (`«interface, Entity»`); None when it has no stereotype, so the kind's word stays.
pub fn kind_keywords(kind: &str, stereotypes: &[String]) -> Option<String> {
    keyword_parts(kind, stereotypes).map(|parts| parts.concat())
}

/// A classifier's eyebrow: its stereotypes in place of its kind's word, as [`kind_keywords`]
/// writes them; the package beside it for an outsider (AR-135, F3). `here` and `away` are the
/// kind's own eyebrow, alone and with the package.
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

/// The compartments of the values set on `c`'s stereotypes, one per stereotype with a value set,
/// headed by its `«Entity»`, when `diagram` shows them (AR-135, F3); none otherwise. They count
/// against `room` as the members do.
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

/// What a classifier's name row says in braces after its name: `final` when nothing may
/// specialize it (AR-137), `leaf` when nothing may redefine it (AR-138), in one pair of braces
/// (`{final, leaf}`); None when it says nothing.
fn braces(store: &Store, c: Obj) -> Option<String> {
    let words: Vec<&str> = [(crate::relations::is_final(store, c), "final"), (crate::relations::is_leaf(store, c), "leaf")]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, w)| w)
        .collect();
    (!words.is_empty()).then(|| format!("{{{}}}", words.join(", ")))
}

/// The package of `c` when it is another than `diagram`'s: `c` is drawn there as an outsider. A
/// nested classifier's package is its owner's (AR-132).
fn elsewhere(store: &Store, c: Obj, diagram: Obj) -> Option<Obj> {
    let here = store.get(diagram, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|o| store.is_alive(*o));
    crate::nesting::home_package(store, c).filter(|p| here.is_some_and(|h| h != *p))
}

/// The name a classifier's card shows on `diagram` (AR-132): its own, or, nested in a classifier
/// the diagram does not show, its owners' names before it, `Order::Priority`, so its context is
/// never lost. With its owner on the diagram the line ending in ⊕ shows whose it is.
pub fn card_name(store: &Store, c: Obj, diagram: Obj) -> String {
    match crate::nesting::classifier_owner(store, c) {
        Some(owner) if !shows(store, diagram, owner) => crate::nesting::qualified_name(store, c),
        _ => name(store, c),
    }
}

/// Whether `diagram` has a node of `element`.
pub fn shows(store: &Store, diagram: Obj, element: Obj) -> bool {
    archforge_diagram::views_of(store, element).2.into_iter().any(|n| archforge_diagram::diagram_of(store, n) == Some(diagram))
}

/// A primitive type's card on `diagram`: the keyword «primitive» in its eyebrow, its package beside
/// it when it is an outsider, and its name, with no compartment, since it has no members.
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

/// An object's card on `diagram` (AR-942): Object in its eyebrow, Link object for a link object
/// (AR-946), its package beside it when it is an outsider, its title, its name and its classifiers,
/// then the value it specifies, cut to a row (AR-926), and its slots (AR-953), but a link object's
/// ends its lines there say ([`ends_drawn_as_line`]), in a compartment it has only while it has a slot;
/// `row_lines` as [`card_on`] takes it.
fn object_card(store: &Store, o: Obj, diagram: Obj, row_lines: bool) -> Card {
    object_card_leaving(store, o, diagram, &ends_drawn_as_line(store, o, diagram), row_lines)
}

/// [`object_card`] with the rows of the slots of the features `lined` left out, ends its line says among
/// them.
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
    // What is left out is slots alone, unless the card has its stereotypes' values too.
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

/// The slots of the object `o` as its card on `diagram` lists them, in the object's order: each as
/// [`crate::objects::slot_text`] writes it, `^` before an inherited feature and the type after one
/// whose type the diagram shows ([`crate::slot_types`]), `^age : Integer = 42`, and two features of one
/// name with their classes, `Person::age = 42`, told apart among all the object's slots, listed or not
/// ([`crate::objects::row_names`]). Two that still read alike, as a file may name a feature
/// `age : Integer`, have their features' ids. A row starts at the
/// card's inset, as a slot has neither a key mark nor a visibility. It says where its value starts, so a
/// card too narrow for it shortens both and hides neither. The slots of the features `left_out`, ends a
/// link object's line says among them, are left out, and so, where `row_lines` says a line of the
/// diagram says a card's row, is a value the diagram draws as a path, a slot whose values are all drawn
/// so having no row ([`crate::slot_paths`]): of a slot's values, those up to the first drawn as none
/// are read to tell.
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
    // The names are apart, but not yet with a mark, a type or a value after them.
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

/// The ends of the link object `o` whose rows its card on `diagram` leaves to its lines there: each end
/// that holds one object ([`crate::links::end_held`]) whose card every line of `o` on `diagram` is
/// drawn to at that end ([`archforge_diagram::drawable`]), its first end at a line's source and its second
/// at its target, as `diagram.connect` draws them. An end of another shape keeps its rows on the card,
/// so that what to mend is in sight; and so does one whose object no line shows there, as after a merge
/// that moved the end on one side and drew the link's line to its old object on the other, or where a
/// line has no card at either side, which the canvas cannot draw.
fn ends_drawn_as_line(store: &Store, o: Obj, diagram: Obj) -> Vec<Obj> {
    use crate::links::{drawn_showing, end_object};
    let Some((lines, ends)) = lines_and_ends(store, o, diagram) else { return Vec::new() };
    let drawn = |end: Obj, side| end_object(store, o, end).is_ok_and(|x| lines.iter().all(|l| drawn_showing(store, *l, side) == Some(x)));
    let sides = [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET];
    ends.into_iter().zip(sides).filter(|(end, side)| drawn(*end, *side)).map(|(end, _)| end).collect()
}

/// The lines of the link `o` on `diagram` and its association's ends, while one is drawn there.
fn lines_and_ends(store: &Store, o: Obj, diagram: Obj) -> Option<(Vec<Obj>, Vec<Obj>)> {
    let a = crate::links::association_of(store, o)?;
    let lines = archforge_diagram::commands::edges_showing(store, diagram, o);
    (!lines.is_empty()).then(|| (lines, crate::nary::ends(store, a)))
}

/// The height of the rows the card of the object `o` on `diagram` lists for what a line there would say,
/// but does not (`left_to_card`), as a file or a merge leaves them: the canvas draws the card that much
/// taller than its node, which was sized while the line said them (AR-946). None for anything else, the
/// cheap tests first, as the canvas asks it of every card.
pub fn rows_given_back(store: &Store, o: Obj, diagram: Obj) -> f32 {
    let Some(features) = left_to_card(store, o, diagram) else { return 0.0 };
    (object_card(store, o, diagram, true).height() - object_card_leaving(store, o, diagram, &features, true).height()).max(0.0)
}

/// The card a node of `c` on `diagram` is sized for: its [`card`], but an object's with the rows a line
/// there would say left out while one of them is left to the card (`left_to_card`), as
/// the canvas draws those rows past its node (AR-946). Told by which rows its lines say, never by a
/// height: on a card at the most rows it lists, an end's row takes an attribute's place and the
/// height stays.
pub fn own_card(store: &Store, c: Obj, diagram: Obj) -> Option<Card> {
    match left_to_card(store, c, diagram) {
        Some(features) => Some(object_card_leaving(store, c, diagram, &features, true)),
        None => card(store, c, diagram),
    }
}

/// The features whose rows the lines on `diagram` would say for the card of the object `o`, while one of
/// them is left to the card: every end of a link object its lines there do not all say
/// ([`ends_drawn_as_line`]), being of another shape than one slot naming one object
/// ([`crate::links::EndShape`]) or naming one no line shows at that end; and the feature of each slot whose
/// every value was drawn as a path there and one's was left at another card
/// ([`crate::slot_paths::left_to_card`], AR-951). None where none is, and for anything but an object.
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

/// An actor's figure on a use case diagram (AR-1073): a stick figure with its name below, wherever its
/// package is, which Properties and Models say.
fn actor_card(store: &Store, a: Obj) -> Card {
    Card {
        eyebrow: Text::said("Actor"),
        title: CardTitle::Named(name(store, a)),
        compartments: Vec::new(),
        more: ("+ {n} more member", "+ {n} more members"),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Stick,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    }
}

/// The size a new node of the actor `a` takes when none is named: [`ACTOR_SIZE`], taller by each
/// further line its name takes, so the figure has its full size over a long name too.
pub fn actor_size(store: &Store, a: Obj) -> (f64, f64) {
    let (width, height) = ACTOR_SIZE;
    let more = stick_name_lines(&name(store, a), width as f32).saturating_sub(1);
    (width, (0..more).fold(height, |tall, _| tall + f64::from(STICK_NAME_LINE)))
}

/// The size a new node of the object `o` takes on `diagram` when none is named: a link object's
/// [`fitted_size`]; any other's its card's height and its title's width, its value's among it
/// (AR-926), with [`OBJECT_SPARE`] between the card's insets, a whole number no less than
/// [`OBJECT_MIN_WIDTH`] and no more than a node may be, its rows cut to it as an object's card is.
pub fn object_size(store: &Store, o: Obj, diagram: Obj) -> (f64, f64) {
    if let Some(size) = fitted_size(store, o, diagram) {
        return size;
    }
    let card = object_card(store, o, diagram, true);
    (title_width(&card), f64::from(card.height()).min(MAX_SIZE))
}

/// The size a node of the link object `o` on `diagram` is stored at to show its own rows whole
/// ([`own_card`]), the one size its card is placed at, connected, disconnected, unplaced beside and
/// grown to (AR-946, `archforge_diagram::commands::fit`): its own rows' height, never the rows its lines
/// there give back, which the canvas draws past it, and the width of its title ([`object_size`]) or of
/// its widest own row ([`Card::rows_width`]), whichever is more, no more than a node may be. None for
/// anything else: an object's card keeps the width it was placed at, a long value cut.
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

/// How wide an object's card is placed for its title, its value's among it ([`object_size`]).
fn title_width(card: &Card) -> f64 {
    f64::from(card.title.width() * OBJECT_SPARE + 2.0 * CARD_INSET).ceil().clamp(OBJECT_MIN_WIDTH, MAX_SIZE)
}

/// The height the card of the link object `l` reaches on `diagram` once each feature of its
/// classifiers that is no end of its link has a value (AR-946): a row more for each without a slot
/// yet, up to the rows a card lists.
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

/// A stereotype's card on its profile's diagram (AR-134, F1): `«stereotype»` in its eyebrow, its
/// name, and its properties as a class's attributes, its extensions' ends left out.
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

/// A metaclass's card on a profile's diagram (AR-134, F1): `«metaclass»` over its UML name, with
/// no compartment.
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

/// An enumeration's card on `diagram`: the keyword «enumeration» in its eyebrow, its package beside
/// it when it is an outsider, its name, and one compartment of its literals in their order, empty
/// when it has none; past [`MAX_CARD_ROWS`] the rest are counted, not listed.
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

/// A binary association's two ends, in its member order; None for an n-ary one, whose ends
/// [`crate::nary::ends`] gives (AR-128).
pub fn member_ends<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj) -> Option<[Obj; 2]> {
    match list(store, a, association::MEMBER_END).as_slice() {
        [first, second] => Some([*first, *second]),
        _ => None,
    }
}

/// The diamond of `o`, an n-ary association or a link of one (AR-128): `title` above it, no rows,
/// and in its eyebrow its stereotypes, or else `kind`, its kind's word (AR-135).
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

/// An n-ary link's diamond on `diagram` (AR-965): its association's, with the link's title while
/// the legs the diagram shows leave it one to name it by ([`shows_name`]).
fn link_diamond(store: &Store, l: Obj, diagram: Obj) -> Card {
    let shown = |s: &Obj| archforge_diagram::views_of(store, *s).1.into_iter().any(|e| archforge_diagram::diagram_of(store, e) == Some(diagram));
    let legs: Vec<Line> = crate::objects::slots(store, l).into_iter().filter(shown).filter_map(|s| line(store, s)).collect();
    let named = shows_name(legs.iter().map(|leg| &leg.ends[1]));
    diamond_card(store, l, "Link", if named { crate::objects::title(store, l) } else { CardTitle::Named(String::new()) })
}

/// Whether a link shows its name with the ends `shown`, those its diagram draws: when exactly one
/// is adorned, by a mark or by a name (UML 2.5.1 §9.8.4, Figures 9.28 to 9.32).
fn shows_name<'a>(shown: impl IntoIterator<Item = &'a End>) -> bool {
    shown.into_iter().filter(|end| end.mark != EndMark::None || end.text.is_some()).count() == 1
}

/// What a line of an association draws for: the association itself, or a link of it, which has an
/// object at each end and so says no multiplicity, no modifiers and no qualifiers (AR-965).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Association,
    Link,
}

/// An association's end `end` as a line draws it at `slot`: an association's with its multiplicity
/// and modifiers, its role held apart ([`LineWords::roles`]); a link's with the end's name.
fn drawn_end<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj, drawn: Drawn, mark: EndMark, slot: &'static str) -> End {
    let text = match drawn {
        Drawn::Association => PropertyValues::modifiers(store, end).end_text(),
        Drawn::Link => link_end_name(store, end),
    };
    End { mark, text: (!text.is_empty()).then_some(text), slot, role: None, qualifiers: Vec::new() }
}

/// The name of the association's end `end` as a link writes it, cut as a row is, with no `/` before
/// a derived end's.
fn link_end_name<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> String {
    cut(clipped_name(store, end))
}

fn binary_ends<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj, ends: [Obj; 2], drawn: Drawn) -> [End; 2] {
    let end = |i: usize, slot| {
        let (here, there) = (ends[i], ends[1 - i]);
        // The diamond sits at the whole: the end opposite the part that aggregates.
        let mark = match aggregation(store, there) {
            AggregationKind::Composite => EndMark::FilledDiamond,
            AggregationKind::Shared => EndMark::HollowDiamond,
            AggregationKind::NoneKind if navigable(store, a, here) => EndMark::OpenArrow,
            AggregationKind::NoneKind => EndMark::None,
        };
        let mut made = drawn_end(store, here, drawn, mark, slot);
        if drawn == Drawn::Association {
            // The qualifier box at the qualified end, its rows in model order (AR-127).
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

/// The leg of the n-ary association `a`'s end `end` (AR-128), or of a link of it: unmarked at the
/// diamond, an open arrow at the end when `a` navigates to it, its words beside it.
fn leg_line<S: crate::reads::Reads + ?Sized>(store: &S, a: Obj, end: Obj, drawn: Drawn) -> Line {
    let mark = if navigable(store, a, end) { EndMark::OpenArrow } else { EndMark::None };
    // A leg is its end's: the end's stereotypes sit at its middle (AR-135).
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

/// Whether the association navigates to its end `end`: a class or an interface owns the end, or the
/// association lists it as navigable. An association class is a class too, but the ends it owns as
/// an association are not its attributes: only an end in another list of a classifier's counts.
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

/// The classes an association, an association class, a generalization, a dependency, an interface
/// realization, a template binding or an extension joins, as its line runs: a realization from its
/// implementing class to its interface, a template binding from its bound element to its template,
/// an extension from its stereotype to its metaclass; and the packages a package import joins, from
/// the importing package to the imported one (AR-591), and a package merge, from the receiving
/// package to the merged one (AR-612).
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
        // An extension runs from its stereotype to the metaclass it extends (AR-134).
        c if c == crate::EXTENSION => crate::profiles::extension_ends(store, element),
        c if c == TEMPLATE_BINDING => Some((crate::templates::bound_element(store, element)?, crate::bindings::template_of(store, element)?)),
        c if c == PACKAGE_IMPORT => {
            Some((one(store, element, package_import::IMPORTING_NAMESPACE)?, one(store, element, package_import::IMPORTED_PACKAGE)?))
        }
        c if c == PACKAGE_MERGE => {
            Some((one(store, element, package_merge::RECEIVING_PACKAGE)?, one(store, element, package_merge::MERGED_PACKAGE)?))
        }
        _ => None,
    }
}

/// The kind of relationship a line is drawn for, read off its element with the line
/// ([`LineWords::kind`]): each line [`line()`] draws has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// An n-ary association's leg, from its diamond to one of its classes (AR-128).
    Leg,
    Association,
    AssociationClass,
    Extension,
    Generalization,
    Dependency,
    InterfaceRealization,
    TemplateBinding,
    /// A binary link, between two objects (AR-965).
    Link,
    /// An n-ary link's leg, from its diamond to one of its objects.
    LinkLeg,
    /// A public package import, which passes the imported members on.
    PackageImport,
    /// A private package import, which keeps the imported members to the importing package.
    PackageAccess,
    PackageMerge,
}

impl LineKind {
    /// The keyword the kind generates, which its line writes first at its middle, its stereotypes'
    /// following in the same guillemets ([`LineWords::written`]), as [`kind_keywords`] puts a
    /// kind's keyword first (`«import, Audited»`): a package import's `«import»`, a package
    /// access's `«access»` and a package merge's `«merge»`, as UML writes them, so never
    /// translated; none for any other kind.
    pub fn keyword(self) -> Option<&'static str> {
        match self {
            LineKind::PackageImport => Some("«import»"),
            LineKind::PackageAccess => Some("«access»"),
            LineKind::PackageMerge => Some("«merge»"),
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

/// The kind of the package relationship `r`: a package merge (AR-612), or a package import
/// (AR-591) by its visibility, a visibility no import takes, which only a project edited by hand
/// holds, no access either.
fn package_kind<S: crate::reads::Reads + ?Sized>(store: &S, r: Obj) -> LineKind {
    let private =
        || matches!(store.get(r, package_import::VISIBILITY), Ok(Value::Enum(v)) if VisibilityKind::from_index(v) == Some(VisibilityKind::Private));
    match store.class_of(r) {
        Ok(c) if c == PACKAGE_MERGE => LineKind::PackageMerge,
        _ if private() => LineKind::PackageAccess,
        _ => LineKind::PackageImport,
    }
}

/// Which line an element draws, read without drawing it: an n-ary association's end its leg, with
/// its association; an association with two member ends its own, with them.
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
}

/// The line `element` draws, by its metatype; none for one that draws no line, as an n-ary
/// association or a link of one, whose diamond is a card, does not, nor an object or its slot. A
/// slot's value drawn as a path is its feature's.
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
        _ => return None,
    })
}

/// Whether `element` is one element drawn as a line and a card tied to it: an association class
/// (AR-125), or a link object (AR-946).
pub fn is_line_with_card<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> bool {
    store.class_of(element).ok() == Some(ASSOCIATION_CLASS) || crate::links::is_link_object(store, element)
}

/// The title a binary link's line writes at its middle, `: Job` underlined, while exactly one end it
/// draws is adorned; none for anything else.
pub fn link_title(store: &Store, l: Obj) -> Option<CardTitle> {
    let Some(Shape::Link(a, ends)) = shape(store, l) else { return None };
    shows_name(&binary_ends(store, a, ends, Drawn::Link)).then(|| crate::objects::title(store, l))
}

/// The line `element` draws on `diagram`: [`line()`], a binary link's title written also while the
/// diagram draws a slot's path between its two objects, so the two read apart (AR-951). A link
/// object's line writes its title by the same two rules where the diagram does not show its card,
/// and none where it does, its card saying it. No path is looked for where `row_lines` says no line of
/// the diagram says a card's row ([`card_on`]).
pub fn line_on(store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
    let Some(words) = line_words(store, element) else { return slot_path_line(store, element) };
    let link = words.kind == LineKind::Link;
    let mut line = words.copied();
    // A link that is no object writes its title already while one end alone is adorned.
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

/// Whether `element` draws a line, read without drawing it: [`line()`] gives one exactly when it does.
pub fn draws_line<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> bool {
    shape(store, element).is_some()
}

/// The line of an association, an association class (an association's line: its card is drawn
/// apart), a link, a generalization, a dependency, an interface realization, a package import or a
/// package merge.
pub fn line(store: &Store, element: Obj) -> Option<Line> {
    line_words(store, element).map(LineWords::copied).or_else(|| slot_path_line(store, element))
}

/// The path the value `v` of a slot is drawn as: solid, an open arrow at the object it names and the
/// slot's name there, the one its card's row has ([`crate::objects::row_name`]); none for anything else.
fn slot_path_line(store: &Store, v: Obj) -> Option<Line> {
    let name = crate::objects::row_name(store, crate::slot_paths::slot_of(store, v)?);
    let at = End { text: (!name.is_empty()).then_some(name), slot: "to_end", ..End::marked(EndMark::OpenArrow) };
    Some(Line { ends: [End::marked(EndMark::None), at], status: None, ..Line::default() })
}

/// An end's role as its line writes it, the end's name held as the store holds it, shared: `/`
/// before it when the end is derived, cut as a row is ([`PropertyValues::end_role`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    pub derived: bool,
    pub name: Arc<str>,
}

impl Role {
    /// The role of `end`; none when it has neither a name nor the derived flag.
    fn of<S: crate::reads::Reads + ?Sized>(store: &S, end: Obj) -> Option<Role> {
        let role = Role { derived: crate::modifiers::is_derived(store, end), name: shared_name(store, end).unwrap_or_default() };
        (role.derived || !role.name.is_empty()).then_some(role)
    }

    /// A derived role as it is written, cut, from no more of its name than it shows; none for one
    /// written as its name whole.
    pub fn cut(&self) -> Option<String> {
        self.derived.then(|| cut(format!("/{}", clip(&self.name))))
    }
}

/// A line as [`line()`] draws it, but for the words no cut bounds, held as the store holds them,
/// shared, for a caller that pays for them before it copies them ([`LineWords::written`]): the
/// keyword it writes at its middle, its kind's own ([`LineKind::keyword`]) and the names of the
/// stereotypes applied to it, and each end's role.
#[derive(Clone, Debug, PartialEq)]
pub struct LineWords {
    /// The line, with no keyword and no role.
    pub line: Line,
    pub kind: LineKind,
    pub stereotypes: Vec<Arc<str>>,
    pub roles: [Option<Role>; 2],
}

impl LineWords {
    /// The line with its words written in by `copy`, each from the parts it is made of, which a
    /// caller may refuse.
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

    /// The line with its words copied whole.
    pub fn copied(self) -> Line {
        match self.written(|parts| Ok::<_, Infallible>(parts.concat())) {
            Ok(line) => line,
            Err(never) => match never {},
        }
    }
}

/// The line `element` draws ([`line()`]), its keyword and roles held apart ([`LineWords`]). A
/// link's title is in the line already. None for a slot's value drawn as a path, whose name only the
/// live store tells apart ([`line()`]).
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
        // An extension: a solid line with a filled triangle at the metaclass (AR-134, F1).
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
        Shape::Dependency => Line {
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
        // Thin in the muted ink as a generalization is, but dashed: realizing is not specializing.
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
        // Dashed with an open arrow at the template, as a dependency's, and labelled «bind» with its
        // substitutions: a binding is neither a dependency nor a realization (AR-131).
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
        // Dashed with an open arrow at the imported or the merged package, as a dependency's, and
        // labelled with its keyword first, `«import»` or `«access»` (AR-591), `«merge»` (AR-612):
        // neither is a dependency. The problems shown on it badge it (400-10b).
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

/// The text slots a label of an association or a dependency may show; an association class's line
/// its ends' alone, its name being on its card; a template binding's its `«bind»` label, in the
/// name's slot, as it has no name. A link's are its ends' names: its own name is the line's title,
/// never a label (AR-965). A package import's line has none, nor a package merge's: neither
/// has a name, and its keyword is written as a stereotype is (AR-591, AR-612).
pub fn text_slots(class: archforge_mof::ClassId) -> &'static [&'static str] {
    if class == ASSOCIATION {
        &["name", "from_end", "to_end", "from_role", "to_role"]
    } else if class == ASSOCIATION_CLASS {
        &["from_end", "to_end", "from_role", "to_role"]
    } else if class == DEPENDENCY || class == TEMPLATE_BINDING {
        &["name"]
    } else if class == crate::PROPERTY {
        // An n-ary association's leg: its end's texts at the class (AR-128).
        &["to_end", "to_role"]
    } else if class == INSTANCE_SPECIFICATION {
        &["from_end", "to_end"]
    } else if class == crate::SLOT || class == crate::INSTANCE_VALUE {
        &["to_end"]
    } else {
        &[]
    }
}

/// The text of an association's, an association class's or a dependency's slot a label shows: an
/// end's role and its text after it, as [`end_role`] and [`end_text`] write them, and a link's
/// end's name.
pub fn slot_text(store: &Store, element: Obj, slot: &str) -> String {
    let end = |i: usize| member_ends(store, element).map(|e| e[i]);
    let ends = store.class_of(element).is_ok_and(crate::is_association);
    // An n-ary association's leg writes its own end's texts (AR-128).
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

/// The most lines of a constraint's expression its note lists.
const MAX_EXPRESSION_LINES: usize = 64;

/// A constraint as `diagram` shows it (AR-133): braces, its one row `{expression}` as written; or a
/// constraint note, `Constraint · not evaluated` in its eyebrow, its name, and its expression's
/// lines between braces, as written. The expression is never read for meaning.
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

/// A package as a tabbed card: its name, which its tab shows, over a thumbnail of its own diagram
/// that the canvas draws (AR-113), so it lists no rows; and the names of its owners, which say where
/// it lives (AR-564).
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

/// The names of the packages that own the package `p`, from the model's root down to its parent:
/// empty for the root, which has none. At most [`MAX_OWNERS`] of them, the nearest kept, since a
/// card is built every frame.
pub(crate) fn owner_path(store: &Store, p: Obj) -> Vec<String> {
    let mut owners = Vec::new();
    let mut at = p;
    while owners.len() < MAX_OWNERS {
        let Some(owner) = crate::commands::package_of(store, at) else { break };
        owners.push(name(store, owner));
        at = owner;
    }
    owners.reverse();
    owners
}
