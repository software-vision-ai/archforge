//! What keeps work that is not saved whole beside a merge made on the command line.
//!
//! Dolt refuses a merge beside changes that are not committed only when a table they are in differs
//! between the last versions of the two branches. A merge could so remove a class that an unsaved
//! attribute has as its type, and the project would no longer open. So every write that leaves unsaved
//! work puts a new random mark in one table ([`mark`]). A version that changes the model has a mark of
//! its own then, and a merge that brings it changes that table too, which Dolt refuses beside other
//! work.
//!
//! A merge that leaves the model as it is, as one that brings conversations, still goes through while
//! the branch has no version of the model of its own since the two parted. Dolt then drops the foreign
//! keys of every table no version has yet, and opening puts them back ([`put_keys_back`]).

use std::collections::BTreeSet;
use std::path::Path;

use mysql::prelude::Queryable;

use crate::Error;
use crate::held::{ForeignKey, WORK};
use crate::model::{ModelSchema, as_made, sql, unsaved_tables};

/// Marks what `tx` has written as work of its own, or, where it holds what the last version holds, as
/// that version: its marks are put back then, of which a merge can have left two. `going` are the
/// tables that go once it is written. Settings are no work on the model, nor are conversations.
///
/// A new mark each time and not one for all the work since a version: a project's folder can be
/// copied with its work, and the copies must not save two versions under one mark.
pub(crate) fn mark(tx: &mut impl Queryable, path: &Path, going: &[&str]) -> Result<(), Error> {
    let (mut works, mut marked) = (false, false);
    for table in unsaved_tables(tx, path)? {
        match table.as_str() {
            WORK => marked = true,
            "settings" => {}
            table => works |= !going.contains(&table),
        }
    }
    if works {
        return mark_anew(tx, path);
    }
    if marked {
        clear(tx)?;
        tx.query_drop(format!("INSERT INTO `{WORK}` SELECT * FROM `{WORK}` AS OF 'HEAD'")).map_err(sql("cannot mark the work"))?;
    }
    Ok(())
}

/// Gives the work a mark that no other has.
fn mark_anew(tx: &mut impl Queryable, path: &Path) -> Result<(), Error> {
    let mut mark = [0; 16];
    getrandom::fill(&mut mark).map_err(|e| Error::io("no random mark can be made for", path, std::io::Error::other(e.to_string())))?;
    clear(tx)?;
    tx.exec_drop(format!("INSERT INTO `{WORK}` VALUES (?)"), (mark,)).map_err(sql("cannot mark the work"))
}

fn clear(tx: &mut impl Queryable) -> Result<(), Error> {
    tx.query_drop(format!("DELETE FROM `{WORK}`")).map_err(sql("cannot mark the work"))
}

/// Puts back each foreign key the tables of the model must have and do not. [`Error::Dangling`] when
/// what one of them holds is gone: that is looked at for all of them first, so the project stays as
/// it was. A key put back is unsaved work as any other.
pub(crate) fn put_keys_back(c: &mut mysql::Conn, path: &Path, schema: &ModelSchema) -> Result<(), Error> {
    let there = names(
        c,
        "SELECT constraint_name FROM information_schema.table_constraints WHERE constraint_schema = DATABASE() AND constraint_type = 'FOREIGN KEY'",
    )?;
    let tables = names(c, "SHOW FULL TABLES WHERE table_type = 'BASE TABLE'")?;
    let mut missing = schema.foreign_keys(|table| tables.contains(table));
    missing.retain(|key| !there.contains(&key.name));
    if missing.is_empty() {
        return Ok(());
    }
    // A table of another shape is refused with its reason where the model is read.
    let both = |key: &ForeignKey| [key.table, key.to];
    let made = as_made(c, schema, missing.iter().flat_map(both)).map_err(|why| Error::Damaged { path: path.to_path_buf(), why })?;
    missing.retain(|key| both(key).iter().all(|table| made.contains(table)));
    for key in &missing {
        if holds_nothing(c, key)? {
            return Err(Error::Dangling { kind: schema.kind_in(key.table).to_string() });
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    // The mark first: were this to end halfway, the keys are work with a mark all the same.
    let mut tx = c.start_transaction(mysql::TxOpts::default()).map_err(sql("cannot mark the work"))?;
    mark_anew(&mut tx, path)?;
    tx.commit().map_err(sql("cannot mark the work"))?;
    for key in &missing {
        c.query_drop(format!("ALTER TABLE `{}` ADD {key}", key.table)).map_err(sql("cannot put a foreign key back"))?;
    }
    log::info!("{} has {} foreign keys again that a merge had dropped", path.display(), missing.len());
    Ok(())
}

/// The first column of the answer to `query`.
fn names(c: &mut mysql::Conn, query: &str) -> Result<BTreeSet<String>, Error> {
    let rows: Vec<mysql::Row> = c.query(query).map_err(sql("cannot look at the foreign keys"))?;
    Ok(rows.iter().filter_map(|row| row.get_opt::<String, usize>(0)?.ok()).collect())
}

/// Whether a row of the table of `key` refers to what is not there. As for the database, one with an
/// empty column refers to nothing.
fn holds_nothing(c: &mut mysql::Conn, key: &ForeignKey) -> Result<bool, Error> {
    let each = |say: &dyn Fn(&str, &str) -> String| key.columns.iter().map(|(own, other)| say(own, other)).collect::<Vec<_>>().join(" AND ");
    let query = format!(
        "SELECT 1 FROM `{}` a LEFT JOIN `{}` b ON {} WHERE {} AND {} LIMIT 1",
        key.table,
        key.to,
        each(&|own, other| format!("a.`{own}` = b.`{other}`")),
        each(&|own, _| format!("a.`{own}` IS NOT NULL")),
        each(&|_, other| format!("b.`{other}` IS NULL")),
    );
    let found: Option<u8> = c.query_first(query).map_err(sql("cannot look at the foreign keys"))?;
    Ok(found.is_some())
}
