use archforge_mof::claims::Claims;
use archforge_mof::places::{ListRules, Mark, Rank, before};
use archforge_mof::rows::{Cell, Rows};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{DataKind, MAX_STRING, TypeRef, Universe, Uuid, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};

use mysql::prelude::Queryable;

use crate::VersionReader;
use crate::branch_name::SafeBranch;
use crate::chat::{is_chat_table, is_commit};
use crate::held::{ForeignKey, Kept, OWNER};
use crate::outside::{Moment, Prints, Seen, Taken, Work, at, prints, see, unheard};
use crate::saving::{After, AfterFailure, Author, SaveFailure, Saved, after_failed_commit, version_answered};
use crate::sessions::{Session, Sessions};
use crate::writing::{BATCH, RowKey, Target};
use crate::{DATABASE, Error, Project, held, judge, work};

const MAX_TABLE_ROWS: usize = archforge_mof::store::MAX_OBJECTS;
const MAX_READ_CELLS: usize = 8_000_000;
pub(crate) const MAX_READ_BYTES: usize = 384 << 20;
const MAX_COLUMNS: usize = 64;
const SCHEMA_KEY: &str = "model_schema";
pub const EARLIER_MODELS: &[&str] = &["7666551b88d9af5b", "8c7ee9a29f10f219", "bb92f9913c8937ef", "ec10a90c07449e4e", "f6395c0df6a06762"];
pub(crate) const IN_USE: &str = "model_tables";
const IN_USE_COLUMNS: [(&str, &str); 1] = [("name", "VARCHAR(64) NOT NULL")];
const BESIDE: &str = "model_beside";
pub(crate) const OWN: [&str; 7] = [IN_USE, held::PARTS, held::CLAIMS, held::ORDER, held::ANCHORS, held::RESTS, held::WORK];
pub(crate) const MAX_TABLES: usize = 4096;
const POSITION: &str = "position";
const VALUE: &str = "value";

struct List {
    junction: Junction,
    value: &'static str,
    kept: Kept,
}

impl List {
    fn columns(&self) -> Vec<(&'static str, &'static str)> {
        match self.kept {
            Kept::Places => Vec::new(),
            Kept::Set => vec![(OWNER, "BINARY(16) NOT NULL"), (VALUE, self.value)],
            Kept::Positions => vec![(OWNER, "BINARY(16) NOT NULL"), (POSITION, "INT NOT NULL"), (VALUE, self.value)],
        }
    }

    fn table(&self) -> Option<&'static str> {
        (self.kept != Kept::Places).then_some(self.junction.name)
    }
}

