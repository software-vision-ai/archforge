use std::collections::BTreeSet;

use archforge_diagram::{ProjectView, drawable, end_node};
use archforge_engine::{CommandError, CommandSpec, Ctx, EndMend, EndMisfit, Facts, Params, Reason, SlotRule, always, expected_revision_if_given};
use archforge_mof::{Invalid, Obj, PropId, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, id_of, name_of, refuse, short, text, uuid_of, what, with_article};
use crate::reads::Reads;
use crate::{
    ASSOCIATION, INSTANCE_SPECIFICATION, INSTANCE_VALUE, PACKAGE, SLOT, instance_specification, instance_value, package, slot, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const NO_LINKS: &str = "There is no link yet.";

pub(crate) fn packaged<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION)
        && store.container(o).ok().flatten().is_some_and(|(_, prop)| prop == package::PACKAGED_ELEMENT)
}

pub(crate) fn by_association<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store
        .walk(o, instance_specification::CLASSIFIER)
        .filter_map(|v| v.as_ref())
        .any(|c| store.is_alive(c) && store.class_of(c).ok() == Some(ASSOCIATION))
}

pub fn is_link<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    packaged(store, o) && association_of(store, o).is_some()
}

pub fn is_link_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    crate::objects::is_object(store, o) && association_of(store, o).is_some()
}

pub fn association_of<S: Reads + ?Sized>(store: &S, l: Obj) -> Option<Obj> {
    let mut class_of_link = None;
    for c in store.walk(l, instance_specification::CLASSIFIER).filter_map(|v| v.as_ref()).filter(|c| store.is_alive(*c)) {
        match store.class_of(c) {
            Ok(ASSOCIATION) => return Some(c),
            Ok(class) if crate::is_association(class) && class_of_link.is_none() => class_of_link = Some(c),
            _ => {}
        }
    }
    class_of_link
}

pub fn is_end_of<S: Reads + ?Sized>(store: &S, l: Obj, feature: Obj) -> bool {
    is_link(store, l) && association_of(store, l).is_some_and(|a| crate::nary::ends(store, a).contains(&feature))
}

pub fn links(store: &Store, package: Obj) -> Vec<Obj> {
    crate::commands::members(store, package, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION)
        .into_iter()
        .filter(|l| association_of(store, *l).is_some())
        .collect()
}

