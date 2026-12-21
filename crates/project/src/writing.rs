//! Writing the rows of a table as they are to be, only those that differ from the ones it holds: a
//! row that stays as it was is not written, so a save costs what changed.

use std::collections::HashMap;
use std::path::Path;

use archforge_mof::Uuid;
use archforge_mof::rows::Cell;
use mysql::prelude::Queryable;

use crate::Error;
use crate::model::{from_sql, sql, to_sql};

/// Rows written or deleted per statement at most.
pub(crate) const BATCH: usize = 500;
/// Bytes of values sent per statement at most: a quarter of the packet limit, so a statement of
/// long texts never exceeds it.
const BATCH_BYTES: usize = archforge_dolt::MAX_PACKET / 4;

/// A table to write: its columns, each with its SQL type, and which of them are its key.
pub(crate) struct Target<'a> {
    /// The project's folder, for a refusal to name.
    pub(crate) path: &'a Path,
    pub(crate) table: &'a str,
    pub(crate) columns: Vec<(&'a str, &'a str)>,
    pub(crate) key: RowKey,
}

/// The columns that tell a table's rows apart.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RowKey {
    /// The column of an id.
    Id(usize),
    /// The first two: an owner and a position in its list.
    Place,
}

/// A row's key: an id, and a position where the key has one.
type KeyOf = (Uuid, i64);

/// What a table lacks and what it holds too much of.
pub(crate) struct Difference<'a, R> {
    new: Vec<&'a R>,
    changed: Vec<&'a R>,
    gone: Vec<KeyOf>,
}

impl RowKey {
    fn of(self, cells: &[Cell]) -> Option<KeyOf> {
        match (self, cells) {
            (RowKey::Id(at), _) => match cells.get(at) {
                Some(Cell::Id(id)) => Some((*id, 0)),
                _ => None,
            },
            (RowKey::Place, [Cell::Id(owner), Cell::Int(at), ..]) => Some((*owner, *at)),
            (RowKey::Place, _) => None,
        }
    }
}

