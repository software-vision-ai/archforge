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
use std::sync::Arc;

use archforge_mof::Uuid;
use archforge_mof::rows::Cell;
use mysql::prelude::Queryable;

use crate::Error;
use crate::model::{from_sql, sql, to_sql};

/// Rows written or deleted per statement at most.
pub(crate) const BATCH: usize = 500;
/// The temporary table, seen by the writing session alone, of the keys of the rows to take out where
/// they are many: made and taken away by each such delete, whether it goes through or not.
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
    /// The first two: an owner, and what tells its rows apart.
    Two,
}

/// A row's key: an id, and what the key has beside it.
type KeyOf = (Uuid, Beside);

/// What a key of two columns has beside the owner.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Beside {
    Nothing,
    Position(i64),
    Element(Uuid),
    List(Arc<str>),
}

impl Beside {
    fn to_sql(&self) -> Option<mysql::Value> {
        match self {
            Beside::Nothing => None,
            Beside::Position(at) => Some(mysql::Value::Int(*at)),
            Beside::Element(id) => Some(mysql::Value::Bytes(id.0.to_vec())),
            Beside::List(name) => Some(mysql::Value::Bytes(name.as_bytes().to_vec())),
        }
    }
}

/// What sets a table apart from the rows it is to hold.
struct Difference<'a, R> {
    new: Vec<&'a R>,
    changed: Vec<&'a R>,
    gone: Vec<KeyOf>,
}

impl<'a, R> Difference<'a, R> {
    fn all_new(rows: &'a [R]) -> Difference<'a, R> {
        Difference { new: rows.iter().collect(), changed: Vec::new(), gone: Vec::new() }
    }
}

/// The most rows that may go from a table that is to hold `rows` rows without more going than stay,
/// once they are many.
fn most_gone(rows: usize) -> usize {
    rows.max(BATCH)
}

impl RowKey {
    fn of(self, cells: &[Cell]) -> Option<KeyOf> {
        match (self, cells) {
            (RowKey::Id(at), _) => match cells.get(at) {
                Some(Cell::Id(id)) => Some((*id, Beside::Nothing)),
                _ => None,
            },
            (RowKey::Two, [Cell::Id(owner), Cell::Int(at), ..]) => Some((*owner, Beside::Position(*at))),
            (RowKey::Two, [Cell::Id(owner), Cell::Id(element), ..]) => Some((*owner, Beside::Element(*element))),
            (RowKey::Two, [Cell::Id(owner), Cell::Text(list), ..]) => Some((*owner, Beside::List(list.clone()))),
            (RowKey::Two, _) => None,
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
        let difference = if empty { Some(Difference::all_new(rows)) } else { self.difference(c, rows)? };
        let Some(Difference { new, changed, gone }) = difference else {
            self.clear(c)?;
            return self.insert(c, &rows.iter().collect::<Vec<_>>());
        };
        self.delete(c, &gone)?;
        self.insert(c, &new)?;
        self.update(c, &changed)
    }

    /// What sets the table apart from `rows`, none where it is to be emptied and filled again. No more
    /// of it is read than decides that, however many rows it holds.
    fn difference<'r, R: AsRef<[Cell]>>(&self, c: &mut impl Queryable, rows: &'r [R]) -> Result<Option<Difference<'r, R>>, Error> {
        let names: Vec<String> = self.columns.iter().map(|(name, _)| format!("`{name}`")).collect();
        let most = rows.len() + most_gone(rows.len()) + 1;
        let stored = c
            .query_iter(format!("SELECT {} FROM `{}` LIMIT {most}", names.join(", "), self.table))
            .map_err(sql("cannot read what a table holds"))?
            .map(|row| row.map_err(sql("cannot read what a table holds")));
        self.compare(rows, stored, |row, i| row.as_ref(i))
    }

