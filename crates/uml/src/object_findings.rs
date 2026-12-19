//! The objects' findings for UML's one findings source (AR-939): what in a snapshot, its objects
//! and its links, is provably wrong against the class model, and nothing else, so an example that
//! says only part of what it could stays right. The class model changes freely (D4): an attribute
//! retyped or narrowed below the values objects set goes through, and what no longer fits is listed
//! here.
//!
//! - [`SLOT_TYPE`], `object.slot.type`: a value that is none of its feature's type, a finding each.
//! - [`SLOT_UPPER`], `object.slot.upper`: more values than the feature's upper bound, nulls left out.
//! - [`SLOT_UNIQUE`], `object.slot.unique`: one value twice in a unique feature, nulls left out, a
//!   finding per slot about the first value that surely comes again. Of a type of numbers, a whole
//!   number is one value however it was typed.
//! - [`SLOT_FEATURE`], `object.slot.feature`: a slot of a feature none of the classifiers has,
//!   declared or inherited, or of an inherited one that one of them redefines.
//! - [`SLOT_REPEATED`], `object.slot.repeated`: several slots of one feature, all named.
//! - [`LINK_TYPE`], `link.end.type`: an object at a link's end that is no instance of the end's type.
//! - [`LINK_UPPER`], `link.end.upper`: objects joined to more objects at the end across from them than
//!   its upper bound allows.
//! - [`LINK_SHAPE`], `link.end.shape`: a link's end that has several slots, or one that does not hold
//!   one value naming an object, about the link and the end ([`crate::links::EndShape`]); such an end
//!   is no object's, so it is neither typed nor counted. An end without a slot is not given yet, which
//!   is no finding.
//! - [`LINK_LINE`], `link.end.line`: a line of a link, on any diagram, that ends at the card of another
//!   object than its end holds, or at any card where its end is not given yet, or at no card of its
//!   diagram whatever its end holds, so that it cannot be drawn ([`archforge_diagram::drawable`]), or an
//!   n-ary link's leg that starts at another card than its own diamond: about the link, the end, the
//!   line, the card at its side that is elsewhere, or the line itself where it has none there, what
//!   that side should show, which carries the side (the link itself
//!   at a leg's start, its own diamond; the end itself where it names no object yet; else the object
//!   it names), and what that card shows where it shows something, as a note shows nothing.
//! - [`VALUE_TYPE`], `object.value.type`: an object's own value (AR-926) that is of none of its
//!   classifiers, which `uml.object.set` refuses and a file may hold. An object of none has no type to
//!   fit, a literal's value is its own, never one of its enumeration's, and a link has none.
//!
//! Each is a violation. The three type rules give an unresolved finding instead where the model cannot
//! tell (`Fit::Unknown`), [`VALUE_TYPE`] where it cannot for one classifier and the others misfit: a
//! value of a data type or of a primitive type of the model's own, an expression, an instance without a
//! classifier, a type that is a template's parameter or a UML metaclass. [`SLOT_UPPER`] gives one where a slot of a bounded feature holds an expression and its other
//! values keep the bound, as an expression may give no value or several, and [`SLOT_UNIQUE`] where only expressions repeat, as two alike may give two values.
//! Never a finding: a feature without a slot, a link's end's among them, fewer values or links than the lower bound,
//! an instance of a classifier that specializes the type, realizes it or substitutes for it, a literal
//! the type inherits, a number the type has however it was typed, a value repeated where the feature is
//! not unique.
//!
//! Read are the instances whose classifiers and features are guarded (`crate::objects::guarded`):
//! objects, links, those no package holds, and literals, as a file may give one slots. A literal is
//! not asked which features it may have, and a link's slot for an end is not asked how many values it
//! holds, as the end's bounds count links. [`LINK_UPPER`] reads them as UML 2.5.1 §11.5.3.1 does: for
//! objects at all ends but one, how many objects links join them to at that one, each counted once where
//! that end is unique, however many links join it, and once for each link where it is not. It leaves out
//! a link without an object at some end or with several. The bound across from a qualified end counts
//! the links of one qualifier value, which no link holds, so it is passed only by more than it allows
//! under every value together: by any link where it is 0, and never where the values have no end the
//! model tells, as a String's.
//!
//! A link object, an association class's instance (UML 2.5.1 §11.5.3.2), is read as both (AR-946): its
//! slots for the ends as a link's, counted against the ends' bounds with the association class's other
//! links, and its attributes' as an object's. One limit: the links of an association that specializes
//! another count for their own association alone, though each is a link of the general one too.
//!
//! A finding is about the instance first, then its slot, the feature, the value and what the value
//! names; for [`VALUE_TYPE`], the instance, its value and what that names; for [`SLOT_REPEATED`], the
//! instance, the feature and each of its slots; for [`LINK_UPPER`], the objects at the other ends, the
//! end and its links. Each reads by its path (`crate::defaults::path_with`), an object without a name as
//! `: Person`. A data value is checked as an object is, its slots by these rules (AR-949), and reads by
//! the slot that holds it, `Shop::ann::address::street`: its findings are listed with the package of the
//! object or the link that holds it.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, cmd};
use archforge_mof::{Obj, Store, TypeRef};
use serde_json::Value as Json;