pub fn is_nary<S: Reads + ?Sized>(store: &S, l: Obj) -> bool {
    is_link(store, l) && association_of(store, l).is_some_and(|a| crate::nary::is_nary(store, a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leg {
    pub link: Obj,
    pub association: Obj,
    pub end: Obj,
}

pub fn leg_of<S: Reads + ?Sized>(store: &S, s: Obj) -> Option<Leg> {
    if store.class_of(s).ok() != Some(SLOT) {
        return None;
    }
    let (link, _) = store.container(s).ok().flatten().filter(|(l, prop)| *prop == instance_specification::SLOT && is_nary(store, *l))?;
    let association = association_of(store, link)?;
    let end = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref().filter(|e| crate::nary::ends(store, association).contains(e))?;
    Some(Leg { link, association, end })
}

pub fn slots_of_end<S: Reads + ?Sized>(store: &S, l: Obj, end: Obj) -> Vec<Obj> {
    let of_end = |s: &Obj| store.is_alive(*s) && store.get(*s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == Some(end);
    store.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).filter(of_end).collect()
}

pub fn line_ends(store: &Store, element: Obj) -> Option<(Obj, Obj)> {
    if let Some(leg) = leg_of(store, element) {
        let held = end_held(store, leg.link, leg.end).ok().filter(|held| held.slot == element)?;
        return Some((leg.link, held.object));
    }
    let a = association_of(store, element).filter(|_| is_link(store, element))?;
    match ends_of(store, element, a).as_slice() {
        [(_, Some(from)), (_, Some(to))] => Some((*from, *to)),
        _ => None,
    }
}

pub fn end_slots(store: &Store, l: Obj) -> Vec<Option<Obj>> {
    let ends = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    ends.into_iter().map(|e| if let [s] = slots_of_end(store, l, e).as_slice() { Some(*s) } else { None }).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndShape {
    NoSlot,
    Slots(usize),
    Values(usize),
    NoObject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndHeld {
    pub slot: Obj,
    pub value: Obj,
    pub object: Obj,
}

pub fn end_held<S: Reads + ?Sized>(store: &S, l: Obj, end: Obj) -> Result<EndHeld, EndShape> {
    let slot = match slots_of_end(store, l, end).as_slice() {
        [] => return Err(EndShape::NoSlot),
        [s] => *s,
        several => return Err(EndShape::Slots(several.len())),
    };
    let values: Vec<Obj> = store.walk(slot, slot::VALUE).filter_map(|v| v.as_ref()).collect();
    let [value] = values.as_slice() else { return Err(EndShape::Values(values.len())) };
    let named = (store.class_of(*value).ok() == Some(INSTANCE_VALUE)).then(|| store.get(*value, instance_value::INSTANCE).ok()?.as_ref());
    let object = named.flatten().filter(|o| store.is_alive(*o) && crate::objects::is_object(store, *o)).ok_or(EndShape::NoObject)?;
    Ok(EndHeld { slot, value: *value, object })
}

pub fn end_object(store: &Store, l: Obj, end: Obj) -> Result<Obj, EndShape> {
    end_held(store, l, end).map(|held| held.object)
}

pub(crate) fn drawn_showing(store: &Store, e: Obj, side: PropId) -> Option<Obj> {
    let (source, target) = drawable(store, e)?;
    shown_by(store, if side == archforge_diagram::edge::SOURCE { source } else { target })
}

fn shown_by(store: &Store, node: Obj) -> Option<Obj> {
    store.get(node, archforge_diagram::node::ELEMENT).ok()?.as_ref()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaleLine {
    pub line: Obj,
    pub end: Obj,
    pub side: PropId,
    pub card: Option<Obj>,
    pub shows: Option<Obj>,
}

pub fn stale_lines(store: &Store, l: Obj) -> Vec<StaleLine> {
    use archforge_diagram::edge;
    let Some(a) = association_of(store, l) else { return Vec::new() };
    let held: Vec<(Obj, Result<EndHeld, EndShape>)> = crate::nary::ends(store, a).into_iter().map(|end| (end, end_held(store, l, end))).collect();
    let off = |line: Obj, side, end: Obj, wants: Result<Obj, EndShape>| {
        let card = end_node(store, line, side);
        let shows = card.and_then(|c| shown_by(store, c));
        let elsewhere = match (card, wants) {
            (None, _) => true,
            (Some(_), Ok(object)) => shows != Some(object),
            (Some(_), Err(EndShape::NoSlot)) => true,
            (Some(_), Err(_)) => false,
        };
        elsewhere.then_some(StaleLine { line, end, side, card, shows })
    };
    if is_nary(store, l) {
        let legs = held.iter().flat_map(|(end, at)| {
            let slots = slots_of_end(store, l, *end).into_iter();
            slots.flat_map(|s| archforge_diagram::views_of(store, s).1).map(move |leg| (leg, *end, at.map(|at| at.object)))
        });
        let sides = |(leg, end, object): (Obj, Obj, Result<Obj, EndShape>)| {
            off(leg, edge::SOURCE, end, Ok(l)).into_iter().chain(off(leg, edge::TARGET, end, object))
        };
        return legs.flat_map(sides).collect();
    }
    let sides = |line: Obj| {
        let paired = held.iter().zip([edge::SOURCE, edge::TARGET]);
        paired.filter_map(move |((end, at), side)| off(line, side, *end, at.map(|at| at.object)))
    };
    archforge_diagram::views_of(store, l).1.into_iter().flat_map(sides).collect()
}

pub(crate) fn shape_refusal(store: &Store, key: &str, l: Obj, end: Obj, shape: EndShape) -> CommandError {
    let (link, role) = (object_said(store, l), end_name(store, end));
    let holds = match shape {
        EndShape::NoSlot => format!("{link} has no slot for its end {role}, where it has one naming one object"),
        EndShape::Slots(n) => format!("{link} has {n} slots for its end {role}, where it has one"),
        EndShape::Values(0) => format!("{link}'s slot for its end {role} holds no value, where it names one object"),
        EndShape::Values(n) => format!("{link}'s slot for its end {role} holds {n} values, where it names one object"),
        EndShape::NoObject => format!("{link}'s slot for its end {role} names no object"),
    };
    let (mend, how) = match shape {
        EndShape::Slots(_) if is_link_object(store, l) => (EndMend::Clear, "take them away with uml.slot.clear first"),
        EndShape::Slots(_) => (EndMend::Redraw, "remove the link with element.remove and add it again"),
        _ => (EndMend::Set, "set that end first with uml.link.reconnect"),
    };
    let said = format!("{holds} (link.end.shape); {how}");
    refuse(key, said).because(Reason::SlotRefused { object: link.into(), feature: role.into(), why: SlotRule::EndShape(mend) })
}

pub fn link_ends(store: &Store, l: Obj) -> Vec<(Obj, Option<Obj>)> {
    association_of(store, l).map(|a| ends_of(store, l, a)).unwrap_or_default()
}

fn ends_of(store: &Store, l: Obj, a: Obj) -> Vec<(Obj, Option<Obj>)> {
    crate::nary::ends(store, a).into_iter().map(|e| (e, end_object(store, l, e).ok())).collect()
}

fn at(store: &Store, o: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.referrers(o).into_iter().filter(|(_, prop)| *prop == instance_value::INSTANCE).filter_map(move |(v, _)| {
        let (s, _) = store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE)?;
        let (l, _) = store.container(s).ok().flatten().filter(|(_, prop)| *prop == instance_specification::SLOT)?;
        let end = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?;
        let at_end = association_of(store, l).is_some_and(|a| crate::nary::ends(store, a).contains(&end));
        (at_end && is_link(store, l)).then_some(l)
    })
}

pub(crate) fn reclassify_refusal(store: &Store, key: &str, o: Obj, to: &[Obj]) -> Option<CommandError> {
    let links: BTreeSet<Obj> = at(store, o).collect();
    let misfit = links.into_iter().flat_map(|l| link_ends(store, l)).find_map(|(end, object)| {
        let ty = crate::nary::end_type(store, end).filter(|_| object == Some(o))?;
        (!crate::objects::instance_of(store, to, ty)).then_some((end, ty))
    })?;
    let (end, ty) = misfit;
    let (object, end, ty) = (object_said(store, o), end_name(store, end), name_of(store, ty));
    let said = format!("{object} would be no instance of {ty}, which the end {end} of its link takes; reconnect or remove the link first");
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
}

pub(crate) fn at_any(store: &Store, objects: impl IntoIterator<Item = Obj>) -> BTreeSet<Obj> {
    objects.into_iter().flat_map(|o| at(store, o)).collect()
}

pub fn links_of(store: &Store, o: Obj) -> Vec<Obj> {
    crate::objects::in_models_order(store, &at(store, o).collect())
}

pub fn all_links(store: &Store) -> Vec<Obj> {
    crate::objects::in_models_order(store, &store.alive().filter(|o| is_link(store, *o)).collect())
}

pub fn row_text(store: &Store, l: Obj) -> String {
    let a = association_of(store, l);
    let ends = a.map(|a| ends_of(store, l, a)).unwrap_or_default();
    let object = |o: Option<Obj>| o.map_or_else(|| "?".to_string(), |o| object_said(store, o));
    let association = || a.map(|a| name_of(store, a)).unwrap_or_default();
    let [(from_end, from), (to_end, to)] = ends.as_slice() else {
        let objects: Vec<String> = ends.iter().map(|(_, o)| object(*o)).collect();
        return format!("{}({})", association(), objects.join(", "));
    };
    let roles = [name_of(store, *from_end), name_of(store, *to_end)];
    let between = if roles.iter().all(String::is_empty) { association() } else { roles.join("/") };
    let (from, to) = (object(*from), object(*to));
    if between.is_empty() { format!("{from} — {to}") } else { format!("{from} —{between}— {to}") }
}

pub(crate) fn object_said(store: &Store, o: Obj) -> String {
    let name = name_of(store, o);
    if name.is_empty() { crate::objects::header(store, o) } else { name }
}

pub fn end_word(store: &Store, end: Obj) -> String {
    let role = name_of(store, end);
    if role.is_empty() { crate::nary::end_type(store, end).map(|ty| name_of(store, ty)).unwrap_or_default() } else { role }
}

pub fn association_text(store: &Store, a: Obj) -> String {
    let name = name_of(store, a);
    if !name.is_empty() {
        return name;
    }
    let words: Vec<String> = crate::nary::ends(store, a).into_iter().map(|e| end_word(store, e)).collect();
    if words.iter().all(String::is_empty) { String::new() } else { words.join("/") }
}

pub fn end_name(store: &Store, end: Obj) -> String {
    let word = end_word(store, end);
    let association =
        crate::nary::association_of_end(store, end).or_else(|| store.get(end, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()));
    let ends = association.map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    let Some(place) = ends.iter().position(|e| *e == end) else { return word };
    if word.is_empty() {
        return place.to_string();
    }
    let alike: Vec<Obj> = ends.into_iter().filter(|e| archforge_mof::same_name(&end_word(store, *e), &word)).collect();
    match alike.iter().position(|e| *e == end) {
        Some(n) if alike.len() > 1 => format!("{word} {}", n + 1),
        _ => word,
    }
}

fn association_refusal(store: &Store, key: &str, a: Obj) -> Option<CommandError> {
    if store.class_of(a).is_ok_and(crate::is_association) {
        return None;
    }
    let name = crate::applications::name_or_id(store, a);
    Some(
        refuse(key, format!("{name} is {}, not an association", crate::commands::a_what(store, a)))
            .because(Reason::NotA { kind: "association", name }),
    )
}

fn end_refusal(store: &Store, key: &str, end: Obj, o: Obj) -> Option<CommandError> {
    if !crate::objects::is_object(store, o) {
        let (name, kind) = (crate::applications::name_or_id(store, o), what(store, o));
        let said = format!("{name} is {}, not an object; a link's ends are objects", with_article(kind));
        return Some(refuse(key, said).because(Reason::NotAnObject { name: name.into(), kind }));
    }
    let ty = crate::nary::end_type(store, end)?;
    if takes(store, end, &crate::objects::classifiers_of(store, o)) {
        return None;
    }
    let (object, end, ty) = (object_said(store, o), end_name(store, end), name_of(store, ty));
    let said = format!("{object} is no instance of {ty}, which the end {end} takes");
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
}

fn takes(store: &Store, end: Obj, classifiers: &[Obj]) -> bool {
    crate::nary::end_type(store, end).is_none_or(|ty| crate::objects::instance_of(store, classifiers, ty))
}

pub fn candidates(store: &Store, end: Obj) -> Vec<Obj> {
    let fits = |o: &Obj| crate::objects::is_object(store, *o) && takes(store, end, &crate::objects::classifiers_of(store, *o));
    crate::objects::in_models_order(store, &store.alive().filter(fits).collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub association: Obj,
    pub ends: Vec<Obj>,
}

pub fn offers(store: &Store, objects: &[Obj]) -> Vec<Offer> {
    if objects.is_empty() || !objects.iter().all(|o| crate::objects::is_object(store, *o)) {
        return Vec::new();
    }
    let classifiers: Vec<Vec<Obj>> = objects.iter().map(|o| crate::objects::classifiers_of(store, *o)).collect();
    let held = |p: Obj| {
        let all = store.list(p, package::PACKAGED_ELEMENT).unwrap_or_default();
        all.iter().filter_map(Value::as_ref).filter(|a| store.is_alive(*a) && store.class_of(*a).is_ok_and(crate::is_association)).collect::<Vec<_>>()
    };
    crate::commands::all_packages(store)
        .into_iter()
        .flat_map(held)
        .filter_map(|association| {
            let ends = crate::nary::ends(store, association);
            let undrawn = ends.len() != 2 && store.class_of(association).ok() == Some(crate::ASSOCIATION_CLASS);
            if ends.len() != objects.len() || undrawn {
                return None;
            }
            let fits: Vec<Vec<bool>> = ends.iter().map(|e| classifiers.iter().map(|c| takes(store, *e, c)).collect()).collect();
            Some(Offer { association, ends: seated(&fits)?.into_iter().filter_map(|i| objects.get(i).copied()).collect() })
        })
        .collect()
}

impl Offer {
    pub fn refusal(&self, store: &Store) -> Option<CommandError> {
        link_refusal(store, self.association, &self.ends)
    }

    pub fn text(&self, store: &Store) -> (String, String) {
        let ends = crate::nary::ends(store, self.association);
        let at: Vec<String> = ends.iter().zip(&self.ends).map(|(e, o)| format!("{} = {}", end_name(store, *e), object_said(store, *o))).collect();
        (association_text(store, self.association), at.join(", "))
    }
}

fn seated(fits: &[Vec<bool>]) -> Option<Vec<usize>> {
    let takes = |end: usize, o: usize| fits.get(end).and_then(|row| row.get(o)).copied().unwrap_or(false);
    if (0..fits.len()).all(|i| takes(i, i)) {
        return Some((0..fits.len()).collect());
    }
    let mut seats: Vec<usize> = Vec::new();
    for end in 0..fits.len() {
        let seat = (0..fits.len()).find(|o| takes(end, *o) && !seats.contains(o) && rest_seated(fits, &seats, *o))?;
        seats.push(seat);
    }
    Some(seats)
}

fn rest_seated(fits: &[Vec<bool>], seats: &[usize], next: usize) -> bool {
    fn seat(fits: &[Vec<bool>], end: usize, held: &mut [Option<usize>], tried: &mut [bool]) -> bool {
        for o in 0..held.len() {
            if tried[o] || !fits[end][o] {
                continue;
            }
            tried[o] = true;
            if held[o].is_none_or(|by| seat(fits, by, held, tried)) {
                held[o] = Some(end);
                return true;
            }
        }
        false
    }
    let mut held: Vec<Option<usize>> = vec![None; fits.len()];
    let taken: Vec<bool> = (0..fits.len()).map(|o| o == next || seats.contains(&o)).collect();
    (seats.len().saturating_add(1)..fits.len()).all(|end| seat(fits, end, &mut held, &mut taken.clone()))
}

fn count_refusal(store: &Store, key: &str, a: Obj, given: usize) -> Option<CommandError> {
    let ends = crate::nary::ends(store, a).len();
    if ends == given {
        return None;
    }
    let name = crate::applications::name_or_id(store, a);
    let said = format!("a link of {name} has an object at each of its {ends} ends; {given} were given");
    Some(refuse(key, said).because(Reason::EndCount { association: name.into(), ends, given }))
}

fn put_end(st: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), Invalid> {
    let feature = |st: &Store, s: Obj| st.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref());
    let found = st.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).find(|s| feature(st, *s) == Some(end));
    let s = match found {
        Some(s) => s,
        None => {
            let ends = association_of(st, l).map(|a| crate::nary::ends(st, a)).unwrap_or_default();
            let earlier: Vec<Obj> = ends.into_iter().take_while(|e| *e != end).collect();
            let slots: Vec<Obj> = st.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).collect();
            let at = slots.iter().position(|s| feature(st, *s).is_none_or(|f| !earlier.contains(&f))).unwrap_or(slots.len());
            let s = st.create(SLOT)?;
            st.set(s, slot::DEFINING_FEATURE, Value::Ref(end))?;
            st.insert(l, instance_specification::SLOT, u32::try_from(at).unwrap_or(u32::MAX), Value::Ref(s))?;
            s
        }
    };
    let held: Vec<Obj> = st.list(s, slot::VALUE)?.iter().filter_map(Value::as_ref).collect();
    for v in held {
        crate::data_values::destroy(st, v)?;
    }
    let v = st.create(INSTANCE_VALUE)?;
    st.set(v, instance_value::INSTANCE, Value::Ref(o))?;
    st.set(v, typed_element::TYPE, crate::nary::end_type(st, end).map_or(Value::Null, Value::Ref))?;
    st.push(s, slot::VALUE, Value::Ref(v)).map(drop)
}

fn link_refusal(store: &Store, a: Obj, ends: &[Obj]) -> Option<CommandError> {
    association_refusal(store, "association", a)
        .or_else(|| count_refusal(store, "ends", a, ends.len()))
        .or_else(|| crate::nary::ends(store, a).into_iter().zip(ends).find_map(|(e, o)| end_refusal(store, "ends", e, *o)))
}

pub fn add_link(store: &mut Store, package: Obj, a: Obj, ends: &[Obj]) -> Result<Obj, CommandError> {
    if let Some(refused) = link_refusal(store, a, ends) {
        return Err(refused);
    }
    make(store, package, a, ends)
}

fn make(store: &mut Store, package: Obj, a: Obj, ends: &[Obj]) -> Result<Obj, CommandError> {
    let members = crate::nary::ends(store, a);
    store
        .transaction(|st| {
            let l = st.create(INSTANCE_SPECIFICATION)?;
            st.set(l, crate::named_element::NAME, Value::str(""))?;
            st.push(l, instance_specification::CLASSIFIER, Value::Ref(a))?;
            for (e, o) in members.iter().zip(ends) {
                put_end(st, l, *e, *o)?;
            }
            st.push(package, package::PACKAGED_ELEMENT, Value::Ref(l))?;
            Ok(l)
        })
        .map_err(fail)
}

pub fn reconnect(store: &mut Store, (key, given): (&str, &str), l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    let held = end_object(store, l, end);
    if let Err(shape @ EndShape::Slots(_)) = held {
        return Err(shape_refusal(store, key, l, end, shape));
    }
    if let Some(refused) = end_refusal(store, given, end, o) {
        return Err(refused);
    }
    if held == Ok(o) {
        return mend_end(store, l, end, o);
    }
    store.transaction(|st| put_end(st, l, end, o)).map_err(fail)?;
    if drawn_beside_another_shape(store, l, end) {
        return Ok(());
    }
    if !is_nary(store, l) {
        return reroute_lines(store, l, Some(end));
    }
    let Ok(at) = end_held(store, l, end) else { return Ok(()) };
    crate::nary::follow_leg(store, at.slot, Some(o))?;
    crate::nary::draw_legs(store, l, at.slot, o)
}

fn mend_end(store: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let stale: Vec<StaleLine> = stale_lines(store, l).into_iter().filter(|s| s.end == end).collect();
    if stale.is_empty() || drawn_beside_another_shape(store, l, end) {
        return Ok(());
    }
    let nary = is_nary(store, l);
    for s in stale {
        let Some((d, _)) = store.container(s.line).map_err(fail)? else { continue };
        let at = if nary && s.side == edge::SOURCE { l } else { o };
        let Some(card) = archforge_diagram::commands::nodes_showing(store, d, at).into_iter().next() else { continue };
        store.set(s.line, s.side, Value::Ref(card)).map_err(fail)?;
        for w in store.list(s.line, edge::WAYPOINT).map_err(fail)?.into_iter().filter_map(|w| w.as_ref()) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

fn drawn_beside_another_shape(store: &Store, l: Obj, end: Obj) -> bool {
    if is_nary(store, l) || archforge_diagram::views_of(store, l).1.is_empty() {
        return false;
    }
    let others = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    others.into_iter().any(|e| e != end && end_held(store, l, e).is_err())
}

pub(crate) fn reroute_lines(store: &mut Store, l: Obj, edited: Option<Obj>) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let Some((from, to)) = line_ends(store, l) else {
        return Ok(());
    };
    let ends = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    for line in archforge_diagram::views_of(store, l).1 {
        let Some((d, _)) = store.container(line).map_err(fail)? else { continue };
        let (mut moves, mut gone) = (Vec::new(), false);
        for ((side, object), end) in [(edge::SOURCE, from), (edge::TARGET, to)].into_iter().zip(&ends) {
            if end_node(store, line, side).and_then(|c| shown_by(store, c)) == Some(object) {
                continue;
            }
            match archforge_diagram::commands::nodes_showing(store, d, object).into_iter().next() {
                Some(card) => moves.push((side, card)),
                None => gone |= edited == Some(*end),
            }
        }
        if gone {
            archforge_diagram::destroy_edge_with_links(store, line).map_err(fail)?;
            continue;
        }
        if moves.is_empty() {
            continue;
        }
        for (side, card) in moves {
            store.set(line, side, Value::Ref(card)).map_err(fail)?;
        }
        for w in store.list(line, edge::WAYPOINT).map_err(fail)?.into_iter().filter_map(|w| w.as_ref()) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

fn has_links(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_link(f.doc, o)) { Ok(()) } else { Err(NO_LINKS) }
}

fn id_in<'a>(key: &str, given: &'a Json, kind: &'static str) -> Result<&'a str, CommandError> {
    if let Some(extra) = given.as_object().and_then(|o| o.keys().find(|k| *k != "id" && *k != "name")) {
        let said = format!("{} is not a key of {}; it holds id and name", short(extra), with_article(kind));
        return Err(refuse(key, said).because(Reason::NotAnItemKey { key: short(extra) }));
    }
    let Some(id) = given.as_str().or_else(|| given.get("id").and_then(Json::as_str)) else {
        let said = format!("{} is not {}'s id, as text or as an {{id, name}} object", short(&given.to_string()), with_article(kind));
        return Err(refuse(key, said).because(Reason::IdsExpected { kind }));
    };
    if id.is_empty() {
        return Err(refuse(key, format!("no {kind} is given; give its id")).because(Reason::IdEmpty { kind }));
    }
    Ok(id)
}

fn element_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let none = |said: String| refuse(key, said).because(Reason::NoElement { id: short(id) });
    let Some(uuid) = Uuid::parse(id) else { return Err(none(format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| none(format!("there is no element {}", short(id))))
}

fn object_given(store: &Store, key: &str, given: &Json) -> Result<Obj, CommandError> {
    element_named(store, key, id_in(key, given, "object")?)
}

fn end_given(store: &Store, key: &str, a: Obj, members: &[Obj], given: &Json) -> Result<(usize, Obj), CommandError> {
    let last = members.len().saturating_sub(1);
    if let Some(at) = given.as_i64() {
        let nowhere = || refuse(key, format!("there is no end {at}; the ends are 0 to {last}")).because(Reason::NoPlace { kind: "end", at, last });
        return usize::try_from(at).ok().and_then(|i| members.get(i).map(|e| (i, *e))).ok_or_else(nowhere);
    }
    let e = element_named(store, key, id_in(key, given, "association end")?)?;
    members.iter().position(|m| *m == e).map(|i| (i, e)).ok_or_else(|| {
        let (name, of) = (crate::applications::name_or_id(store, e), crate::applications::name_or_id(store, a));
        refuse(key, format!("{name} is no end of {of}")).because(Reason::NotA { kind: "association end", name })
    })
}

fn ends_given(store: &Store, p: &Params, a: Obj) -> Result<Vec<Obj>, CommandError> {
    const KEY: &str = "ends";
    let items = p.get(KEY).and_then(Json::as_array).map(Vec::as_slice).unwrap_or_default();
    if let Some(refused) = count_refusal(store, KEY, a, items.len()) {
        return Err(refused);
    }
    if !items.iter().any(|i| i.get("end").is_some()) {
        return items.iter().map(|i| object_given(store, KEY, i)).collect();
    }
    let members = crate::nary::ends(store, a);
    let mut placed: Vec<Option<Obj>> = vec![None; members.len()];
    for item in items {
        let Some(map) = item.as_object().filter(|m| m.contains_key("end") && m.contains_key("object")) else {
            let said = format!(
                "{} is no {{end, object}} item; give every end as one, or every object by its id in the ends' order",
                short(&item.to_string())
            );
            return Err(refuse(KEY, said).because(Reason::ItemsExpected { kind: "link end" }));
        };
        if let Some(extra) = map.keys().find(|k| *k != "end" && *k != "object") {
            let said = format!("{} is not a key of an end; an end holds end and object", short(extra));
            return Err(refuse(KEY, said).because(Reason::UnknownKey { key: short(extra), takes: &["end", "object"] }));
        }
        let (at, end) = end_given(store, KEY, a, &members, &map["end"])?;
        let o = object_given(store, KEY, &map["object"])?;
        if placed.get_mut(at).and_then(|p| p.replace(o)).is_some() {
            let name = end_name(store, end);
            return Err(
                refuse(KEY, format!("the end {name} is given twice; give each end one object")).because(Reason::NamedTwice { kind: "end", name })
            );
        }
    }
    Ok(placed.into_iter().flatten().collect())
}

fn association_given(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let a = element_named(store, key, text(p, key))?;
    association_refusal(store, key, a).map_or(Ok(a), Err)
}

fn link_given(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let l = element_named(store, key, text(p, key))?;
    if let Some(a) = association_of(store, l).filter(|_| is_link(store, l)) {
        return Ok((l, a));
    }
    let name = crate::applications::name_or_id(store, l);
    Err(refuse(key, format!("{name} is {}, not a link", crate::commands::a_what(store, l))).because(Reason::NotA { kind: "link", name }))
}

fn link_add(ctx: &mut C<'_>, p: &Params) -> R {
    let a = association_given(ctx.doc, p, "association")?;
    let ends = ends_given(ctx.doc, p, a)?;
    if let Some(refused) = link_refusal(ctx.doc, a, &ends) {
        return Err(refused);
    }
    let package = match p.get("package") {
        Some(_) => id_of(ctx.doc, p, "package", PACKAGE, "a package")?,
        None => ends.first().and_then(|o| ctx.doc.container(*o).ok().flatten()).map(|(pkg, _)| pkg).ok_or_else(|| {
            let name = crate::applications::name_or_id(ctx.doc, a);
            refuse("ends", format!("{name} has no end")).because(Reason::EndCount { association: name.into(), ends: 0, given: 0 })
        })?,
    };
    let l = make(ctx.doc, package, a, &ends)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)?, "slots": end_slots(ctx.doc, l).into_iter().map(|s| id_json(ctx.doc, s)).collect::<Vec<_>>() }))
}

fn link_reconnect(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision_if_given(ctx, p)?;
    let (l, a) = link_given(ctx.doc, p, "link")?;
    let members = crate::nary::ends(ctx.doc, a);
    let (_, end) = end_given(ctx.doc, "end", a, &members, p.get("end").unwrap_or(&Json::Null))?;
    let o = object_given(ctx.doc, "object", p.get("object").unwrap_or(&Json::Null))?;
    reconnect(ctx.doc, ("end", "object"), l, end, o)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

fn named_json(store: &Store, o: Obj) -> Json {
    json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) })
}