    /// [`Target::difference`] from the rows `stored`, whose cells `at` gives. A row that does not read
    /// as a row of the table's columns is one to write again.
    fn compare<'r, R: AsRef<[Cell]>, S>(
        &self,
        rows: &'r [R],
        stored: impl Iterator<Item = Result<S, Error>>,
        at: impl Fn(&S, usize) -> Option<&mysql::Value>,
    ) -> Result<Option<Difference<'r, R>>, Error> {
        let mut out = Difference { new: Vec::new(), changed: Vec::new(), gone: Vec::new() };
        // Each row to write by its key, until the table is found to hold it.
        let mut wanted: HashMap<KeyOf, &R> = HashMap::with_capacity(rows.len());
        for row in rows {
            let key = self.key.of(row.as_ref()).ok_or_else(|| self.unkeyed())?;
            wanted.insert(key, row);
        }
        for row in stored {
            let row = row?;
            let key = self.stored_key(|i| at(&row, i)).ok_or_else(|| self.unkeyed())?;
            match wanted.remove(&key) {
                None if out.gone.len() == most_gone(rows.len()) => return Ok(None),
                None => out.gone.push(key),
                Some(cells) => {
                    let same = self.columns.iter().zip(cells.as_ref()).enumerate().all(|(i, ((_, ty), cell))| holds(at(&row, i), ty, cell));
                    if !same {
                        out.changed.push(cells);
                    }
                }
            }
        }
        let (other, stay) = (out.gone.len() + out.changed.len(), rows.len().saturating_sub(wanted.len() + out.changed.len()));
        if other > BATCH && other > stay {
            return Ok(None);
        }
        // In the order they were given, so that what is written hangs on no hash.
        out.new.extend(rows.iter().filter(|row| self.key.of(row.as_ref()).is_some_and(|key| wanted.contains_key(&key))));
        Ok(Some(out))
    }

    fn unkeyed(&self) -> Error {
        Error::Damaged { path: self.path.to_path_buf(), why: format!("a row of {} has no key", self.table) }
    }

    /// The key of the stored row whose cells `at` gives.
    fn stored_key<'v>(&self, at: impl Fn(usize) -> Option<&'v mysql::Value>) -> Option<KeyOf> {
        let read = |i: usize| from_sql(at(i)?, self.columns.get(i)?.1).ok();
        match self.key {
            RowKey::Id(at) => match read(at)? {
                Cell::Id(id) => Some((id, Beside::Nothing)),
                _ => None,
            },
            RowKey::Two => self.key.of(&[read(0)?, read(1)?]),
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
        let key: Vec<(&str, &str)> = match self.key {
            RowKey::Id(at) => self.columns.iter().skip(at).take(1).copied().collect(),
            RowKey::Two => self.columns.iter().take(2).copied().collect(),
        };
        match gone.len() {
            0 => Ok(()),
            1..=BATCH => self.delete_by_key(c, gone, &key),
            _ => self.delete_listed(c, gone, &key),
        }
        .map_err(sql("cannot take rows out of a model table"))
    }

    /// The keys `gone` as the parameters of a statement.
    fn params(gone: &[KeyOf]) -> Vec<mysql::Value> {
        gone.iter().flat_map(|(id, beside)| [Some(mysql::Value::Bytes(id.0.to_vec())), beside.to_sql()].into_iter().flatten()).collect()
    }

    fn delete_by_key(&self, c: &mut impl Queryable, gone: &[KeyOf], key: &[(&str, &str)]) -> Result<(), mysql::Error> {
        let one: Vec<String> = key.iter().map(|(name, _)| format!("`{name}` = ?")).collect();
        let one = format!("({})", one.join(" AND "));
        c.exec_drop(format!("DELETE FROM `{}` WHERE {}", self.table, vec![one.as_str(); gone.len()].join(" OR ")), Self::params(gone))
    }

    /// Dolt looks up the keys a condition names one by one, but reads two joined tables side by
    /// side, which takes a quarter of the time or less: so many keys go to a table first.
    fn delete_listed(&self, c: &mut impl Queryable, gone: &[KeyOf], key: &[(&str, &str)]) -> Result<(), mysql::Error> {
        let table = self.table;
        let listed = |of: &dyn Fn(&(&str, &str)) -> String, between: &str| key.iter().map(of).collect::<Vec<_>>().join(between);
        let names = listed(&|(name, _)| format!("`{name}`"), ", ");
        let columns = listed(&|(name, ty)| format!("`{name}` {ty}"), ", ");
        let same = listed(&|(name, _)| format!("`{table}`.`{name}` = `{GONE}`.`{name}`"), " AND ");
        let one = format!("({})", vec!["?"; key.len()].join(", "));
        c.query_drop(format!("CREATE TEMPORARY TABLE `{GONE}` ({columns}, PRIMARY KEY ({names}))"))?;
        let mut deleted = || -> Result<(), mysql::Error> {
            for chunk in gone.chunks(BATCH) {
                c.exec_drop(format!("INSERT INTO `{GONE}` ({names}) VALUES {}", vec![one.as_str(); chunk.len()].join(", ")), Self::params(chunk))?;
            }
            c.query_drop(format!("DELETE `{table}` FROM `{table}` JOIN `{GONE}` ON {same}"))
        };
        let deleted = deleted();
        // Whatever became of the delete: a temporary table outlives the transaction's rollback, and
        // the next large delete over this connection makes it anew.
        let dropped = c.query_drop(format!("DROP TEMPORARY TABLE `{GONE}`"));
        deleted.and(dropped)
    }
}