use crate::commands::{fail, has_packages, id_of};
use crate::defaults::path_with;
use crate::effective::Inspected;
use crate::findings::{Finding, FindingStatus};
use crate::objects::{classifiers_of, guarded, instance_of, slots, specification, values_of};
use crate::pages::{current_cursor, findings_page, offset_in};
use crate::relations::specializes;
use crate::slots::{feature_of, redefined_in, slottable_features, with_generals};
use crate::values::{Key, Value, ValueForm, key, stored};
use crate::{
    ASSOCIATION, ASSOCIATION_CLASS, CLASS, ENUMERATION, ENUMERATION_LITERAL, INSTANCE_SPECIFICATION, INTERFACE, LITERAL_INTEGER,
    LITERAL_UNLIMITED_NATURAL, PACKAGE, PROPERTY, SLOT, VALUE_SPECIFICATION, multiplicity_element, typed_element,
};

/// A value that is none of its feature's type.
pub const SLOT_TYPE: &str = "object.slot.type";
/// A slot of more values than its feature's upper bound.
pub const SLOT_UPPER: &str = "object.slot.upper";
/// One value twice in a slot of a unique feature.
pub const SLOT_UNIQUE: &str = "object.slot.unique";
/// A slot of a feature none of its object's classifiers has.
pub const SLOT_FEATURE: &str = "object.slot.feature";
/// Several slots of one feature on one object.
pub const SLOT_REPEATED: &str = "object.slot.repeated";
/// An object at a link's end that is no instance of the end's type.
pub const LINK_TYPE: &str = "link.end.type";
/// Objects joined to more objects at the end across from them than its upper bound.
pub const LINK_UPPER: &str = "link.end.upper";
/// A link's end that has several slots, or one that does not name one object ([`crate::links::EndShape`]).
pub const LINK_SHAPE: &str = "link.end.shape";
/// A line of a link that ends at a card of another object than its end holds
/// ([`crate::links::stale_lines`]).
pub const LINK_LINE: &str = "link.end.line";

/// An object's own value that is of none of its classifiers.
pub const VALUE_TYPE: &str = "object.value.type";

/// Every rule of the objects and the links, which `uml.object.findings` lists.
pub const RULES: [&str; 10] =
    [SLOT_TYPE, SLOT_UPPER, SLOT_UNIQUE, SLOT_FEATURE, SLOT_REPEATED, LINK_TYPE, LINK_UPPER, LINK_SHAPE, LINK_LINE, VALUE_TYPE];

/// The most characters of a value a finding's path gives.
const VALUE_SHOWN: usize = 40;

/// Whether a value is of a type, as far as the model tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Fits,
    Misfits,
    /// The model does not say, as for an expression, which nothing evaluates.
    Unknown,
}

impl Fit {
    /// What a type rule says of it: a misfit is a violation, what cannot be told is unresolved, and a
    /// value that fits is no finding.
    fn status(self) -> Option<FindingStatus> {
        match self {
            Fit::Fits => None,
            Fit::Misfits => Some(FindingStatus::Violation),
            Fit::Unknown => Some(FindingStatus::Unresolved),
        }
    }
}

