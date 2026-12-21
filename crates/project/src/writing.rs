//! Writing the rows of a table as they are to be, only those that differ from the ones it holds: a
//! row that stays as it was is not written, so a save costs what changed. The one exception is a
//! table of which more rows go or change than stay, once they are many: it is emptied and filled
//! again, which costs less and leaves the same rows.
//!
//! The rows are written with the database's foreign key checks off, so the tables may come in any
//! order. For every row that goes, the database would look in every table that may refer to it, which
//! takes seconds for a large part of a model. The caller has looked, for the whole model at once,
//! that every element a row refers to is there.

use std::collections::HashMap;
use std::path::Path;

use archforge_mof::Uuid;
use archforge_mof::rows::Cell;
use mysql::prelude::Queryable;

use crate::Error;
use crate::model::{from_sql, sql, to_sql};

/// Rows written or deleted per statement at most.
pub(crate) const BATCH: usize = 500;
/// The temporary table, seen by the writing session alone, of the keys of the rows to take out where
/// they are many.
const GONE: &str = "model_gone";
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

/// What sets a table apart from the rows it is to hold.
struct Difference<'a, R> {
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
    /// Makes the table's rows `rows`, writing only those that differ from what it holds, which is
    /// nothing where it is `empty`.
    pub(crate) fn bring<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[R], empty: bool) -> Result<(), Error> {
        if rows.is_empty() {
            return if empty { Ok(()) } else { self.clear(c) };
        }
        let Difference { new, changed, gone } = self.difference(c, rows, empty)?;
        let (other, stay) = (gone.len() + changed.len(), rows.len().saturating_sub(new.len() + changed.len()));
        if other > BATCH && other > stay {
            self.clear(c)?;
            return self.insert(c, &rows.iter().collect::<Vec<_>>());
        }
        self.delete(c, &gone)?;
        self.insert(c, &new)?;
        self.update(c, &changed)
    }

    /// What sets the table apart from `rows`; every row is new to a table known to be `empty`. A
    /// row it holds that does not read as a row of its columns is one to write again.
    fn difference<'r, R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &'r [R], empty: bool) -> Result<Difference<'r, R>, Error> {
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

    /// Takes every row out.
    fn clear(&self, c: &mut impl Queryable) -> Result<(), Error> {
        c.query_drop(format!("DELETE FROM `{}`", self.table)).map_err(sql("cannot take rows out of a model table"))
    }

    /// Puts in `rows`, none of which the table holds. A column that is empty in every row of a
    /// statement is left out of it, as it is empty by default. One that may not be empty stays, so
    /// that the database refuses the row and does not fill in a default an upgrade gave the column.
    fn insert<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[&R]) -> Result<(), Error> {
        for chunk in batches(rows, bytes_of) {
            let filled = |at: usize| chunk.iter().any(|row| !matches!(row.as_ref().get(at), Some(Cell::Null)));
            let columns = self.columns.iter().enumerate().filter(|(at, (_, ty))| ty.contains("NOT NULL") || filled(*at)).map(|(at, _)| at);
            let columns: Vec<usize> = columns.collect();
            self.put(c, chunk, &columns, "")?;
        }
        Ok(())
    }

    /// Makes the rows of the same key as `rows` these.
    fn update<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[&R]) -> Result<(), Error> {
        let columns: Vec<usize> = (0..self.columns.len()).collect();
        let set: Vec<String> = self.columns.iter().map(|(name, _)| format!("`{name}` = VALUES(`{name}`)")).collect();
        let otherwise = format!(" ON DUPLICATE KEY UPDATE {}", set.join(", "));
        batches(rows, bytes_of).into_iter().try_for_each(|chunk| self.put(c, chunk, &columns, &otherwise))
    }

    /// The one statement that puts in `columns` of `rows`, or does `otherwise` where a row is there.
    fn put<R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &[&R], columns: &[usize], otherwise: &str) -> Result<(), Error> {
        let names: Vec<String> = columns.iter().filter_map(|at| self.columns.get(*at)).map(|(name, _)| format!("`{name}`")).collect();
        let one = format!("({})", vec!["?"; names.len()].join(", "));
        let values = vec![one.as_str(); rows.len()].join(", ");
        let statement = format!("INSERT INTO `{}` ({}) VALUES {values}{otherwise}", self.table, names.join(", "));
        let cells = rows.iter().flat_map(|row| columns.iter().filter_map(|at| row.as_ref().get(*at)));
        c.exec_drop(statement, cells.map(to_sql).collect::<Vec<mysql::Value>>()).map_err(sql("cannot write a model table"))
    }

    /// Takes out the rows of the keys `gone`.
    fn delete(&self, c: &mut impl Queryable, gone: &[KeyOf]) -> Result<(), Error> {
        let name = |i: usize| self.columns.get(i).map_or("", |(name, _)| name);
        let (id, place) = match self.key {
            RowKey::Id(at) => (name(at), None),
            RowKey::Place => (name(0), Some(name(1))),
        };
        match gone.len() {
            0 => Ok(()),
            1..=BATCH => self.delete_by_key(c, gone, id, place),
            _ => self.delete_listed(c, gone, id, place),
        }
        .map_err(sql("cannot take rows out of a model table"))
    }

    fn delete_by_key(&self, c: &mut impl Queryable, gone: &[KeyOf], id: &str, place: Option<&str>) -> Result<(), mysql::Error> {
        let one = format!("(`{id}` = ?{})", place.map(|place| format!(" AND `{place}` = ?")).unwrap_or_default());
        let params: Vec<mysql::Value> = gone
            .iter()
            .flat_map(|(id, at)| [Some(mysql::Value::Bytes(id.0.to_vec())), place.map(|_| mysql::Value::Int(*at))].into_iter().flatten())
            .collect();
        c.exec_drop(format!("DELETE FROM `{}` WHERE {}", self.table, vec![one.as_str(); gone.len()].join(" OR ")), params)
    }

    /// Dolt looks up the keys a condition names one by one, but reads two joined tables side by
    /// side, which takes a quarter of the time or less: so many keys go to a table first.
    fn delete_listed(&self, c: &mut impl Queryable, gone: &[KeyOf], id: &str, place: Option<&str>) -> Result<(), mysql::Error> {
        let table = self.table;
        c.query_drop(format!("CREATE TEMPORARY TABLE `{GONE}` (`id` BINARY(16) NOT NULL, `place` INT NOT NULL, PRIMARY KEY (`id`, `place`))"))?;
        for chunk in gone.chunks(BATCH) {
            let params: Vec<mysql::Value> = chunk.iter().flat_map(|(id, at)| [mysql::Value::Bytes(id.0.to_vec()), mysql::Value::Int(*at)]).collect();
            c.exec_drop(format!("INSERT INTO `{GONE}` (`id`, `place`) VALUES {}", vec!["(?, ?)"; chunk.len()].join(", ")), params)?;
        }
        let same_place = place.map(|place| format!(" AND `{table}`.`{place}` = `{GONE}`.`place`")).unwrap_or_default();
        c.query_drop(format!("DELETE `{table}` FROM `{table}` JOIN `{GONE}` ON `{table}`.`{id}` = `{GONE}`.`id`{same_place}"))?;
        c.query_drop(format!("DROP TEMPORARY TABLE `{GONE}`"))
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

/// The bytes a row takes in a statement.
fn bytes_of<R: AsRef<[Cell]>>(row: &&R) -> usize {
    row.as_ref().iter().map(cell_bytes).sum()
}

/// The bytes a cell takes in a statement.
fn cell_bytes(cell: &Cell) -> usize {
    match cell {
        Cell::Text(t) => t.len() + 4,
        Cell::Id(_) => 20,
        _ => 8,
    }
}
