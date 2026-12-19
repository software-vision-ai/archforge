//! Each link object's drawing kept to its model after every UML command (AR-946), at a cost that
//! follows what the command changed, never the model's size: the ops the command recorded name the
//! objects it touched ([`Store::recorded`]), each is mapped to the link objects whose drawings read
//! it ([`Reach`]), and those alone are seen to. Each card is sized by its own rows, by what they asked
//! before the command, read in the state before it ([`Store::as_before`]), and what they ask now; and
//! a link object that stopped being one, its association class taken from its classifiers, loses
//! its lines, which no notation draws for an object. A command whose changes reach no link object's
//! drawing returns once it has read its own ops.

use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, Ctx, Document, Params};
use archforge_mof::{Obj, Op, PropId, Store, TypeRef, Value};
use serde_json::Value as Json;

use crate::commands::fail;
use crate::{
    CLASSIFIER, ENUMERATION_LITERAL, GENERALIZATION, INSTANCE_SPECIFICATION, NAMESPACE, PROPERTY, SLOT, VALUE_SPECIFICATION, generalization,
    instance_specification, instance_value, slot, typed_element,
};

/// How deep a value nests in values, or a classifier's specializations are followed, at most.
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
}

impl Mark {
    /// The mark before a change.
    pub(crate) fn take(store: &mut Store) -> Mark {
        if let Some(ops) = store.recorded() {
            return Mark { at: ops.len(), own: false };
        }
        store.begin();
        Mark { at: 0, own: true }
    }

