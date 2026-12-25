//! Each link object's drawing kept to its model after every UML command (AR-946), at a cost that
//! follows what the command changed, never the model's size: the ops the command recorded name the
//! objects it touched ([`Store::recorded`]), each is mapped to the link objects whose drawings read
//! it ([`Reach`]), and those alone are seen to. Each card is sized by its own rows, by what they asked
//! before the command, read in the state before it ([`Store::as_before`]), and what they ask now; and
//! a link object that stopped being one, its association class taken from its classifiers, loses
//! its lines, which no notation draws for an object. An object's card, which only ever grows, grows as
//! a slot's path that said one of its rows goes ([`left_by_paths`], AR-951). A command whose changes
//! reach no link object's drawing and take nothing away returns once it has read its own ops. In tests, with the feature `testing`, every change is
//! checked against a full scan of the cards, so a card the reach misses fails whatever test runs it.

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

/// How deep a value nests in values, at most.
const MAX_DEPTH: usize = 64;

/// Runs the UML command `run` and then sizes each link object's card whose rows it could have
/// changed by those rows, and takes the lines of one it made no link object ([`Mark::fit`]): a
/// name, a type shown, a value, a slot, a line, a stereotype, a classifier. Every undoable UML command runs through it (the crate's `cmd!`), and so does a UML
/// element's removal, so the window, the control channel and Chat size a card alike, in the
/// command's own undo step, and no command is left out.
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

/// Where a command's ops start in the store's recording, so that what it touched is read after it.
/// Outside a recording, as a test may run a change, one is kept for the change alone.
pub(crate) struct Mark {
    at: usize,
    own: bool,
    /// The full scan the change is checked against, in tests alone.
    #[cfg(feature = "testing")]
    scan: Option<scan::Scan>,
}

impl Mark {
    /// The mark before a change.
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

    /// Once the change `ran`, sizes each link object's card its ops reach by its own rows, having
    /// asked as they did before it, by the one rule (`archforge_diagram::commands::fit_node`): one
    /// whose rows ask what they did keeps its size, one a person sized by hand among them; one at the
    /// size its rows asked follows them; one sized by hand keeps the room it was given beyond its
    /// rows. A card the change sized itself, as drawing a line does, keeps that size, and one it made
    /// was sized as it was made, so no card is fitted twice. An object the change made a link object,
    /// as `uml.object.set` giving it an association class does, has its cards fitted from the size an
    /// object's card asked ([`Sized`]). A link object the change left an object and no link, as
    /// `uml.object.set` taking its association class from its classifiers does, loses every line it
    /// has on every diagram, with the notes' links on them, in the same step, and keeps its cards as
    /// an object's, each grown to its rows where it is shorter. A change refused fits nothing.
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
            // The ops of a change outside a recording are kept by no one.
            drop(store.end());
        }
        fitted
    }
}

/// The full scan every change is checked against in tests, with the feature `testing` (AR-946), as
/// every card was sized before a change's reach was read from its ops: before the change, each
/// object's card, a link object's among them, with the size its node holds and the size its rows ask
/// ([`super::Sized`]), and each link object with a line; after it, a card the change left at the size
/// it held must be, where it is a link object's card now, at what the one rule
/// (`archforge_diagram::commands::fit`) gives from what it asked then and its rows ask now, a link
/// object's before or an object's that became one, and where a link object's card became an object's,
/// grown to its rows where it is shorter, its width kept; an object's card whose slots' values had an
/// edge the change took or moved must be no shorter than its rows where they ask for more than they did,
/// and every other object's card as the change left it (AR-951); and a link object the change left an
/// object alone must have no line. A card or a line [`Reach`] missed fails the change, naming it, so
/// whatever test runs that command fails. A test that times commands over many link objects leaves
/// the scan out ([`crate::testing::unchecked`]).
#[cfg(feature = "testing")]
mod scan {
    use std::collections::BTreeMap;

    use archforge_engine::CommandError;
    use archforge_mof::{Obj, Store};

    use crate::commands::fault;

    use super::{Sized, asked, asked_by_object, shown_by, size_of, sized};

    pub(super) struct Scan {
        /// Each object's card, a link object's among them, as it was sized.
        cards: Vec<(Obj, Sized)>,
        /// Each object's card whose slots' values have an edge on its diagram, with the height its own
        /// rows ask and those edges.
        left: BTreeMap<Obj, (f32, Vec<EdgeAt>)>,
        /// Each link object drawn as a line.
        lined: Vec<Obj>,
    }

    /// An edge with the nodes it joins.
    type EdgeAt = (Obj, [Option<Obj>; 2]);

