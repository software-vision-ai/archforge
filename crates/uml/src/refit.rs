use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, Ctx, Document, Params};
use archforge_mof::{Obj, Op, PropId, Store, TypeRef, Value};
use serde_json::Value as Json;

use crate::commands::fail;
use crate::{
    CLASSIFIER, GENERALIZATION, INSTANCE_SPECIFICATION, NAMESPACE, PROPERTY, SLOT, VALUE_SPECIFICATION, association, generalization,
    instance_specification, instance_value, slot, typed_element,
};

const MAX_DEPTH: usize = 64;

pub(crate) fn fitting(
    ctx: &mut Ctx<'_, Store, ProjectView>,
    p: &Params,
    run: archforge_engine::cmd::RunFn<Store, ProjectView>,
) -> Result<Json, CommandError> {
    let mark = Mark::take(ctx.doc);
    let ran = run(ctx, p);
    mark.fit(ctx.doc, ran.is_ok())?;
    ran
}

pub(crate) struct Mark {
    at: usize,
    own: bool,
    #[cfg(feature = "testing")]
    scan: Option<scan::Scan>,
}

impl Mark {
    pub(crate) fn take(store: &mut Store) -> Mark {
        #[cfg(feature = "testing")]
        let scan = scan::Scan::take(store);
        let (at, own) = match store.recorded() {
            Some(ops) => (ops.len(), false),
            None => {
                store.begin();
                (0, true)
            }
        };
        Mark {
            at,
            own,
            #[cfg(feature = "testing")]
            scan,
        }
    }

    pub(crate) fn fit(self, store: &mut Store, ran: bool) -> Result<(), CommandError> {
        #[cfg(feature = "testing")]
        let scanned = self.scan.filter(|_| ran).map(|scan| {
            let held = scan.ran(store);
            (scan, held)
        });
        let fitted = if ran { fit_reached(store, self.at) } else { Ok(()) };
        #[cfg(feature = "testing")]
        let fitted = fitted.and_then(|()| scanned.map_or(Ok(()), |(scan, held)| scan.check(store, &held)));
        if self.own {
            drop(store.end());
        }
        fitted
    }
}

#[cfg(feature = "testing")]
mod scan {
    use std::collections::BTreeMap;

    use archforge_engine::CommandError;
    use archforge_mof::{Obj, Store};

    use crate::commands::fault;

    use super::{Sized, asked, asked_by_object, shown_by, size_of, sized};

    pub(super) struct Scan {
        cards: Vec<(Obj, Sized)>,
        left: BTreeMap<Obj, (f32, Vec<EdgeAt>)>,
        lined: Vec<Obj>,
    }

    type EdgeAt = (Obj, [Option<Obj>; 2]);

    fn edges_of(store: &Store, n: Obj) -> Vec<EdgeAt> {
        use archforge_diagram::edge;
        let Some((o, d)) = shown_by(store, n).zip(archforge_diagram::diagram_of(store, n)) else { return Vec::new() };
        let values = crate::objects::slots(store, o).into_iter().flat_map(|s| crate::objects::values_of(store, s).collect::<Vec<_>>());
        let edges = values.flat_map(|v| archforge_diagram::commands::edges_showing(store, d, v));
        edges.map(|e| (e, [edge::SOURCE, edge::TARGET].map(|side| store.get(e, side).ok().and_then(|v| v.as_ref())))).collect()
    }

    impl Scan {
        pub(super) fn take(store: &Store) -> Option<Scan> {
            if !crate::testing::checked() {
                return None;
            }
            let (mut cards, mut left, mut lined) = (Vec::new(), BTreeMap::new(), Vec::new());
            let objects = store.alive().filter(|o| store.class_of(*o).ok() == Some(crate::INSTANCE_SPECIFICATION));
            for o in objects.collect::<Vec<_>>() {
                let (_, lines, nodes) = archforge_diagram::views_of(store, o);
                if !lines.is_empty() && crate::links::is_link_object(store, o) {
                    lined.push(o);
                }
                for n in nodes {
                    let edges = edges_of(store, n);
                    if let Some(asked) = asked_by_object(store, n).filter(|_| !edges.is_empty()) {
                        left.insert(n, (asked, edges));
                    }
                    cards.extend(sized(store, n).map(|sized| (n, sized)));
                }
            }
            Some(Scan { cards, left, lined })
        }