impl Target<'_> {
    /// Makes the table's rows `rows`, writing only those that differ.
    pub(crate) fn bring<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[R], empty: bool) -> Result<(), Error> {
        let difference = self.difference(c, rows, empty)?;
        self.delete(c, &difference)?;
        self.write(c, &difference)
    }

    /// What sets the table apart from `rows`; every row is new to a table known to be `empty`. A
    /// row it holds that does not read as a row of its columns is one to write again.
    pub(crate) fn difference<'r, R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &'r [R], empty: bool) -> Result<Difference<'r, R>, Error> {
        let mut out = Difference { new: Vec::new(), changed: Vec::new(), gone: Vec::new() };
        if empty {
            out.new.extend(rows);
            return Ok(out);
        }
        // Each row to write by its key, until the table is found to hold it.
        let mut wanted: HashMap<KeyOf, &R> = HashMap::with_capacity(rows.len());
        for row in rows {
            let key = self.key.of(row.as_ref()).ok_or_else(|| self.unkeyed())?;
            wanted.insert(key, row);
        }
        let names: Vec<String> = self.columns.iter().map(|(name, _)| format!("`{name}`")).collect();
        let stored = c.query_iter(format!("SELECT {} FROM `{}`", names.join(", "), self.table)).map_err(sql("cannot read what a table holds"))?;
        for row in stored {
            let row = row.map_err(sql("cannot read what a table holds"))?;
            let key = self.stored_key(&row).ok_or_else(|| self.unkeyed())?;
            match wanted.remove(&key) {
                None => out.gone.push(key),
                Some(cells) => {
                    let same = self.columns.iter().zip(cells.as_ref()).enumerate().all(|(i, ((_, ty), cell))| holds(row.as_ref(i), ty, cell));
                    if !same {
                        out.changed.push(cells);
                    }
                }
            }
        }
        // In the order they were given, so that what is written hangs on no hash.
        out.new.extend(rows.iter().filter(|row| self.key.of(row.as_ref()).is_some_and(|key| wanted.contains_key(&key))));
        Ok(out)
    }

    fn unkeyed(&self) -> Error {
        Error::Damaged { path: self.path.to_path_buf(), why: format!("a row of {} has no key", self.table) }
    }

    fn stored_key(&self, row: &mysql::Row) -> Option<KeyOf> {
        let read = |i: usize| from_sql(row.as_ref(i)?, self.columns.get(i)?.1).ok();
        match self.key {
            RowKey::Id(at) => match read(at)? {
                Cell::Id(id) => Some((id, 0)),
                _ => None,
            },
            RowKey::Place => self.key.of(&[read(0)?, read(1)?]),
        }
    }

    /// Writes the rows the table lacks and those it holds otherwise, each in place.
    pub(crate) fn write<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, difference: &Difference<'_, R>) -> Result<(), Error> {
        self.insert(c, &difference.new, "")?;
        let set: Vec<String> = self.columns.iter().map(|(name, _)| format!("`{name}` = VALUES(`{name}`)")).collect();
        self.insert(c, &difference.changed, &format!(" ON DUPLICATE KEY UPDATE {}", set.join(", ")))
    }

    fn insert<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[&R], otherwise: &str) -> Result<(), Error> {
        let names: Vec<String> = self.columns.iter().map(|(name, _)| format!("`{name}`")).collect();
        let one = format!("({})", vec!["?"; self.columns.len()].join(", "));
        for chunk in batches(rows, |row| row.as_ref().iter().map(cell_bytes).sum()) {
            let values = vec![one.as_str(); chunk.len()].join(", ");
            let statement = format!("INSERT INTO `{}` ({}) VALUES {values}{otherwise}", self.table, names.join(", "));
            let params: Vec<mysql::Value> = chunk.iter().flat_map(|row| row.as_ref()).map(to_sql).collect();
            c.exec_drop(statement, params).map_err(sql("cannot write a model table"))?;
        }
        Ok(())
    }

    /// Deletes the rows the table holds too much of.
    pub(crate) fn delete<R>(&self, c: &mut impl Queryable, difference: &Difference<'_, R>) -> Result<(), Error> {
        let name = |i: usize| self.columns.get(i).map_or("", |(name, _)| name);
        let one = match self.key {
            RowKey::Id(at) => format!("`{}` = ?", name(at)),
            RowKey::Place => format!("(`{}` = ? AND `{}` = ?)", name(0), name(1)),
        };
        for chunk in difference.gone.chunks(BATCH) {
            let statement = format!("DELETE FROM `{}` WHERE {}", self.table, vec![one.as_str(); chunk.len()].join(" OR "));
            let params: Vec<mysql::Value> = chunk
                .iter()
                .flat_map(|(id, at)| {
                    let place = matches!(self.key, RowKey::Place).then_some(mysql::Value::Int(*at));
                    [Some(mysql::Value::Bytes(id.0.to_vec())), place].into_iter().flatten()
                })
                .collect();
            c.exec_drop(statement, params).map_err(sql("cannot take rows out of a model table"))?;
        }
        Ok(())
    }
}

/// Whether the stored `value`, of a column of `ty`, is `cell`.
fn holds(value: Option<&mysql::Value>, ty: &str, cell: &Cell) -> bool {
    match (value, cell) {
        (Some(mysql::Value::Bytes(stored)), Cell::Text(text)) => stored == text.as_bytes(),
        (Some(mysql::Value::Bytes(stored)), Cell::Id(id)) => stored == &id.0,
        (Some(stored), _) => from_sql(stored, ty).as_ref() == Ok(cell),
        (None, _) => false,
    }
}

/// Splits `rows` into runs of at most [`BATCH`] rows and [`BATCH_BYTES`] bytes (a run holds at
/// least one row, which the packet limit still fits: a row is at most a few megabytes).
fn batches<T>(rows: &[T], bytes: impl Fn(&T) -> usize) -> Vec<&[T]> {
    let mut out = Vec::new();
    let (mut start, mut size) = (0, 0);
    for (i, row) in rows.iter().enumerate() {
        let b = bytes(row);
        if i > start && (i - start == BATCH || size + b > BATCH_BYTES) {
            out.push(&rows[start..i]);
            (start, size) = (i, 0);
        }
        size += b;
    }
    if start < rows.len() {
        out.push(&rows[start..]);
    }
    out
}

/// The bytes a cell takes in a statement.
fn cell_bytes(cell: &Cell) -> usize {
    match cell {
        Cell::Text(t) => t.len() + 4,
        Cell::Id(_) => 20,
        _ => 8,
    }
}
