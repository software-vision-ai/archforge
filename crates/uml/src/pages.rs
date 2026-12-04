//! Pages of a long answer for agents (AR-628), as the design pages findings: an opaque cursor that
//! names where the next page starts and the model it was read from. A cursor is bound to that
//! model: to the session's undo history and to every change its store has applied
//! ([`Store::changes`]), so a cursor read before any change, an undo or a redo included, is expired
//! rather than answered with what the model holds now. The cursor also names what it pages, so one
//! given for another list is refused, and carries a check of its own, so one cut short or mistyped
//! is refused as malformed. Agents pass it back as it was given and read nothing in it.

use std::hash::{DefaultHasher, Hasher};

use archforge_mof::{Store, Uuid};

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

/// What a merge findings cursor's check is taken over besides its fields.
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
