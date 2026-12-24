//! Works a merge out again from the versions themselves, where the two sides have several newest
//! common versions.
//!
//! Dolt compares such a merge with a version it makes up from the common ones, and that may hold what
//! no version held. Here two common versions are merged from the versions they come from, row by row
//! and in a row cell by cell. Of three or more, each two are merged like that, and a row is the one of
//! the version that wins against each of the others: merged one after the other, a clash of two could go
//! unseen, or a row come out that none of them has. Then the two sides are merged from that. An element
//! on which two common versions clash, of which none of three wins a row, or that a reference to nothing
//! begins or ends at, has no one state both sides come from: it is *open*. The merge is right when each
//! open element is alike on both sides, nothing else clashes, no reference breaks, and the rows are the
//! ones Dolt stored.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use super::way_back::NAMED;
use super::{Judge, MOST_BYTES, Row, Stop, Wrong, taken, text};
use crate::chat::is_chat_table;
use crate::held::{ANCHORS, OWNER, PARTS, REST_COLUMNS, RESTS, WORK};
use crate::model::ModelSchema;

/// The most characters of an element's name in a message.
const NAME_CHARS: usize = 60;
/// How many owners up a name is looked for.
const OWNERS_UP: usize = 32;

/// What a clash is about: an element, or a row that belongs to the whole project, as a setting.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Element {
    Part(Box<[u8]>),
    /// Such a row, by its table and its key.
    Project(String, Box<[u8]>),
}

pub(super) type Elements = BTreeSet<Element>;

/// Where in its columns a table says which row is which, whose it is and what it refers to.
#[derive(Debug, Clone, PartialEq)]
struct Columns {
    names: Vec<String>,
    key: Vec<usize>,
    /// None for a table whose rows belong to the whole project.
    element: Option<usize>,
    refers: Vec<usize>,
}

/// A table as one version holds it, its rows by their keys.
#[derive(Debug, PartialEq)]
pub(super) struct Table {
    columns: Columns,
    rows: HashMap<Box<[u8]>, Row>,
}

/// The model's tables and the settings as one version holds them. Versions share what is the same.
pub(super) type State = BTreeMap<String, Rc<Table>>;

/// The bytes in column `at` of `row`; none where it is empty.
fn cell(row: &Row, at: usize) -> Option<&[u8]> {
    row.get(at)?.as_deref()
}

/// The key of `row`: its cells in the columns `key`, each after its length.
fn key_of(row: &Row, key: &[usize]) -> Box<[u8]> {
    let mut out = Vec::with_capacity(24);
    for at in key {
        let cell = cell(row, *at);
        out.extend(cell.map_or(u64::MAX, |bytes| bytes.len() as u64).to_le_bytes());
        out.extend(cell.unwrap_or_default());
    }
    out.into()
}

impl Columns {
    /// The columns `names` of `table`, when it is one of the model's or the settings and they are
    /// those Archforge gives it: a table that only one of the versions has is compared with no other.
    fn of(schema: &ModelSchema, table: &str, names: Vec<String>) -> Result<Columns, Stop> {
        let foreign = || Stop::Wrong(Wrong::Shape(format!("the table {table} is not one of this Archforge's")));
        let at = |name: &str| names.iter().position(|n| n == name).ok_or_else(|| Stop::other_columns(table));
        let (key, element) = schema.told_apart(table).ok_or_else(foreign)?;
        if !schema.columns(table).ok_or_else(foreign)?.iter().map(|(name, _)| *name).eq(names.iter().map(String::as_str)) {
            return Err(Stop::other_columns(table));
        }
        let key = key.into_iter().map(at).collect::<Result<_, _>>()?;
        let element = element.map(at).transpose()?;
        let refers = schema.references().filter(|(of, _)| *of == table).map(|(_, column)| at(column)).collect::<Result<_, _>>()?;
        Ok(Columns { key, element, refers, names })
    }
}

