use std::collections::BTreeSet;
use std::path::Path;

use mysql::prelude::Queryable;

use crate::Error;
use crate::held::{ForeignKey, WORK};
use crate::model::{ModelSchema, check_made, sql, unsaved_tables};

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

fn mark_anew(tx: &mut impl Queryable, path: &Path) -> Result<(), Error> {
    let mut mark = [0; 16];
    getrandom::fill(&mut mark).map_err(|e| Error::io("no random mark can be made for", path, std::io::Error::other(e.to_string())))?;
    clear(tx)?;
    tx.exec_drop(format!("INSERT INTO `{WORK}` VALUES (?)"), (mark,)).map_err(sql("cannot mark the work"))
}

fn clear(tx: &mut impl Queryable) -> Result<(), Error> {
    tx.query_drop(format!("DELETE FROM `{WORK}`")).map_err(sql("cannot mark the work"))
}

pub(crate) fn put_keys_back(c: &mut mysql::Conn, path: &Path, schema: &ModelSchema) -> Result<(), Error> {
    let there = names(
        c,
        "SELECT constraint_name FROM information_schema.table_constraints WHERE constraint_schema = DATABASE() AND constraint_type = 'FOREIGN KEY'",
    )?;
    let tables = names(c, "SHOW FULL TABLES WHERE table_type = 'BASE TABLE'")?;
    let all = schema.foreign_keys(|table| tables.contains(table));
    let missing: Vec<&ForeignKey> = all.iter().filter(|key| !there.contains(&key.name)).collect();
    if missing.is_empty() {
        return Ok(());
    }
    check_made(c, schema).map_err(|why| Error::Damaged { path: path.to_path_buf(), why })?;
    for key in &all {
        if holds_nothing(c, key)? {
            return Err(Error::Dangling { kind: schema.kind_in(key.table).to_string() });
        }
    }
    let mut tx = c.start_transaction(mysql::TxOpts::default()).map_err(sql("cannot mark the work"))?;
    mark_anew(&mut tx, path)?;
    tx.commit().map_err(sql("cannot mark the work"))?;
    for key in &missing {
        c.query_drop(format!("ALTER TABLE `{}` ADD {key}", key.table)).map_err(sql("cannot put a foreign key back"))?;
    }
    log::info!("{} has {} foreign keys again that a merge had dropped", path.display(), missing.len());
    Ok(())
}

fn names(c: &mut mysql::Conn, query: &str) -> Result<BTreeSet<String>, Error> {
    let rows: Vec<mysql::Row> = c.query(query).map_err(sql("cannot look at the foreign keys"))?;
    Ok(rows.iter().filter_map(|row| row.get_opt::<String, usize>(0)?.ok()).collect())
}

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
