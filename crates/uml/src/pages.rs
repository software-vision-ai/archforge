use std::hash::{DefaultHasher, Hasher};

use archforge_engine::{CommandError, Params, Reason};
use archforge_mof::{Store, Uuid};
use serde_json::{Map, Value as Json};

use crate::commands::{refuse, refuse_unseen};
use crate::findings::Finding;

pub const PAGE_MAX: usize = 100;

const FIELDS: usize = 8 + 8 + 16 + 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub history: u64,
    pub changes: u64,
    pub subject: Uuid,
    pub offset: usize,
}

impl Cursor {
    pub fn at(store: &Store, history: u64, subject: Uuid, offset: usize) -> Cursor {
        Cursor { history, changes: store.changes(), subject, offset }
    }

    pub fn current(&self, store: &Store, history: u64) -> bool {
        self.history == history && self.changes == store.changes()
    }

    pub fn word(&self) -> String {
        seal(DOMAIN, &self.fields())
    }

    pub fn read(word: &str) -> Option<Cursor> {
        let fields: [u8; FIELDS] = open(DOMAIN, word)?.try_into().ok()?;
        let number = |at: usize| Some(u64::from_be_bytes(fields.get(at..at + 8)?.try_into().ok()?));
        let subject = Uuid(fields.get(16..32)?.try_into().ok()?);
        let offset = usize::try_from(number(32)?).ok()?;
        Some(Cursor { history: number(0)?, changes: number(8)?, subject, offset })
    }

    fn fields(&self) -> [u8; FIELDS] {
        let mut out = [0u8; FIELDS];
        let numbers = |n: u64| n.to_be_bytes().into_iter();
        let parts =
            numbers(self.history).chain(numbers(self.changes)).chain(self.subject.0).chain(numbers(u64::try_from(self.offset).unwrap_or(u64::MAX)));
        for (to, from) in out.iter_mut().zip(parts) {
            *to = from;
        }
        out
    }
}

pub(crate) fn current_cursor(store: &Store, history: u64, p: &Params, of: &str) -> Result<Option<Cursor>, CommandError> {
    let key = "cursor";
    let Some(word) = p.str(key) else { return Ok(None) };
    let none = || format!("this is no cursor a {of}'s findings gave; pass one back as it was given, or leave it out for the first page");
    let cursor = Cursor::read(word).ok_or_else(|| refuse_unseen(key, none()))?;
    if !cursor.current(store, history) {
        let said = "expiredResult: the model has changed since this cursor was given, so the pages it continued are gone; list the findings again without a cursor";
        return Err(refuse(key, said).because(Reason::ExpiredResult));
    }
    Ok(Some(cursor))
}

pub(crate) fn offset_in(cursor: Option<Cursor>, subject: Uuid, of: &str) -> Result<usize, CommandError> {
    match cursor {
        Some(cursor) if cursor.subject != subject => {
            let said = format!("this cursor pages the findings of another {of}; pass it with that {of}, or leave it out for this {of}'s first page");
            Err(refuse_unseen("cursor", said))
        }
        Some(cursor) => Ok(cursor.offset),
        None => Ok(0),
    }
}

pub(crate) fn findings_page<'a>(
    (store, history): (&Store, u64),
    p: &Params,
    (subject, offset): (Uuid, usize),
    found: impl ExactSizeIterator<Item = &'a Finding>,
    of: &str,
) -> Result<Map<String, Json>, CommandError> {
    let size = p.integer("page_size").and_then(|n| usize::try_from(n).ok());
    let size = size.ok_or_else(|| refuse_unseen("page_size", format!("a page holds 1 to {PAGE_MAX} findings")))?;
    let total = found.len();
    if offset > 0 && offset >= total {
        let said = format!("this cursor points past the {of}'s findings, which no page gave; leave it out for the first page");
        return Err(refuse_unseen("cursor", said));
    }
    let mut page = Map::new();
    page.insert("total".into(), total.into());
    page.insert("offset".into(), offset.into());
    page.insert("page_size".into(), size.into());
    page.insert("findings".into(), found.skip(offset).take(size).map(finding_json).collect());
    let next = offset.saturating_add(size);
    if next < total {
        page.insert("next_cursor".into(), Cursor::at(store, history, subject, next).word().into());
    }
    Ok(page)
}

pub(crate) fn finding_json(f: &Finding) -> Json {
    let mut finding = f.json();
    finding.as_object_mut().map(|fields| fields.remove("inspected"));
    finding
}

const DOMAIN: &[u8] = b"archforge.page-cursor.1";

pub(crate) fn seal(domain: &[u8], fields: &[u8]) -> String {
    let mut out = String::with_capacity(fields.len().saturating_add(8).saturating_mul(2));
    for b in fields.iter().chain(&check(domain, fields).to_be_bytes()) {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub(crate) fn open(domain: &[u8], word: &str) -> Option<Vec<u8>> {
    if !word.len().is_multiple_of(2) {
        return None;
    }
    let bytes = word.as_bytes().chunks_exact(2).map(|pair| match pair {
        [high, low] => Some((nibble(*high)? << 4) | nibble(*low)?),
        _ => None,
    });
    let mut fields = bytes.collect::<Option<Vec<u8>>>()?;
    let at = fields.len().checked_sub(8)?;
    let kept = u64::from_be_bytes(fields.get(at..)?.try_into().ok()?);
    fields.truncate(at);
    (kept == check(domain, &fields)).then_some(fields)
}

fn check(domain: &[u8], fields: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(domain);
    hasher.write(fields);
    hasher.finish()
}

fn nibble(c: u8) -> Option<u8> {
    char::from(c).to_digit(16).and_then(|d| u8::try_from(d).ok())
}