impl Table {
    /// Whose the row `row` of this table, called `name`, is.
    fn whose(&self, name: &str, key: &[u8], row: &Row) -> Element {
        let part = self.columns.element.and_then(|at| cell(row, at));
        part.map_or_else(|| Element::Project(name.to_string(), key.into()), |id| Element::Part(id.into()))
    }
}

/// One row of the merge of `x` and `y`, which both come from `base`; none where the two clash.
fn row_of(x: Option<&Row>, y: Option<&Row>, base: Option<&Row>) -> Option<Option<Row>> {
    if x == y || y == base {
        return Some(x.cloned());
    }
    if x == base {
        return Some(y.cloned());
    }
    let (x, y, base) = (x?, y?, base?);
    let cells = x.iter().zip(y.iter()).zip(base.iter()).map(|((x, y), base)| match () {
        () if x == y || y == base => Some(x.clone()),
        () if x == base => Some(y.clone()),
        () => None,
    });
    cells.collect::<Option<Row>>().map(Some)
}

/// Merges `x` and `y`, which both come from `base`. `unknown` are the elements `base` has no one
/// state of. Gives the rows and the elements left open: those that clash, those of `unknown` that are
/// not alike on both sides, and those a reference to nothing begins or ends at. Of an open element
/// the rows are any, and nothing may be read from them.
fn meet(x: &State, y: &State, base: &State, unknown: &Elements) -> Result<(State, Elements), Stop> {
    let (mut merged, mut open) = (State::new(), Elements::new());
    let names: BTreeSet<&String> = x.keys().chain(y.keys()).chain(base.keys()).collect();
    for name in names {
        let [xt, yt, bt] = [x, y, base].map(|state| state.get(name));
        let Some(any) = xt.or(yt).or(bt) else { continue };
        if [xt, yt, bt].into_iter().flatten().any(|t| t.columns != any.columns) {
            return Err(Stop::other_columns(name));
        }
        if let (Some(xt), Some(yt)) = (xt, yt)
            && Rc::ptr_eq(xt, yt)
        {
            merged.insert(name.clone(), xt.clone());
            continue;
        }
        let row = |table: Option<&Rc<Table>>, key: &[u8]| table.and_then(|t| t.rows.get(key)).cloned();
        let keys: HashSet<&Box<[u8]>> = [xt, yt, bt].into_iter().flatten().flat_map(|t| t.rows.keys()).collect();
        let mut rows = HashMap::with_capacity(keys.len());
        for key in keys {
            let [xr, yr, br] = [xt, yt, bt].map(|table| table.and_then(|t| t.rows.get(key)));
            if xr != yr {
                let whose = [xr, yr].into_iter().flatten().map(|r| any.whose(name, key, r));
                open.extend(whose.filter(|element| unknown.contains(element)));
            }
            let kept = row_of(xr, yr, br).unwrap_or_else(|| {
                open.extend([xr, yr, br].into_iter().flatten().map(|r| any.whose(name, key, r)));
                row(bt, key)
            });
            if let Some(kept) = kept {
                rows.insert(key.clone(), kept);
            }
        }
        merged.insert(name.clone(), Rc::new(Table { columns: any.columns.clone(), rows }));
    }
    Ok(with_broken(merged, open))
}

