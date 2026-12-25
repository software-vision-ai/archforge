//! A store as the rows of its metamodels' generated tables, and back: what a project writes to its
//! database as the user works and reads when it opens. One row per object in the table of its
//! class (its id and its single-valued stored properties), one row per value of a multi-valued
//! stored property in that property's junction (owner, position, value), and beside them the order of
//! the lists as two branches may change it ([`Order`]). Nothing here talks to a database: the project
//! crate moves these rows.
//!
//! Reading back trusts nothing: every row is checked against its table's shape, every value goes
//! through the store's own setters (types, multiplicities, containment, lengths), an id seen twice,
//! a reference to no object, an object listed as a part twice, a value twice in a unique list or a
//! nesting deeper than [`MAX_NESTING`] refuses the whole snapshot, and the store is left as it was.
//! The work is linear in the rows: depths are found once, and a unique list is checked for repeats
//! once before it is built.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;

use archforge_engine::{CommandError, Reason};

use crate::meta::{ClassId, DataKind, PropId, Property, TypeRef};
use crate::places::{ListRule, Mark, Rank, before};
use crate::schema::{Junction, Table};
use crate::store::{Delta, Invalid, Marked, Obj, Op, Placing, Store};
use crate::{Uuid, Value};

/// The deepest an object may be nested in its containers when read back: every containment step
/// walks the chain above it, so the depth is checked before anything is built.
pub const MAX_NESTING: usize = 256;
/// What a change that nests too deep is refused about, the kind of its [`Reason::TooDeep`].
pub const NESTED: &str = "nested element";

/// One stored value as a database cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Null,
    Bool(bool),
    /// An integer, an enumeration literal's index, or an unlimited natural (-1 for `*`).
    Int(i64),
    /// Always finite.
    Real(f64),
    Text(Arc<str>),
    /// An object's id: a row's own, or a reference.
    Id(Uuid),
    /// Bytes a host keeps of its own; no property holds any.
    Bytes(Arc<[u8]>),
}

/// The rows of a store: per table (in the order the tables were given) its rows, each with its
/// columns in the table's order; per junction (likewise) its (owner, position, value) rows. A list
/// without order ([`ListRule::NoOrder`]) stands in the order of its values' ids.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rows {
    pub tables: Vec<Vec<Vec<Cell>>>,
    pub junctions: Vec<Vec<(Uuid, u32, Cell)>>,
    pub order: Order,
}

/// What the store keeps of the order of its lists beside the lists ([`crate::places`]). It is no
/// content: a comparison of two models does not read it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Order {
    /// Per junction of a list that holds parts, the rank of each of its rows' values, in the rows'
    /// order; none for any other. A list whose ranks are missing or do not stand in the order of its
    /// rows is given new ones when it is built.
    pub ranks: Vec<Vec<Rank>>,
    /// Per junction, the mark of each owner's list that has one.
    pub marks: Vec<Vec<(Uuid, Mark)>>,
    /// The mark of who owns whom.
    pub tree: Option<Mark>,
}

impl Order {
    /// The bytes it holds: each rank and each mark.
    pub fn bytes(&self) -> usize {
        let ranks = self.ranks.iter().flatten().map(|rank| size_of_val(rank).saturating_add(rank.heap_bytes()));
        let marks = self.marks.iter().flatten().map(size_of_val);
        ranks.chain(marks).chain(self.tree.as_ref().map(size_of_val)).fold(0, usize::saturating_add)
    }
}