/// Whether the value specification `v` is a value of the type `ty`.
fn fit(store: &Store, ty: Option<Obj>, v: Obj) -> Fit {
    let value = stored(store, v);
    let Some(ty) = ty.filter(|_| value != Some(Value::Null)) else { return Fit::Fits };
    if crate::templates::is_parameter_element(store, ty) || crate::profiles::is_metaclass(store, ty) {
        return Fit::Unknown;
    }
    let fits = match value {
        None | Some(Value::Null | Value::Opaque(_)) => return Fit::Unknown,
        Some(Value::Literal(i)) if has_literal(store, ty, i) => true,
        Some(Value::Instance(i) | Value::Literal(i)) => {
            let classifiers = classifiers_held(store, i);
            if classifiers.is_empty() {
                return Fit::Unknown;
            }
            instance_of(store, &classifiers, ty)
        }
        Some(literal) => match ValueForm::of(store, Some(ty)) {
            // A number is of every type that has it, however it was typed.
            ValueForm::Integer => match literal {
                Value::Integer(_) | Value::Unlimited(Some(_)) => true,
                Value::Real(n) => n.fract() == 0.0,
                _ => false,
            },
            ValueForm::Real => matches!(literal, Value::Real(_) | Value::Integer(_) | Value::Unlimited(Some(_))),
            ValueForm::Boolean => matches!(literal, Value::Boolean(_)),
            ValueForm::UnlimitedNatural => match literal {
                Value::Unlimited(_) => true,
                Value::Integer(n) => n >= 0,
                Value::Real(n) => n >= 0.0 && n.fract() == 0.0,
                _ => false,
            },
            ValueForm::String => matches!(literal, Value::String(_)),
            ValueForm::Enumeration(_) => false,
            ValueForm::Opaque if store.class_of(ty).is_ok_and(|c| [CLASS, INTERFACE, ASSOCIATION_CLASS].contains(&c)) => false,
            // A data type, or a primitive type of the model's own: nothing says how its values are written.
            ValueForm::Opaque => return Fit::Unknown,
        },
    };
    if fits { Fit::Fits } else { Fit::Misfits }
}

/// Whether `v`, the value an instance of `classifiers` specifies, is of one of them: it fits one, or
/// there are none; it misfits every one; or else that cannot be told.
fn fit_one_of(store: &Store, classifiers: &[Obj], v: Obj) -> Fit {
    let each: Vec<Fit> = classifiers.iter().map(|c| fit(store, Some(*c), v)).collect();
    if each.is_empty() || each.contains(&Fit::Fits) {
        Fit::Fits
    } else if each.contains(&Fit::Unknown) {
        Fit::Unknown
    } else {
        Fit::Misfits
    }
}

/// Whether the literal `i` is a value of the enumeration `ty`: its own, one it inherits (UML 2.5.1
/// §10.2.3), or one of an enumeration whose values are its values too.
fn has_literal(store: &Store, ty: Obj, i: Obj) -> bool {
    let of = classifiers_held(store, i);
    of.iter().any(|e| specializes(store, ty, *e)) || instance_of(store, &of, ty)
}

/// What the instance `i` is an instance of: its classifiers, or the enumeration that holds a literal.
fn classifiers_held(store: &Store, i: Obj) -> Vec<Obj> {
    if store.class_of(i).ok() == Some(ENUMERATION_LITERAL) {
        store.container(i).ok().flatten().map(|(e, _)| e).filter(|e| store.class_of(*e).ok() == Some(ENUMERATION)).into_iter().collect()
    } else {
        classifiers_of(store, i)
    }
}

/// What a check asks of a feature: an attribute, a qualifier or an association's end.
struct Asked {
    ty: Option<Obj>,
    /// The most values it takes; none for many, and for a bound no literal gives, which cannot be told.
    upper: Option<u64>,
    unique: bool,
}

impl Asked {
    fn of(store: &Store, feature: Obj) -> Asked {
        let one = |prop| store.get(feature, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x));
        let told = one(multiplicity_element::UPPER_VALUE).is_none_or(|v| store.class_of(v).ok() == Some(LITERAL_UNLIMITED_NATURAL));
        Asked {
            ty: one(typed_element::TYPE),
            upper: crate::modifiers::bounds(store, feature).1.filter(|_| told),
            unique: crate::modifiers::flags(store, feature).3,
        }
    }
}