/// The one state of three or more versions that hold `states`. `pairs` has what each two of them, by
/// their places, merge into. A row is the one of the version that wins against each of the others:
/// merged with any of them, its own row comes out. So every row is one a version has, and a row a side
/// has and no version had counts as changed. Beside the rows it gives the elements left open: those two
/// of the versions clash on, those no version wins a row of, and those a reference to nothing begins or
/// ends at.
fn winning(states: &[State], pairs: &[([usize; 2], (State, Elements))]) -> (State, Elements) {
    let mut merged = State::new();
    let mut open: Elements = pairs.iter().flat_map(|(_, (_, open))| open).cloned().collect();
    let names: BTreeSet<&String> = states.iter().flat_map(State::keys).collect();
    for name in names {
        let tables: Vec<Option<&Rc<Table>>> = states.iter().map(|state| state.get(name)).collect();
        let Some(any) = tables.iter().copied().flatten().next() else { continue };
        if tables.iter().all(|table| table.is_some_and(|table| Rc::ptr_eq(table, any))) {
            merged.insert(name.clone(), any.clone());
            continue;
        }
        let merges: Vec<([usize; 2], Option<&Rc<Table>>)> = pairs.iter().map(|(two, (state, _))| (*two, state.get(name))).collect();
        let keys: HashSet<&Box<[u8]>> = tables.iter().copied().flatten().flat_map(|t| t.rows.keys()).collect();
        let mut rows = HashMap::with_capacity(keys.len());
        for key in keys {
            let own: Vec<Option<&Row>> = tables.iter().map(|table| table.and_then(|t| t.rows.get(key))).collect();
            let wins = |at: usize, row: Option<&Row>| {
                merges.iter().filter(|(two, _)| two.contains(&at)).all(|(_, merge)| merge.and_then(|t| t.rows.get(key)) == row)
            };
            let kept = own.iter().enumerate().find(|(at, row)| wins(*at, **row)).map(|(_, row)| *row);
            let kept = kept.unwrap_or_else(|| {
                open.extend(own.iter().flatten().map(|row| any.whose(name, key, row)));
                own.iter().copied().flatten().next()
            });
            if let Some(kept) = kept {
                rows.insert(key.clone(), kept.clone());
            }
        }
        merged.insert(name.clone(), Rc::new(Table { columns: any.columns.clone(), rows }));
    }
    with_broken(merged, open)
}

/// `state` with the elements `open` in it, and with them those a reference to nothing begins or ends at.
fn with_broken(state: State, mut open: Elements) -> (State, Elements) {
    loop {
        let broken = broken_references(&state, &open);
        if broken.is_empty() {
            return (state, open);
        }
        open.extend(broken);
    }
}

/// The elements that refer to what is not in `state`, and what they refer to, unless both are
/// `open`. A rest refers to an anchor with the digest it names.
fn broken_references(state: &State, open: &Elements) -> Elements {
    let ids = |table: &str| state.get(table).into_iter().flat_map(|t| t.rows.values());
    let parts: HashSet<&[u8]> = ids(PARTS).filter_map(|row| cell(row, 0)).collect();
    let anchors: HashSet<[Option<&[u8]>; 2]> = ids(ANCHORS).map(|row| [cell(row, 0), cell(row, 1)]).collect();
    let mut out = Elements::new();
    for (name, table) in state {
        let Some(element) = table.columns.element else { continue };
        let on = table.columns.names.iter().position(|n| name == RESTS && n == REST_COLUMNS[1].0);
        for row in table.rows.values() {
            let Some(own) = cell(row, element) else { continue };
            let gone = table.columns.refers.iter().filter_map(|at| cell(row, *at)).filter(|to| !parts.contains(to));
            let unheld = on.and_then(|at| cell(row, at).filter(|to| !anchors.contains(&[Some(*to), cell(row, at + 1)])));
            for to in gone.chain(unheld) {
                let ends = [own, to].map(|id| Element::Part(id.into()));
                if !ends.iter().all(|end| open.contains(end)) {
                    out.extend(ends);
                }
            }
        }
    }
    out
}

/// Whose rows `worked_out` and `stored` do not hold alike.
fn differing(worked_out: &State, stored: &State) -> Result<Elements, Stop> {
    let mut out = Elements::new();
    let names: BTreeSet<&String> = worked_out.keys().chain(stored.keys()).collect();
    for name in names {
        let (one, other) = (worked_out.get(name), stored.get(name));
        if let (Some(one), Some(other)) = (one, other)
            && one.columns != other.columns
        {
            return Err(Stop::other_columns(name));
        }
        for (table, beside) in [(one, other), (other, one)] {
            for (key, row) in table.into_iter().flat_map(|t| &t.rows) {
                if beside.and_then(|t| t.rows.get(key)) != Some(row) {
                    out.extend(table.map(|t| t.whose(name, key, row)));
                }
            }
        }
    }
    Ok(out)
}