impl Rows {
    /// How many rows there are in all.
    pub fn len(&self) -> usize {
        self.tables.iter().map(Vec::len).sum::<usize>() + self.junctions.iter().map(Vec::len).sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn refused(why: impl Into<String>) -> Invalid {
    Invalid::Refused(why.into())
}

/// A value as a key for finding repeats in a list: equal keys exactly for the values the store
/// calls equal (it is made from the value read, not the cell, so two cells read as one value are
/// one key).
#[derive(PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Null,
    Bool(bool),
    Int(i64),
    /// The bits of a real; both zeros are one key, as they are one value.
    Real(u64),
    Text(Arc<str>),
    Unlimited(Option<u64>),
    Enum(u32),
    Ref(Obj),
}

pub(crate) fn key(value: &Value) -> Key {
    match value {
        Value::Null => Key::Null,
        Value::Bool(b) => Key::Bool(*b),
        Value::Int(i) => Key::Int(*i),
        Value::Real(r) => Key::Real(if *r == 0.0 { 0 } else { r.to_bits() }),
        Value::Str(t) => Key::Text(t.clone()),
        Value::Unlimited(n) => Key::Unlimited(*n),
        Value::Enum(i) => Key::Enum(*i),
        Value::Ref(o) => Key::Ref(*o),
    }
}

/// A stored value as a cell.
fn cell_of(store: &Store, value: &Value) -> Result<Cell, Invalid> {
    Ok(match value {
        Value::Null => Cell::Null,
        Value::Bool(b) => Cell::Bool(*b),
        Value::Int(i) => Cell::Int(*i),
        Value::Real(r) => Cell::Real(*r),
        Value::Str(s) => Cell::Text(s.clone()),
        Value::Unlimited(None) => Cell::Int(-1),
        Value::Unlimited(Some(n)) => Cell::Int(i64::try_from(*n).map_err(|_| refused(format!("the unlimited natural {n} is too large to store")))?),
        Value::Enum(i) => Cell::Int(i64::from(*i)),
        Value::Ref(o) => Cell::Id(store.uuid(*o)?),
    })
}

/// A cell read back as a value of `prop`; a cell of the wrong kind is refused.
fn value_of(store: &Store, prop: &Property, cell: &Cell, ids: &HashMap<Uuid, Obj>) -> Result<Value, Invalid> {
    let wrong = || refused(format!("{} holds a value of the wrong kind", prop.name));
    if *cell == Cell::Null {
        return Ok(Value::Null);
    }
    match prop.ty {
        TypeRef::Class(_) | TypeRef::Any => match cell {
            Cell::Id(u) => {
                ids.get(u).copied().map(Value::Ref).ok_or_else(|| refused(format!("{} refers to {u}, which is not in the project", prop.name)))
            }
            _ => Err(wrong()),
        },
        TypeRef::Data(d) => {
            let kind =
                store.universe().data_type(d).map(|t| t.kind.clone()).ok_or_else(|| Invalid::Internal(format!("there is no data type {}", d.0)))?;
            match (kind, cell) {
                (DataKind::Boolean, Cell::Bool(b)) => Ok(Value::Bool(*b)),
                (DataKind::Boolean, Cell::Int(0)) => Ok(Value::Bool(false)),
                (DataKind::Boolean, Cell::Int(1)) => Ok(Value::Bool(true)),
                (DataKind::Integer, Cell::Int(i)) => Ok(Value::Int(*i)),
                (DataKind::Real, Cell::Real(r)) if r.is_finite() => Ok(Value::Real(*r)),
                // An integer cell for a real column is exact only within the 53 bits of an f64.
                (DataKind::Real, Cell::Int(i)) if i.unsigned_abs() <= 1 << 53 => Ok(Value::Real(*i as f64)),
                (DataKind::String, Cell::Text(t)) => Ok(Value::Str(t.clone())),
                (DataKind::UnlimitedNatural, Cell::Int(-1)) => Ok(Value::Unlimited(None)),
                (DataKind::UnlimitedNatural, Cell::Int(n)) => u64::try_from(*n).map(|n| Value::Unlimited(Some(n))).map_err(|_| wrong()),
                (DataKind::Enumeration(literals), Cell::Int(i)) => match (usize::try_from(*i), u32::try_from(*i)) {
                    (Ok(at), Ok(index)) if at < literals.len() => Ok(Value::Enum(index)),
                    _ => Err(wrong()),
                },
                _ => Err(wrong()),
            }
        }
    }
}

#[cfg(feature = "testing")]
thread_local! {
    static BUILT_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times [`snapshot`] has run on the calling thread, for tests that check which thread
/// builds rows.
#[cfg(feature = "testing")]
pub fn built_here() -> u64 {
    BUILT_HERE.with(std::cell::Cell::get)
}

/// The store's rows for `tables` and `junctions`. An object whose class has no table is refused,
/// so nothing is ever left out of a save without a word.
pub fn snapshot(store: &Store, tables: &[Table], junctions: &[Junction]) -> Result<Rows, Invalid> {
    #[cfg(feature = "testing")]
    BUILT_HERE.with(|n| n.set(n.get().saturating_add(1)));
    let mut by_class: HashMap<ClassId, Vec<Obj>> = HashMap::new();
    for o in store.alive() {
        by_class.entry(store.class_of(o)?).or_default().push(o);
    }
    let mut rows = Rows::default();
    for table in tables {
        let mut out = Vec::new();
        for &o in by_class.get(&table.class).map(Vec::as_slice).unwrap_or_default() {
            let mut row = Vec::with_capacity(table.columns.len());
            for c in table.columns {
                row.push(match c.prop {
                    None => Cell::Id(store.uuid(o)?),
                    Some(p) => cell_of(store, &store.get(o, p)?)?,
                });
            }
            out.push(row);
        }
        rows.tables.push(out);
    }
    let tabled: HashSet<ClassId> = tables.iter().map(|t| t.class).collect();
    if let Some(class) = by_class.keys().find(|c| !tabled.contains(c)) {
        let name = store.universe().class(*class).map(|c| c.name.to_string()).unwrap_or_default();
        return Err(refused(format!("objects of {name} have no table to be saved in")));
    }
    // Every list a saved object has must have its junction, or its values would be left out.
    let covered: HashSet<(ClassId, crate::meta::PropId)> = junctions.iter().map(|j| (j.class, j.prop)).collect();
    for table in tables {
        let info = store.universe().info(table.class).ok_or_else(|| Invalid::Internal(format!("there is no class {}", table.class.0)))?;
        for p in &info.stored {
            let many = store.universe().prop(*p).is_some_and(Property::is_many);
            if many && !covered.contains(&(table.class, *p)) {
                return Err(refused(format!(
                    "{}'s lists of {} have no table to be saved in",
                    table.name,
                    store.universe().prop(*p).map(|x| x.name.to_string()).unwrap_or_default()
                )));
            }
        }
    }
    let mut marks: HashMap<(ClassId, PropId), Vec<(Uuid, Mark)>> = HashMap::new();
    for (of, mark) in store.marks() {
        match of {
            Marked::Tree => rows.order.tree = Some(mark),
            Marked::List(o, prop) => marks.entry((store.class_of(o)?, prop)).or_default().push((store.uuid(o)?, mark)),
        }
    }
    for j in junctions {
        let (mut out, mut ranks) = (Vec::new(), Vec::new());
        let parts = store.universe().prop(j.prop).is_some_and(|p| p.is_composite);
        let any_order = store.rules().of(j.prop) == ListRule::NoOrder;
        // A junction is one concrete class's: two classes sharing a property each have their own.
        for &o in by_class.get(&j.class).map(Vec::as_slice).unwrap_or_default() {
            let owner = store.uuid(o)?;
            let mut values = store.list(o, j.prop)?;
            if any_order {
                values.sort_by_key(|v| v.as_ref().and_then(|o| store.uuid(o).ok()));
            }
            for (i, v) in values.iter().enumerate() {
                let at = u32::try_from(i).map_err(|_| refused("a list is too long to save"))?;
                out.push((owner, at, cell_of(store, v)?));
                if parts {
                    ranks.push(v.as_ref().and_then(|o| store.rank(o)).cloned().unwrap_or_else(Rank::none));
                }
            }
        }
        let mut marks = marks.remove(&(j.class, j.prop)).unwrap_or_default();
        marks.sort_unstable();
        rows.junctions.push(out);
        rows.order.ranks.push(ranks);
        rows.order.marks.push(marks);
    }
    Ok(rows)
}

/// Builds the objects of `rows` into `store`, all of them or none: the objects first under their
/// ids, then their single values, then each list in its order. The caller validates the result.
/// It is one transaction, so a model past [`crate::store::MAX_OPS`] steps is refused; a project
/// being opened uses [`restore_into_empty`], which has no such bound.
pub fn restore(store: &mut Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<(), Invalid> {
    if rows.tables.len() != tables.len() || rows.junctions.len() != junctions.len() {
        return Err(refused("the rows do not match the project's tables"));
    }
    check_nesting(store, rows, tables, junctions)?;
    store.unplaced(|st| st.transaction(|st| build(st, rows, tables, junctions, &mut go_on).map_err(Halted::refusal)))
}

/// Builds the objects of `rows` into `store`, which must hold nothing yet, and gives it back built.
/// No undo log is kept, so a model of any size the read budgets let through opens: all of
/// it or none comes from the store being given back only when everything was built, and dropped
/// otherwise. The caller validates the result.
pub fn restore_into_empty(store: Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<Store, Invalid> {
    restore_into_empty_ticked(store, rows, tables, junctions, go_on).map_err(Halted::refusal)
}

/// [`restore_into_empty`], asking `tick` before each object is made and before its values are set,
/// so a caller can stop it as it goes (a cancelled request): an error `tick` gives stops the
/// restore, the store half built is dropped, and the error comes back as [`Halted::Stopped`].
pub fn restore_into_empty_ticked<E>(
    mut store: Store,
    rows: &Rows,
    tables: &[Table],
    junctions: &[Junction],
    mut tick: impl FnMut() -> Result<(), E>,
) -> Result<Store, Halted<E>> {
    if store.live() != 0 {
        return Err(Invalid::Internal("a model is built into an empty store only".into()).into());
    }
    if rows.tables.len() != tables.len() || rows.junctions.len() != junctions.len() {
        return Err(refused("the rows do not match the project's tables").into());
    }
    check_nesting(&store, rows, tables, junctions)?;
    store.unplaced(|st| build(st, rows, tables, junctions, &mut tick))?;
    Ok(store)
}

/// The tick of a restore nobody stops.
fn go_on() -> Result<(), Infallible> {
    Ok(())
}

/// Why a restore that can be stopped ([`restore_into_empty_ticked`]) gave back no store.
#[derive(Debug, Clone, PartialEq)]
pub enum Halted<E> {
    /// The rows were refused, as [`restore_into_empty`] refuses them.
    Refused(Invalid),
    /// The caller's tick stopped the restore with this error.
    Stopped(E),
}

impl<E> From<Invalid> for Halted<E> {
    /// The refusal, as what halted the restore.
    fn from(refusal: Invalid) -> Halted<E> {
        Halted::Refused(refusal)
    }
}

impl Halted<Infallible> {
    /// The refusal of a restore nobody could stop.
    fn refusal(self) -> Invalid {
        match self {
            Halted::Refused(refusal) => refusal,
            Halted::Stopped(never) => match never {},
        }
    }
}

/// What the rows of a store would hold, counted without building them ([`account`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Account {
    /// The cells that refer to an object, single values and list values; a row's own id is none.
    pub references: u64,
    /// The bytes the rows would hold: every row, every cell and the length of every text, and what
    /// goes with them of the order of the lists ([`Order::bytes`]).
    pub bytes: u64,
}

impl Account {
    /// Counts one cell holding `value` in a holder of `holder` bytes: a column's cell, or a list's
    /// row with its cell.
    fn add(&mut self, value: &Value, holder: usize) {
        let text = if let Value::Str(t) = value { t.len() } else { 0 };
        self.bytes = self.bytes.saturating_add(count(holder)).saturating_add(count(text));
        self.references = self.references.saturating_add(u64::from(matches!(value, Value::Ref(_))));
    }
}

/// `n` as a count, at most `u64::MAX`.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The reference edges and accounted bytes of the rows [`snapshot`] builds of `store` for `tables`
/// and `junctions`, counted object by object without building a row: a table row is its `Vec` and
/// its cells, a list's row its (owner, position, value) tuple with the rank of the part it holds, and
/// a text adds its length. The marks of the lists count before the objects do. The walk
/// stops after the first object that takes a count past its cap in `caps`, so the account it gives
/// back holds a count past its cap exactly when the rows would. An object whose class has no table
/// is left for [`snapshot`] to refuse.
pub fn account(store: &Store, tables: &[Table], junctions: &[Junction], caps: Account) -> Result<Account, Invalid> {
    let table: HashMap<ClassId, &Table> = tables.iter().map(|t| (t.class, t)).collect();
    // Each list of a class, and whether its values are parts, which have a rank.
    let mut lists: HashMap<ClassId, Vec<(PropId, bool)>> = HashMap::new();
    for j in junctions {
        lists.entry(j.class).or_default().push((j.prop, store.universe().prop(j.prop).is_some_and(|p| p.is_composite)));
    }
    let marks: usize = store.marks().map(|(of, mark)| if of == Marked::Tree { size_of_val(&mark) } else { size_of::<(Uuid, Mark)>() }).sum();
    let mut total = Account { bytes: count(marks), ..Account::default() };
    for o in store.alive() {
        let class = store.class_of(o)?;
        let Some(t) = table.get(&class) else { continue };
        total.bytes = total.bytes.saturating_add(count(size_of::<Vec<Cell>>()));
        for c in t.columns {
            let value = match c.prop {
                None => Value::Null,
                Some(p) => store.get(o, p)?,
            };
            total.add(&value, size_of::<Cell>());
        }
        for (p, parts) in lists.get(&class).map(Vec::as_slice).unwrap_or_default() {
            for v in store.slice(o, *p)? {
                total.add(v, size_of::<(Uuid, u32, Cell)>());
                if *parts {
                    let long = v.as_ref().and_then(|part| store.rank(part)).map_or(0, Rank::heap_bytes);
                    total.bytes = total.bytes.saturating_add(count(size_of::<Rank>())).saturating_add(count(long));
                }
            }
        }
        if total.references > caps.references || total.bytes > caps.bytes {
            break;
        }
    }
    Ok(total)
}

/// The objects of `rows`, their single values, then their lists, built into `st`, asking `tick`
/// before each object is made and before its values are set: an error it gives stops the build. The
/// store places and marks nothing of its own meanwhile ([`Store::unplaced`]): `rows` say it all.
fn build<E>(st: &mut Store, rows: &Rows, tables: &[Table], junctions: &[Junction], tick: &mut dyn FnMut() -> Result<(), E>) -> Result<(), Halted<E>> {
    {
        let mut ids: HashMap<Uuid, Obj> = HashMap::new();
        for (table, table_rows) in tables.iter().zip(&rows.tables) {
            let id_column =
                table.columns.iter().position(|c| c.prop.is_none()).ok_or_else(|| Invalid::Internal(format!("{} has no id column", table.name)))?;
            for row in table_rows {
                tick().map_err(Halted::Stopped)?;
                if row.len() != table.columns.len() {
                    return Err(refused(format!("a row of {} has {} columns, not {}", table.name, row.len(), table.columns.len())).into());
                }
                let Some(Cell::Id(uuid)) = row.get(id_column) else { return Err(refused(format!("a row of {} has no id", table.name)).into()) };
                if ids.contains_key(uuid) {
                    return Err(refused(format!("the id {uuid} is there twice")).into());
                }
                let o = st.create_with_uuid(table.class, *uuid)?;
                ids.insert(*uuid, o);
            }
        }
        for (table, table_rows) in tables.iter().zip(&rows.tables) {
            for row in table_rows {
                tick().map_err(Halted::Stopped)?;
                let Some(Cell::Id(uuid)) = table.columns.iter().zip(row).find(|(c, _)| c.prop.is_none()).map(|(_, cell)| cell) else { continue };
                let o = ids.get(uuid).copied().ok_or_else(|| Invalid::Internal("a created object went missing".into()))?;
                for (column, cell) in table.columns.iter().zip(row) {
                    let Some(p) = column.prop else { continue };
                    let prop = st.universe().prop(p).cloned().ok_or_else(|| Invalid::Internal(format!("there is no property {}", p.0)))?;
                    let value = value_of(st, &prop, cell, &ids)?;
                    if st.get(o, p)? != value {
                        st.set(o, p, value)?;
                    }
                }
            }
        }
        let mut placing = Placing::default();
        for (index, (j, junction_rows)) in junctions.iter().zip(&rows.junctions).enumerate() {
            let prop = st.universe().prop(j.prop).cloned().ok_or_else(|| Invalid::Internal(format!("there is no property {}", j.prop.0)))?;
            let given = rows.order.ranks.get(index).filter(|ranks| ranks.len() == junction_rows.len());
            let mut lists: HashMap<Uuid, Vec<(u32, &Cell, Option<&Rank>)>> = HashMap::new();
            for (row, (owner, at, cell)) in junction_rows.iter().enumerate() {
                lists.entry(*owner).or_default().push((*at, cell, given.and_then(|ranks| ranks.get(row))));
            }
            let mut owners: Vec<&Uuid> = lists.keys().collect();
            owners.sort();
            for owner in owners {
                let o =
                    ids.get(owner).copied().ok_or_else(|| refused(format!("{} lists values for {owner}, which is not in the project", j.name)))?;
                let mut items = lists.get(owner).cloned().unwrap_or_default();
                items.sort_by_key(|(at, ..)| *at);
                // A unique list is checked for repeats once, so each value is added without a
                // search of the list built so far. A unique list with an opposite may hold values
                // already, put there as their opposites were set from a column or another list,
                // and so may a unique list a stored subsetting list fills (a template signature's
                // `parameter`, filled by its `ownedParameter`): read once, they are not added
                // again, and the list then takes its saved order in one step.
                let mut seen = HashSet::new();
                let held = if prop.is_unique { st.list(o, j.prop)? } else { Vec::new() };
                let paired = prop.is_unique && (prop.opposite.is_some() || !held.is_empty());
                let present: HashSet<Key> = if paired { held.iter().map(key).collect() } else { HashSet::new() };
                let mut order: Vec<Value> = if paired { Vec::with_capacity(items.len()) } else { Vec::new() };
                for (k, (at, cell, _)) in items.iter().enumerate() {
                    if *at as usize != k {
                        return Err(refused(format!("{} misses position {k} of a list", j.name)).into());
                    }
                    let value = value_of(st, &prop, cell, &ids)?;
                    if prop.is_unique {
                        if !seen.insert(key(&value)) {
                            return Err(refused(format!("{} holds a value twice in a list", j.name)).into());
                        }
                        if paired {
                            order.push(value.clone());
                            if present.contains(&key(&value)) {
                                continue;
                            }
                        }
                        st.push_new(o, j.prop, value)?;
                    } else {
                        st.push(o, j.prop, value)?;
                    }
                }
                // A value the list holds that its rows do not list makes the reorder refuse.
                if paired {
                    st.reorder(o, j.prop, order).map_err(|_| refused(format!("{} does not list every value its opposites give it", j.name)))?;
                }
                if prop.is_composite {
                    let ranks = items.iter().map(|(_, _, rank)| *rank);
                    placing.ranks.extend(ranked(st, o, j.prop, ranks)?.into_iter().map(|(part, rank)| (part, None, Some(rank))));
                }
            }
            for (owner, mark) in rows.order.marks.get(index).into_iter().flatten() {
                let o = ids.get(owner).copied().filter(|o| st.class_of(*o) == Ok(j.class));
                let o = o.ok_or_else(|| refused(format!("{} marks a list of {owner}, which is not in the project", j.name)))?;
                placing.marks.push((Marked::List(o, j.prop), None, Some(*mark)));
            }
        }
        if let Some(mark) = rows.order.tree {
            placing.marks.push((Marked::Tree, st.mark(Marked::Tree), Some(mark)));
        }
        st.placed(placing)?;
        Ok(())
    }
}

/// The parts `list` of `owner` holds, each with its rank: those `given`, or new ones for all of them
/// where one is missing or two do not stand in the list's order.
fn ranked<'a>(st: &Store, owner: Obj, list: PropId, given: impl Iterator<Item = Option<&'a Rank>>) -> Result<Vec<(Obj, Rank)>, Invalid> {
    let parts: Vec<Obj> = st.slice(owner, list)?.iter().filter_map(Value::as_ref).collect();
    if st.rules().of(list) == ListRule::NoOrder {
        return Ok(parts.into_iter().map(|part| (part, Rank::none())).collect());
    }
    let mut out: Vec<(Obj, Rank)> = Vec::with_capacity(parts.len());
    let mut last: Option<(&Rank, Uuid)> = None;
    for (part, rank) in parts.iter().zip(given) {
        let (Some(rank), id) = (rank, st.uuid(*part)?) else { break };
        if last.is_some_and(|last| before(last, (rank, id)).is_ge()) {
            break;
        }
        last = Some((rank, id));
        out.push((*part, rank.clone()));
    }
    if out.len() == parts.len() {
        return Ok(out);
    }
    Ok(parts.into_iter().enumerate().map(|(at, part)| (part, Rank::at(at))).collect())
}

/// Refuses the change `delta` made to `store` when it put an object deeper than [`MAX_NESTING`], as
/// itself or inside what it moved: such a model is written, but [`check_nesting`] refuses its rows,
/// so the project would not open again (AR-1001). What is moved is walked once, each object in it once.
pub(crate) fn check_nesting_kept(store: &Store, delta: &Delta) -> Result<(), CommandError> {
    let composite = |p: &PropId| store.universe().prop(*p).is_some_and(|x| x.is_composite);
    let placed: BTreeSet<Obj> = delta
        .0
        .iter()
        .filter_map(|op| match op {
            Op::Set { prop, new: Value::Ref(part), .. } | Op::Insert { prop, value: Value::Ref(part), .. } if composite(prop) => Some(*part),
            _ => None,
        })
        .filter(|part| store.is_alive(*part))
        .collect();
    let above = |part: Obj| std::iter::successors(Some(part), |o| store.container(*o).ok().flatten().map(|(up, _)| up)).skip(1).take(MAX_NESTING + 1);
    let mut seen = HashSet::new();
    let mut below: Vec<(Obj, usize)> = placed.into_iter().map(|part| (part, above(part).count())).collect();
    while let Some((o, depth)) = below.pop() {
        if depth > MAX_NESTING {
            let said = format!("an element would lie more than {MAX_NESTING} levels deep, and the project would not open again");
            return Err(CommandError::new(said).because(Reason::TooDeep { kind: NESTED, max: u32::try_from(MAX_NESTING).unwrap_or(u32::MAX) }));
        }
        if seen.insert(o) {
            let parts = store.owned_elements(o).map_err(|e| CommandError::new(e.to_string()))?;
            below.extend(parts.into_iter().map(|part| (part, depth + 1)));
        }
    }
    Ok(())
}

/// Refuses rows whose containment nests deeper than [`MAX_NESTING`], or in a loop, or lists an
/// object as a part twice, before anything is built: each object's depth is found once, walking
/// up through its containers, those only the part itself names among them. (The store keeps an
/// object's last container, so a second one would make a different tree from the one checked.)
fn check_nesting(store: &Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<(), Invalid> {
    let composite = |p| store.universe().prop(p).is_some_and(|x| x.is_composite);
    // Each contained object's container, from the composite columns and lists.
    let mut container: HashMap<Uuid, (Uuid, PropId)> = HashMap::new();
    for (table, table_rows) in tables.iter().zip(&rows.tables) {
        let Some(id_column) = table.columns.iter().position(|c| c.prop.is_none()) else { continue };
        let parts: Vec<(usize, PropId)> =
            table.columns.iter().enumerate().filter_map(|(i, c)| c.prop.filter(|p| composite(*p)).map(|p| (i, p))).collect();
        if parts.is_empty() {
            continue;
        }
        for row in table_rows {
            let Some(Cell::Id(owner)) = row.get(id_column) else { continue };
            for &(i, prop) in &parts {
                if let Some(Cell::Id(part)) = row.get(i) {
                    contain(&mut container, *part, *owner, prop)?;
                }
            }
        }
    }
    for (j, junction_rows) in junctions.iter().zip(&rows.junctions) {
        if composite(j.prop) {
            for (owner, _, cell) in junction_rows {
                if let Cell::Id(part) = cell {
                    contain(&mut container, *part, *owner, j.prop)?;
                }
            }
        }
    }
    // A part that names its container in a column (an attribute its class), which no list or column of
    // that container's names: the build puts it there all the same, so its depth counts (AR-1011).
    // By two properties, of two containers or of one, both would keep it, and the next save would list
    // it twice; of two containers by one property, the list's is kept.
    for (table, table_rows) in tables.iter().zip(&rows.tables) {
        let Some(id_column) = table.columns.iter().position(|c| c.prop.is_none()) else { continue };
        let whole = |p| store.universe().prop(p).and_then(|x| x.opposite).filter(|q| composite(*q));
        let wholes: Vec<(usize, PropId)> = table.columns.iter().enumerate().filter_map(|(i, c)| c.prop.and_then(whole).map(|q| (i, q))).collect();
        for row in table_rows.iter().filter(|_| !wholes.is_empty()) {
            let Some(Cell::Id(part)) = row.get(id_column) else { continue };
            for &(i, prop) in &wholes {
                let Some(Cell::Id(owner)) = row.get(i) else { continue };
                let (kept, by) = *container.entry(*part).or_insert((*owner, prop));
                if by != prop {
                    return Err(refused(format!("{part} is a part twice, of {kept} and of {owner}")));
                }
            }
        }
    }
    let mut depth: HashMap<Uuid, usize> = HashMap::with_capacity(container.len());
    let mut path = Vec::new();
    for start in container.keys() {
        path.clear();
        let mut at = *start;
        let base = loop {
            if let Some(d) = depth.get(&at) {
                break *d;
            }
            if path.len() > MAX_NESTING {
                return Err(refused(format!("the model nests deeper than {MAX_NESTING} levels, or in a loop")));
            }
            path.push(at);
            match container.get(&at) {
                Some((up, _)) => at = *up,
                None => break 0,
            }
        };
        // The walk ended at a root (the last on the path is at depth 0) or at an object whose depth
        // was known.
        let known = depth.contains_key(&at);
        for (k, o) in path.iter().rev().enumerate() {
            let d = if known { base + k + 1 } else { base + k };
            if d > MAX_NESTING {
                return Err(refused(format!("the model nests deeper than {MAX_NESTING} levels, or in a loop")));
            }
            depth.insert(*o, d);
        }
    }
    Ok(())
}

/// Records `owner` as `part`'s container, by its property `prop`. The store gives an object one place in one container,
/// so a part listed a second time, by another container or by the same one in another list, is
/// refused: building it would move the part, searching the list it leaves.
fn contain(container: &mut HashMap<Uuid, (Uuid, PropId)>, part: Uuid, owner: Uuid, prop: PropId) -> Result<(), Invalid> {
    match container.insert(part, (owner, prop)) {
        Some(_) => Err(refused(format!("{part} is listed twice as a part"))),
        None => Ok(()),
    }
}