/// Whether an instance of `classifiers` has `feature` though [`slottable_features`] does not give it:
/// an end of an association, which classifies a link, its own or of one it specializes, or a private end
/// of an association class it specializes; or an attribute of a classifier of a kind no command gives
/// attributes ([`crate::members::member_lists`]), such as an enumeration in a file. One that the same
/// classifier redefines is replaced, as an attribute is.
fn has_otherwise(store: &Store, classifiers: &[Obj], feature: Obj, redefined: &mut BTreeMap<(Obj, Obj), bool>) -> bool {
    let holder = store.container(feature).ok().flatten().map(|(c, _)| c);
    let gives = |g: Obj| {
        let end = store.class_of(g).is_ok_and(|c| [ASSOCIATION, ASSOCIATION_CLASS].contains(&c)) && crate::nary::ends(store, g).contains(&feature);
        end || (holder == Some(g) && crate::members::member_lists(store, g).is_none())
    };
    // The links of an association ask alike, so each classifier is asked once of a feature.
    classifiers
        .iter()
        .any(|c| with_generals(store, *c).any(gives) && !*redefined.entry((*c, feature)).or_insert_with(|| redefined_in(store, *c, feature)))
}

/// The ends of the associations and association classes among `classifiers` and of those they
/// specialize, which a link's slots, a link object's among them, name its objects at.
fn link_ends_of(store: &Store, classifiers: &[Obj]) -> BTreeSet<Obj> {
    let associations = classifiers.iter().filter(|c| store.class_of(**c).is_ok_and(crate::is_association));
    associations.flat_map(|a| with_generals(store, *a)).flat_map(|a| crate::nary::ends(store, a)).collect()
}

/// What each line of the link `l` that ends at another card than its end holds is about
/// ([`crate::links::stale_lines`]): the link, its end, the line, the card at the line's side that is
/// elsewhere, the line itself where it has no card of its diagram there, so that it cannot be drawn
/// ([`archforge_diagram::drawable`]), then what that side should show,
/// which carries the side: the link itself at an n-ary link's leg's start, its own diamond, the end
/// itself where it names no object yet, else the object it names; then what the card shows where it
/// shows something.
fn lines_elsewhere(store: &Store, l: Obj) -> Vec<Vec<Obj>> {
    let about = |stale: crate::links::StaleLine| {
        let card = stale.card.unwrap_or(stale.line);
        let should = if stale.side == archforge_diagram::edge::SOURCE && crate::links::is_nary(store, l) {
            l
        } else {
            crate::links::end_object(store, l, stale.end).unwrap_or(stale.end)
        };
        [[l, stale.end, stale.line, card, should].as_slice(), stale.shows.as_slice()].concat()
    };
    crate::links::stale_lines(store, l).into_iter().map(about).collect()
}