fn id_json(store: &Store, o: Option<Obj>) -> Json {
    o.and_then(|o| uuid_of(store, o).ok()).map_or(Json::Null, Json::from)
}

fn link_json(store: &Store, l: Obj) -> Json {
    let named_end = |e: Obj| json!({ "id": uuid_of(store, e).unwrap_or_default(), "name": end_name(store, e) });
    let end = |((e, o), s): ((Obj, Option<Obj>), Option<Obj>)| json!({ "end": named_end(e), "object": o.map(|o| named_json(store, o)), "slot": id_json(store, s) });
    let ends: Vec<Json> = link_ends(store, l).into_iter().zip(end_slots(store, l)).map(end).collect();
    json!({ "id": uuid_of(store, l).unwrap_or_default(), "association": association_of(store, l).map(|a| named_json(store, a)), "ends": ends })
}

fn link_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let package = p.get("package").map(|_| id_of(store, p, "package", PACKAGE, "a package")).transpose()?;
    let object = p.get("object").map(|_| id_of(store, p, "object", INSTANCE_SPECIFICATION, "an object")).transpose()?;
    let listed = match (package, object) {
        (Some(pkg), _) => links(store, pkg),
        (None, Some(o)) => links_of(store, o),
        (None, None) => all_links(store),
    };
    let at_object = |l: &Obj| object.is_none_or(|o| link_ends(store, *l).iter().any(|(_, x)| *x == Some(o)));
    Ok(json!({ "links": listed.into_iter().filter(at_object).map(|l| link_json(store, l)).collect::<Vec<_>>() }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.link.add",
            "Add link",
            &["Link"],
            None,
            concat!(
                "association: string; the id of the association it is a link of, binary or n-ary, or of an association class, whose link is an object too, a link object: uml.slot.set gives it its attributes' values, and on a diagram diagram.place draws its card, tied to its line\n",
                "ends: array; the objects at its ends, one for each: each an object's id, or an {id, name} object as the reads give them, in the order of the association's ends; or each an {end, object} item, in any order, end its place among the ends from 0, its id or an {id, name} object, as uml.link.list gives a link's ends; each object an instance of its end's type, of a classifier specializing it or, for an interface, of a class realizing it; one object at several ends links it to itself; a qualified end takes no qualifier value\n",
                "package: string?; the id of the package that holds it; left out, the package of the object at its first end; the answer gives the link's id and, under slots, the ids of its slots in the ends' order: on a diagram a link of two ends is a line, diagram.connect from its first object to its second, and a link of an association of three ends or more a diamond, diagram.place the link, then diagram.connect each slot from it to the object at that end; a link object of an association class of three ends or more, which only a file makes, is drawn as its card alone, diagram.place it"
            ),
            crate::objects::has_objects,
            link_add
        ),
        cmd!(
            "uml.link.reconnect",
            "Reconnect link",
            &["Link"],
            None,
            concat!(
                "link: string; the link's id\n",
                "end: integer, 0..31; which end, by its place among its association's ends from 0; set whole whatever its one slot held, made where it has none; an end with several slots, a link.end.shape finding, is refused, typed as SlotRefused EndShape, until a link object's uml.slot.clear takes them\n",
                "object: string; the id of the object the end moves onto, an instance of the end's type, of a classifier specializing it or, for an interface, of a class realizing it; onto the object the end names already, only the lines that end at another card there, or at no card of their diagram, move back (link.end.line), one the diagram shows no card of that object for staying as it is, and with none it changes nothing; the link's line, or that end's leg of one of three ends or more, follows it on every diagram, and goes where the diagram does not show it; a line of a link of two ends moves at its other side too onto a card of the object there, and keeps that side where the diagram shows none; while the other end of a link of two ends drawn on a diagram has no one object (link.end.shape, or not given yet), the end is set and every drawing of the link stays as it is, its line a link.end.line finding at this end until that other end is set, which moves it onto both ends' cards\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; checked whenever given, and left out or null not checked"
            ),
            has_links,
            link_reconnect
        ),
        cmd!(
            query "uml.link.list",
            "List links",
            &["Link"],
            None,
            concat!(
                "package: string?; the id of a package, whose links are listed in its order; left out, every package's, by package in Models' order, then in each package's order; each link with its id, its association as {id, name} and its ends in the association's order, each {end: {id, name}, object: {id, name}, slot: id}, the end's name the one uml.slot.list gives it and uml.slot.set finds it by, its role or else its type's, numbered where two read alike, Person 1, the slot what diagram.connect draws the end's leg by on a link of three ends or more, once it names one object; the object null at an end that names other than one object (link.end.shape), and the slot null where the end has no slot or several\n",
                "object: string?; the id of an object; only the links with it at an end are listed"
            ),
            always,
            link_list
        ),
    ]
}