        pub(super) fn ran(&self, store: &Store) -> BTreeMap<Obj, (f64, f64)> {
            self.cards.iter().filter(|(n, _)| store.is_alive(*n)).map(|(n, _)| (*n, size_of(store, *n))).collect()
        }

        pub(super) fn check(self, store: &Store, ran: &BTreeMap<Obj, (f64, f64)>) -> Result<(), CommandError> {
            let said = |o: Obj| store.uuid(o).map(|u| u.to_string()).unwrap_or_else(|_| format!("{o:?}"));
            for (n, Sized { held, was, linked }) in self.cards {
                let Some(after_run) = ran.get(&n).copied().filter(|_| store.is_alive(n)) else { continue };
                let want = match (asked(store, n), shown_by(store, n)) {
                    (Some((_, now)), _) if after_run == held => archforge_diagram::commands::fit(held, was, now),
                    (None, Some(o)) if linked && after_run == held => {
                        let rows = archforge_diagram::diagram_of(store, n).map_or(0.0, |d| crate::figures::object_size(store, o, d).1);
                        (after_run.0, after_run.1.max(rows))
                    }
                    (None, _) => {
                        let changed = self.left.get(&n).filter(|(_, edges)| edges_of(store, n) != *edges);
                        let back = changed.and_then(|(was, _)| asked_by_object(store, n).filter(|now| now > was));
                        (after_run.0, after_run.1.max(back.map_or(0.0, f64::from).min(archforge_diagram::rules::MAX_SIZE)))
                    }
                    _ => after_run,
                };
                let is = size_of(store, n);
                if is != want {
                    let l = shown_by(store, n).map(said).unwrap_or_default();
                    return Err(fault(format!(
                        "refit missed the card {} of the object {l}: it is {is:?}, where the full scan sizes it {want:?}",
                        said(n)
                    )));
                }
            }
            for l in self.lined {
                let alone = store.is_alive(l) && !crate::links::is_link_object(store, l) && !crate::links::is_link(store, l);
                if alone && !archforge_diagram::views_of(store, l).1.is_empty() {
                    return Err(fault(format!("refit left the lines of {}, which is no link object now", said(l))));
                }
            }
            Ok(())
        }
    }
}

fn fit_reached(store: &mut Store, at: usize) -> Result<(), CommandError> {
    let ops = store.recorded().and_then(|ops| ops.get(at..)).unwrap_or_default();
    if ops.is_empty() {
        return Ok(());
    }
    let touched = Touched::of(store, ops);
    let mut reach = Reach::default();
    reach.read(store, &touched);
    if reach.is_empty() && !touched.unties {
        return Ok(());
    }
    let (before, were, left) = store
        .as_before(at, |st| {
            reach.read(st, &touched);
            let before: Vec<_> = reach.cards.iter().filter_map(|n| sized(st, *n).map(|sized| (*n, sized))).collect();
            let were: Vec<Obj> = reach.drawn.iter().copied().filter(|l| crate::links::is_link_object(st, *l)).collect();
            (before, were, left_by_paths(st, &touched))
        })
        .map_err(fail)?;
    #[cfg(feature = "testing")]
    crate::testing::count(reach.cards.len());
    let unlinked: Vec<Obj> =
        were.into_iter().filter(|l| store.is_alive(*l) && !crate::links::is_link_object(store, *l) && !crate::links::is_link(store, *l)).collect();
    for l in unlinked {
        for line in archforge_diagram::views_of(store, l).1 {
            if store.is_alive(line) {
                archforge_diagram::destroy_edge_with_links(store, line).map_err(fail)?;
            }
        }
    }
    for (n, Sized { held, was, linked }) in before {
        if !store.is_alive(n) || size_of(store, n) != held {
            continue;
        }
        match (asked(store, n), shown_by(store, n)) {
            (Some((_, now)), _) => archforge_diagram::commands::fit_node(store, n, was, now).map_err(fail)?,
            (None, Some(o)) if linked => crate::figures::grow_node(store, o, n).map_err(fail)?,
            _ => {}
        }
    }
    for (n, was) in left {
        if let Some(now) = asked_by_object(store, n) {
            archforge_diagram::commands::grow_back(store, n, was, now).map_err(fail)?;
        }
    }
    Ok(())
}

