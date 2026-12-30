use std::collections::{BTreeSet, HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;

use archforge_engine::{CommandError, Reason};

use crate::meta::{ClassId, DataKind, PropId, Property, TypeRef};
use crate::places::{ListRule, Mark, Rank, before};
use crate::schema::{Junction, Table};
use crate::store::{Delta, Invalid, Marked, Obj, Op, Placing, Store};
use crate::{Uuid, Value};

pub const MAX_NESTING: usize = 256;
pub const NESTED: &str = "nested element";

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Text(Arc<str>),
    Id(Uuid),
    Bytes(Arc<[u8]>),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rows {
    pub tables: Vec<Vec<Vec<Cell>>>,
    pub junctions: Vec<Vec<(Uuid, u32, Cell)>>,
    pub order: Order,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Order {
    pub ranks: Vec<Vec<Rank>>,
    pub marks: Vec<Vec<(Uuid, Mark)>>,
    pub tree: Option<Mark>,
}

impl Order {
    pub fn bytes(&self) -> usize {
        let ranks = self.ranks.iter().flatten().map(|rank| size_of_val(rank).saturating_add(rank.heap_bytes()));
        let marks = self.marks.iter().flatten().map(size_of_val);
        ranks.chain(marks).chain(self.tree.as_ref().map(size_of_val)).fold(0, usize::saturating_add)
    }
}

impl Rows {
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

#[derive(PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Null,
    Bool(bool),
    Int(i64),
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

#[cfg(feature = "testing")]
pub fn built_here() -> u64 {
    BUILT_HERE.with(std::cell::Cell::get)
}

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

pub fn restore(store: &mut Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<(), Invalid> {
    if rows.tables.len() != tables.len() || rows.junctions.len() != junctions.len() {
        return Err(refused("the rows do not match the project's tables"));
    }
    check_nesting(store, rows, tables, junctions)?;
    store.unplaced(|st| st.transaction(|st| build(st, rows, tables, junctions, &mut go_on).map_err(Halted::refusal)))
}

pub fn restore_into_empty(store: Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<Store, Invalid> {
    restore_into_empty_ticked(store, rows, tables, junctions, go_on).map_err(Halted::refusal)
}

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

fn go_on() -> Result<(), Infallible> {
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Halted<E> {
    Refused(Invalid),
    Stopped(E),
}

impl<E> From<Invalid> for Halted<E> {
    fn from(refusal: Invalid) -> Halted<E> {
        Halted::Refused(refusal)
    }
}

impl Halted<Infallible> {
    fn refusal(self) -> Invalid {
        match self {
            Halted::Refused(refusal) => refusal,
            Halted::Stopped(never) => match never {},
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Account {
    pub references: u64,
    pub bytes: u64,
}

impl Account {
    fn add(&mut self, value: &Value, holder: usize) {
        let text = if let Value::Str(t) = value { t.len() } else { 0 };
        self.bytes = self.bytes.saturating_add(count(holder)).saturating_add(count(text));
        self.references = self.references.saturating_add(u64::from(matches!(value, Value::Ref(_))));
    }
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

pub fn account(store: &Store, tables: &[Table], junctions: &[Junction], caps: Account) -> Result<Account, Invalid> {
    let table: HashMap<ClassId, &Table> = tables.iter().map(|t| (t.class, t)).collect();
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

fn check_nesting(store: &Store, rows: &Rows, tables: &[Table], junctions: &[Junction]) -> Result<(), Invalid> {
    let composite = |p| store.universe().prop(p).is_some_and(|x| x.is_composite);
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

fn contain(container: &mut HashMap<Uuid, (Uuid, PropId)>, part: Uuid, owner: Uuid, prop: PropId) -> Result<(), Invalid> {
    match container.insert(part, (owner, prop)) {
        Some(_) => Err(refused(format!("{part} is listed twice as a part"))),
        None => Ok(()),
    }
}