    /// Once the change `ran`, sizes each link object's card its ops reach by its own rows, having
    /// asked as they did before it, by the one rule (`archforge_diagram::commands::fit_node`): one
    /// whose rows ask what they did keeps its size, one a person sized by hand among them; one at the
    /// size its rows asked follows them; one sized by hand keeps the room it was given beyond its
    /// rows. A card the change sized itself, as drawing a line does, keeps that size, and one it made
    /// was sized as it was made, so no card is fitted twice. A link object the change left an object
    /// and no link, as `uml.object.set` taking its association class from its classifiers does,
    /// loses every line it has on every diagram, with the notes' links on them, in the same step,
    /// and keeps its cards as an object's. A change refused fits nothing.
    pub(crate) fn fit(self, store: &mut Store, ran: bool) -> Result<(), CommandError> {
        let fitted = if ran { fit_reached(store, self.at) } else { Ok(()) };
        if self.own {
            // The ops of a change outside a recording are kept by no one.
            drop(store.end());
        }
        fitted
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
    let (before, were) = store
        .as_before(at, |st| {
            reach.read(st, &touched);
            let before: Vec<_> = reach.cards.iter().filter_map(|n| asked(st, *n).map(|(held, was)| (*n, held, was))).collect();
            let were: Vec<Obj> = reach.drawn.iter().copied().filter(|l| crate::links::is_link_object(st, *l)).collect();
            (before, were)
        })
        .map_err(fail)?;
    let unlinked: Vec<Obj> =
        were.into_iter().filter(|l| store.is_alive(*l) && !crate::links::is_link_object(store, *l) && !crate::links::is_link(store, *l)).collect();
    for l in unlinked {
        for line in archforge_diagram::views_of(store, l).1 {
            if store.is_alive(line) {
                archforge_diagram::destroy_edge_with_links(store, line).map_err(fail)?;
            }
        }
    }
    for (n, held, was) in before {
        if !store.is_alive(n) || size_of(store, n) != held {
            continue;
        }
        if let Some((_, now)) = asked(store, n) {
            archforge_diagram::commands::fit_node(store, n, was, now).map_err(fail)?;
        }
    }
    Ok(())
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
/// names, as a line's old end, a node a diagram takes in or an object a value names. `placed` holds
/// each object whose name or place changed, as a package renamed or a class moved: a card names a
/// feature by its owners' names where two of its features share a name (`Work::Job::salary`), so it
/// reads every owner above it. `unties` says whether an op took a reference or an object away, which
/// the state after the change no longer shows.
struct Touched {
    own: BTreeSet<Obj>,
    named: BTreeSet<Obj>,
    placed: BTreeSet<Obj>,
    unties: bool,
}

impl Touched {
    fn of(store: &Store, ops: &[Op]) -> Touched {
        let mut touched = Touched { own: BTreeSet::new(), named: BTreeSet::new(), placed: BTreeSet::new(), unties: false };
        let composite = |prop: PropId| store.universe().prop(prop).is_some_and(|p| p.is_composite);
        let name_of = |o: Obj| store.class_of(o).ok().and_then(|c| store.universe().info(c)).and_then(|i| i.name_prop);
        for op in ops {
            touched.own.insert(op.obj());
            let (prop, values): (Option<PropId>, [Option<&Value>; 2]) = match op {
                Op::Set { prop, old, new, .. } => {
                    touched.unties |= old.as_ref().is_some();
                    (Some(*prop), [Some(old), Some(new)])
                }
                Op::Insert { prop, value, .. } => (Some(*prop), [Some(value), None]),
                Op::Remove { prop, value, .. } => {
                    touched.unties = true;
                    (Some(*prop), [Some(value), None])
                }
                Op::Destroy { .. } => {
                    touched.unties = true;
                    (None, [None, None])
                }
                Op::Create { .. } | Op::Move { .. } | Op::Reorder { .. } => (None, [None, None]),
            };
            let values = values.into_iter().flatten().filter_map(Value::as_ref);
            match prop {
                Some(prop) if composite(prop) => {
                    let values: Vec<Obj> = values.collect();
                    touched.placed.extend(values.iter().copied());
                    touched.named.extend(values);
                }
                Some(prop) if name_of(op.obj()) == Some(prop) => {
                    touched.placed.insert(op.obj());
                    touched.named.extend(values);
                }
                _ => touched.named.extend(values),
            }
        }
        touched
    }
}

/// The nodes of the link objects' cards that read what a change touched, in one state of the store or
/// in both. A card reads its link object, its slots and their values, a data value they hold, the
/// objects at its ends, its classifiers and their features, its general classifiers, the types of
/// those features, a stereotype applied to it with its values, and its lines and the cards they end
/// at on its diagram.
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
        }
        for o in touched.named.difference(&touched.own) {
            self.reach(store, *o, false);
        }
        for o in &touched.placed {
            self.owned(store, *o);
        }
    }

    /// The cards with a slot of a feature `o` holds, at any depth of packages, folders and
    /// classifiers, each of which a card may name it by: what a name or a place changed reaches, so
    /// it costs what `o` holds. An instance and what it holds are no owner of a feature.
    fn owned(&mut self, store: &Store, o: Obj) {
        let mut next = vec![o];
        while let Some(o) = next.pop() {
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

    /// Adds the cards that read `o`. A touched object is followed `deep` to what reads it through the
    /// model, as an object's name reaches each link object whose end names it; an object a value
    /// named is no change of its own, so it reaches only the cards it is part of.
    fn reach(&mut self, store: &Store, o: Obj, deep: bool) {
        let Ok(class) = store.class_of(o) else { return };
        if !store.is_alive(o) {
            return;
        }
        let is = |kind| store.universe().conforms(class, TypeRef::Class(kind));
        if class == INSTANCE_SPECIFICATION {
            self.instance(store, o);
            if deep {
                self.named(store, o);
            }
        } else if class == ENUMERATION_LITERAL {
            if deep {
                self.named(store, o);
            }
        } else if class == SLOT {
            if let Some(holder) = holder_of(store, o) {
                self.instance(store, holder);
            }
        } else if is(VALUE_SPECIFICATION) {
            if let Some(holder) = holding(store, o) {
                self.instance(store, holder);
            }
        } else if class == archforge_diagram::NODE {
            self.node(store, o);
        } else if class == archforge_diagram::EDGE {
            self.edge(store, o);
        } else if class == archforge_core::LINK {
            if let Some(element) = store.get(o, archforge_core::link::TARGET).ok().and_then(|v| v.as_ref()) {
                self.reach(store, element, false);
            }
        } else if deep {
            if is(PROPERTY) {
                self.slots_of(store, o);
            } else if class == GENERALIZATION {
                if let Some((specific, _)) = store.container(o).ok().flatten() {
                    self.classifier(store, specific, &mut BTreeSet::new());
                }
            } else if is(CLASSIFIER) {
                self.classifier(store, o, &mut BTreeSet::new());
            }
        }
    }

    /// The cards of the object `o`: its own, those of the object or link that holds it where it is a
    /// data value, and those of the element it is applied to where it is a stereotype application.
    fn instance(&mut self, store: &Store, o: Obj) {
        for x in [o, crate::data_values::root(store, o)] {
            if crate::links::is_link_object(store, x) {
                let (_, lines, cards) = archforge_diagram::views_of(store, x);
                if !lines.is_empty() || !cards.is_empty() {
                    self.drawn.insert(x);
                }
                self.cards.extend(cards);
            }
        }
        if !crate::applications::is_application(store, o) {
            return;
        }
        let applied = store.referring(o).filter(|(_, prop)| *prop == archforge_core::link::SOURCE);
        for (link, _) in applied.collect::<Vec<_>>() {
            if let Some(element) = store.get(link, archforge_core::link::TARGET).ok().and_then(|v| v.as_ref())
                && element != o
                && store.class_of(element).ok() == Some(INSTANCE_SPECIFICATION)
            {
                self.instance(store, element);
            }
        }
    }

    /// The cards of each object a value names `o` in: the objects at a link object's ends, an
    /// enumeration's literal a slot holds.
    fn named(&mut self, store: &Store, o: Obj) {
        let values: Vec<Obj> = store.referring(o).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(|(v, _)| v).collect();
        for v in values {
            if let Some(holder) = holding(store, v) {
                self.instance(store, holder);
            }
        }
    }

    /// The cards of each object with a slot of the feature `f`.
    fn slots_of(&mut self, store: &Store, f: Obj) {
        let slots: Vec<Obj> = store.referring(f).filter(|(_, prop)| *prop == slot::DEFINING_FEATURE).map(|(s, _)| s).collect();
        for s in slots {
            if let Some(holder) = holder_of(store, s) {
                self.instance(store, holder);
            }
        }
    }

    /// The cards that read the classifier `c`: each of its instances', each object's with a slot of a
    /// feature it types, and each that reads a classifier specializing it, whose instances inherit
    /// its features and name them by it.
    fn classifier(&mut self, store: &Store, c: Obj, seen: &mut BTreeSet<Obj>) {
        if seen.len() >= MAX_DEPTH || !seen.insert(c) {
            return;
        }
        let readers: Vec<_> = store.referring(c).collect();
        for (x, prop) in readers {
            if prop == instance_specification::CLASSIFIER {
                self.instance(store, x);
            } else if prop == typed_element::TYPE && store.class_of(x).is_ok_and(|k| store.universe().conforms(k, TypeRef::Class(PROPERTY))) {
                self.slots_of(store, x);
            } else if prop == generalization::GENERAL
                && let Some((specific, _)) = store.container(x).ok().flatten()
            {
                self.classifier(store, specific, seen);
            }
        }
    }

    /// The node `n` where it is a link object's card.
    fn node(&mut self, store: &Store, n: Obj) {
        if shown_by(store, n).is_some_and(|l| crate::links::is_link_object(store, l)) {
            self.cards.insert(n);
        }
    }

    /// The cards the line `e` ends at, and those of the link object it is a line of.
    fn edge(&mut self, store: &Store, e: Obj) {
        use archforge_diagram::edge;
        for side in [edge::SOURCE, edge::TARGET] {
            if let Some(n) = store.get(e, side).ok().and_then(|v| v.as_ref()) {
                self.node(store, n);
            }
        }
        if let Some(element) = store.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref())
            && store.class_of(element).ok() == Some(INSTANCE_SPECIFICATION)
        {
            self.instance(store, element);
        }
    }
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
