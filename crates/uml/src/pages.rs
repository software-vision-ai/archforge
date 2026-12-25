//! Pages of a long answer for agents (AR-628), as the design pages findings: an opaque cursor that
//! names where the next page starts and the model it was read from. A cursor is bound to that
//! model: to the session's undo history and to every change its store has applied
//! ([`Store::changes`]), so a cursor read before any change, an undo or a redo included, is expired
//! rather than answered with what the model holds now. The cursor also names what it pages, so one
//! given for another list is refused, and carries a check of its own, so one cut short or mistyped
//! is refused as malformed. Agents pass it back as it was given and read nothing in it.
//!
//! The listings of findings read their cursor and make their page here (`current_cursor`,
//! `offset_in`, `findings_page`): a merge's, `uml.package-merge.findings`, and the objects',
//! `uml.object.findings` (AR-939).

use std::hash::{DefaultHasher, Hasher};

use archforge_engine::{CommandError, Params, Reason};
use archforge_mof::{Store, Uuid};
use serde_json::{Map, Value as Json};

use crate::commands::{refuse, refuse_unseen};
use crate::findings::Finding;

/// The most entries one page holds, and the page size a caller who names none gets.
pub const PAGE_MAX: usize = 100;

/// The bytes a cursor's fields take: history, changes, the subject's id and the offset.
const FIELDS: usize = 8 + 8 + 16 + 8;

/// Where the next page of a list starts, and what it is bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    /// The session's undo history it was read in.
    pub history: u64,
    /// How many changes the store had applied when it was read ([`Store::changes`]).
    pub changes: u64,
    /// The id of what the list is about, as the merge whose findings it pages.
    pub subject: Uuid,
    /// The place in the list of the first entry of the next page, counted from 0.
    pub offset: usize,
}

impl Cursor {
    /// The cursor at `offset` of the list about `subject`, read from `store` as it is now in the
    /// session's `history`.
    pub fn at(store: &Store, history: u64, subject: Uuid, offset: usize) -> Cursor {
        Cursor { history, changes: store.changes(), subject, offset }
    }

    /// Whether the model the cursor was read from is the one `store` holds in the session's
    /// `history`: nothing changed since, in the same session.
    pub fn current(&self, store: &Store, history: u64) -> bool {
        self.history == history && self.changes == store.changes()
    }

    /// The cursor as agents are given it: its fields and their check, as lower-case hexadecimal.
    pub fn word(&self) -> String {
        seal(DOMAIN, &self.fields())
    }

    /// The cursor `word` gives, or none when it is no cursor's: not of a cursor's length, not
    /// hexadecimal, not matching its check, or with an offset past what this machine counts.
    pub fn read(word: &str) -> Option<Cursor> {
        let fields: [u8; FIELDS] = open(DOMAIN, word)?.try_into().ok()?;
        let number = |at: usize| Some(u64::from_be_bytes(fields.get(at..at + 8)?.try_into().ok()?));
        let subject = Uuid(fields.get(16..32)?.try_into().ok()?);
        let offset = usize::try_from(number(32)?).ok()?;
        Some(Cursor { history: number(0)?, changes: number(8)?, subject, offset })
    }

    /// Its fields in the order a cursor's word gives them, each number big-endian in 8 bytes, an
    /// offset past them, which no list reaches, as the largest.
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

/// The cursor under `cursor`, none when it is left out, read in the session's `history` (AR-628):
/// refused when it is no cursor's, and as [`Reason::ExpiredResult`] when the model changed since it
/// was given, or it was given in another session, whatever the change did, the removal of what it
/// pages among it; so no page of what the model holds now is answered under it. `of` names what
/// gives the cursors, as `merge`.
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

/// Where the page `cursor` asks for starts in the findings of `subject`, the first when there is no
/// cursor; a cursor of another subject is refused, `of` naming what each is.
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

/// The page from `offset` of `found`, the findings of `subject` in their order, as a listing answers
/// it: the `total` of them, the `offset`, the `page_size` asked for, at most so many `findings`,
/// each as [`finding_json`] gives it, and `next_cursor` while findings follow them. An offset past
/// them is no cursor's a page gave, and is refused.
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

/// A finding as a listing gives it: [`Finding::json`] without `inspected`, the revision it was read
/// at, which a merge's answer cannot name ([`crate::package_relationships`]); its pages give it
/// alike, so one listing continues the other.
pub(crate) fn finding_json(f: &Finding) -> Json {
    let mut finding = f.json();
    finding.as_object_mut().map(|fields| fields.remove("inspected"));
    finding
}

/// What a findings cursor's check is taken over besides its fields.
const DOMAIN: &[u8] = b"archforge.page-cursor.1";

/// `fields` and their check in `domain`, as lower-case hexadecimal: the one encoding of every page
/// cursor, this module's and the effective results' ([`crate::effective::pages`]). The domain names
/// the kind of cursor, so one kind never reads as another.
pub(crate) fn seal(domain: &[u8], fields: &[u8]) -> String {
    let mut out = String::with_capacity(fields.len().saturating_add(8).saturating_mul(2));
    for b in fields.iter().chain(&check(domain, fields).to_be_bytes()) {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// The fields `word` holds, when it is hexadecimal, of either case, and ends in their check in
/// `domain` ([`seal`]); none for a word cut short, mistyped or sealed in another domain.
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

/// The check of a cursor's `fields` in `domain`, which tells a cursor cut short or mistyped from
/// one given.
fn check(domain: &[u8], fields: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(domain);
    hasher.write(fields);
    hasher.finish()
}

/// The value of the hexadecimal digit `c`, lower or upper case; none for another character.
fn nibble(c: u8) -> Option<u8> {
    char::from(c).to_digit(16).and_then(|d| u8::try_from(d).ok())
}