fn left_by_paths(store: &Store, touched: &Touched) -> Vec<(Obj, f32)> {
    let mut held = BTreeSet::new();
    for e in &touched.own {
        if store.class_of(*e).ok() == Some(archforge_diagram::EDGE) {
            visit(1);
            held.extend(crate::slot_paths::row_of(store, *e));
        }
    }
    let cards = held.into_iter().flat_map(|(d, o)| archforge_diagram::commands::nodes_showing(store, d, o));
    cards.filter_map(|n| Some((n, asked_by_object(store, n)?))).collect()
}

fn asked_by_object(store: &Store, n: Obj) -> Option<f32> {
    if !store.is_alive(n) {
        return None;
    }
    let (o, d) = (shown_by(store, n)?, archforge_diagram::diagram_of(store, n)?);
    if !crate::objects::is_object(store, o) || crate::links::is_link_object(store, o) {
        return None;
    }
    crate::figures::own_card(store, o, d).map(|card| card.height())
}

#[derive(Clone, Copy, Debug)]
struct Sized {
    held: (f64, f64),
    was: (f64, f64),
    linked: bool,
}

fn sized(store: &Store, n: Obj) -> Option<Sized> {
    if let Some((held, was)) = asked(store, n) {
        return Some(Sized { held, was, linked: true });
    }
    let (o, d) = (shown_by(store, n)?, archforge_diagram::diagram_of(store, n)?);
    let object = store.is_alive(n) && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION) && crate::objects::is_object(store, o);
    object.then(|| Sized { held: size_of(store, n), was: crate::figures::object_size(store, o, d), linked: false })
}

fn asked(store: &Store, n: Obj) -> Option<((f64, f64), (f64, f64))> {
    if !store.is_alive(n) {
        return None;
    }
    let (l, d) = (shown_by(store, n)?, archforge_diagram::diagram_of(store, n)?);
    Some((size_of(store, n), crate::figures::fitted_size(store, l, d)?))
}

fn size_of(store: &Store, n: Obj) -> (f64, f64) {
    let b = archforge_diagram::grid::bounds_of(store, n);
    (b.width, b.height)
}

fn shown_by(store: &Store, n: Obj) -> Option<Obj> {
    store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref()
}

struct Touched {
    own: BTreeSet<Obj>,
    named: BTreeSet<Obj>,
    placed: BTreeSet<Obj>,
    written: BTreeSet<Obj>,
    diagrams: BTreeSet<Obj>,
    unties: bool,
}