/// What a person calls `element`: its name, or the one of the nearest owner that has one, in the
/// first of `states` that holds it.
fn name_in(states: &[State], element: &Element) -> String {
    let Element::Part(id) = element else { return "the project's settings".into() };
    let named = |state: &State, id: &[u8]| {
        state.iter().filter(|(_, t)| t.columns.element.is_some()).find_map(|(_, t)| {
            let at = t.columns.names.iter().position(|n| n == "name")?;
            // Only an element's own table has a name in it, keyed by the id alone.
            let row = t.rows.get(&key_of(&[Some(id.into())].into(), &[0]))?;
            let name = String::from_utf8_lossy(cell(row, at)?).into_owned();
            (!name.trim().is_empty()).then_some(name)
        })
    };
    let owner = |state: &State, id: &[u8]| {
        let parts = state.get(PARTS)?;
        let at = parts.columns.names.iter().position(|n| n == OWNER)?;
        cell(parts.rows.get(&key_of(&[Some(id.into())].into(), &[0]))?, at).map(Box::<[u8]>::from)
    };
    for state in states {
        let mut at: Box<[u8]> = id.clone();
        for _ in 0..OWNERS_UP {
            if let Some(name) = named(state, &at) {
                let line: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                let short: String = line.chars().take(NAME_CHARS).collect();
                return if short.len() < line.len() { format!("{short}…") } else { short };
            }
            let Some(up) = owner(state, &at) else { break };
            at = up;
        }
    }
    "an element without a name".into()
}