/// The findings of the objects and the links in `store` read at `at`.
pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    let (mut out, mut links, mut redefined) = (Vec::new(), BTreeMap::<Obj, BTreeSet<Obj>>::new(), BTreeMap::new());
    let mut given = BTreeMap::<Vec<Obj>, (BTreeSet<Obj>, BTreeSet<Obj>)>::new();
    let mut find = |rule, status, about: &[Obj]| out.extend(finding(store, at, rule, status, about));
    for o in store.alive().filter(|o| guarded(store, *o)) {
        let literal = store.class_of(o).ok() == Some(ENUMERATION_LITERAL);
        let value = specification(store, o).filter(|_| !literal && !crate::links::by_association(store, o));
        let held = slots(store, o);
        if held.is_empty() && value.is_none() {
            // A link given no end yet is no finding, but its line drawn to a card is.
            if crate::links::is_link(store, o) {
                for about in lines_elsewhere(store, o) {
                    find(LINK_LINE, FindingStatus::Violation, &about);
                }
            }
            continue;
        }
        let classifiers = classifiers_of(store, o);
        if let Some(v) = value
            && let Some(status) = fit_one_of(store, &classifiers, v).status()
        {
            find(VALUE_TYPE, status, &about_value(store, &[o], v));
        }
        // A file may give a link several associations; it counts for each, an association class's too.
        for a in classifiers.iter().filter(|c| store.class_of(**c).is_ok_and(crate::is_association)) {
            links.entry(*a).or_default().insert(o);
        }
        // Many objects share their classifiers, so what those give is read once for a check.
        let (slottable, ends) = given
            .entry(classifiers.clone())
            .or_insert_with(|| (slottable_features(store, &classifiers).into_iter().collect(), link_ends_of(store, &classifiers)));
        let mut of_feature = BTreeMap::<Obj, Vec<Obj>>::new();
        // The ends it holds a slot for: an end not yet given is no finding, as a missing slot is not.
        let mut at_ends = BTreeSet::new();
        for s in held {
            let Some(f) = feature_of(store, s) else { continue };
            if ends.contains(&f) {
                at_ends.insert(f);
            }
            if !literal && !slottable.contains(&f) && !has_otherwise(store, &classifiers, f, &mut redefined) {
                find(SLOT_FEATURE, FindingStatus::Violation, &[o, s, f]);
            }
            // A link's end is read whole, once, below.
            if ends.contains(&f) {
                continue;
            }
            of_feature.entry(f).or_default().push(s);
            let asked = Asked::of(store, f);
            for v in values_of(store, s) {
                if let Some(status) = fit(store, asked.ty, v).status() {
                    find(SLOT_TYPE, status, &about_value(store, &[o, s, f], v));
                }
            }
            let numeric = matches!(ValueForm::of(store, asked.ty), ValueForm::Integer | ValueForm::Real | ValueForm::UnlimitedNatural);
            let told = |v| if numeric { as_number(key(store, v)) } else { key(store, v) };
            let said: Vec<(Obj, Key)> = values_of(store, s).map(|v| (v, told(v))).filter(|(_, k)| *k != Key::Null).collect();
            // An expression may give no value or several (UML 2.5.1 §8.6.22), which nothing evaluates, so
            // one alone may pass any bound.
            let sure = said.iter().filter(|(_, k)| !matches!(k, Key::Opaque { .. } | Key::Unread(_))).count();
            if let Some(upper) = asked.upper {
                if count(sure) > upper {
                    find(SLOT_UPPER, FindingStatus::Violation, &[o, s, f]);
                } else if sure < said.len() {
                    find(SLOT_UPPER, FindingStatus::Unresolved, &[o, s, f]);
                }
            }
            let mut seen = HashSet::new();
            let again: Vec<&(Obj, Key)> = said.iter().filter(|(_, k)| asked.unique && !seen.insert(k)).collect();
            // Two expressions alike may give two values, which nothing evaluates.
            let proven = again.iter().find(|(_, k)| !matches!(k, Key::Opaque { .. }));
            let status = if proven.is_some() { FindingStatus::Violation } else { FindingStatus::Unresolved };
            if let Some((v, _)) = proven.or(again.first()) {
                find(SLOT_UNIQUE, status, &about_value(store, &[o, s, f], *v));
            }
        }
        for (f, held) in of_feature.into_iter().filter(|(_, held)| held.len() > 1) {
            find(SLOT_REPEATED, FindingStatus::Violation, &[&[o, f], held.as_slice()].concat());
        }
        // Each end it holds a slot for, of its associations or of those they specialize.
        for end in at_ends {
            match crate::links::end_held(store, o, end) {
                Ok(at) => {
                    if let Some(status) = fit(store, Asked::of(store, end).ty, at.value).status() {
                        find(LINK_TYPE, status, &about_value(store, &[o, at.slot, end], at.value));
                    }
                }
                Err(_) => find(LINK_SHAPE, FindingStatus::Violation, &[o, end]),
            }
        }
        for about in lines_elsewhere(store, o) {
            find(LINK_LINE, FindingStatus::Violation, &about);
        }
    }
    let mut literals = BTreeMap::new();
    for (a, of) in links {
        for about in crowded(store, a, &of, &mut literals) {
            find(LINK_UPPER, FindingStatus::Violation, &about);
        }
    }
    out
}

/// `key` with a whole number as an Integer, or as a natural number past the largest one, whichever kind
/// of literal gives it, as a Real's 4 and an Integer's are one value of a type of numbers.
fn as_number(key: Key) -> Key {
    let digits = match key {
        // Written to no decimals, a whole Real gives every digit it has, where its shortest form rounds.
        Key::Real(bits) if f64::from_bits(bits).fract() == 0.0 => format!("{:.0}", f64::from_bits(bits)),
        Key::Unlimited(Some(n)) => n.to_string(),
        _ => return key,
    };
    digits.parse().map(Key::Integer).or_else(|_| digits.parse().map(|n| Key::Unlimited(Some(n)))).unwrap_or(key)
}

/// What a finding of the value `v` is about: `held`, its instance, then the slot and the feature that
/// hold it where a slot does, then the value and the instance it names.
fn about_value(store: &Store, held: &[Obj], v: Obj) -> Vec<Obj> {
    let named = match stored(store, v) {
        Some(Value::Instance(i) | Value::Literal(i)) => Some(i),
        _ => None,
    };
    held.iter().copied().chain([v]).chain(named).collect()
}