impl Touched {
    fn of(store: &Store, ops: &[Op]) -> Touched {
        let (mut own, mut named, mut placed, mut written, mut diagrams, mut unties) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), false);
        let prop = |p: PropId| store.universe().prop(p);
        for op in ops {
            let Some(obj) = op.obj() else { continue };
            own.insert(obj);
            let on = match op {
                Op::Set { prop, .. } | Op::Insert { prop, .. } | Op::Remove { prop, .. } | Op::Move { prop, .. } | Op::Reorder { prop, .. } => {
                    Some(*prop)
                }
                Op::Create { .. } | Op::Destroy { .. } | Op::Placed(_) => None,
            };
            if on.is_some_and(|p| p == instance_specification::CLASSIFIER || prop(p).is_some_and(|p| p.is_name)) {
                written.insert(obj);
            }
            let (changed, values): (Option<PropId>, [Option<&Value>; 2]) = match op {
                Op::Set { prop, old, new, .. } => {
                    unties |= old.as_ref().is_some();
                    (Some(*prop), [Some(old), Some(new)])
                }
                Op::Insert { prop, value, .. } => (Some(*prop), [Some(value), None]),
                Op::Remove { prop, value, .. } => {
                    unties = true;
                    (Some(*prop), [Some(value), None])
                }
                Op::Destroy { .. } => {
                    unties = true;
                    (None, [None, None])
                }
                Op::Create { .. } | Op::Move { .. } | Op::Reorder { .. } | Op::Placed(_) => (None, [None, None]),
            };
            let values = values.into_iter().flatten().filter_map(Value::as_ref);
            let Some(changed) = changed.and_then(prop) else { continue };
            if changed.is_composite {
                let values: Vec<Obj> = values.collect();
                placed.extend(values.iter().copied());
                named.extend(values);
                continue;
            }
            if changed.is_name {
                placed.insert(obj);
            } else if store.class_of(obj).ok() == Some(archforge_diagram::DIAGRAM) {
                diagrams.insert(obj);
            }
            named.extend(values);
        }
        Touched { own, named, placed, written, diagrams, unties }
    }
}

#[derive(Default)]
struct Reach {
    cards: BTreeSet<Obj>,
    drawn: BTreeSet<Obj>,
}