impl Judge<'_> {
    /// Refuses the merge `merge` of `one` and `other` unless it is right: one with a single newest
    /// common version is, as Dolt makes nothing up for it.
    pub(super) fn check_merge(&mut self, merge: &str, one: &str, other: &str) -> Result<(), Stop> {
        let common = self.common(one, other)?;
        if common.len() == 1 {
            return Ok(());
        }
        self.looked.several += 1;
        let (base, unknown) = self.folded(&common)?;
        self.looked.clashing += usize::from(!unknown.is_empty());
        let (x, y) = (self.state(one)?, self.state(other)?);
        let (worked_out, mut open) = meet(&x, &y, &base, &unknown)?;
        let stored = self.state(merge)?;
        if open.is_empty() {
            open = differing(&worked_out, &stored)?;
        }
        if open.is_empty() {
            return Ok(());
        }
        let mut names = Vec::new();
        for element in &open {
            let name = name_in(&[x.clone(), y.clone(), base.clone(), stored.clone()], element);
            if !names.contains(&name) {
                names.push(name);
            }
            if names.len() > NAMED {
                break;
            }
        }
        Err(Stop::Wrong(Wrong::Clash(names)))
    }

    /// The newest versions both `one` and `other` come from.
    pub(super) fn common(&mut self, one: &str, other: &str) -> Result<Vec<String>, Stop> {
        let query = format!("SELECT merge_base FROM DOLT_MERGE_BASES('{one}', '{other}')");
        let mut all = self.hashes(&query)?;
        if all.is_empty() {
            return Err(Stop::Unread(format!("no version is given that {one} and {other} both come from")));
        }
        all.sort_unstable();
        Ok(all)
    }

    /// One state for the versions `all`, and the elements that have none. It is worked out once for a
    /// merge and those after it: branches that keep taking one another come from the same versions time
    /// after time, and each of those from the ones before by several ways, twice as many at every step.
    fn folded(&mut self, all: &[String]) -> Result<(State, Elements), Stop> {
        let versions = all.join(",");
        // The versions stay held with it, so that others share their rows.
        self.used.extend(all.iter().chain([&versions]).cloned());
        if let Some(folded) = self.folds.get(&versions) {
            return Ok(folded.clone());
        }
        let folded = self.fold(all)?;
        self.folds.insert(versions, folded.clone());
        Ok(folded)
    }

    /// Works out [`Judge::folded`]: two versions are merged from the common ones of their own, and of more
    /// each two are, and one of them has to win ([`winning`]).
    fn fold(&mut self, all: &[String]) -> Result<(State, Elements), Stop> {
        let states = all.iter().map(|version| self.state(version)).collect::<Result<Vec<_>, _>>()?;
        self.looked.folded += usize::from(all.len() > 1);
        match (all, &states[..]) {
            ([], _) => Err(Stop::Unread("no common version is given".into())),
            ([_], [state]) => Ok((state.clone(), Elements::new())),
            ([one, other], [x, y]) => {
                let from = self.common(one, other)?;
                let (base, unknown) = self.folded(&from)?;
                meet(x, y, &base, &unknown)
            }
            _ => {
                let mut pairs = Vec::new();
                for (at, one) in all.iter().enumerate() {
                    for (beside, other) in all.iter().enumerate().skip(at + 1) {
                        pairs.push(([at, beside], self.folded(&[one.clone(), other.clone()])?));
                    }
                }
                Ok(winning(&states, &pairs))
            }
        }
    }

    /// The model and the settings as the version `commit` holds them.
    fn state(&mut self, commit: &str) -> Result<State, Stop> {
        self.used.insert(commit.to_string());
        if let Some((state, _)) = self.states.get(commit) {
            return Ok(state.clone());
        }
        let held: usize = self.states.values().map(|(_, bytes)| bytes).sum();
        let (mut state, mut added) = (State::new(), 0_usize);
        for name in self.tables(commit)? {
            let quoted = name.replace('`', "``");
            let answer = self.read(&format!("SELECT * FROM `{quoted}` AS OF '{commit}'"))?;
            if answer.rows.is_empty() {
                // A table may be empty. That it reads as empty is asked in another way as well.
                let count = self.read(&format!("SELECT COUNT(*) FROM `{quoted}` AS OF '{commit}'"))?;
                if count.rows.first().and_then(|row| cell(row, 0)) != Some(b"0") {
                    return Err(Stop::Unread(format!("the table {name} of the version {commit} reads as empty and is not")));
                }
            }
            let columns = Columns::of(self.schema, &name, answer.columns)?;
            let alike: Vec<&Rc<Table>> = self.states.values().filter_map(|(other, _)| other.get(&name)).filter(|t| t.columns == columns).collect();
            let mut rows = HashMap::with_capacity(answer.rows.len());
            for row in answer.rows {
                let key = key_of(&row, &columns.key);
                let shared = alike.iter().find_map(|t| t.rows.get(&key).filter(|other| **other == row)).cloned();
                if shared.is_none() {
                    added = added.saturating_add(taken(&row));
                }
                rows.insert(key, shared.unwrap_or(row));
            }
            if held.saturating_add(added) > MOST_BYTES {
                return Err(Stop::Unread("its versions are more than Archforge reads at once".into()));
            }
            let table = Table { columns, rows };
            let same = alike.into_iter().find(|other| ***other == table).cloned();
            state.insert(name, same.unwrap_or_else(|| Rc::new(table)));
        }
        self.states.insert(commit.to_string(), (state.clone(), added));
        Ok(state)
    }

    /// The tables of the version `commit` that are judged: all but the conversations', Dolt's own and
    /// the marks of unsaved work, which say nothing of the model. A view is none: Dolt lists the views
    /// there are now with every version.
    fn tables(&mut self, commit: &str) -> Result<Vec<String>, Stop> {
        let mut names = Vec::new();
        for row in &self.read(&format!("SHOW FULL TABLES AS OF '{commit}'"))?.rows {
            if text(row, 1)?.as_deref() == Some("VIEW") {
                continue;
            }
            names.extend(text(row, 0)?.filter(|name| !is_chat_table(name) && !name.starts_with("dolt_") && name != WORK));
        }
        // Every version since the project was made holds its settings.
        if !names.iter().any(|name| name == "settings") {
            return Err(Stop::Unread(format!("the version {commit} reads as empty")));
        }
        Ok(names)
    }
}