    /// The edges of the values of the slots of the object whose card is at `n`, on its diagram.
    fn edges_of(store: &Store, n: Obj) -> Vec<EdgeAt> {
        use archforge_diagram::edge;
        let Some((o, d)) = shown_by(store, n).zip(archforge_diagram::diagram_of(store, n)) else { return Vec::new() };
        let values = crate::objects::slots(store, o).into_iter().flat_map(|s| crate::objects::values_of(store, s).collect::<Vec<_>>());
        let edges = values.flat_map(|v| archforge_diagram::commands::edges_showing(store, d, v));
        edges.map(|e| (e, [edge::SOURCE, edge::TARGET].map(|side| store.get(e, side).ok().and_then(|v| v.as_ref())))).collect()
    }

    impl Scan {
        /// The scan before a change; none where this thread leaves it out.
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

        /// The size each card holds once the change ran, before it is fitted.
        pub(super) fn ran(&self, store: &Store) -> BTreeMap<Obj, (f64, f64)> {
            self.cards.iter().filter(|(n, _)| store.is_alive(*n)).map(|(n, _)| (*n, size_of(store, *n))).collect()
        }

        /// The change refused where its fit differs from the full scan's.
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

/// [`Mark::fit`] for the ops recorded since `at`.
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
    // What the state before the change read the same way finds too: a line the change took away, a
    // value it destroyed, joined what is gone now to the card that read it.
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

/// The cards, in the state before a change, of the objects whose slots' values had an edge the change
/// took away or moved (AR-951), each with the height its own rows asked then: the row a path said, or one
/// left at another card left past the card's node, is the card's own again where the value stays, whatever
/// took the edge, the card it ran to, one that card was nested in, or the edge alone. A link object's
/// card is none of them, as it follows its rows by its own rule ([`asked`]).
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

/// The height the card at the node `n` of an object asks by its own rows ([`crate::figures::own_card`]);
/// none for a node that is gone or shows anything else, a link object, which is sized by [`asked`],
/// among them.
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

/// What a node of a card held and asked before a change: a link object's card the size its own rows
/// asked ([`asked`]), and an object's card, which the change may make a link object's, the size an
/// object's card is placed at ([`crate::figures::object_size`]), so a card at it follows the link
/// object's rows and one sized larger by hand keeps that room. A card the change left an object's
/// follows an object's rule ([`crate::figures::grow_node`]): grown to its rows where it is shorter, its
/// width kept.
#[derive(Clone, Copy, Debug)]
struct Sized {
    held: (f64, f64),
    was: (f64, f64),
    /// Whether it was a link object's card.
    linked: bool,
}

/// [`Sized`] for the node `n` in `store` as it is; none for a node that is gone or shows no object.
fn sized(store: &Store, n: Obj) -> Option<Sized> {
    if let Some((held, was)) = asked(store, n) {
        return Some(Sized { held, was, linked: true });
    }
    let (o, d) = (shown_by(store, n)?, archforge_diagram::diagram_of(store, n)?);
    let object = store.is_alive(n) && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION) && crate::objects::is_object(store, o);
    object.then(|| Sized { held: size_of(store, n), was: crate::figures::object_size(store, o, d), linked: false })
}

/// The size the node `n` of a link object's card holds and the size its own rows ask there
/// ([`crate::figures::fitted_size`]); None for a node that is gone or shows no link object.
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

/// The objects a change's ops touched: each op's own object, and apart, each object an op's value
/// names, as a line's old end, a node a diagram takes in, a diagram a tag lists or an object a value
/// names. `placed` holds each object whose name or place changed, as a package renamed or a class
/// moved: a card names a feature by its owners' names where two of its features share a name
/// (`Work::Job::salary`), so it reads every owner above it. `written` holds each object whose name or
/// classifiers changed, all a value naming it writes of it. `diagrams` holds each diagram whose own
/// setting an op changed, neither its name nor what it holds. `unties` says whether an op took a
/// reference or an object away, which the state after the change no longer shows.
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

/// The nodes of the link objects' cards that read what a change touched, in one state of the store or
/// in both. A card reads its link object, its slots and their values, a data value they hold, each
/// object a value names, by its name or else its classifiers' names, the objects at its ends, its
/// ends' names, which each end's siblings number, its classifiers and their features, its general
/// classifiers, the types of those features, a stereotype applied to it with its values, what its
/// diagram is set to show, and its lines and the cards they end at on its diagram.
#[derive(Default)]
struct Reach {
    /// The nodes of link objects' cards.
    cards: BTreeSet<Obj>,
    /// The link objects drawn as a card or a line.
    drawn: BTreeSet<Obj>,
}

impl Reach {
    fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.drawn.is_empty()
    }

    /// Adds the cards that read what `touched` names in `store` as it is.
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

    /// Adds the cards that read `o`. A touched object is followed `deep` to what reads it through the
    /// model, as a feature reaches each object with a slot of it; an object a value named is no change
    /// of its own, so it reaches only the cards it is part of, and a diagram it names, as a tag that
    /// lists it, each link object's card on it. An object whose name or classifiers changed reaches
    /// the cards whose values name it apart ([`Touched`]'s `written`).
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
            // A link at a link, which only a damaged file holds, reaches no further: no read loops.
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