/// `n` as a bound counts.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Where `links`, the links of the association `a`, pass an end's upper bound: for each the objects at
/// the other ends, in the ends' order, the end and the links that join them to it, by UUID.
fn crowded(store: &Store, a: Obj, links: &BTreeSet<Obj>, literals: &mut BTreeMap<Obj, u64>) -> Vec<Vec<Obj>> {
    let ends = crate::nary::ends(store, a);
    let joined = |l: &Obj| Some((*l, ends.iter().map(|end| crate::links::end_object(store, *l, *end).ok()).collect::<Option<Vec<Obj>>>()?));
    let joined: Vec<(Obj, Vec<Obj>)> = links.iter().filter_map(joined).collect();
    let mut out = Vec::new();
    for (i, end) in ends.iter().enumerate() {
        let of = Asked::of(store, *end);
        let Some(upper) = of.upper else { continue };
        let most = std::cell::LazyCell::new(|| {
            let across = ends.iter().enumerate().filter(|(j, _)| *j != i);
            most_under(store, upper, across.flat_map(|(_, e)| crate::qualifiers::qualifiers(store, *e)), literals)
        });
        let mut groups = BTreeMap::<Vec<Obj>, Vec<(Obj, Obj)>>::new();
        for (l, objects) in &joined {
            let others = objects.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| *o).collect();
            if let Some(here) = objects.get(i) {
                groups.entry(others).or_default().push((*here, *l));
            }
        }
        for (others, across) in groups {
            let n = if of.unique { across.iter().map(|(here, _)| here).collect::<BTreeSet<_>>().len() } else { across.len() };
            if count(n) > upper && most.is_some_and(|most| count(n) > most) {
                let mut by: Vec<Obj> = across.into_iter().map(|(_, l)| l).collect();
                by.sort_by_key(|l| store.uuid(*l).ok());
                out.push(others.into_iter().chain([*end]).chain(by).collect());
            }
        }
    }
    out
}

/// The most objects links join to the same ones at an end bounded by `upper` across from `qualifiers`:
/// `upper` for each combination of values they can have. None where that has no end the model tells.
fn most_under(store: &Store, upper: u64, mut qualifiers: impl Iterator<Item = Obj>, literals: &mut BTreeMap<Obj, u64>) -> Option<u64> {
    if upper == 0 {
        return Some(0);
    }
    qualifiers.try_fold(upper, |most, q| most.checked_mul(values_of_qualifier(store, q, literals)?))
}

/// How many ways the qualifier `q` can be filled: as many collections of its type's values as its
/// multiplicity takes, the empty one where it need not have any, each kept in order where it is ordered
/// and without a value twice where it is unique. None where the model does not tell, as for a String,
/// for a qualifier that may repeat a value without an upper bound and for an enumeration without
/// literals yet, and where there are too many to count.
fn values_of_qualifier(store: &Store, q: Obj, literals: &mut BTreeMap<Obj, u64>) -> Option<u64> {
    let asked = Asked::of(store, q);
    if asked.upper == Some(0) {
        // A qualifier that takes no value is filled in one way, the empty one, whatever its type.
        return Some(1);
    }
    if asked.ty.is_some_and(|ty| crate::templates::is_parameter_element(store, ty)) {
        return None;
    }
    let values = match ValueForm::of(store, asked.ty) {
        ValueForm::Boolean => 2,
        // Counted once for a check, as many associations may share the type.
        ValueForm::Enumeration(e) => *literals.entry(e).or_insert_with(|| {
            count(store.alive().filter(|i| store.class_of(*i).ok() == Some(ENUMERATION_LITERAL) && has_literal(store, e, *i)).count())
        }),
        _ => return None,
    };
    let lower = store.get(q, multiplicity_element::LOWER_VALUE).ok().and_then(|v| v.as_ref()).filter(|v| store.is_alive(*v));
    let told = lower.is_none_or(|v| store.class_of(v).ok() == Some(LITERAL_INTEGER));
    let lower = if told { u32::try_from(crate::modifiers::bounds(store, q).0).ok()? } else { 0 };
    let (_, _, ordered, unique) = crate::modifiers::flags(store, q);
    // A unique qualifier holds each value once at most, so it holds no more than there are, bound or not.
    let upper = if unique { Some(asked.upper.map_or(values, |upper| upper.min(values))) } else { asked.upper };
    let upper = upper.and_then(|upper| u32::try_from(upper).ok()).filter(|upper| *upper <= u64::BITS)?;
    let ways = (lower..=upper).try_fold(0_u64, |ways, k| ways.checked_add(collections(values, k, ordered, unique)?))?;
    (values > 0 && ways > 0).then_some(ways)
}