/// Whether the stored `value`, of a column of `ty`, is `cell`.
fn holds(value: Option<&mysql::Value>, ty: &str, cell: &Cell) -> bool {
    match (value, cell) {
        (Some(mysql::Value::Bytes(stored)), Cell::Text(text)) => stored == text.as_bytes(),
        (Some(mysql::Value::Bytes(stored)), Cell::Id(id)) => stored == &id.0,
        (Some(mysql::Value::Bytes(stored)), Cell::Bytes(bytes)) => **stored == **bytes,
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
        Cell::Bytes(bytes) => bytes.len() + 4,
        _ => 8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However many rows a table holds that are not to stay, no more of them are read and kept than
    /// decide that it is emptied: here they never end.
    #[test]
    fn a_table_of_many_unexpected_rows_is_read_no_further_than_decides() {
        let id = |n: usize| Uuid((n as u128).to_be_bytes());
        let columns = vec![("id", "BINARY(16) NOT NULL"), ("name", "MEDIUMTEXT NULL")];
        let target = Target { path: Path::new("/p"), table: "t", columns, key: RowKey::Id(0) };
        let row = |n: usize| [Cell::Id(id(n)), Cell::Text("a".into())];
        for wanted in [1, BATCH, 3 * BATCH] {
            let rows: Vec<[Cell; 2]> = (0..wanted).map(row).collect();
            let read = std::cell::Cell::new(0);
            // The rows that stay come first, then those that do not.
            let stored = (0..).map(|n| {
                read.set(n + 1);
                assert!(n <= 100 * BATCH, "the reading does not end");
                Ok(row(n).iter().map(to_sql).collect::<Vec<_>>())
            });
            assert!(target.compare(&rows, stored, |row, i| row.get(i)).unwrap().is_none(), "emptied");
            assert_eq!(read.get(), wanted + most_gone(wanted) + 1, "{wanted} rows to write");
        }
    }

    /// A table is emptied when more of its rows go or change than stay, once they are many, and
    /// changed row by row otherwise.
    #[test]
    fn a_table_is_emptied_only_when_most_of_it_goes_or_changes() {
        let id = |n: usize| Uuid((n as u128).to_be_bytes());
        let columns = vec![("id", "BINARY(16) NOT NULL"), ("name", "MEDIUMTEXT NULL")];
        let target = Target { path: Path::new("/p"), table: "t", columns, key: RowKey::Id(0) };
        let row = |n: usize, name: &str| [Cell::Id(id(n)), Cell::Text(name.into())];
        // Of `stay` rows that stay as they are, `change` that change, `new` ones and `go` that go.
        let compared = |stay: usize, change: usize, new: usize, go: usize| {
            let rows: Vec<[Cell; 2]> = (0..stay + change + new).map(|n| row(n, "a")).collect();
            let there = (0..stay).map(|n| row(n, "a")).chain((stay..stay + change).map(|n| row(n, "b")));
            let there = there.chain((0..go).map(|n| row(1_000_000 + n, "a")));
            let stored = there.map(|cells| Ok(cells.iter().map(to_sql).collect::<Vec<_>>()));
            target.compare(&rows, stored, |row, i| row.get(i)).unwrap().map(|d| (d.new.len(), d.changed.len(), d.gone.len()))
        };
        assert_eq!(compared(3, 2, 4, 1), Some((4, 2, 1)));
        assert_eq!(compared(0, 300, 7, 200), Some((7, 300, 200)), "not many yet");
        assert_eq!(compared(0, 300, 7, 201), None);
        assert_eq!(compared(501, 300, 7, 201), Some((7, 300, 201)), "as many stay");
        assert_eq!(compared(500, 300, 7, 201), None);
        assert_eq!(compared(2000, 0, 7, 2000), Some((7, 0, 2000)));
        assert_eq!(compared(2000, 0, 7, 2001), None);
    }
}