    /// The cards of the object `o`: its own, those of the object or link that holds it where it is a
    /// data value, and those of the element it is applied to where it is a stereotype application;
    /// and where what a value naming it writes `changed`, its name, its classifiers or their names,
    /// the cards of each object or link whose value names it ([`Reach::named`]). An object whose slots
    /// or lines changed alone, or that an op's value only names, is written as it was, so it reaches
    /// no further: an object at a thousand links costs no more to edit than one at none.
    fn instance(&mut self, store: &Store, o: Obj, changed: bool) {
        self.cards_of(store, o);
        if changed {
            self.named(store, o);
        }
    }

    /// The cards of the object `o` and of what it is part of: the object or link that holds it where it
    /// is a data value, and the element it is applied to where it is a stereotype application, through
    /// each core link from it, as its element's card reads it ([`crate::applications::applied_to`]).
    /// Each object is read once: a damaged file may apply one application to another and that one back.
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
            // A data value a stereotype's value holds is part of the application, which its element's
            // card writes.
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

    /// The cards of each object a value names `o` in: the objects at a link object's ends, an
    /// enumeration's literal a slot holds.
    fn named(&mut self, store: &Store, o: Obj) {
        let values: Vec<Obj> = store.referring(o).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(|(v, _)| v).collect();
        visit(values.len());
        for v in values {
            if let Some(holder) = holding(store, v) {
                self.cards_of(store, holder);
            }
        }
    }

    /// The cards that read the feature `f`: each object's with a slot of it, and where it is an end
    /// of an association, each link's of that association, as each end's name is numbered by its
    /// siblings' (`Person 1`), so an end renamed or retyped renames another.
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

    /// The cards of each object with a slot of the feature `f`.
    fn slots_of(&mut self, store: &Store, f: Obj) {
        let slots: Vec<Obj> = store.referring(f).filter(|(_, prop)| *prop == slot::DEFINING_FEATURE).map(|(s, _)| s).collect();
        visit(slots.len());
        for s in slots {
            if let Some(holder) = holder_of(store, s) {
                self.cards_of(store, holder);
            }
        }
    }

    /// The cards that read the classifier `c`: each of its instances', which a value names by its
    /// classifiers' names where it has no name of its own, each that reads a feature it types, and
    /// each that reads a classifier specializing it, whose instances inherit its features and name
    /// them by it, at any depth and however many specialize it, each classifier read once.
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

    /// Each link object's card on the diagram `d`, nested in another card or not: what the diagram is
    /// set to show, as a stereotype's values, its cards read.
    fn diagram(&mut self, store: &Store, d: Obj) {
        visit(1);
        let tops: Vec<Obj> = store.list(d, archforge_diagram::diagram::NODE).unwrap_or_default().iter().filter_map(Value::as_ref).collect();
        for n in tops.into_iter().flat_map(|top| archforge_diagram::node_tree(store, top)) {
            self.node(store, n);
        }
    }

    /// The cards with a slot of a feature `o` holds, at any depth of packages, folders and
    /// classifiers, each of which a card may name it by: what a name or a place changed reaches, so
    /// it costs what `o` holds. An instance and what it holds are no owner of a feature.
    fn owned(&mut self, store: &Store, o: Obj) {
        // Containment is a tree, which the store keeps as a change makes one and as a file is read
        // back (`archforge_mof::rows::restore` refuses a loop), so the walk ends.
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

    /// The node `n` where it is a link object's card.
    fn node(&mut self, store: &Store, n: Obj) {
        visit(1);
        if shown_by(store, n).is_some_and(|l| crate::links::is_link_object(store, l)) {
            self.cards.insert(n);
        }
    }

    /// The cards the line `e` ends at, and those of the link object it is a line of.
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

/// Counts `objects` more read by a reach, what the crate's tests count of a change's fit
/// ([`crate::testing::objects_visited`]); nothing outside them.
fn visit(objects: usize) {
    #[cfg(feature = "testing")]
    crate::testing::visit(objects);
    #[cfg(not(feature = "testing"))]
    let _ = objects;
}

/// The diagrams the object `o` names by a reference of its own, as a tag lists the diagrams that show
/// stereotypes' values: an op on it changes what they are set to show.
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

/// The object or link whose slot `s` is.
fn holder_of(store: &Store, s: Obj) -> Option<Obj> {
    store.container(s).ok().flatten().filter(|(_, prop)| *prop == instance_specification::SLOT).map(|(o, _)| o)
}

/// The object or link a value is part of, at any depth of values: the holder of the slot it is in, or
/// the object it specifies. None for a value elsewhere, such as an attribute's default.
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

    /// A store over the core, the diagrams and UML, its ids counted up so none repeats.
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

    /// Two core links at each other, which no command makes but a file may hold, end the reach of
    /// either: a link reaches the element at its target, and a link there no further.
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