/// How many collections of `k` values can be made of `n`: lists where they are `ordered`, sets where
/// they are `unique`, and lists or bags of them where not; none past what a u64 holds.
fn collections(n: u64, k: u32, ordered: bool, unique: bool) -> Option<u64> {
    // n·(n−1)·…·(n−k+1) is n!/(n−k)!; divided by 1·2·…·k it is n choose k.
    let falling = |n: u64| (0..u64::from(k)).try_fold(1_u128, |out, i| out.checked_mul(u128::from(n.checked_sub(i)?)));
    let choose = |n: u64| (0..u64::from(k)).try_fold(1_u128, |out, i| Some(out.checked_mul(u128::from(n - i))? / u128::from(i + 1)));
    let out = match (ordered, unique) {
        (true, true) => falling(n).or(Some(0)),
        (true, false) => n.checked_pow(k).map(u128::from),
        (false, true) if u64::from(k) > n => Some(0),
        (false, true) => choose(n),
        // Bags of k from n are sets of k from n + k − 1; of none there is only the empty one.
        (false, false) if n == 0 => Some(u128::from(k == 0)),
        (false, false) => choose(n.checked_add(u64::from(k))? - 1),
    };
    out.and_then(|out| u64::try_from(out).ok())
}

/// The finding of `rule` with `status` about `about` in `store` read at `at`; none when one of them has
/// no UUID.
fn finding(store: &Store, at: &Inspected, rule: &'static str, status: FindingStatus, about: &[Obj]) -> Option<Finding> {
    let subjects = about.iter().map(|o| store.uuid(*o).ok()).collect::<Option<Box<_>>>()?;
    let paths = about.iter().map(|o| path_through(store, *o, MAX_HELD).into()).collect();
    Some(Finding { rule, status, subjects, paths, inspected: at.clone() })
}

/// How many data values inside data values a finding's path reads through.
const MAX_HELD: usize = 16;

/// `o`'s path ([`path_with`]), a data value read as the slot that holds it, `Shop::ann::address`, and what
/// it holds below that, `Shop::ann::address::street` (AR-949), through `depth` data values at most.
fn path_through(store: &Store, o: Obj, depth: usize) -> crate::effective::Path {
    let (mut below, mut at, mut seen) = (Vec::new(), Some(o), BTreeSet::new());
    while let Some(p) = at.filter(|p| depth > 0 && seen.insert(*p)) {
        if let Some((s, _)) = crate::data_values::holder_of(store, p) {
            return below.iter().rev().fold(path_through(store, s, depth - 1), |path, name: &String| path.child(name));
        }
        below.push(said(store, p));
        at = store.container(p).ok().flatten().map(|(c, _)| c);
    }
    path_with(store, o, said)
}

