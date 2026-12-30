use std::collections::{BTreeMap, BTreeSet, HashSet};

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, always};
use archforge_mof::{Obj, Store, TypeRef};
use serde_json::Value as Json;

use crate::commands::{fail, id_of};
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

pub const SLOT_TYPE: &str = "object.slot.type";
pub const SLOT_UPPER: &str = "object.slot.upper";
pub const SLOT_UNIQUE: &str = "object.slot.unique";
pub const SLOT_FEATURE: &str = "object.slot.feature";
pub const SLOT_REPEATED: &str = "object.slot.repeated";
pub const LINK_TYPE: &str = "link.end.type";
pub const LINK_UPPER: &str = "link.end.upper";
pub const LINK_SHAPE: &str = "link.end.shape";
pub const LINK_LINE: &str = "link.end.line";

pub const VALUE_TYPE: &str = "object.value.type";

pub const RULES: [&str; 10] =
    [SLOT_TYPE, SLOT_UPPER, SLOT_UNIQUE, SLOT_FEATURE, SLOT_REPEATED, LINK_TYPE, LINK_UPPER, LINK_SHAPE, LINK_LINE, VALUE_TYPE];

const VALUE_SHOWN: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Fits,
    Misfits,
    Unknown,
}

impl Fit {
    fn status(self) -> Option<FindingStatus> {
        match self {
            Fit::Fits => None,
            Fit::Misfits => Some(FindingStatus::Violation),
            Fit::Unknown => Some(FindingStatus::Unresolved),
        }
    }
}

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
            ValueForm::Opaque => return Fit::Unknown,
        },
    };
    if fits { Fit::Fits } else { Fit::Misfits }
}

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

fn has_literal(store: &Store, ty: Obj, i: Obj) -> bool {
    let of = classifiers_held(store, i);
    of.iter().any(|e| specializes(store, ty, *e)) || instance_of(store, &of, ty)
}

fn classifiers_held(store: &Store, i: Obj) -> Vec<Obj> {
    if store.class_of(i).ok() == Some(ENUMERATION_LITERAL) {
        store.container(i).ok().flatten().map(|(e, _)| e).filter(|e| store.class_of(*e).ok() == Some(ENUMERATION)).into_iter().collect()
    } else {
        classifiers_of(store, i)
    }
}