impl Reach {
    fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.drawn.is_empty()
    }

    fn read(&mut self, store: &Store, touched: &Touched) {
        for o in &touched.own {
            self.reach(store, *o, true);
            for d in diagrams_named(store, *o) {
                self.diagram(store, d);
            }
        }
        for o in touched.named.difference(&touched.own) {
            self.reach(store, *o, false);
        }
        for o in &touched.placed {
            self.owned(store, *o);
        }
        for o in &touched.written {
            if store.is_alive(*o) {
                self.named(store, *o);
            }
        }
        for d in &touched.diagrams {
            self.diagram(store, *d);
        }
    }

    fn reach(&mut self, store: &Store, o: Obj, deep: bool) {
        visit(1);
        let Ok(class) = store.class_of(o) else { return };
        if !store.is_alive(o) {
            return;
        }
        let is = |kind| store.universe().conforms(class, TypeRef::Class(kind));
        if class == INSTANCE_SPECIFICATION {
            self.instance(store, o, false);
        } else if class == SLOT {
            if let Some(holder) = holder_of(store, o) {
                self.instance(store, holder, false);
            }
        } else if is(VALUE_SPECIFICATION) {
            if let Some(holder) = holding(store, o) {
                self.instance(store, holder, false);
            }
        } else if class == archforge_diagram::DIAGRAM {
            if !deep {
                self.diagram(store, o);
            }
        } else if class == archforge_diagram::NODE {
            self.node(store, o);
        } else if class == archforge_diagram::EDGE {
            self.edge(store, o);
        } else if class == archforge_core::LINK {
            if let Some(element) = store.get(o, archforge_core::link::TARGET).ok().and_then(|v| v.as_ref())
                && store.class_of(element).ok() != Some(archforge_core::LINK)
            {
                self.reach(store, element, false);
            }
        } else if deep {
            if is(PROPERTY) {
                self.feature(store, o);
            } else if class == GENERALIZATION {
                if let Some((specific, _)) = store.container(o).ok().flatten() {
                    self.classifier(store, specific);
                }
            } else if is(CLASSIFIER) {
                self.classifier(store, o);
            }
        }
    }

    fn instance(&mut self, store: &Store, o: Obj, changed: bool) {
        self.cards_of(store, o);
        if changed {
            self.named(store, o);
        }
    }

    fn cards_of(&mut self, store: &Store, o: Obj) {
        let (mut next, mut seen) = (vec![o], BTreeSet::new());
        while let Some(o) = next.pop() {
            if !seen.insert(o) {
                continue;
            }
            visit(1);
            let root = crate::data_values::root(store, o);
            for x in [o, root] {
                if crate::links::is_link_object(store, x) {
                    let (_, lines, cards) = archforge_diagram::views_of(store, x);
                    if !lines.is_empty() || !cards.is_empty() {
                        self.drawn.insert(x);
                    }
                    self.cards.extend(cards);
                }
            }
            if !crate::applications::is_application(store, root) {
                continue;
            }
            let applied: Vec<_> = store.referring(root).filter(|(_, prop)| *prop == archforge_core::link::SOURCE).collect();
            visit(applied.len());
            for (link, _) in applied {
                if let Some(element) = store.get(link, archforge_core::link::TARGET).ok().and_then(|v| v.as_ref())
                    && element != root
                    && store.class_of(element).ok() == Some(INSTANCE_SPECIFICATION)
                {
                    next.push(element);
                }
            }
        }
    }

    fn named(&mut self, store: &Store, o: Obj) {
        let values: Vec<Obj> = store.referring(o).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(|(v, _)| v).collect();
        visit(values.len());
        for v in values {
            if let Some(holder) = holding(store, v) {
                self.cards_of(store, holder);
            }
        }
    }

    fn feature(&mut self, store: &Store, f: Obj) {
        self.slots_of(store, f);
        let associations: Vec<Obj> = store.referring(f).filter(|(_, prop)| *prop == association::MEMBER_END).map(|(a, _)| a).collect();
        visit(associations.len());
        for a in associations {
            let links: Vec<Obj> = store.referring(a).filter(|(_, prop)| *prop == instance_specification::CLASSIFIER).map(|(l, _)| l).collect();
            visit(links.len());
            for l in links {
                self.cards_of(store, l);
            }
        }
    }

    fn slots_of(&mut self, store: &Store, f: Obj) {
        let slots: Vec<Obj> = store.referring(f).filter(|(_, prop)| *prop == slot::DEFINING_FEATURE).map(|(s, _)| s).collect();
        visit(slots.len());
        for s in slots {
            if let Some(holder) = holder_of(store, s) {
                self.cards_of(store, holder);
            }
        }
    }

    fn classifier(&mut self, store: &Store, c: Obj) {
        let (mut next, mut seen) = (vec![c], BTreeSet::new());
        while let Some(c) = next.pop() {
            if !seen.insert(c) {
                continue;
            }
            let readers: Vec<_> = store.referring(c).collect();
            visit(1 + readers.len());
            for (x, prop) in readers {
                if prop == instance_specification::CLASSIFIER {
                    self.instance(store, x, true);
                } else if prop == typed_element::TYPE && store.class_of(x).is_ok_and(|k| store.universe().conforms(k, TypeRef::Class(PROPERTY))) {
                    self.feature(store, x);
                } else if prop == generalization::GENERAL
                    && let Some((specific, _)) = store.container(x).ok().flatten()
                {
                    next.push(specific);
                }
            }
        }
    }

    fn diagram(&mut self, store: &Store, d: Obj) {
        visit(1);
        let tops: Vec<Obj> = store.list(d, archforge_diagram::diagram::NODE).unwrap_or_default().iter().filter_map(Value::as_ref).collect();
        for n in tops.into_iter().flat_map(|top| archforge_diagram::node_tree(store, top)) {
            self.node(store, n);
        }
    }

    fn owned(&mut self, store: &Store, o: Obj) {
        let mut next = vec![o];
        while let Some(o) = next.pop() {
            visit(1);
            let Ok(class) = store.class_of(o) else { continue };
            if !store.is_alive(o) {
                continue;
            }
            let is = |kind| store.universe().conforms(class, TypeRef::Class(kind));
            if is(PROPERTY) {
                self.slots_of(store, o);
            } else if is(NAMESPACE) || class == archforge_core::FOLDER {
                next.extend(store.owned_elements(o).unwrap_or_default());
            }
        }
    }

    fn node(&mut self, store: &Store, n: Obj) {
        visit(1);
        if shown_by(store, n).is_some_and(|l| crate::links::is_link_object(store, l)) {
            self.cards.insert(n);
        }
    }

    fn edge(&mut self, store: &Store, e: Obj) {
        use archforge_diagram::edge;
        visit(1);
        for side in [edge::SOURCE, edge::TARGET] {
            if let Some(n) = store.get(e, side).ok().and_then(|v| v.as_ref()) {
                self.node(store, n);
            }
        }
        if let Some(element) = store.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref())
            && store.class_of(element).ok() == Some(INSTANCE_SPECIFICATION)
        {
            self.cards_of(store, element);
        }
    }
}