/// `o` as a finding's path says it, on one line: a link as its row in Models, a link object too while
/// it has no name, an object by its name or its header, a slot by its feature, an end without a role by
/// its type, an association without a name by its ends, a value as a card writes it, cut short, a card
/// as what it shows and a note by its text, cut short; anything else, and what says nothing, by its
/// name or its id.
fn said(store: &Store, o: Obj) -> String {
    let unnamed_link = |o| crate::links::is_link(store, o) && archforge_core::name_of(store, o).is_empty();
    let said = match store.class_of(o) {
        // A link object without a name is told apart from the others of its association class by its ends.
        Ok(INSTANCE_SPECIFICATION) if crate::links::by_association(store, o) || unnamed_link(o) => crate::links::row_text(store, o),
        Ok(INSTANCE_SPECIFICATION) => crate::links::object_said(store, o),
        Ok(SLOT) => feature_of(store, o).map(|f| crate::links::end_name(store, f)).unwrap_or_default(),
        Ok(PROPERTY) => crate::links::end_name(store, o),
        Ok(ASSOCIATION | ASSOCIATION_CLASS) => crate::links::association_text(store, o),
        Ok(c) if store.universe().conforms(c, TypeRef::Class(VALUE_SPECIFICATION)) => value_said(store, o),
        // A card as what it shows, a note by its text on one line, cut short.
        Ok(archforge_diagram::NODE) => match store.get(o, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()) {
            Some(shown) => said(store, shown),
            None => {
                let text = store.get(o, archforge_diagram::node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
                cut_short(crate::objects::in_row(&text, VALUE_SHOWN.saturating_add(1)).into_owned())
            }
        },
        _ => String::new(),
    };
    if said.is_empty() { crate::applications::name_or_id(store, o) } else { said }
}

/// The value `v` as a card writes it, on one line and at most [`VALUE_SHOWN`] characters, the last an
/// ellipsis when there are more.
fn value_said(store: &Store, v: Obj) -> String {
    let more = VALUE_SHOWN.saturating_add(1);
    cut_short(crate::objects::in_row(&crate::values::show_within(store, v, more), more).into_owned())
}

/// `text` cut to at most [`VALUE_SHOWN`] characters, the last an ellipsis when there are more.
fn cut_short(mut text: String) -> String {
    if let Some((cut, _)) = text.char_indices().nth(VALUE_SHOWN.saturating_sub(1)).filter(|_| text.chars().nth(VALUE_SHOWN).is_some()) {
        text.truncate(cut);
        text.push('…');
    }
    text
}

/// `uml.object.findings`: a page of the objects' and the links' findings ([`RULES`]) in the package
/// under `package` or inside one it holds, at any depth, as the Problems section of that package has
/// them, those whose first source is there, and the unresolved ones too, which the window leaves out.
/// Left out, those of the whole model. They are read from the one source the window reads
/// ([`crate::findings::shared`]), in its order, and paged as a merge's are ([`crate::pages`]).
fn object_findings(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> Result<Json, CommandError> {
    let (store, at, of) = (&*ctx.doc, ctx.revision(), "listing");
    let cursor = current_cursor(store, at.history, p, of)?;
    let package = p.str("package").map(|_| id_of(store, p, "package", PACKAGE, "a package")).transpose()?;
    let listed = store.uuid(package.map_or_else(|| crate::commands::model(store), Ok)?).map_err(fail)?;
    let offset = offset_in(cursor, listed, of)?;
    let found = crate::findings::shared(store, at);
    let held = |o: Obj| crate::data_values::root(store, o);
    let inside =
        |f: &Finding| package.is_none_or(|p| f.subjects.first().and_then(|id| store.by_uuid(*id)).is_some_and(|o| store.contains(p, held(o))));
    let found: Vec<&Finding> = found.iter().filter(|f| RULES.contains(&f.rule) && inside(f)).collect();
    findings_page((store, at.history), p, (listed, offset), found.into_iter(), of).map(Json::Object)
}

/// The command of the objects' findings.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![cmd!(
        query "uml.object.findings",
        "List object findings",
        &["Object"],
        None,
        concat!(
            "package: string?; a package's id: what its objects and links, and those of the packages inside it, have provably wrong against the class model; left out or null, the whole model's. Each is {rule, status, subjects, paths, path_names}, ordered by its first path, then by its subjects. The rules: object.slot.type, a value that is none of its attribute's type; object.slot.upper, more values than its upper bound; object.slot.unique, one value twice though it is unique; object.slot.feature, a slot of an attribute none of the object's classifiers has; object.slot.repeated, several slots of one attribute; link.end.type, an object that is no instance of its end's type; link.end.upper, objects linked to more objects than the upper bound of the end across, one linked twice counted once where that end is unique; link.end.shape, a link's end with several slots, or with one that does not hold one value naming an object, which uml.link.reconnect, and uml.slot.set at a link object's end, set whole, but refuse at an end of several slots as SlotRefused EndShape, Clear at a link object's, uml.slot.clear taking them away first, Redraw at a plain link's, the link removed with element.remove and added again; an end without a slot is not given yet and never listed; link.end.line, a line of a link on a diagram that ends at another object's card than its end names, or at any card where its end is not given yet, as once uml.slot.clear takes a link object's end, or at no card of its diagram, or a leg of a link of three ends or more that starts at another diamond than its own; object.value.type, an object's own value that is of none of its classifiers. The status is violation, or unresolved where a type rule cannot tell, as for an expression or a value of a data type, where only such values repeat, and where an attribute with an upper bound holds one, as it may give no value or several; a missing slot and too few values are never listed\n",
            "cursor: string?; the next_cursor an earlier page gave, passed back as it was given, to continue from there; refused when it is no such cursor or one of another listing, and as ExpiredResult when the model changed since it was given (an undo or a redo included) or it was given in another session; left out or null, the first page\n",
            "page_size: integer = 100, 1..100; the most findings the page holds"
        ),
        has_packages,
        object_findings
    )]
}