struct Asked {
    ty: Option<Obj>,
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

fn has_otherwise(store: &Store, classifiers: &[Obj], feature: Obj, redefined: &mut BTreeMap<(Obj, Obj), bool>) -> bool {
    let holder = store.container(feature).ok().flatten().map(|(c, _)| c);
    let gives = |g: Obj| {
        let end = store.class_of(g).is_ok_and(|c| [ASSOCIATION, ASSOCIATION_CLASS].contains(&c)) && crate::nary::ends(store, g).contains(&feature);
        end || (holder == Some(g) && crate::members::member_lists(store, g).is_none())
    };
    classifiers
        .iter()
        .any(|c| with_generals(store, *c).any(gives) && !*redefined.entry((*c, feature)).or_insert_with(|| redefined_in(store, *c, feature)))
}

fn link_ends_of(store: &Store, classifiers: &[Obj]) -> BTreeSet<Obj> {
    let associations = classifiers.iter().filter(|c| store.class_of(**c).is_ok_and(crate::is_association));
    associations.flat_map(|a| with_generals(store, *a)).flat_map(|a| crate::nary::ends(store, a)).collect()
}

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

pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    let (mut out, mut links, mut redefined) = (Vec::new(), BTreeMap::<Obj, BTreeSet<Obj>>::new(), BTreeMap::new());
    let mut given = BTreeMap::<Vec<Obj>, (BTreeSet<Obj>, BTreeSet<Obj>)>::new();
    let mut find = |rule, status, about: &[Obj]| out.extend(finding(store, at, rule, status, about));
    for o in store.alive().filter(|o| guarded(store, *o)) {
        let literal = store.class_of(o).ok() == Some(ENUMERATION_LITERAL);
        let value = specification(store, o).filter(|_| !literal && !crate::links::by_association(store, o));
        let held = slots(store, o);
        if held.is_empty() && value.is_none() {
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
        for a in classifiers.iter().filter(|c| store.class_of(**c).is_ok_and(crate::is_association)) {
            links.entry(*a).or_default().insert(o);
        }
        let (slottable, ends) = given
            .entry(classifiers.clone())
            .or_insert_with(|| (slottable_features(store, &classifiers).into_iter().collect(), link_ends_of(store, &classifiers)));
        let mut of_feature = BTreeMap::<Obj, Vec<Obj>>::new();
        let mut at_ends = BTreeSet::new();
        for s in held {
            let Some(f) = feature_of(store, s) else { continue };
            if ends.contains(&f) {
                at_ends.insert(f);
            }
            if !literal && !slottable.contains(&f) && !has_otherwise(store, &classifiers, f, &mut redefined) {
                find(SLOT_FEATURE, FindingStatus::Violation, &[o, s, f]);
            }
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
            let proven = again.iter().find(|(_, k)| !matches!(k, Key::Opaque { .. }));
            let status = if proven.is_some() { FindingStatus::Violation } else { FindingStatus::Unresolved };
            if let Some((v, _)) = proven.or(again.first()) {
                find(SLOT_UNIQUE, status, &about_value(store, &[o, s, f], *v));
            }
        }
        for (f, held) in of_feature.into_iter().filter(|(_, held)| held.len() > 1) {
            find(SLOT_REPEATED, FindingStatus::Violation, &[&[o, f], held.as_slice()].concat());
        }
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

fn as_number(key: Key) -> Key {
    let digits = match key {
        Key::Real(bits) if f64::from_bits(bits).fract() == 0.0 => format!("{:.0}", f64::from_bits(bits)),
        Key::Unlimited(Some(n)) => n.to_string(),
        _ => return key,
    };
    digits.parse().map(Key::Integer).or_else(|_| digits.parse().map(|n| Key::Unlimited(Some(n)))).unwrap_or(key)
}

fn about_value(store: &Store, held: &[Obj], v: Obj) -> Vec<Obj> {
    let named = match stored(store, v) {
        Some(Value::Instance(i) | Value::Literal(i)) => Some(i),
        _ => None,
    };
    held.iter().copied().chain([v]).chain(named).collect()
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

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

fn most_under(store: &Store, upper: u64, mut qualifiers: impl Iterator<Item = Obj>, literals: &mut BTreeMap<Obj, u64>) -> Option<u64> {
    if upper == 0 {
        return Some(0);
    }
    qualifiers.try_fold(upper, |most, q| most.checked_mul(values_of_qualifier(store, q, literals)?))
}

fn values_of_qualifier(store: &Store, q: Obj, literals: &mut BTreeMap<Obj, u64>) -> Option<u64> {
    let asked = Asked::of(store, q);
    if asked.upper == Some(0) {
        return Some(1);
    }
    if asked.ty.is_some_and(|ty| crate::templates::is_parameter_element(store, ty)) {
        return None;
    }
    let values = match ValueForm::of(store, asked.ty) {
        ValueForm::Boolean => 2,
        ValueForm::Enumeration(e) => *literals.entry(e).or_insert_with(|| {
            count(store.alive().filter(|i| store.class_of(*i).ok() == Some(ENUMERATION_LITERAL) && has_literal(store, e, *i)).count())
        }),
        _ => return None,
    };
    let lower = store.get(q, multiplicity_element::LOWER_VALUE).ok().and_then(|v| v.as_ref()).filter(|v| store.is_alive(*v));
    let told = lower.is_none_or(|v| store.class_of(v).ok() == Some(LITERAL_INTEGER));
    let lower = if told { u32::try_from(crate::modifiers::bounds(store, q).0).ok()? } else { 0 };
    let (_, _, ordered, unique) = crate::modifiers::flags(store, q);
    let upper = if unique { Some(asked.upper.map_or(values, |upper| upper.min(values))) } else { asked.upper };
    let upper = upper.and_then(|upper| u32::try_from(upper).ok()).filter(|upper| *upper <= u64::BITS)?;
    let ways = (lower..=upper).try_fold(0_u64, |ways, k| ways.checked_add(collections(values, k, ordered, unique)?))?;
    (values > 0 && ways > 0).then_some(ways)
}

fn collections(n: u64, k: u32, ordered: bool, unique: bool) -> Option<u64> {
    let falling = |n: u64| (0..u64::from(k)).try_fold(1_u128, |out, i| out.checked_mul(u128::from(n.checked_sub(i)?)));
    let choose = |n: u64| (0..u64::from(k)).try_fold(1_u128, |out, i| Some(out.checked_mul(u128::from(n - i))? / u128::from(i + 1)));
    let out = match (ordered, unique) {
        (true, true) => falling(n).or(Some(0)),
        (true, false) => n.checked_pow(k).map(u128::from),
        (false, true) if u64::from(k) > n => Some(0),
        (false, true) => choose(n),
        (false, false) if n == 0 => Some(u128::from(k == 0)),
        (false, false) => choose(n.checked_add(u64::from(k))? - 1),
    };
    out.and_then(|out| u64::try_from(out).ok())
}

fn finding(store: &Store, at: &Inspected, rule: &'static str, status: FindingStatus, about: &[Obj]) -> Option<Finding> {
    let subjects = about.iter().map(|o| store.uuid(*o).ok()).collect::<Option<Box<_>>>()?;
    let paths = about.iter().map(|o| path_through(store, *o, MAX_HELD).into()).collect();
    Some(Finding { rule, status, subjects, paths, inspected: at.clone() })
}

const MAX_HELD: usize = 16;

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

fn said(store: &Store, o: Obj) -> String {
    let unnamed_link = |o| crate::links::is_link(store, o) && archforge_core::name_of(store, o).is_empty();
    let said = match store.class_of(o) {
        Ok(INSTANCE_SPECIFICATION) if crate::links::by_association(store, o) || unnamed_link(o) => crate::links::row_text(store, o),
        Ok(INSTANCE_SPECIFICATION) => crate::links::object_said(store, o),
        Ok(SLOT) => feature_of(store, o).map(|f| crate::links::end_name(store, f)).unwrap_or_default(),
        Ok(PROPERTY) => crate::links::end_name(store, o),
        Ok(ASSOCIATION | ASSOCIATION_CLASS) => crate::links::association_text(store, o),
        Ok(c) if store.universe().conforms(c, TypeRef::Class(VALUE_SPECIFICATION)) => value_said(store, o),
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

fn value_said(store: &Store, v: Obj) -> String {
    let more = VALUE_SHOWN.saturating_add(1);
    cut_short(crate::objects::in_row(&crate::values::show_within(store, v, more), more).into_owned())
}

fn cut_short(mut text: String) -> String {
    if let Some((cut, _)) = text.char_indices().nth(VALUE_SHOWN.saturating_sub(1)).filter(|_| text.chars().nth(VALUE_SHOWN).is_some()) {
        text.truncate(cut);
        text.push('…');
    }
    text
}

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
        always,
        object_findings
    )]
}