enum Wrote {
    All,
    Lacks(Vec<(&'static str, Vec<String>)>),
}

const DIAGRAMS: &str = "diagram_diagram";
pub const MOST_UNKNOWN_KINDS: usize = 16;
const KIND_READ: usize = 256;
const KIND_BYTES: usize = 256;
const KIND_LONGEST: u64 = (MAX_STRING * 4) as u64;

pub struct ModelSchema {
    tables: Vec<Table>,
    lists: Vec<List>,
    fingerprint: String,
    fills: Vec<(&'static str, &'static str, String)>,
    rules: held::Rules,
    references: BTreeSet<(&'static str, &'static str)>,
    kinds: BTreeMap<&'static str, String>,
}

impl ModelSchema {
    pub fn new(universe: &Universe, tables: Vec<Table>, junctions: Vec<Junction>, claims: &Claims, rules: &ListRules) -> Result<ModelSchema, String> {
        let plain =
            |s: &str| !s.is_empty() && s.len() <= held::MAX_NAME && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        let most = MAX_TABLES - 1 - OWN.len();
        if tables.len() + junctions.len() > most {
            return Err(format!("the model has more than {most} tables"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for name in tables.iter().map(|t| t.name).chain(junctions.iter().map(|j| j.name)) {
            if name == "settings" || OWN.contains(&name) || is_chat_table(name) || name.starts_with("chat_") {
                return Err(format!("a model table is named {name}, as the project's own"));
            }
            if !seen.insert(name) {
                return Err(format!("two tables are named {name}"));
            }
        }
        let mut text = String::new();
        let mut fills = Vec::new();
        for t in &tables {
            for c in t.columns.iter().filter(|c| c.sql.contains("NOT NULL")) {
                let Some(prop) = c.prop.and_then(|p| universe.prop(p)) else { continue };
                let fill = match (&prop.default, &prop.ty) {
                    (Some(Value::Bool(b)), _) => Some(i64::from(*b).to_string()),
                    (Some(Value::Int(i)), _) => Some(i.to_string()),
                    (Some(Value::Real(r)), _) if r.is_finite() => Some(r.to_string()),
                    (Some(Value::Enum(i)), _) => Some(i.to_string()),
                    (Some(_), _) => None,
                    (None, TypeRef::Data(d)) => match universe.data_type(*d).map(|t| &t.kind) {
                        Some(DataKind::Boolean | DataKind::Integer | DataKind::Real | DataKind::Enumeration(_)) => Some("0".into()),
                        _ => None,
                    },
                    (None, _) => None,
                };
                if let Some(fill) = fill {
                    fills.push((t.name, c.name, fill));
                }
            }
            if !plain(t.name) || t.columns.iter().any(|c| !plain(c.name)) {
                return Err(format!("the table {:?} has a name that is not a plain identifier", t.name));
            }
            if t.columns.len() > MAX_COLUMNS {
                return Err(format!("the table {} has more than {MAX_COLUMNS} columns", t.name));
            }
            text.push_str(t.name);
            for c in t.columns {
                text.push_str(&format!(" {}:{}", c.name, c.sql));
            }
            text.push('\n');
        }
        let mut lists = Vec::with_capacity(junctions.len());
        for j in junctions {
            if !plain(j.name) {
                return Err(format!("the junction {:?} has a name that is not a plain identifier", j.name));
            }
            let sql = if j.reference {
                "BINARY(16) NOT NULL"
            } else {
                let prop = universe.prop(j.prop).ok_or_else(|| format!("{} has no property", j.name))?;
                match prop.ty {
                    TypeRef::Data(d) => match universe.data_type(d).map(|t| &t.kind) {
                        Some(DataKind::String) => "MEDIUMTEXT NOT NULL",
                        Some(DataKind::Boolean) => "TINYINT NOT NULL",
                        Some(DataKind::Integer | DataKind::UnlimitedNatural) => "BIGINT NOT NULL",
                        Some(DataKind::Enumeration(_)) => "INT NOT NULL",
                        Some(DataKind::Real) => "DOUBLE NOT NULL",
                        None => return Err(format!("{} has no data type", j.name)),
                    },
                    _ => "BINARY(16) NOT NULL",
                }
            };
            let kept = held::kept(universe, rules, &j)?;
            text.push_str(&format!("{} {sql} {kept:?}\n", j.name));
            lists.push(List { junction: j, value: sql, kept });
        }
        let mut references = BTreeSet::new();
        for t in &tables {
            references.extend(t.columns.iter().filter(|c| c.prop.is_some_and(|p| held::refers(universe, p))).map(|c| (t.name, c.name)));
        }
        for list in lists.iter().filter(|list| list.table().is_some()) {
            references.insert((list.junction.name, OWNER));
            if held::refers(universe, list.junction.prop) {
                references.insert((list.junction.name, VALUE));
            }
        }
        references.extend(held::TOGETHER_REFER);
        for (table, columns, _) in held::TOGETHER {
            for (name, ty) in columns {
                text.push_str(&format!("{table}.{name} {ty}\n"));
            }
        }
        for (table, column) in &references {
            text.push_str(&format!("{table} {}\n", held::reference(table, column)));
        }
        text.push_str(&format!("{} {}\n{} {}\n", held::ANCHORS, held::ANCHOR_KEY, held::RESTS, held::rests()));
        let rules = held::Rules::new(universe, &tables, &lists.iter().map(|list| list.junction).collect::<Vec<_>>(), claims, rules)?;
        text.push_str(&rules.describe());
        let listed = lists.iter().filter_map(|list| Some((list.table()?, list.junction.class)));
        let classes = tables.iter().map(|t| (t.name, t.class)).chain(listed);
        let kinds = classes.map(|(table, class)| (table, one_of(&universe.class_name(class)))).collect();
        Ok(ModelSchema { tables, lists, fingerprint: fingerprint(&text), fills, rules, references, kinds })
    }

    pub fn references(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.references.iter().copied()
    }

    pub fn tables(&self) -> &[Table] {
        &self.tables
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub(crate) fn foreign_keys(&self, there: impl Fn(&str) -> bool) -> Vec<ForeignKey> {
        let references = self.references().map(|(table, column)| held::reference(table, column));
        references.chain([held::rests()]).filter(|key| there(key.table)).collect()
    }

    pub(crate) fn kind_in(&self, table: &str) -> &str {
        self.kinds.get(table).map_or("an element", String::as_str)
    }

    pub(crate) fn columns(&self, table: &str) -> Option<Vec<(&'static str, &'static str)>> {
        if let Some((_, columns, _)) = held::TOGETHER.into_iter().find(|(name, ..)| *name == table) {
            return Some(columns.to_vec());
        }
        if table == IN_USE {
            return Some(IN_USE_COLUMNS.to_vec());
        }
        if table == "settings" {
            return Some(crate::SETTINGS_COLUMNS.to_vec());
        }
        if let Some(t) = self.tables.iter().find(|t| t.name == table) {
            return Some(t.columns.iter().map(|col| (col.name, col.sql)).collect());
        }
        self.lists.iter().find(|list| list.table() == Some(table)).map(List::columns)
    }

    pub(crate) fn told_apart(&self, table: &str) -> Option<(Vec<&'static str>, Option<&'static str>)> {
        if let Some((_, columns, key)) = held::TOGETHER.into_iter().find(|(name, ..)| *name == table) {
            let key: Vec<&str> = columns.iter().take(key).map(|(name, _)| *name).collect();
            let element = match table {
                held::CLAIMS => Some(held::CLAIM_COLUMNS[1].0),
                held::WORK => None,
                _ => Some(*key.first()?),
            };
            return Some((key, element));
        }
        match table {
            "settings" => return Some((vec!["key"], None)),
            IN_USE => return Some((vec!["name"], None)),
            _ => {}
        }
        if self.tables.iter().any(|t| t.name == table) {
            return Some((vec!["id"], Some("id")));
        }
        let list = self.lists.iter().find(|list| list.table() == Some(table))?;
        Some((list.columns().iter().take(2).map(|(name, _)| *name).collect(), Some(OWNER)))
    }

    pub fn junctions(&self) -> Vec<Junction> {
        self.lists.iter().map(|list| list.junction).collect()
    }
}

fn one_of(class: &str) -> String {
    let mut words = String::new();
    for c in class.chars() {
        if c.is_uppercase() && words.ends_with(char::is_lowercase) {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    format!("{} {words}", if words.starts_with(['a', 'e', 'i', 'o']) { "an" } else { "a" })
}

fn fingerprint(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

pub(crate) fn sql(what: &'static str) -> impl Fn(mysql::Error) -> Error {
    move |source| Error::Sql { what, source }
}

pub(crate) fn database_connection(sessions: &Sessions, branch: &SafeBranch) -> Result<Session, Error> {
    let mut c = sessions.open()?;
    c.use_database(&database_name(branch)).map_err(sql("cannot use the project database"))?;
    Ok(c)
}

pub(crate) fn database_name(branch: &SafeBranch) -> String {
    format!("{DATABASE}/{}", branch.stored())
}

impl Project {
    pub(crate) fn model_connection(&self) -> Result<Session, Error> {
        self.connection_to(&self.current_branch())
    }

    pub(crate) fn connection_to(&self, branch: &SafeBranch) -> Result<Session, Error> {
        if self.branch_is_unclear() {
            return Err(Error::BranchUnclear { path: self.path().to_path_buf() });
        }
        database_connection(&self.sessions, branch)
    }
}

impl VersionReader {
    fn revision_connection(&self, branch: &SafeBranch, commit: &str) -> Result<Session, Error> {
        let refused = || Error::NotAVersion { commit: commit.chars().take(40).collect() };
        if !is_commit(commit) {
            return Err(refused());
        }
        let mut c = self.branch_connection(branch).map_err(|e| match e {
            Error::Sql { source: mysql::Error::MySqlError(_), .. } => refused(),
            other => other,
        })?;
        let base: Option<mysql::Row> = match c.exec_first("SELECT LEFT(CAST(DOLT_MERGE_BASE(?, 'HEAD') AS CHAR), 64)", (commit,)) {
            Ok(base) => base,
            Err(mysql::Error::MySqlError(e)) => {
                log::warn!("the commit {commit} of {} could not be looked up: {e}", self.path().display());
                return Err(refused());
            }
            Err(e) => return Err(sql("cannot look up the version")(e)),
        };
        if base.and_then(|r| r.get_opt::<String, usize>(0)).and_then(Result::ok).as_deref() != Some(commit) {
            return Err(refused());
        }
        c.use_database(&format!("{DATABASE}/{commit}")).map_err(sql("cannot open the version"))?;
        Ok(c)
    }

    fn held_fingerprint(&self, c: &mut mysql::Conn) -> Result<Option<String>, Error> {
        let held: Option<mysql::Row> = c
            .exec_first("SELECT LEFT(CAST(`value` AS CHAR), 64) FROM settings WHERE `key` = ?", (SCHEMA_KEY,))
            .map_err(sql("cannot read the model's fingerprint"))?;
        held.map(|row| {
            row.get_opt::<String, usize>(0)
                .and_then(Result::ok)
                .ok_or_else(|| Error::Damaged { path: self.path().to_path_buf(), why: "the model's fingerprint is not text".into() })
        })
        .transpose()
    }
}

impl Project {
    pub fn prepare_model(&self, schema: &ModelSchema) -> Result<(), Error> {
        let branch = self.current_branch();
        let mut c = self.prepare_on(self.settled(&branch)?, &branch, schema)?;
        at(self.path(), Moment::ToTake);
        let taken = match self.transaction(&mut c, |c| self.see_judged(c, &branch, schema)) {
            Ok(seen) => Some(Taken { prints: seen.prints, newest: seen.head }),
            Err(Error::ChangedOutside) => None,
            Err(e) => return Err(e),
        };
        self.go_by(taken);
        Ok(())
    }

    pub fn open_model(&self, schema: &ModelSchema) -> Result<Work, Error> {
        let branch = self.current_branch();
        let mut c = self.prepare_on(self.settled(&branch)?, &branch, schema)?;
        let (work, taken) = self.take_rows(&mut c, &branch, schema)?;
        self.go_by(Some(taken));
        Ok(work)
    }

    pub fn check_history(&self, branch: &SafeBranch, schema: &ModelSchema) -> Result<judge::Looked, Error> {
        judge::branch(&self.sessions, self.path(), schema, branch)
    }

    pub(crate) fn prepare_on(&self, mut c: Session, branch: &SafeBranch, schema: &ModelSchema) -> Result<Session, Error> {
        let held = self.version_reader().held_fingerprint(&mut c)?;
        match held {
            Some(f) if f != schema.fingerprint => {
                let other = || Error::OtherModel { path: self.path().to_path_buf(), found: f.clone(), expected: schema.fingerprint.clone() };
                if !EARLIER_MODELS.contains(&f.as_str()) {
                    return Err(other());
                }
                let added = match upgrade(&mut c, schema) {
                    Ok(added) => added,
                    Err(Refusal::Shape(why)) => {
                        log::warn!("{} is not upgraded: {why}", self.path().display());
                        return Err(other());
                    }
                    Err(Refusal::Read(why)) => return Err(Error::Damaged { path: self.path().to_path_buf(), why }),
                };
                self.check_history(branch, schema)?;
                for statement in &added {
                    c.query_drop(statement).map_err(sql("cannot add a column to a model table"))?;
                }
                let held = tables_held(&mut c, schema).map_err(|why| Error::Damaged { path: self.path().to_path_buf(), why })?;
                create_own(&mut c, schema)?;
                let used: Vec<&str> =
                    held.iter().filter(|(name, base)| **base && schema.is_model_table(name)).map(|(name, _)| name.as_str()).collect();
                record_in_use(&mut c, &used)?;
                c.exec_drop("UPDATE settings SET `value` = ? WHERE `key` = ?", (&schema.fingerprint, SCHEMA_KEY))
                    .map_err(sql("cannot record the model's fingerprint"))?;
                log::info!("{} upgraded: {} columns added", self.path().display(), added.len());
            }
            Some(_) => _ = self.check_history(branch, schema)?,
            None => {
                let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
                let held = shapes(&mut c, schema).map_err(damaged)?;
                let used: Vec<&str> = held.keys().map(String::as_str).filter(|name| schema.is_model_table(name)).collect();
                if !used.is_empty() && !held.contains_key(held::PARTS) {
                    let found = "without a fingerprint".to_string();
                    return Err(Error::OtherModel { path: self.path().to_path_buf(), found, expected: schema.fingerprint.clone() });
                }
                check_tables(&held, schema).map_err(damaged)?;
                check_unrecorded(&mut c, schema, &held, None).map_err(damaged)?;
                self.check_history(branch, schema)?;
                create_own(&mut c, schema)?;
                record_in_use(&mut c, &used)?;
                c.exec_drop("INSERT INTO settings (`key`, `value`) VALUES (?, ?)", (SCHEMA_KEY, &schema.fingerprint))
                    .map_err(sql("cannot record the model's fingerprint"))?;
            }
        }
        match self.take_away_left(&mut c, schema) {
            Err(e @ Error::Damaged { .. }) => return Err(e),
            Err(e) => log::warn!("{} keeps the tables nothing uses: {e}", self.path().display()),
            Ok(()) => {}
        }
        work::put_keys_back(&mut c, self.path(), schema)?;
        Ok(c)
    }

    pub fn check_branch(&self, branch: &SafeBranch, schema: &ModelSchema) -> Result<Rows, Error> {
        self.take_branch(branch, schema).map(|(work, _)| work.rows)
    }

    pub fn take_branch(&self, branch: &SafeBranch, schema: &ModelSchema) -> Result<(Work, Taken), Error> {
        self.check_branch_settings(branch)?;
        let mut c = self.prepare_on(self.settled(branch)?, branch, schema)?;
        self.take_rows(&mut c, branch, schema)
    }

    pub fn check_branch_settings(&self, branch: &SafeBranch) -> Result<(), Error> {
        crate::checked_settings(&self.sessions, self.path(), branch).map(|_| ())
    }

    pub fn unknown_diagram_kinds(&self, branch: &SafeBranch, known: &[&str]) -> Result<Vec<String>, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let mut c = self.connection_to(branch)?;
        let held: Option<mysql::Row> = c
            .exec_first(
                "SELECT LEFT(CAST(table_type AS CHAR), 32) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = ?",
                (DIAGRAMS,),
            )
            .map_err(sql("cannot look for the diagrams"))?;
        let Some(held) = held else { return Ok(Vec::new()) };
        if held.get_opt::<String, usize>(0).and_then(Result::ok).as_deref() != Some("BASE TABLE") {
            return Err(damaged(format!("{DIAGRAMS} is not a table")));
        }
        let column: Option<(Option<String>, Option<String>)> = c
            .exec_first(
                "SELECT LEFT(CAST(COALESCE(extra, '') AS CHAR), 64), LEFT(CAST(COALESCE(generation_expression, '') AS CHAR), 64) \
                 FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name = ? AND column_name = 'kind'",
                (DIAGRAMS,),
            )
            .map_err(sql("cannot look at the diagrams' kind"))?;
        let blank = |text: Option<String>| text.is_some_and(|t| t.trim().is_empty());
        if column.is_some_and(|(extra, generation)| !(blank(extra) && blank(generation))) {
            return Err(damaged(format!("{DIAGRAMS}.kind is generated, not stored")));
        }
        let most = known.len().saturating_add(MOST_UNKNOWN_KINDS);
        let query = format!(
            "SELECT OCTET_LENGTH(`kind`), CASE WHEN OCTET_LENGTH(`kind`) <= {KIND_LONGEST} THEN CAST(CONVERT(LEFT(`kind`, {}) USING utf8mb4) AS BINARY) END FROM `{DIAGRAMS}` LIMIT {}",
            KIND_READ + 1,
            MAX_TABLE_ROWS + 1
        );
        let unreadable = |e: mysql::Error| damaged(format!("the diagrams' kinds cannot be read: {e}"));
        let rows = c.query_iter(query).map_err(unreadable)?.map(|row| {
            let row = row.map_err(unreadable)?;
            Ok((row.get_opt::<u64, usize>(0).and_then(Result::ok), row.as_ref(1).cloned().unwrap_or(mysql::Value::NULL)))
        });
        let (first, read) = first_kinds(rows, most, MAX_TABLE_ROWS, self.path());
        let mut unknown = Vec::new();
        for kind in first {
            let text = String::from_utf8_lossy(&kind);
            let whole = text.chars().count() <= KIND_READ;
            let shown = crate::chat::cut_bytes(&text, KIND_BYTES).0.to_string();
            let known_kind = whole && known.iter().any(|k| k.as_bytes() == kind);
            if !known_kind && !unknown.contains(&shown) && unknown.len() < MOST_UNKNOWN_KINDS {
                unknown.push(shown);
            }
        }
        unknown.sort();
        if let (Err(e), false) = (&read, unknown.is_empty()) {
            log::warn!("the diagram kinds of {} were read in part: {e}", self.path().display());
        }
        read.or_else(|e| if unknown.is_empty() { Err(e) } else { Ok(()) })?;
        Ok(unknown)
    }

    pub fn write_model(&self, schema: &ModelSchema, rows: &Rows) -> Result<(), Error> {
        self.write_over(&mut self.settled(&self.current_branch())?, schema, rows, false)
    }

    pub(crate) fn write_model_on(&self, c: &mut Session, schema: &ModelSchema, rows: &Rows) -> Result<(), Error> {
        self.write_over(c, schema, rows, true)
    }

    fn write_over(&self, c: &mut Session, schema: &ModelSchema, rows: &Rows, new_branch: bool) -> Result<(), Error> {
        if rows.tables.len() != schema.tables.len() || rows.junctions.len() != schema.lists.len() {
            return Err(Error::Damaged { path: self.path().to_path_buf(), why: "the rows do not match the model's tables".into() });
        }
        let held = schema.rules.held(rows).map_err(|why| Error::Damaged { path: self.path().to_path_buf(), why })?;
        check_reads_back(schema, rows, &held)?;
        let mut made = Vec::new();
        let mut written = self.write_once(c, schema, rows, &held, new_branch);
        if let Ok(Wrote::Lacks(tables)) = written {
            let making = tables.into_iter().try_for_each(|(table, mut definition)| {
                definition.extend(schema.keys_of(table).map(|key| key.to_string()));
                let definition = definition.join(", ");
                c.query_drop(format!("CREATE TABLE `{table}` ({definition})")).map_err(sql("cannot create a model table"))?;
                made.push(table);
                Ok(())
            });
            written = self.heard(c, making).and_then(|()| {
                at(self.path(), Moment::TablesMade);
                self.write_once(c, schema, rows, &held, new_branch)
            });
        }
        let written = match written {
            Err(e) if unheard(&e) => return Err(e),
            written => written,
        };
        let checked = c.query_drop("SET foreign_key_checks = 1").map_err(sql("cannot finish writing the model"));
        let written = match written {
            Ok(Wrote::All) => return checked,
            Ok(Wrote::Lacks(_)) => Err(Error::ChangedOutside),
            Err(e @ Error::Sql { .. }) if !new_branch => self.transaction(c, |c| self.look(c)).and(Err(e)),
            Err(e) => Err(e),
        };
        if let Err(e) = self.take_away_empty(c, &made, None) {
            log::warn!("{} keeps the tables a failed write made: {e}", self.path().display());
        }
        written
    }

    fn write_once(&self, c: &mut Session, schema: &ModelSchema, rows: &Rows, held: &held::Held, new_branch: bool) -> Result<Wrote, Error> {
        self.transaction(c, |c| {
            if !new_branch {
                self.look(c)?;
            }
            at(self.path(), Moment::WriteLooked);
            let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
            let shapes = shapes(c, schema).map_err(damaged)?;
            let recorded = in_use(c, &shapes).map_err(damaged)?;
            check_own(&shapes).map_err(damaged)?;
            check_tables(&shapes, schema).map_err(damaged)?;
            check_unrecorded(c, schema, &shapes, Some(&recorded)).map_err(damaged)?;
            if rows_unnamed(c, schema, shapes.keys(), &recorded)? {
                return Err(Error::ChangedOutside);
            }
            let used = schema.used(rows);
            let lacks = schema.definitions(|table| used.contains(table) && !shapes.contains_key(table));
            if !lacks.is_empty() {
                return Ok(Wrote::Lacks(lacks));
            }
            let new: Vec<&str> = used.iter().copied().filter(|table| !recorded.contains(*table)).collect();
            let unused: Vec<&str> = shapes.keys().map(String::as_str).filter(|t| schema.is_model_table(t) && !used.contains(t)).collect();
            let since = if unused.is_empty() { BTreeSet::new() } else { made_since_the_last_version(c, self.path())? };
            let going: Vec<&str> = unused.into_iter().filter(|table| since.contains(*table)).collect();
            c.query_drop("SET foreign_key_checks = 0").map_err(sql("cannot start writing the model"))?;
            if recorded.is_empty() {
                c.exec_drop(
                    "INSERT INTO settings (`key`, `value`) VALUES (?, ?) ON DUPLICATE KEY UPDATE `value` = `value`",
                    (SCHEMA_KEY, &schema.fingerprint),
                )
                .map_err(sql("cannot record the model's fingerprint"))?;
            }
            let filled = recorded.iter().map(String::as_str).filter(|table| shapes.contains_key(*table)).collect();
            self.write_rows(c, schema, rows, held, &filled, (&new, &going))?;
            let then = if !new_branch { Some(Taken { prints: prints(c)?, ..self.taken()? }) } else { None };
            at(self.path(), Moment::RowsWritten);
            let last = if going.is_empty() { "COMMIT".to_string() } else { format!("DROP TABLE `{}`", going.join("`, `")) };
            self.finish(c, &last, then).map_err(sql("cannot finish writing the model"))?;
            Ok(Wrote::All)
        })
    }

    fn take_away_empty(&self, c: &mut Session, tables: &[impl AsRef<str>], then: Option<Taken>) -> Result<(), Error> {
        if tables.is_empty() {
            return Ok(());
        }
        self.transaction(c, |c| {
            let unread = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
            let there = tables_held_by(c, &|_| false).map_err(unread)?;
            let named = if there.contains_key(IN_USE) { named_in_use(c).map_err(unread)? } else { BTreeSet::new() };
            let mut empty = Vec::new();
            for table in tables.iter().map(AsRef::as_ref).filter(|table| there.contains_key(*table) && !named.contains(*table)) {
                if !holds_rows(c, table)? {
                    empty.push(quoted(table));
                }
            }
            if empty.is_empty() {
                return Ok(());
            }
            self.finish(c, &format!("DROP TABLE {}", empty.join(", ")), then).map_err(sql("cannot take away an unused model table"))
        })
    }

    fn take_away_left(&self, c: &mut mysql::Conn, schema: &ModelSchema) -> Result<(), Error> {
        let made = made_since_the_last_version(c, self.path())?;
        let made: Vec<&str> = made.iter().map(String::as_str).filter(|table| schema.is_model_table(table)).collect();
        if made.is_empty() {
            return Ok(());
        }
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let shapes = shapes(c, schema).map_err(damaged)?;
        check_tables(&shapes, schema).map_err(damaged)?;
        let recorded = in_use(c, &shapes).map_err(damaged)?;
        check_unrecorded(c, schema, &shapes, Some(&recorded)).map_err(damaged)?;
        for table in made.into_iter().filter(|table| shapes.contains_key(*table) && !recorded.contains(*table)) {
            c.query_drop(format!("DROP TABLE IF EXISTS `{table}`")).map_err(sql("cannot take away an unused model table"))?;
            log::info!("{} no longer holds the table {table}, which no version has and nothing uses", self.path().display());
        }
        Ok(())
    }

    fn write_rows(
        &self,
        tx: &mut mysql::Conn,
        schema: &ModelSchema,
        rows: &Rows,
        held: &held::Held,
        filled: &BTreeSet<&str>,
        (new, going): (&[&str], &[&str]),
    ) -> Result<(), Error> {
        let of = |table, columns, key| Target { path: self.path(), table, columns, key };
        record_in_use(tx, new)?;
        forget_in_use(tx, going)?;
        of(held::PARTS, held::PART_COLUMNS.to_vec(), RowKey::Id(0)).bring(tx, &held.parts, false)?;
        for (t, table_rows) in schema.tables.iter().zip(&rows.tables) {
            let id = t.columns.iter().position(|col| col.prop.is_none()).unwrap_or_default();
            let table = of(t.name, t.columns.iter().map(|col| (col.name, col.sql)).collect(), RowKey::Id(id));
            table.bring(tx, table_rows, !filled.contains(t.name))?;
        }
        for (list, list_rows) in schema.lists.iter().zip(&rows.junctions) {
            let Some(name) = list.table() else { continue };
            let (table, empty) = (of(name, list.columns(), RowKey::Two), !filled.contains(name));
            if list.kept == Kept::Set {
                let list_rows: Vec<[Cell; 2]> = list_rows.iter().map(|(owner, _, value)| [Cell::Id(*owner), value.clone()]).collect();
                table.bring(tx, &list_rows, empty)?;
            } else {
                let row = |(owner, at, value): &(Uuid, u32, Cell)| [Cell::Id(*owner), Cell::Int(i64::from(*at)), value.clone()];
                table.bring(tx, &list_rows.iter().map(row).collect::<Vec<_>>(), empty)?;
            }
        }
        of(held::CLAIMS, held::CLAIM_COLUMNS.to_vec(), RowKey::Id(0)).bring(tx, &held.claims, false)?;
        of(held::ORDER, held::ORDER_COLUMNS.to_vec(), RowKey::Two).bring(tx, &held.order, false)?;
        let anchors: Vec<_> = held.anchors.iter().map(|row| row.map(Cell::Id)).collect();
        of(held::ANCHORS, held::ANCHOR_COLUMNS.to_vec(), RowKey::Id(0)).bring(tx, &anchors, false)?;
        let rests: Vec<_> = held.rests.iter().map(|row| row.map(Cell::Id)).collect();
        of(held::RESTS, held::REST_COLUMNS.to_vec(), RowKey::Id(0)).bring(tx, &rests, false)?;
        work::mark(tx, self.path(), going)
    }

    pub fn read_model(&self, schema: &ModelSchema) -> Result<Rows, Error> {
        let branch = self.current_branch();
        self.version_reader().read_rows(&mut *self.connection_to(&branch)?, &mut *self.connection_to(&branch)?, schema, None)
    }

    pub fn read_model_at(&self, schema: &ModelSchema, commit: &str) -> Result<Rows, Error> {
        self.version_reader().read_model_at(schema, commit)
    }
}

impl VersionReader {
    pub fn read_model_at(&self, schema: &ModelSchema, commit: &str) -> Result<Rows, Error> {
        self.read_model_on(schema, &self.current_branch(), commit)
    }

    pub fn read_model_on(&self, schema: &ModelSchema, branch: &SafeBranch, commit: &str) -> Result<Rows, Error> {
        let mut c = self.revision_connection(branch, commit)?;
        let refused = |why: String| Error::VersionShape { commit: commit.to_string(), why };
        let earlier = match self.held_fingerprint(&mut c)? {
            Some(held) if held == schema.fingerprint => None,
            Some(held) if EARLIER_MODELS.contains(&held.as_str()) => Some(commit),
            Some(held) => return Err(refused(format!("its model tables are {held:?} where this Archforge has {:?}", schema.fingerprint))),
            None => return Err(refused("it records no fingerprint of its model tables".into())),
        };
        judge::version(&self.sessions, self.path(), schema, branch, commit)?;
        self.read_rows(&mut c, &mut *self.revision_connection(branch, commit)?, schema, earlier)
    }

    pub(crate) fn read_rows(
        &self,
        c: &mut mysql::Conn,
        beside: &mut mysql::Conn,
        schema: &ModelSchema,
        earlier: Option<&str>,
    ) -> Result<Rows, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let refused = |why: String| match earlier {
            Some(commit) => Error::VersionShape { commit: commit.to_string(), why },
            None => damaged(why),
        };
        let shapes = shapes(c, schema).map_err(damaged)?;
        if earlier.is_some() {
            foreign_table(&shapes).map_err(refused)?;
        }
        check_own(&shapes).map_err(refused)?;
        let recorded = if earlier.is_some() && !shapes.contains_key(IN_USE) {
            std::collections::BTreeSet::new()
        } else {
            in_use(c, &shapes).map_err(refused)?
        };
        for name in recorded {
            if !schema.is_model_table(&name) {
                return Err(refused(format!("the model uses the table {name:?}, which this Archforge does not know")));
            }
            if !shapes.contains_key(&name) {
                return Err(damaged(format!("the table {name:?}, which the model uses, is missing")));
            }
        }
        let budget = Budget::new();
        std::thread::scope(|scope| {
            let order = std::thread::Builder::new().name("archforge-read".into());
            let order = order.spawn_scoped(scope, || self.read_order(beside, schema, &budget));
            let order = order.map_err(|e| Error::io("no thread could read the places of", self.path(), e))?;
            let mut rows = self.read_elements(c, schema, &shapes, earlier, &budget)?;
            let (placed, marks, (anchors, rests)) = order.join().map_err(|_| damaged("the reading of the places ended early".into()))??;
            for ((list, placed), out) in schema.lists.iter().zip(placed).zip(&mut rows.junctions) {
                let mut ranks = Vec::new();
                if list.kept == Kept::Places {
                    for (owner, rank, part) in placed {
                        out.push((owner, next_in(out, owner), Cell::Id(part)));
                        ranks.push(rank);
                    }
                }
                rows.order.ranks.push(ranks);
            }
            (rows.order.marks, rows.order.tree) = marks;
            let model = held::Model::new(&schema.rules, &rows);
            if let Some(gone) = model.gone(&schema.rules) {
                log::warn!("{} is refused: {gone}", self.path().display());
                return Err(Error::Dangling { kind: schema.kind_in(gone.table).to_string() });
            }
            schema.rules.check_rests(&model, &anchors, &rests).map_err(damaged)?;
            Ok(rows)
        })
    }

    fn read_elements(
        &self,
        c: &mut mysql::Conn,
        schema: &ModelSchema,
        shapes: &BTreeMap<String, Shape>,
        earlier: Option<&str>,
        budget: &Budget,
    ) -> Result<Rows, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let refused = |why: String| match earlier {
            Some(commit) => Error::VersionShape { commit: commit.to_string(), why },
            None => damaged(why),
        };
        let mut rows = Rows::default();
        for t in &schema.tables {
            let held = if earlier.is_some() {
                earlier_columns(schema, shapes, t).map_err(refused)?
            } else {
                let expected: Vec<(&str, &str)> = t.columns.iter().map(|col| (col.name, col.sql)).collect();
                check_shape(shapes, t.name, &expected).map_err(damaged)?.then_some(t.columns.len())
            };
            let Some(held) = held else {
                rows.tables.push(Vec::new());
                continue;
            };
            let names: Vec<String> = t.columns.iter().take(held).map(|col| format!("`{}`", col.name)).collect();
            let mut filled = Vec::new();
            for col in t.columns.iter().skip(held) {
                let v = schema.fill(t.name, col.name).map_or(mysql::Value::NULL, |fill| mysql::Value::Bytes(fill.as_bytes().to_vec()));
                filled.push(from_sql(&v, col.sql).map_err(|why| damaged(format!("{}.{}: {why}", t.name, col.name)))?);
            }
            let mut out = Vec::new();
            let read = c
                .query_iter(format!("SELECT {} FROM `{}` LIMIT {}", names.join(", "), t.name, MAX_TABLE_ROWS + 1))
                .map_err(|e| damaged(format!("the table {} cannot be read: {e}", t.name)))?;
            for row in read {
                let row = row.map_err(|e| damaged(format!("the table {} cannot be read: {e}", t.name)))?;
                within_rows(t.name, out.len())?;
                let mut cells = Vec::with_capacity(t.columns.len());
                for (i, col) in t.columns.iter().take(held).enumerate() {
                    let v = row.as_ref(i).cloned().unwrap_or(mysql::Value::NULL);
                    cells.push(from_sql(&v, col.sql).map_err(|why| damaged(format!("{}.{}: {why}", t.name, col.name)))?);
                }
                cells.extend_from_slice(&filled);
                budget.row(&cells)?;
                out.push(cells);
            }
            rows.tables.push(out);
        }
        for list in &schema.lists {
            let there = list.kept != Kept::Places && check_shape(shapes, list.junction.name, &list.columns()).map_err(refused)?;
            rows.junctions.push(if there { self.read_list(c, list, budget)? } else { Vec::new() });
        }
        Ok(rows)
    }

    fn read_order(&self, c: &mut mysql::Conn, schema: &ModelSchema, budget: &Budget) -> Result<(Vec<Vec<Placed>>, Marks, Rests), Error> {
        let placed = self.read_places(c, schema, budget)?;
        let marks = self.read_marks(c, schema, budget)?;
        let anchors = self.read_ids(c, held::ANCHORS, held::ANCHOR_COLUMNS, budget)?;
        let rests = self.read_ids(c, held::RESTS, held::REST_COLUMNS, budget)?;
        Ok((placed, marks, (anchors, rests)))
    }

    fn read_ids<const N: usize>(
        &self,
        c: &mut mysql::Conn,
        table: &str,
        columns: [(&str, &str); N],
        budget: &Budget,
    ) -> Result<BTreeSet<[Uuid; N]>, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let unreadable = |e: mysql::Error| damaged(format!("the table {table} cannot be read: {e}"));
        let mut out = BTreeSet::new();
        let query = format!("SELECT {} FROM `{table}` LIMIT {}", columns.map(|(name, _)| format!("`{name}`")).join(", "), MAX_TABLE_ROWS + 1);
        for (held, row) in c.query_iter(query).map_err(unreadable)?.enumerate() {
            let row = row.map_err(unreadable)?;
            within_rows(table, held)?;
            budget.cells(N)?;
            let mut ids = [Uuid([0; 16]); N];
            for (at, id) in ids.iter_mut().enumerate() {
                let read = from_sql(row.as_ref(at).unwrap_or(&mysql::Value::NULL), "BINARY(16)");
                let Ok(Cell::Id(read)) = read else { return Err(damaged(format!("a row of {table} does not read"))) };
                *id = read;
            }
            out.insert(ids);
        }
        Ok(out)
    }

    fn read_places(&self, c: &mut mysql::Conn, schema: &ModelSchema, budget: &Budget) -> Result<Vec<Vec<Placed>>, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let unreadable = |e: mysql::Error| damaged(format!("the table {} cannot be read: {e}", held::PARTS));
        let mut out: Vec<Vec<Placed>> = schema.lists.iter().map(|_| Vec::new()).collect();
        let lists = schema.lists.iter().enumerate().filter(|(_, list)| list.kept == Kept::Places);
        let lists: HashMap<&[u8], usize> = lists.map(|(at, list)| (list.junction.name.as_bytes(), at)).collect();
        let query = format!("SELECT `id`, `place` FROM `{}` WHERE `place` IS NOT NULL LIMIT {}", held::PARTS, MAX_TABLE_ROWS + 1);
        for (held, row) in c.query_iter(query).map_err(unreadable)?.enumerate() {
            let row = row.map_err(unreadable)?;
            within_rows(held::PARTS, held)?;
            let (Some(id), Some(place)) = (row.as_ref(0), row.as_ref(1)) else { continue };
            let Ok(Cell::Id(part)) = from_sql(id, "BINARY(16)") else { return Err(damaged(format!("{} has a row without its id", held::PARTS))) };
            let read = if let mysql::Value::Bytes(bytes) = place { held::read_place(bytes) } else { None };
            let (owner, list, rank) = read.ok_or_else(|| damaged(format!("the place of {part} does not read")))?;
            budget.place(&rank)?;
            let list = lists.get(list).and_then(|at| out.get_mut(*at));
            let list = list.ok_or_else(|| damaged(format!("{part} is in a list this Archforge does not know")))?;
            list.push((owner, rank, part));
        }
        for placed in &mut out {
            placed.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| before((&a.1, a.2), (&b.1, b.2))));
        }
        Ok(out)
    }

    fn read_list(&self, c: &mut mysql::Conn, list: &List, budget: &Budget) -> Result<Vec<(Uuid, u32, Cell)>, Error> {
        let name = list.junction.name;
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let unreadable = |e: mysql::Error| damaged(format!("the table {name} cannot be read: {e}"));
        let names: Vec<String> = list.columns().iter().map(|(name, _)| format!("`{name}`")).collect();
        let mut out = Vec::new();
        for row in c.query_iter(format!("SELECT {} FROM `{name}` LIMIT {}", names.join(", "), MAX_TABLE_ROWS + 1)).map_err(unreadable)? {
            let row = row.map_err(unreadable)?;
            within_rows(name, out.len())?;
            let get = |i: usize| row.as_ref(i).unwrap_or(&mysql::Value::NULL);
            let Ok(Cell::Id(owner)) = from_sql(get(0), "BINARY(16)") else { return Err(damaged(format!("{name} has a row without its owner"))) };
            let value = from_sql(get(names.len() - 1), list.value).map_err(|why| damaged(format!("{name}: {why}")))?;
            budget.entry(names.len() - 1, &value)?;
            let at = match from_sql(get(1), "INT NOT NULL") {
                _ if list.kept == Kept::Set => Some(0),
                Ok(Cell::Int(i)) => u32::try_from(i).ok(),
                _ => None,
            };
            out.push((owner, at.ok_or_else(|| damaged(format!("{name} has a position that is not a number in range")))?, value));
        }
        if list.kept == Kept::Set {
            let id = |cell: &Cell| if let Cell::Id(id) = cell { Some(*id) } else { None };
            out.sort_unstable_by_key(|(owner, _, value)| (*owner, id(value)));
            let mut last = None;
            for (owner, at, _) in &mut out {
                *at = last.filter(|(of, _)| of == owner).map_or(0, |(_, at)| at + 1);
                last = Some((*owner, *at));
            }
        }
        Ok(out)
    }

    fn read_marks(&self, c: &mut mysql::Conn, schema: &ModelSchema, budget: &Budget) -> Result<Marks, Error> {
        let damaged = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
        let unreadable = |e: mysql::Error| damaged(format!("the table {} cannot be read: {e}", held::ORDER));
        let lists: HashMap<&[u8], usize> = schema.lists.iter().enumerate().map(|(at, list)| (list.junction.name.as_bytes(), at)).collect();
        let (mut marked, mut tree) = (schema.lists.iter().map(|_| Vec::new()).collect::<Vec<_>>(), None);
        let query = format!("SELECT `owner`, `list`, `mark` FROM `{}` LIMIT {}", held::ORDER, MAX_READ_CELLS / 3 + 1);
        for row in c.query_iter(query).map_err(unreadable)? {
            let row = row.map_err(unreadable)?;
            let get = |i: usize| row.as_ref(i).unwrap_or(&mysql::Value::NULL);
            budget.cells(MARK_CELLS)?;
            let (Ok(Cell::Id(owner)), mysql::Value::Bytes(list), Ok(Cell::Id(mark))) =
                (from_sql(get(0), "BINARY(16)"), get(1), from_sql(get(2), "BINARY(16)"))
            else {
                return Err(damaged(format!("a row of {} does not read", held::ORDER)));
            };
            let mark = Mark(mark.0);
            if list.is_empty() {
                if tree.replace(mark).is_some() {
                    return Err(damaged("who owns whom is marked twice".into()));
                }
                continue;
            }
            let marks = lists.get(list.as_slice()).and_then(|at| marked.get_mut(*at));
            marks.ok_or_else(|| damaged(format!("{} names a list this Archforge does not know", held::ORDER)))?.push((owner, mark));
        }
        marked.iter_mut().for_each(|marks| marks.sort_unstable());
        Ok((marked, tree))
    }
}

type Placed = (Uuid, Rank, Uuid);

type Marks = (Vec<Vec<(Uuid, Mark)>>, Option<Mark>);

type Rests = (BTreeSet<held::Anchor>, BTreeSet<held::Rested>);

fn next_in(rows: &[(Uuid, u32, Cell)], owner: Uuid) -> u32 {
    rows.last().filter(|(of, ..)| *of == owner).map_or(0, |(_, at, _)| at.saturating_add(1))
}

impl Project {
    pub fn has_unsaved(&self) -> Result<bool, Error> {
        let mut c = self.model_connection()?;
        Ok(!unsaved_tables(&mut c, self.path())?.is_empty())
    }

    pub fn commit(&self, message: &str) -> Result<bool, Error> {
        self.save_version(message, &Author::person("")).map(|saved| matches!(saved, Saved::Version { .. })).map_err(|failure| failure.error)
    }

    pub fn save_version(&self, message: &str, author: &Author) -> Result<Saved, SaveFailure> {
        self.save_with(|c| author.commit_as(|line| version_answered(c.exec_first("CALL DOLT_COMMIT('-m', ?, '--author', ?)", (message, line))?)))
    }

    pub fn newest_commit_author(&self) -> Result<(String, String), Error> {
        let mut c = self.model_connection()?;
        let row: Option<mysql::Row> =
            c.query_first("SELECT committer, email FROM dolt_log LIMIT 1").map_err(sql("cannot read the project's history"))?;
        let text = |i: usize| row.as_ref().and_then(|r| r.get_opt::<String, usize>(i)).and_then(Result::ok);
        text(0).zip(text(1)).ok_or_else(|| Error::Damaged { path: self.path().to_path_buf(), why: "its newest commit has no author".into() })
    }

    pub fn save_with(&self, commit: impl FnOnce(&mut mysql::Conn) -> Result<String, mysql::Error>) -> Result<Saved, SaveFailure> {
        self.save_with_steps(stage, commit)
    }

    pub fn save_with_steps(
        &self,
        staging: impl FnOnce(&mut mysql::Conn, &[String]) -> Result<(), mysql::Error>,
        commit: impl FnOnce(&mut mysql::Conn) -> Result<String, mysql::Error>,
    ) -> Result<Saved, SaveFailure> {
        let branch = self.current_branch();
        let mut before = None;
        let made = self.settled(&branch).and_then(|mut c| {
            self.transaction(&mut c, |c| {
                self.look(c)?;
                at(self.path(), Moment::SaveLooked);
                unstage(c).map_err(sql("cannot prepare the save"))?;
                c.query_drop("START TRANSACTION").map_err(sql("cannot prepare the save"))?;
                let seen = self.look(c)?;
                at(self.path(), Moment::SaveUnstaged);
                let tables = unsaved_tables(c, self.path())?;
                at(self.path(), Moment::SaveListed);
                if tables.is_empty() {
                    c.query_drop("COMMIT").map_err(sql("cannot prepare the save"))?;
                    return Ok(None);
                }
                staging(c, &tables).map_err(sql("cannot prepare the save"))?;
                at(self.path(), Moment::SaveStaged);
                let work = seen.prints.clone();
                before = Some(seen);
                let hash = commit(c).map_err(sql("cannot save the project"))?;
                at(self.path(), Moment::VersionMade);
                Ok(Some((hash, work)))
            })
        });
        match (made, before) {
            (Ok(Some((hash, work))), _) => self.version_made(&branch, hash, &work),
            (Ok(None), _) => {
                self.changes_saved();
                Ok(Saved::NothingNew)
            }
            (Err(error), Some(before)) => Err(self.version_not_made(&branch, before, error)),
            (Err(error), None) => Err(SaveFailure { error, version: AfterFailure::NoVersion }),
        }
    }

    fn version_made(&self, branch: &SafeBranch, hash: String, work: &Prints) -> Result<Saved, SaveFailure> {
        match self.prints_of(&hash) {
            Ok(held) if held == *work => {
                self.saved_as(branch, &hash);
                Ok(Saved::Version { hash })
            }
            Ok(_) | Err(Error::ChangedOutside) => Err(SaveFailure { error: Error::ChangedOutside, version: AfterFailure::Version(hash) }),
            Err(error) => Err(SaveFailure { error, version: AfterFailure::CannotTell }),
        }
    }

    fn version_not_made(&self, branch: &SafeBranch, before: Seen, error: Error) -> SaveFailure {
        let lost = unheard(&error);
        let looked = self.settled(branch).and_then(|mut c| {
            self.transaction(&mut c, |c| {
                let seen = see(c)?;
                Ok((seen, !unsaved_tables(c, self.path())?.is_empty()))
            })
        });
        let (found, error) = match looked {
            Ok((seen, unsaved)) => {
                let own = !seen.merging && seen.prints == before.prints;
                (Some(After { head: seen.head, own, unsaved }), if own { error } else { Error::ChangedOutside })
            }
            Err(Error::ChangedOutside) => (None, Error::ChangedOutside),
            Err(_) => (None, error),
        };
        let version = after_failed_commit(&before.head, found, lost);
        if let AfterFailure::Version(hash) = &version {
            self.saved_as(branch, hash);
        }
        SaveFailure { error, version }
    }

    fn saved_as(&self, branch: &SafeBranch, hash: &str) {
        self.changes_saved();
        if self.current_branch() == *branch {
            self.proven(hash);
        }
    }

    pub fn newest_commit_messages(&self, limit: u32) -> Result<Vec<String>, Error> {
        let mut c = self.model_connection()?;
        let query = format!("SELECT message FROM dolt_log LIMIT {limit}");
        let rows: Vec<mysql::Row> = c.query(query).map_err(sql("cannot read the project's history"))?;
        rows.iter()
            .map(|r| match r.as_ref(0) {
                Some(mysql::Value::Bytes(b)) => std::str::from_utf8(b).ok().map(str::to_string),
                _ => None,
            })
            .map(|m| {
                m.ok_or_else(|| Error::Damaged { path: self.path().to_path_buf(), why: "a commit in its history has no readable message".into() })
            })
            .collect()
    }

    pub fn discard(&self, now: &str) -> Result<(), Error> {
        let branch = self.current_branch();
        let mut c = self.settled(&branch)?;
        self.transaction(&mut c, |c| self.look(c))?;
        self.keep_chats(&mut c)?;
        at(self.path(), Moment::ChatsKept);
        let (made, saved) = self.transaction(&mut c, |c| {
            let newest = self.look(c)?.head;
            let made: Vec<String> = made_since_the_last_version(c, self.path())?.into_iter().collect();
            let unread = |why: String| Error::Damaged { path: self.path().to_path_buf(), why };
            let recorded = tables_held_by(c, &|_| false).map_err(unread)?.contains_key(IN_USE);
            let named = if recorded { named_in_use(c).map_err(unread)? } else { BTreeSet::new() };
            c.query_drop("SET foreign_key_checks = 0").map_err(sql("cannot put the project back to its last save"))?;
            for table in made.iter().filter(|table| named.contains(*table) || OWN.contains(&table.as_str())) {
                c.query_drop(format!("DELETE FROM {}", quoted(table))).map_err(sql("cannot put the project back to its last save"))?;
            }
            let saved = Taken { prints: self.prints_of(&newest)?, newest };
            let then = if saved.prints.is_none() { Taken { prints: prints(c)?, ..saved.clone() } } else { saved.clone() };
            at(self.path(), Moment::BackLooked);
            self.finish(c, "CALL DOLT_RESET('--hard')", Some(then)).map_err(sql("cannot put the project back to its last save"))?;
            Ok((made, saved))
        })?;
        drop(c);
        at(self.path(), Moment::WentBack);
        if let Err(e) = self.settled(&branch).and_then(|mut c| self.take_away_empty(&mut c, &made, Some(saved))) {
            log::warn!("{} keeps the empty tables made since its last save: {e}", self.path().display());
        }
        match self.settled(&branch) {
            Ok(mut c) => self.chats_after_discard(&mut c, now),
            Err(e) => log::warn!("the conversations of {} are not put back with the model: {e}", self.path().display()),
        }
        Ok(())
    }
}

const MAX_STATUS: usize = 2 * MAX_TABLES + 2;

pub(crate) fn changed_tables(c: &mut impl Queryable, path: &std::path::Path) -> Result<BTreeSet<String>, Error> {
    listed_tables(c, path, "").map(|(names, _)| names)
}

fn made_since_the_last_version(c: &mut impl Queryable, path: &std::path::Path) -> Result<BTreeSet<String>, Error> {
    listed_tables(c, path, "WHERE status = 'new table'").map(|(names, _)| names)
}

fn listed_tables(c: &mut impl Queryable, path: &std::path::Path, wanted: &str) -> Result<(BTreeSet<String>, bool), Error> {
    let rows: Vec<mysql::Row> = c
        .query(format!("SELECT LEFT(CAST(table_name AS CHAR), 160), staged FROM dolt_status {wanted} LIMIT {}", MAX_STATUS + 1))
        .map_err(sql("cannot read the project's status"))?;
    if rows.len() > MAX_STATUS {
        return Err(Error::Damaged { path: path.to_path_buf(), why: format!("its status lists more than {MAX_STATUS} tables") });
    }
    let mut names = BTreeSet::new();
    let mut staged = false;
    for row in &rows {
        let Some(name) = row.get_opt::<String, usize>(0).and_then(Result::ok) else {
            return Err(Error::Damaged { path: path.to_path_buf(), why: "its status names a table that does not read".into() });
        };
        staged |= !matches!(row.get_opt::<i64, usize>(1), Some(Ok(0)));
        match name.split_once(" -> ") {
            Some((from, to)) => {
                names.insert(from.to_string());
                names.insert(to.to_string());
            }
            None => {
                names.insert(name);
            }
        }
    }
    Ok((names, staged))
}

pub(crate) fn unsaved_tables(c: &mut impl Queryable, path: &std::path::Path) -> Result<Vec<String>, Error> {
    let (listed, staged) = listed_tables(c, path, "")?;
    let changed = if staged { changed_since_the_last_version(c, path)? } else { listed };
    Ok(changed.into_iter().filter(|name| !is_chat_table(name)).collect())
}

fn changed_since_the_last_version(c: &mut impl Queryable, path: &std::path::Path) -> Result<BTreeSet<String>, Error> {
    let rows: Vec<mysql::Row> = c
        .query(format!(
            "SELECT LEFT(CAST(from_table_name AS CHAR), 64), LEFT(CAST(to_table_name AS CHAR), 64) FROM dolt_diff_summary('HEAD', 'WORKING') LIMIT {}",
            MAX_STATUS + 1
        ))
        .map_err(sql("cannot read the project's changes"))?;
    if rows.len() > MAX_STATUS {
        return Err(Error::Damaged { path: path.to_path_buf(), why: format!("its changes name more than {MAX_STATUS} tables") });
    }
    let mut names = BTreeSet::new();
    for row in &rows {
        for at in 0..2 {
            let Some(name) = row.get_opt::<Option<String>, usize>(at).and_then(Result::ok) else {
                return Err(Error::Damaged { path: path.to_path_buf(), why: "its changes name a table that does not read".into() });
            };
            names.extend(name.filter(|name| !name.is_empty()));
        }
    }
    Ok(names)
}

pub(crate) fn unstage(c: &mut impl Queryable) -> Result<(), mysql::Error> {
    c.query_drop("CALL DOLT_RESET()")
}

pub(crate) fn stage(c: &mut impl Queryable, tables: &[String]) -> Result<(), mysql::Error> {
    for chunk in tables.chunks(BATCH) {
        c.exec_drop(format!("CALL DOLT_ADD({})", vec!["?"; chunk.len()].join(", ")), chunk.to_vec())?;
    }
    Ok(())
}

fn most_bytes() -> usize {
    #[cfg(test)]
    if let Some(fewer) = tests::MOST_BYTES.get() {
        return fewer;
    }
    MAX_READ_BYTES
}

fn within_rows(table: &str, held: usize) -> Result<(), Error> {
    if held >= MAX_TABLE_ROWS {
        return Err(Error::ModelTooLarge { why: format!("the table {table} has more than {MAX_TABLE_ROWS} rows") });
    }
    Ok(())
}

type KindRow = Result<(Option<u64>, mysql::Value), Error>;

fn first_kinds(rows: impl Iterator<Item = KindRow>, most: usize, max_rows: usize, path: &std::path::Path) -> (BTreeSet<Vec<u8>>, Result<(), Error>) {
    let (mut kinds, mut read) = (BTreeSet::new(), Ok(()));
    for (held, row) in rows.enumerate() {
        let damaged = |why: String| Err(Error::Damaged { path: path.to_path_buf(), why });
        let kind = match row {
            Err(e) => return (kinds, Err(e)),
            _ if held >= max_rows => return (kinds, Err(Error::ModelTooLarge { why: format!("{DIAGRAMS} has over {max_rows} rows") })),
            Ok((Some(length), _)) if length > KIND_LONGEST => damaged(format!("a diagram's kind is longer than {KIND_LONGEST} bytes")),
            Ok((_, mysql::Value::Bytes(bytes))) => Ok(bytes),
            Ok((_, mysql::Value::NULL)) => Ok(Vec::new()),
            Ok(_) => damaged("a diagram's kind is not text".into()),
        };
        match kind {
            Ok(kind) => _ = kinds.insert(kind),
            Err(e) => read = read.and(Err(e)),
        }
        if kinds.len() > most {
            kinds.pop_last();
        }
    }
    (kinds, read)
}

const MARK_CELLS: usize = 3;

fn check_reads_back(schema: &ModelSchema, rows: &Rows, held: &held::Held) -> Result<(), Error> {
    taken(schema, rows, held).map(|_| ())
}

fn taken(schema: &ModelSchema, rows: &Rows, held: &held::Held) -> Result<Budget, Error> {
    let budget = Budget::new();
    for (t, table_rows) in schema.tables.iter().zip(&rows.tables) {
        within_rows(t.name, table_rows.len().saturating_sub(1))?;
        table_rows.iter().try_for_each(|row| budget.row(row))?;
    }
    let mut placed = 0;
    for (at, (list, list_rows)) in schema.lists.iter().zip(&rows.junctions).enumerate() {
        if list.kept == Kept::Places {
            placed += list_rows.len();
            schema.rules.ranks(rows, at).try_for_each(|rank| budget.place(&rank))?;
            continue;
        }
        within_rows(list.junction.name, list_rows.len().saturating_sub(1))?;
        let beside = list.columns().len().saturating_sub(1);
        list_rows.iter().try_for_each(|(_, _, value)| budget.entry(beside, value))?;
    }
    within_rows(held::PARTS, placed.saturating_sub(1))?;
    let marks = rows.order.marks.iter().map(Vec::len).sum::<usize>() + usize::from(rows.order.tree.is_some());
    budget.cells(marks.saturating_mul(MARK_CELLS))?;
    for (table, rows, cells) in
        [(held::ANCHORS, held.anchors.len(), held::ANCHOR_COLUMNS.len()), (held::RESTS, held.rests.len(), held::REST_COLUMNS.len())]
    {
        within_rows(table, rows.saturating_sub(1))?;
        budget.cells(rows.saturating_mul(cells))?;
    }
    Ok(budget)
}

struct Budget {
    cells: AtomicUsize,
    bytes: AtomicUsize,
    most: usize,
}

impl Budget {
    fn new() -> Budget {
        Budget { cells: AtomicUsize::new(0), bytes: AtomicUsize::new(0), most: most_bytes() }
    }

    fn row(&self, cells: &[Cell]) -> Result<(), Error> {
        self.take(cells.len(), std::mem::size_of::<Vec<Cell>>() + cells.iter().map(bytes_of).sum::<usize>())
    }

    fn entry(&self, beside: usize, value: &Cell) -> Result<(), Error> {
        self.take(beside + 1, beside * std::mem::size_of::<Cell>() + bytes_of(value))
    }

    fn place(&self, rank: &Rank) -> Result<(), Error> {
        self.take(2, 2 * std::mem::size_of::<Cell>() + rank.bytes().len())
    }

    fn cells(&self, n: usize) -> Result<(), Error> {
        self.take(n, n * std::mem::size_of::<Cell>())
    }

    fn take(&self, cells: usize, bytes: usize) -> Result<(), Error> {
        let cells = self.cells.fetch_add(cells, Ordering::Relaxed) + cells;
        let bytes = self.bytes.fetch_add(bytes, Ordering::Relaxed) + bytes;
        if cells > MAX_READ_CELLS || bytes > self.most {
            return Err(Error::ModelTooLarge { why: format!("more than {MAX_READ_CELLS} values or {} MB", MAX_READ_BYTES >> 20) });
        }
        Ok(())
    }
}

fn bytes_of(cell: &Cell) -> usize {
    std::mem::size_of::<Cell>() + if let Cell::Text(text) = cell { text.len() + 16 } else { 0 }
}

fn upgrade(c: &mut mysql::Conn, schema: &ModelSchema) -> Result<Vec<String>, Refusal> {
    let shapes = shapes(c, schema).map_err(Refusal::Read)?;
    foreign_table(&shapes).map_err(Refusal::Shape)?;
    let mut added = Vec::new();
    for t in &schema.tables {
        let Some(held) = earlier_columns(schema, &shapes, t).map_err(Refusal::Shape)? else { continue };
        for col in t.columns.iter().skip(held) {
            let fill = schema.fill(t.name, col.name).map(|fill| format!(" DEFAULT {fill}")).unwrap_or_default();
            let reference = schema.references.contains(&(t.name, col.name)).then(|| format!(", ADD {}", held::reference(t.name, col.name)));
            added.push(format!("ALTER TABLE `{}` ADD COLUMN `{}` {}{fill}{}", t.name, col.name, col.sql, reference.unwrap_or_default()));
        }
    }
    for (name, list) in schema.lists.iter().filter_map(|list| Some((list.table()?, list))) {
        check_shape(&shapes, name, &list.columns()).map_err(Refusal::Shape)?;
    }
    check_own(&shapes).map_err(Refusal::Shape)?;
    Ok(added)
}

fn foreign_table(shapes: &BTreeMap<String, Shape>) -> Result<(), String> {
    match shapes.iter().find(|(_, shape)| matches!(shape, Shape::Unknown)) {
        Some((name, _)) => Err(format!("it holds the table {name:?}, which this Archforge does not know")),
        None => Ok(()),
    }
}

fn earlier_columns(schema: &ModelSchema, shapes: &BTreeMap<String, Shape>, t: &Table) -> Result<Option<usize>, String> {
    let found = match shapes.get(t.name) {
        None => return Ok(None),
        Some(Shape::Columns(found)) => found,
        Some(_) => return Err(format!("{} is not a table", t.name)),
    };
    let expected: Vec<(&str, &str)> = t.columns.iter().map(|col| (col.name, col.sql)).collect();
    if found.len() > expected.len() || !found.iter().zip(&expected).all(|(f, e)| same_column(f, e)) {
        return Err(format!("the table {} has columns this Archforge does not write", t.name));
    }
    for col in t.columns.iter().skip(found.len()) {
        if col.sql.contains("NOT NULL") && schema.fill(t.name, col.name).is_none() {
            return Err(format!("the table {} lacks the column {}, which has no value to give the rows it holds", t.name, col.name));
        }
    }
    Ok(Some(found.len()))
}

enum Refusal {
    Shape(String),
    Read(String),
}

pub(crate) type Found = (Option<String>, Option<String>, Option<i64>, bool, Option<bool>);

pub(crate) fn same_column((name, ty, length, plain, nullable): &Found, (want_name, want_sql): &(&str, &str)) -> bool {
    let want = data_type(want_sql);
    let want_length = want_sql.split_once('(').and_then(|(_, rest)| rest.split_once(')')).and_then(|(n, _)| n.parse::<i64>().ok());
    *plain
        && name.as_deref() == Some(*want_name)
        && ty.as_deref() == Some(want.as_str())
        && want_length.is_none_or(|n| *length == Some(n))
        && *nullable == Some(!want_sql.contains("NOT NULL"))
}

impl ModelSchema {
    fn fill(&self, table: &str, column: &str) -> Option<&str> {
        self.fills.iter().find(|(t, c, _)| *t == table && *c == column).map(|(_, _, fill)| fill.as_str())
    }

    fn used(&self, rows: &Rows) -> BTreeSet<&'static str> {
        let tables = self.tables.iter().map(|t| t.name).zip(rows.tables.iter().map(Vec::is_empty));
        let lists = self.lists.iter().zip(&rows.junctions).filter_map(|(list, rows)| Some((list.table()?, rows.is_empty())));
        tables.chain(lists).filter(|(_, empty)| !empty).map(|(name, _)| name).collect()
    }

    fn definitions(&self, wanted: impl Fn(&str) -> bool) -> Vec<(&'static str, Vec<String>)> {
        let mut out: Vec<(&'static str, Vec<String>)> = Vec::new();
        for t in self.tables.iter().filter(|t| wanted(t.name)) {
            out.push((t.name, t.columns.iter().map(|col| format!("`{}` {}", col.name, col.sql)).collect()));
        }
        for (name, list) in self.lists.iter().filter_map(|list| Some((list.table()?, list))).filter(|(name, _)| wanted(name)) {
            out.push((name, keyed(&list.columns(), 2)));
        }
        out
    }

    fn keys_of(&self, table: &'static str) -> impl Iterator<Item = ForeignKey> {
        let references = self.references.range((table, "")..).take_while(move |(of, _)| *of == table);
        let rests = [held::rests()].into_iter().filter(move |key| key.table == table);
        rests.chain(references.map(|(of, column)| held::reference(of, column)))
    }

    fn is_model_table(&self, name: &str) -> bool {
        self.tables.iter().any(|t| t.name == name) || self.lists.iter().any(|list| list.table() == Some(name))
    }

    fn knows(&self, name: &str) -> bool {
        name == "settings" || OWN.contains(&name) || is_chat_table(name) || self.is_model_table(name)
    }
}

pub(crate) fn keyed(columns: &[(&str, &str)], key: usize) -> Vec<String> {
    let names: Vec<String> = columns.iter().take(key).map(|(name, _)| format!("`{name}`")).collect();
    columns.iter().map(|(name, ty)| format!("`{name}` {ty}")).chain([format!("PRIMARY KEY ({})", names.join(", "))]).collect()
}

fn own_definitions() -> impl Iterator<Item = (&'static str, Vec<String>)> {
    let together = held::TOGETHER.into_iter().map(|(table, columns, key)| {
        let beside = (table == held::ANCHORS).then(|| held::ANCHOR_KEY.to_string());
        (table, keyed(columns, key).into_iter().chain(beside).collect())
    });
    [(IN_USE, keyed(&IN_USE_COLUMNS, 1))].into_iter().chain(together)
}

fn create_own(c: &mut impl Queryable, schema: &ModelSchema) -> Result<(), Error> {
    for (table, mut definition) in own_definitions() {
        definition.extend(schema.keys_of(table).map(|key| key.to_string()));
        c.query_drop(format!("CREATE TABLE IF NOT EXISTS `{table}` ({})", definition.join(", ")))
            .map_err(sql("cannot create the tables that hold the model together"))?;
    }
    Ok(())
}

fn check_own(shapes: &BTreeMap<String, Shape>) -> Result<(), String> {
    for (table, columns, _) in held::TOGETHER {
        if !check_shape(shapes, table, columns)? {
            return Err(format!("the table {table:?}, which holds the model together, is missing"));
        }
    }
    Ok(())
}

fn check_tables(shapes: &BTreeMap<String, Shape>, schema: &ModelSchema) -> Result<(), String> {
    let named = shapes.iter().filter(|(_, shape)| matches!(shape, Shape::Columns(_) | Shape::NotATable));
    named.filter_map(|(name, _)| Some((name, schema.columns(name)?))).try_for_each(|(name, columns)| check_shape(shapes, name, &columns).map(|_| ()))
}

fn check_unrecorded(
    c: &mut mysql::Conn,
    schema: &ModelSchema,
    shapes: &BTreeMap<String, Shape>,
    recorded: Option<&BTreeSet<String>>,
) -> Result<(), String> {
    let own = own_definitions().filter(|(table, _)| recorded.is_none() && shapes.contains_key(*table));
    let models = schema.definitions(|table| shapes.contains_key(table) && !recorded.is_some_and(|recorded| recorded.contains(table)));
    for (table, definition) in own.chain(models) {
        let unread = |e: mysql::Error| format!("the table {table} cannot be looked at: {e}");
        let found = made_of(c, schema, table, table).map_err(unread)?;
        c.query_drop(format!("CREATE TEMPORARY TABLE `{BESIDE}` ({})", definition.join(", "))).map_err(unread)?;
        let made = made_of(c, schema, table, BESIDE);
        c.query_drop(format!("DROP TEMPORARY TABLE `{BESIDE}`")).map_err(unread)?;
        if found != made.map_err(unread)? {
            return Err(other_shape(table));
        }
    }
    Ok(())
}

fn made_of(c: &mut mysql::Conn, schema: &ModelSchema, table: &'static str, called: &str) -> Result<Vec<String>, mysql::Error> {
    let said: Option<(String, String)> = c.query_first(format!("SHOW CREATE TABLE `{called}`"))?;
    let keys: Vec<String> = schema.keys_of(table).flat_map(|key| [key.to_string(), key.index()]).map(|line| line.replace(", ", ",")).collect();
    let said = said.map(|(_, said)| said).unwrap_or_default();
    let lines = said.lines().skip(1).map(|line| line.trim().trim_end_matches(','));
    Ok(lines.filter(|line| !keys.iter().any(|key| key == line)).map(str::to_string).collect())
}

pub(crate) fn holds_rows(c: &mut mysql::Conn, table: &str) -> Result<bool, Error> {
    let found: Option<u8> = c.query_first(format!("SELECT 1 FROM {} LIMIT 1", quoted(table))).map_err(sql("cannot look into a model table"))?;
    Ok(found.is_some())
}

fn rows_unnamed<'a>(
    c: &mut mysql::Conn,
    schema: &ModelSchema,
    there: impl Iterator<Item = &'a String>,
    named: &BTreeSet<String>,
) -> Result<bool, Error> {
    for table in there.filter(|table| schema.is_model_table(table) && !named.contains(*table)) {
        if holds_rows(c, table)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn holds_rows_unnamed(c: &mut mysql::Conn, schema: &ModelSchema) -> Result<bool, Error> {
    let Ok(there) = tables_held(c, schema) else { return Ok(true) };
    let named = if there.contains_key(IN_USE) { named_in_use(c) } else { Ok(BTreeSet::new()) };
    let Ok(named) = named else { return Ok(true) };
    rows_unnamed(c, schema, there.keys(), &named)
}

fn quoted(table: &str) -> String {
    format!("`{}`", table.replace('`', "``"))
}

fn other_shape(table: &str) -> String {
    format!("the table {table} does not have the shape Archforge writes")
}

fn record_in_use(c: &mut impl Queryable, names: &[&str]) -> Result<(), Error> {
    for chunk in names.chunks(BATCH) {
        c.exec_drop(
            format!("INSERT INTO `{IN_USE}` (`name`) VALUES {} ON DUPLICATE KEY UPDATE `name` = `name`", vec!["(?)"; chunk.len()].join(", ")),
            chunk.to_vec(),
        )
        .map_err(sql("cannot record the model's tables"))?;
    }
    Ok(())
}

fn forget_in_use(c: &mut impl Queryable, names: &[&str]) -> Result<(), Error> {
    names.chunks(BATCH).try_for_each(|chunk| {
        c.exec_drop(format!("DELETE FROM `{IN_USE}` WHERE `name` IN ({})", vec!["?"; chunk.len()].join(", ")), chunk.to_vec())
            .map_err(sql("cannot record the model's tables"))
    })
}

fn in_use(c: &mut mysql::Conn, shapes: &BTreeMap<String, Shape>) -> Result<BTreeSet<String>, String> {
    if !check_shape(shapes, IN_USE, &IN_USE_COLUMNS)? {
        return Err("the list of the model's tables in use is missing".into());
    }
    named_in_use(c)
}

fn named_in_use(c: &mut mysql::Conn) -> Result<BTreeSet<String>, String> {
    let rows: Vec<mysql::Row> = c
        .query(format!("SELECT LEFT(CAST(`name` AS CHAR), 64) FROM `{IN_USE}` LIMIT {}", MAX_TABLES + 1))
        .map_err(|e| format!("the model's tables in use cannot be read: {e}"))?;
    if rows.len() > MAX_TABLES {
        return Err(format!("it records more than {MAX_TABLES} tables in use"));
    }
    rows.iter().map(|r| r.get_opt::<String, usize>(0).and_then(Result::ok).ok_or_else(|| "a table in use cannot be read".to_string())).collect()
}

fn tables_held(c: &mut mysql::Conn, schema: &ModelSchema) -> Result<BTreeMap<String, bool>, String> {
    tables_held_by(c, &|name| schema.knows(name))
}

pub(crate) fn tables_held_by(c: &mut mysql::Conn, knows: &dyn Fn(&str) -> bool) -> Result<BTreeMap<String, bool>, String> {
    let names: Vec<mysql::Row> = c
        .query(format!(
            "SELECT LEFT(CAST(table_name AS CHAR), 64), LEFT(CAST(table_type AS CHAR), 32) FROM information_schema.tables WHERE table_schema = DATABASE() LIMIT {}",
            MAX_TABLES + 1
        ))
        .map_err(|e| format!("the tables cannot be listed: {e}"))?;
    if names.len() > MAX_TABLES {
        return Err(format!("it holds more than {MAX_TABLES} tables"));
    }
    let mut held = BTreeMap::new();
    for row in &names {
        let text = |i: usize| row.get_opt::<String, usize>(i).and_then(Result::ok);
        let name = text(0).ok_or("a table's name cannot be read")?;
        if !name.is_ascii() || (!knows(&name) && knows(&name.to_ascii_lowercase())) {
            return Err(format!("it holds the table {name:?}, named as one of Archforge's in another case or script"));
        }
        held.insert(name, text(1).as_deref() == Some("BASE TABLE"));
    }
    Ok(held)
}

pub(crate) fn check_made(c: &mut mysql::Conn, schema: &ModelSchema) -> Result<(), String> {
    let shapes = shapes(c, schema)?;
    check_own(&shapes)?;
    check_tables(&shapes, schema)?;
    let recorded = in_use(c, &shapes)?;
    check_unrecorded(c, schema, &shapes, Some(&recorded))
}

enum Shape {
    Columns(Vec<Found>),
    NotATable,
    Unknown,
    Own,
}

fn shapes(c: &mut mysql::Conn, schema: &ModelSchema) -> Result<BTreeMap<String, Shape>, String> {
    let mut shapes = BTreeMap::new();
    let mut model = Vec::new();
    for (name, base) in tables_held(c, schema)? {
        let shape = if name == "settings" || is_chat_table(&name) {
            Shape::Own
        } else if !schema.knows(&name) {
            Shape::Unknown
        } else if !base {
            Shape::NotATable
        } else {
            model.push(name.clone());
            Shape::Columns(Vec::new())
        };
        shapes.insert(name, shape);
    }
    for (table, found) in columns_of(c, model)? {
        if let Some(Shape::Columns(found_columns)) = shapes.get_mut(&table) {
            *found_columns = found;
        }
    }
    Ok(shapes)
}

pub(crate) fn columns_of(c: &mut mysql::Conn, tables: Vec<String>) -> Result<BTreeMap<String, Vec<Found>>, String> {
    let mut out: BTreeMap<String, Vec<Found>> = tables.iter().map(|t| (t.clone(), Vec::new())).collect();
    if tables.is_empty() {
        return Ok(out);
    }
    let most = tables.len() * (MAX_COLUMNS + 1);
    let columns = c
        .exec_iter(
            format!(
                "SELECT LEFT(CAST(table_name AS CHAR), 64), LEFT(CAST(column_name AS CHAR), 64), LEFT(CAST(data_type AS CHAR), 32), \
                 character_maximum_length, LEFT(CAST(COALESCE(extra, '') AS CHAR), 64), LEFT(CAST(COALESCE(generation_expression, '') AS CHAR), 64), \
                 LEFT(CAST(is_nullable AS CHAR), 8) \
                 FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name IN ({}) ORDER BY table_name, ordinal_position LIMIT {}",
                vec!["?"; tables.len()].join(", "),
                most + 1
            ),
            tables,
        )
        .map_err(|e| format!("the columns of the tables cannot be looked at: {e}"))?;
    for (n, r) in columns.enumerate() {
        let r = r.map_err(|e| format!("the columns of the tables cannot be looked at: {e}"))?;
        if n == most {
            return Err("the tables have more columns than Archforge writes".into());
        }
        let text = |i: usize| r.get_opt::<String, usize>(i).and_then(Result::ok);
        let plain = text(4).is_some_and(|e| e.trim().is_empty()) && text(5).is_some_and(|g| g.trim().is_empty());
        let nullable = match text(6).as_deref() {
            Some("YES") => Some(true),
            Some("NO") => Some(false),
            _ => None,
        };
        let found = (text(1), text(2).map(|t| t.to_ascii_lowercase()), r.get_opt::<i64, usize>(3).and_then(Result::ok), plain, nullable);
        match text(0).and_then(|table| out.get_mut(&table)) {
            Some(found_columns) if found_columns.len() < MAX_COLUMNS => found_columns.push(found),
            Some(_) => return Err("a table has more columns than Archforge writes".into()),
            None => return Err("a column of the tables cannot be read".into()),
        }
    }
    Ok(out)
}

fn data_type(sql: &str) -> String {
    sql.split([' ', '(']).next().unwrap_or_default().to_ascii_lowercase()
}

fn check_shape(shapes: &BTreeMap<String, Shape>, table: &str, expected: &[(&str, &str)]) -> Result<bool, String> {
    match shapes.get(table) {
        None => Ok(false),
        Some(Shape::Columns(found)) if found.len() == expected.len() && found.iter().zip(expected).all(|(f, e)| same_column(f, e)) => Ok(true),
        Some(Shape::Columns(_)) => Err(other_shape(table)),
        Some(_) => Err(format!("{table} is not a table")),
    }
}

pub(crate) fn to_sql(cell: &Cell) -> mysql::Value {
    match cell {
        Cell::Null => mysql::Value::NULL,
        Cell::Bool(b) => mysql::Value::Int(i64::from(*b)),
        Cell::Int(i) => mysql::Value::Int(*i),
        Cell::Real(r) => mysql::Value::Double(*r),
        Cell::Text(t) => mysql::Value::Bytes(t.as_bytes().to_vec()),
        Cell::Id(u) => mysql::Value::Bytes(u.0.to_vec()),
        Cell::Bytes(b) => mysql::Value::Bytes(b.to_vec()),
    }
}

pub(crate) fn from_sql(v: &mysql::Value, sql: &str) -> Result<Cell, String> {
    if *v == mysql::Value::NULL {
        return Ok(Cell::Null);
    }
    let int = || match v {
        mysql::Value::Int(i) => Some(*i),
        mysql::Value::UInt(u) => i64::try_from(*u).ok(),
        mysql::Value::Bytes(b) => std::str::from_utf8(b).ok().and_then(|s| s.parse().ok()),
        _ => None,
    };
    if sql.starts_with("BINARY(16)") {
        return match v {
            mysql::Value::Bytes(b) if b.len() == 16 => {
                let mut a = [0u8; 16];
                a.copy_from_slice(b);
                Ok(Cell::Id(Uuid(a)))
            }
            _ => Err("an id is not 16 bytes".into()),
        };
    }
    if sql.starts_with("MEDIUMTEXT") {
        return match v {
            mysql::Value::Bytes(b) if b.len() <= MAX_STRING * 4 => {
                let s = std::str::from_utf8(b).map_err(|_| "a text is not UTF-8".to_string())?;
                if s.chars().count() > MAX_STRING {
                    return Err(format!("a text is longer than {MAX_STRING} characters"));
                }
                Ok(Cell::Text(s.into()))
            }
            _ => Err("a text is too long or not text".into()),
        };
    }
    if sql.starts_with("VARCHAR") || sql.starts_with("VARBINARY") {
        let mysql::Value::Bytes(b) = v else { return Err("a name or a place is not one".into()) };
        return match std::str::from_utf8(b) {
            _ if b.len() > held::MAX_PLACE => Err("a name or a place is too long".into()),
            _ if sql.starts_with("VARBINARY") => Ok(Cell::Bytes(b.as_slice().into())),
            Ok(name) => Ok(Cell::Text(name.into())),
            Err(_) => Err("a name is not UTF-8".into()),
        };
    }
    if sql.starts_with("TINYINT") {
        return match int() {
            Some(0) => Ok(Cell::Bool(false)),
            Some(1) => Ok(Cell::Bool(true)),
            _ => Err("a flag is neither 0 nor 1".into()),
        };
    }
    if sql.starts_with("DOUBLE") {
        let r = match v {
            mysql::Value::Double(d) => Some(*d),
            mysql::Value::Float(f) => Some(f64::from(*f)),
            mysql::Value::Bytes(b) => std::str::from_utf8(b).ok().and_then(|s| s.parse().ok()),
            _ => None,
        };
        return r.filter(|r| r.is_finite()).map(Cell::Real).ok_or_else(|| "a real number is not finite".into());
    }
    int().map(Cell::Int).ok_or_else(|| "a number is not a whole number".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        pub(super) static MOST_BYTES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    }

    #[test]
    fn a_metaclass_is_said_as_one_of_its_elements() {
        for (class, said) in [
            ("Class", "a class"),
            ("Attribute", "an attribute"),
            ("UniqueConstraint", "a unique constraint"),
            ("InstanceSpecification", "an instance specification"),
        ] {
            assert_eq!(one_of(class), said);
        }
    }

    #[test]
    fn the_first_kinds_are_the_smallest_distinct_ones_within_the_budgets() {
        let path = std::path::Path::new("/p");
        let row = |k: &str| Ok((Some(k.len() as u64), mysql::Value::Bytes(k.into())));
        let kinds = |set: BTreeSet<Vec<u8>>| set.into_iter().map(|k| String::from_utf8(k).unwrap()).collect::<Vec<_>>();
        let (first, read) = first_kinds(["c", "a", "b", "a", "d"].map(row).into_iter(), 3, 5, path);
        assert_eq!((kinds(first), read.is_ok()), (vec!["a".to_string(), "b".into(), "c".into()], true));
        assert_eq!(kinds(first_kinds([Ok((None, mysql::Value::NULL)), row("")].into_iter(), 3, 5, path).0), [""]);
        let (first, read) = first_kinds(["b", "a", "c"].map(row).into_iter(), 3, 2, path);
        assert!(kinds(first) == ["a", "b"] && matches!(read, Err(Error::ModelTooLarge { .. })));
        let (first, read) = first_kinds([row("b"), Ok((Some(KIND_LONGEST + 1), mysql::Value::NULL)), row("a")].into_iter(), 3, 5, path);
        assert!(kinds(first) == ["a", "b"] && matches!(read, Err(Error::Damaged { .. })));
        assert!(first_kinds([Ok((Some(KIND_LONGEST), mysql::Value::Bytes(b"x".to_vec())))].into_iter(), 3, 5, path).1.is_ok());
        let failed = || Err(Error::Damaged { path: path.to_path_buf(), why: "lost".into() });
        let (first, read) = first_kinds([row("b"), row("a"), failed()].into_iter(), 3, 2, path);
        assert!(kinds(first) == ["a", "b"] && matches!(read, Err(Error::Damaged { why, .. }) if why == "lost"));
    }

    #[test]
    fn a_model_past_a_read_budget_is_too_large() {
        assert!(within_rows("t", MAX_TABLE_ROWS - 1).is_ok());
        assert!(matches!(within_rows("t", MAX_TABLE_ROWS), Err(Error::ModelTooLarge { why }) if why.contains("the table t")));
        let full = Budget { cells: (MAX_READ_CELLS - 1).into(), ..Budget::new() };
        assert!(full.cells(1).is_ok());
        assert!(matches!(full.cells(1), Err(Error::ModelTooLarge { .. })));
        let heavy = Budget { bytes: MAX_READ_BYTES.into(), ..Budget::new() };
        assert!(matches!(heavy.row(&[]), Err(Error::ModelTooLarge { .. })));
    }

    #[cfg(unix)]
    #[test]
    fn a_model_too_large_to_read_back_is_not_written() {
        use archforge_dolt::{Dolt, Home, ServerOptions};
        use archforge_notations::fake::NOTATIONS;
        let base = std::env::temp_dir().join(format!("af-large-{}", std::process::id()));
        std::fs::create_dir_all(base.join("run")).unwrap();
        let dolt = Dolt::find(&Home::prepare(&base.join("home")).unwrap()).unwrap();
        let opts = ServerOptions { run_root: Some(base.join("run")), ..ServerOptions::new(base.join("records")) };
        let project = Project::create(&dolt, &opts, &base.join("Projects"), "Large", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let (tables, junctions) = NOTATIONS.storage();
        let schema = ModelSchema::new(&NOTATIONS.universe().unwrap(), tables, junctions, &NOTATIONS.claims(), &NOTATIONS.list_rules()).unwrap();
        project.prepare_model(&schema).unwrap();
        let mut n = 0;
        let ids = Box::new(move || {
            n += 1;
            Uuid([n; 16])
        });
        let mut s = NOTATIONS.new_project_session("Large", ids).unwrap();
        let mut add = |command: &str, p: serde_json::Value| {
            let made = s.execute(command, &p).unwrap().value["id"].clone();
            (made, archforge_mof::rows::snapshot(s.doc(), schema.tables(), &schema.junctions()).unwrap())
        };
        let (package, smaller) = add("sketch.package.add", serde_json::json!({ "name": "a" }));
        add("sketch.package.add", serde_json::json!({ "name": "shop" }));
        let (_, mut fits) = add("sketch.class.add", serde_json::json!({ "package": package, "name": archforge_notations::fake::UNIT }));
        let Some(Cell::Id(model)) = fits.tables.iter().flatten().next().and_then(|row| row.first()).cloned() else { panic!("no element") };
        for kept in [Kept::Positions, Kept::Set] {
            let at = schema.lists.iter().position(|l| l.kept == kept && l.value.starts_with("BINARY(16)")).unwrap();
            fits.junctions[at].push((model, 0, Cell::Id(model)));
            fits.order.marks[at].push((model, Mark([1; 16])));
        }
        fits.order.tree = Some(Mark([2; 16]));
        let rank = fits.order.ranks.iter_mut().filter_map(|ranks| ranks.last_mut()).next().unwrap();
        *rank = Rank::new(&[rank.bytes(), &[1; 300]].concat()).unwrap();
        let mut larger = fits.clone();
        let named = larger.tables.iter_mut().flatten().flatten().find(|cell| matches!(cell, Cell::Text(name) if **name == *"shop")).unwrap();
        *named = Cell::Text("shops".into());
        let held = schema.rules.held(&fits).unwrap();
        assert_eq!((held.anchors.len(), held.rests.len()), (2, 1));
        let taken = taken(&schema, &fits, &held).unwrap().bytes.into_inner();
        let sorted = |rows: &Rows| -> Vec<Vec<String>> {
            let tables = rows.tables.iter().map(|t| t.iter().map(|row| format!("{row:?}")).collect());
            let lists = rows.junctions.iter().map(|j| j.iter().map(|row| format!("{row:?}")).collect());
            let mut all: Vec<Vec<String>> = tables.chain(lists).collect();
            all.iter_mut().for_each(|t| t.sort());
            all
        };
        MOST_BYTES.set(Some(taken));
        project.write_model(&schema, &fits).unwrap();
        assert!(project.commit("Fits").unwrap());
        assert!(matches!(project.write_model(&schema, &larger), Err(Error::ModelTooLarge { .. })));
        assert!(!project.has_unsaved().unwrap(), "the refused write left nothing behind");
        let path = project.path().to_path_buf();
        project.close().unwrap();
        let project = Project::open(&dolt, &opts, &path).unwrap();
        project.prepare_model(&schema).unwrap();
        assert_eq!(sorted(&project.read_model(&schema).unwrap()), sorted(&fits), "the project opens with what it held");
        MOST_BYTES.set(Some(taken - 1));
        assert!(matches!(project.read_model(&schema), Err(Error::ModelTooLarge { .. })), "a reading counts the same");
        let (reader, mut c) = (project.version_reader(), project.model_connection().unwrap());
        let shapes = shapes(&mut c, &schema).unwrap();
        let mut read = |elements: bool, budget: &Budget| match elements {
            true => reader.read_elements(&mut c, &schema, &shapes, None, budget).map(drop),
            false => reader.read_order(&mut c, &schema, budget).map(drop),
        };
        let alone = [true, false].map(|elements| {
            let budget = Budget::new();
            read(elements, &budget).unwrap();
            budget.bytes.into_inner()
        });
        assert_eq!(alone[0] + alone[1], taken);
        MOST_BYTES.set(alone.into_iter().max());
        for first in [true, false] {
            let budget = Budget::new();
            read(first, &budget).unwrap();
            assert!(matches!(read(!first, &budget), Err(Error::ModelTooLarge { .. })));
            assert!(budget.bytes.into_inner() < taken, "all was read before it was refused");
        }
        MOST_BYTES.set(Some(taken - 1));
        drop(c);
        project.write_model(&schema, &smaller).unwrap();
        assert_eq!(sorted(&project.read_model(&schema).unwrap()), sorted(&smaller), "a smaller model is written again");
        MOST_BYTES.set(None);
        project.close().unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_connection_checks_foreign_keys_again_once_the_model_is_written() {
        use archforge_dolt::{Dolt, Home, ServerOptions};
        use archforge_notations::fake::NOTATIONS;
        let base = std::env::temp_dir().join(format!("af-fk-{}", std::process::id()));
        std::fs::create_dir_all(base.join("run")).unwrap();
        let dolt = Dolt::find(&Home::prepare(&base.join("home")).unwrap()).unwrap();
        let opts = ServerOptions { run_root: Some(base.join("run")), ..ServerOptions::new(base.join("records")) };
        let project = Project::create(&dolt, &opts, &base.join("Projects"), "Checks", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let (tables, junctions) = NOTATIONS.storage();
        let schema = ModelSchema::new(&NOTATIONS.universe().unwrap(), tables, junctions, &NOTATIONS.claims(), &NOTATIONS.list_rules()).unwrap();
        project.prepare_model(&schema).unwrap();
        let mut n = 0;
        let ids = Box::new(move || {
            n += 1;
            Uuid([n; 16])
        });
        let mut s = NOTATIONS.new_project_session("Checks", ids).unwrap();
        s.execute("sketch.package.add", &serde_json::json!({ "name": "shop" })).unwrap();
        let rows = archforge_mof::rows::snapshot(s.doc(), schema.tables(), &schema.junctions()).unwrap();
        let mut twice = rows.clone();
        let of_packages = schema.tables().iter().position(|t| t.name == "sketch_package").unwrap();
        let mut another = twice.tables[of_packages][0].clone();
        another[0] = Cell::Id(Uuid([0xee; 16]));
        twice.tables[of_packages].extend([another.clone(), another]);
        let mut c = project.model_connection().unwrap();
        for (what, written, refused) in [("written", &rows, false), ("failed", &twice, true), ("written again", &rows, false)] {
            let result = project.write_over(&mut c, &schema, written, false);
            assert_eq!(matches!(result, Err(Error::Sql { .. })), refused, "{what}: {result:?}");
            let missing = "INSERT INTO `model_order` VALUES (UNHEX(REPEAT('ab', 16)), 'core_model_member', UNHEX(REPEAT('ab', 16)))";
            let held = c.query_drop(missing);
            assert!(held.as_ref().is_err_and(|e| e.to_string().contains("Foreign key violation")), "{what}: {held:?}");
        }
        drop(c);
        project.close().unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_large_delete_after_one_that_failed_on_its_connection_goes_through() {
        use archforge_dolt::{Dolt, Home, ServerOptions};
        use archforge_notations::fake::NOTATIONS;
        let base = std::env::temp_dir().join(format!("af-gone-{}", std::process::id()));
        std::fs::create_dir_all(base.join("run")).unwrap();
        let dolt = Dolt::find(&Home::prepare(&base.join("home")).unwrap()).unwrap();
        let opts = ServerOptions { run_root: Some(base.join("run")), ..ServerOptions::new(base.join("records")) };
        let project = Project::create(&dolt, &opts, &base.join("Projects"), "Gone", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let (tables, junctions) = NOTATIONS.storage();
        let schema = ModelSchema::new(&NOTATIONS.universe().unwrap(), tables, junctions, &NOTATIONS.claims(), &NOTATIONS.list_rules()).unwrap();
        project.prepare_model(&schema).unwrap();
        let mut n = 0u64;
        let ids = Box::new(move || {
            n += 1;
            Uuid(u128::from(n).to_be_bytes())
        });
        let mut s = NOTATIONS.new_project_session("Gone", ids).unwrap();
        let packages: Vec<serde_json::Value> = (0..1300)
            .map(|i| s.execute("sketch.package.add", &serde_json::json!({ "name": format!("p{i}") })).unwrap().value["id"].clone())
            .collect();
        let whole = archforge_mof::rows::snapshot(s.doc(), schema.tables(), &schema.junctions()).unwrap();
        s.execute("element.remove", &serde_json::json!({ "ids": packages[..600] })).unwrap();
        let fewer = archforge_mof::rows::snapshot(s.doc(), schema.tables(), &schema.junctions()).unwrap();
        let count = |c: &mut mysql::Conn| -> Option<i64> { c.query_first("SELECT COUNT(*) FROM sketch_package").unwrap() };
        let refuse =
            "CREATE TRIGGER refused BEFORE DELETE ON model_part FOR EACH ROW BEGIN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'refused'; END";
        let mut c = project.model_connection().unwrap();
        for _ in 0..2 {
            project.write_over(&mut c, &schema, &whole, false).unwrap();
            project.write_over(&mut c, &schema, &fewer, false).unwrap();
            assert_eq!(count(&mut c), Some(700));
        }
        project.write_over(&mut c, &schema, &whole, false).unwrap();
        c.query_drop(refuse).unwrap();
        let failed = project.write_over(&mut c, &schema, &fewer, false);
        assert!(failed.as_ref().is_err_and(|e| e.to_string().contains("cannot take rows out")), "{failed:?}");
        assert_eq!(count(&mut c), Some(1300));
        c.query_drop("DROP TRIGGER refused").unwrap();
        project.write_over(&mut c, &schema, &fewer, false).unwrap();
        assert_eq!(count(&mut c), Some(700));
        project.prepare_model(&schema).unwrap();
        project.write_model(&schema, &whole).unwrap();
        c.query_drop(refuse).unwrap();
        assert!(project.write_model(&schema, &fewer).is_err());
        c.query_drop("DROP TRIGGER refused").unwrap();
        project.write_model(&schema, &fewer).unwrap();
        assert_eq!(count(&mut c), Some(700));
        drop(c);
        project.close().unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn cells_survive_the_trip_through_database_values() {
        let id = Uuid::parse("019a2bc3-2280-7000-8000-00000000000d").unwrap_or_else(|| panic!("an id"));
        for (cell, sql) in [
            (Cell::Null, "MEDIUMTEXT NULL"),
            (Cell::Bool(true), "TINYINT NOT NULL"),
            (Cell::Int(-1), "BIGINT NOT NULL"),
            (Cell::Int(42), "INT NOT NULL"),
            (Cell::Real(2.5), "DOUBLE NOT NULL"),
            (Cell::Text("Kunde · 顧客".into()), "MEDIUMTEXT NULL"),
            (Cell::Id(id), "BINARY(16) NULL"),
        ] {
            assert_eq!(from_sql(&to_sql(&cell), sql), Ok(cell), "{sql}");
        }
    }

    #[test]
    fn values_of_the_wrong_kind_or_size_are_refused() {
        assert!(from_sql(&mysql::Value::Bytes(vec![1, 2, 3]), "BINARY(16) NULL").is_err());
        assert!(from_sql(&mysql::Value::Bytes(vec![0xff, 0xfe]), "MEDIUMTEXT NULL").is_err());
        assert!(from_sql(&mysql::Value::Bytes(vec![b'a'; MAX_STRING * 4 + 1]), "MEDIUMTEXT NULL").is_err());
        assert!(from_sql(&mysql::Value::Int(2), "TINYINT NOT NULL").is_err());
        assert!(from_sql(&mysql::Value::Double(f64::NAN), "DOUBLE NOT NULL").is_err());
        assert!(from_sql(&mysql::Value::Bytes(b"twelve".to_vec()), "INT NOT NULL").is_err());
    }

    #[test]
    fn the_fingerprint_tells_two_descriptions_apart_and_is_stable() {
        assert_eq!(fingerprint("a b"), fingerprint("a b"));
        assert_ne!(fingerprint("a b"), fingerprint("a c"));
        assert_eq!(fingerprint("").len(), 16);
    }
}