fn visit(objects: usize) {
    #[cfg(feature = "testing")]
    crate::testing::visit(objects);
    #[cfg(not(feature = "testing"))]
    let _ = objects;
}

fn diagrams_named(store: &Store, o: Obj) -> Vec<Obj> {
    let Some(info) = store.class_of(o).ok().and_then(|c| store.universe().info(c)) else { return Vec::new() };
    let diagram = |x: &Obj| store.class_of(*x).ok() == Some(archforge_diagram::DIAGRAM);
    let mut out = Vec::new();
    for p in &info.stored {
        let Some(meta) = store.universe().prop(*p) else { continue };
        if meta.is_composite || !matches!(meta.ty, TypeRef::Class(_) | TypeRef::Any) {
            continue;
        }
        let values = if meta.is_many() { store.list(o, *p).unwrap_or_default() } else { store.get(o, *p).map(|v| vec![v]).unwrap_or_default() };
        out.extend(values.iter().filter_map(Value::as_ref).filter(diagram));
    }
    out
}

fn holder_of(store: &Store, s: Obj) -> Option<Obj> {
    store.container(s).ok().flatten().filter(|(_, prop)| *prop == instance_specification::SLOT).map(|(o, _)| o)
}

fn holding(store: &Store, v: Obj) -> Option<Obj> {
    let mut at = v;
    for _ in 0..MAX_DEPTH {
        let (container, prop) = store.container(at).ok().flatten()?;
        if prop == slot::VALUE {
            return holder_of(store, container);
        }
        if prop == instance_specification::SPECIFICATION {
            return Some(container);
        }
        let class = store.class_of(container).ok()?;
        if !store.universe().conforms(class, TypeRef::Class(VALUE_SPECIFICATION)) {
            return None;
        }
        at = container;
    }
    None
}

#[cfg(test)]
mod tests {
    use archforge_mof::{CompositeSlabs, Uuid};

    use super::*;

    fn store() -> Store {
        let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), crate::metamodel().unwrap()]).unwrap();
        let slabs = CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .and_then(|s| s.with(crate::INDEX, Box::new(crate::UmlSlabs::default())))
            .and_then(archforge_diagram::with_slabs)
            .unwrap();
        let mut n: u64 = 0;
        let ids = move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            Uuid::v7(1_761_670_800_000, r)
        };
        Store::new(universe, Box::new(slabs), Box::new(ids))
    }

    #[test]
    fn links_at_each_other_end_the_reach() {
        let mut st = store();
        let (a, b) = (st.create(archforge_core::LINK).unwrap(), st.create(archforge_core::LINK).unwrap());
        st.set(a, archforge_core::link::TARGET, Value::Ref(b)).unwrap();
        st.set(b, archforge_core::link::TARGET, Value::Ref(a)).unwrap();
        for (o, deep) in [(a, true), (b, false)] {
            let mut reach = Reach::default();
            reach.reach(&st, o, deep);
            assert!(reach.is_empty(), "no card is reached");
        }
    }
}
