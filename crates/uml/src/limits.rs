//! The limits of one request (design, "UML audit corrections" and "Effective result identity,
//! caching and limits", the limits tables): at most 256 ownership or nesting levels and 2,000,000
//! units of rule work; an effective result's input snapshot, the result itself and its canvas
//! bounded in bytes and counts; a 10-second deadline. They are named here once, held together in
//! [`Limits`], and come back in a [`LimitReached`] with the resource, the value attempted and the
//! cap; reaching one is a failure of the request, never a result that passes for complete. A
//! request may also be cancelled ([`Stopped::Cancelled`]), which is no limit reached: a
//! cancellable [`Budget`] reads its flag where a request starts ([`Budget::check`]) and at least every
//! [`CANCEL_EVERY`] units of work. A page of
//! a list holds at most [`crate::pages::PAGE_MAX`] entries, named there.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The deepest ownership or nesting level a traversal enters.
pub const MAX_DEPTH: u64 = 256;

/// The units of rule work one request may spend.
pub const MAX_WORK: u64 = 2_000_000;

/// The accounted bytes of an effective result's input snapshot, 64 MiB.
pub const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024 * 1024;
/// The source records an input snapshot holds.
pub const MAX_SNAPSHOT_RECORDS: u64 = 100_000;
/// The reference edges an input snapshot holds.
pub const MAX_SNAPSHOT_REFERENCES: u64 = 200_000;

/// The accounted bytes of one effective result, 64 MiB.
pub const MAX_RESULT_BYTES: u64 = 64 * 1024 * 1024;
/// The effective records one result holds.
pub const MAX_RESULT_RECORDS: u64 = 50_000;
/// The result, reference and provenance edges one result holds.
pub const MAX_RESULT_EDGES: u64 = 100_000;

/// The top-level cards one view of a result draws.
pub const MAX_CANVAS_CARDS: u64 = 5_000;
/// The lines one view of a result draws.
pub const MAX_CANVAS_LINES: u64 = 10_000;
/// The accounted bytes of one view of a result, 64 MiB, as the result's own.
pub const MAX_CANVAS_BYTES: u64 = 64 * 1024 * 1024;

/// The time an interactive request may take, after which it is stopped as past its deadline, which
/// trying again may not reach (design, "Interactive work"). A request still pending at it fails
/// with no [`LimitReached`]; drawing an effective result's scene stops before it, as
/// [`Resource::Deadline`] ([`Budget::until`]), and the result is still given.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// The most units of work a cancellable [`Budget`] spends before it reads its cancel flag again.
pub const CANCEL_EVERY: u64 = 256;

/// Which limit a request reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    /// Ownership or nesting levels, [`MAX_DEPTH`].
    Depth,
    /// Units of rule work, [`MAX_WORK`].
    Work,
    /// An input snapshot's accounted bytes, [`MAX_SNAPSHOT_BYTES`].
    SnapshotBytes,
    /// An input snapshot's source records, [`MAX_SNAPSHOT_RECORDS`].
    SnapshotRecords,
    /// An input snapshot's reference edges, [`MAX_SNAPSHOT_REFERENCES`].
    SnapshotReferences,
    /// A result's accounted bytes, [`MAX_RESULT_BYTES`].
    ResultBytes,
    /// A result's effective records, [`MAX_RESULT_RECORDS`].
    ResultRecords,
    /// A result's edges, [`MAX_RESULT_EDGES`].
    ResultEdges,
    /// A view's top-level cards, [`MAX_CANVAS_CARDS`].
    CanvasCards,
    /// A view's lines, [`MAX_CANVAS_LINES`].
    CanvasLines,
    /// A view's accounted bytes, [`MAX_CANVAS_BYTES`].
    CanvasBytes,
    /// The time a request may take, [`DEADLINE`], in milliseconds: only drawing a scene reaches it as
    /// a limit ([`Budget::until`]).
    Deadline,
}

impl Resource {
    /// The resource as a refusal names it ([`archforge_engine::ResourceLimit`]): `depth`, `work`,
    /// `snapshotBytes`, `snapshotRecords`, `snapshotReferences`, `resultBytes`, `resultRecords`,
    /// `resultEdges`, `canvasCards`, `canvasLines` or `canvasBytes`.
    pub fn word(self) -> &'static str {
        match self {
            Resource::Depth => DEPTH,
            Resource::Work => WORK,
            Resource::SnapshotBytes => SNAPSHOT_BYTES,
            Resource::SnapshotRecords => SNAPSHOT_RECORDS,
            Resource::SnapshotReferences => SNAPSHOT_REFERENCES,
            Resource::ResultBytes => RESULT_BYTES,
            Resource::ResultRecords => RESULT_RECORDS,
            Resource::ResultEdges => RESULT_EDGES,
            Resource::CanvasCards => CANVAS_CARDS,
            Resource::CanvasLines => CANVAS_LINES,
            Resource::CanvasBytes => CANVAS_BYTES,
            Resource::Deadline => DEADLINE_WORD,
        }
    }

    /// What the resource counts, in an agent's message, after the number reached:
    /// "levels of ownership or nesting", "units of rule work", and so on.
    pub fn counted(self) -> &'static str {
        match self {
            Resource::Depth => "levels of ownership or nesting",
            Resource::Work => "units of rule work",
            Resource::SnapshotBytes => "accounted bytes of the model read",
            Resource::SnapshotRecords => "source records of the model read",
            Resource::SnapshotReferences => "reference edges of the model read",
            Resource::ResultBytes => "accounted bytes of the effective result",
            Resource::ResultRecords => "records of the effective result",
            Resource::ResultEdges => "edges of the effective result",
            Resource::CanvasCards => "cards in one view",
            Resource::CanvasLines => "lines in one view",
            Resource::CanvasBytes => "bytes in one view",
            Resource::Deadline => "milliseconds of the request's time",
        }
    }
}

/// [`Resource::Depth`] as a refusal names it.
pub const DEPTH: &str = "depth";
/// [`Resource::Work`] as a refusal names it.
pub const WORK: &str = "work";
/// [`Resource::SnapshotBytes`] as a refusal names it.
pub const SNAPSHOT_BYTES: &str = "snapshotBytes";
/// [`Resource::SnapshotRecords`] as a refusal names it.
pub const SNAPSHOT_RECORDS: &str = "snapshotRecords";
/// [`Resource::SnapshotReferences`] as a refusal names it.
pub const SNAPSHOT_REFERENCES: &str = "snapshotReferences";
/// [`Resource::ResultBytes`] as a refusal names it.
pub const RESULT_BYTES: &str = "resultBytes";
/// [`Resource::ResultRecords`] as a refusal names it.
pub const RESULT_RECORDS: &str = "resultRecords";
/// [`Resource::ResultEdges`] as a refusal names it.
pub const RESULT_EDGES: &str = "resultEdges";
/// [`Resource::CanvasCards`] as a refusal names it.
pub const CANVAS_CARDS: &str = "canvasCards";
/// [`Resource::CanvasLines`] as a refusal names it.
pub const CANVAS_LINES: &str = "canvasLines";
/// [`Resource::CanvasBytes`] as a refusal names it.
pub const CANVAS_BYTES: &str = "canvasBytes";
/// [`Resource::Deadline`] as a refusal names it.
pub const DEADLINE_WORD: &str = "deadline";

/// A limit reached: the resource, the value the request would have reached and the cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitReached {
    pub resource: Resource,
    pub attempted: u64,
    pub cap: u64,
}

/// Why a cancellable request stopped: a limit reached, or cancelled, which is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// A limit reached, which trying again reaches as well.
    Limit(LimitReached),
    /// The request was cancelled: whatever it had found is dropped, and no limit was reached.
    Cancelled,
}

impl From<LimitReached> for Stopped {
    /// The limit reached, as what stopped the request.
    fn from(limit: LimitReached) -> Stopped {
        Stopped::Limit(limit)
    }
}

/// The caps one request runs under: the design's by default ([`Limits::DESIGN`]); a test takes
/// smaller ones, as `Limits { result_records: 3, ..Limits::DESIGN }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub depth: u64,
    pub work: u64,
    pub snapshot_bytes: u64,
    pub snapshot_records: u64,
    pub snapshot_references: u64,
    pub result_bytes: u64,
    pub result_records: u64,
    pub result_edges: u64,
    pub canvas_cards: u64,
    pub canvas_lines: u64,
    pub canvas_bytes: u64,
    pub deadline: Duration,
}

impl Default for Limits {
    /// The design's caps, [`Limits::DESIGN`].
    fn default() -> Self {
        Limits::DESIGN
    }
}

impl Limits {
    /// The design's caps: every `MAX_` constant of this module and [`DEADLINE`].
    pub const DESIGN: Limits = Limits {
        depth: MAX_DEPTH,
        work: MAX_WORK,
        snapshot_bytes: MAX_SNAPSHOT_BYTES,
        snapshot_records: MAX_SNAPSHOT_RECORDS,
        snapshot_references: MAX_SNAPSHOT_REFERENCES,
        result_bytes: MAX_RESULT_BYTES,
        result_records: MAX_RESULT_RECORDS,
        result_edges: MAX_RESULT_EDGES,
        canvas_cards: MAX_CANVAS_CARDS,
        canvas_lines: MAX_CANVAS_LINES,
        canvas_bytes: MAX_CANVAS_BYTES,
        deadline: DEADLINE,
    };

    /// The cap on `resource`.
    pub fn cap(&self, resource: Resource) -> u64 {
        match resource {
            Resource::Depth => self.depth,
            Resource::Work => self.work,
            Resource::SnapshotBytes => self.snapshot_bytes,
            Resource::SnapshotRecords => self.snapshot_records,
            Resource::SnapshotReferences => self.snapshot_references,
            Resource::ResultBytes => self.result_bytes,
            Resource::ResultRecords => self.result_records,
            Resource::ResultEdges => self.result_edges,
            Resource::CanvasCards => self.canvas_cards,
            Resource::CanvasLines => self.canvas_lines,
            Resource::CanvasBytes => self.canvas_bytes,
            Resource::Deadline => millis(self.deadline),
        }
    }

    /// Refuses an `attempted` count of `resource` past its cap; the cap itself is still within it.
    pub fn check(&self, resource: Resource, attempted: u64) -> Result<(), LimitReached> {
        let cap = self.cap(resource);
        if attempted <= cap {
            return Ok(());
        }
        Err(LimitReached { resource, attempted, cap })
    }
}

/// Refuses a `level` deeper than [`MAX_DEPTH`]; the level at the cap is still entered.
pub fn depth(level: u64) -> Result<(), LimitReached> {
    Limits::DESIGN.check(Resource::Depth, level)
}

/// The work one request has spent, out of its cap; every step of every resolver it runs spends
/// from the same budget. A cancellable one ([`Budget::cancellable`]) also reads the request's
/// cancel flag, borrowed for `'c`, as [`Budget::tick`] spends.
#[derive(Debug, Clone)]
pub struct Budget<'c> {
    spent: u64,
    cap: u64,
    /// The units spent since the cancel flag was last read.
    unread: u64,
    cancel: Option<&'c AtomicBool>,
    /// When the work started and the time it may take, once it is given one ([`Budget::until`]).
    until: Option<(Instant, Duration)>,
}

impl Default for Budget<'static> {
    /// A budget with nothing spent, out of [`MAX_WORK`], that is never cancelled.
    fn default() -> Self {
        Budget::new()
    }
}

impl Budget<'static> {
    /// A budget with nothing spent, out of [`MAX_WORK`], that is never cancelled: it borrows no
    /// flag, so it is a `Budget<'static>`.
    pub fn new() -> Budget<'static> {
        Budget { spent: 0, cap: MAX_WORK, unread: 0, cancel: None, until: None }
    }
}

impl<'c> Budget<'c> {
    /// A budget with nothing spent, out of `limits`' work, cancelled once `cancel` is set, as a
    /// job's cancel flag is.
    pub fn cancellable(limits: &Limits, cancel: &'c AtomicBool) -> Budget<'c> {
        Budget { spent: 0, cap: limits.work, unread: 0, cancel: Some(cancel), until: None }
    }

    /// The units spent so far.
    pub fn spent(&self) -> u64 {
        self.spent
    }

    /// Spends `units`, or refuses when they would take the spending past the cap, with nothing
    /// spent: the cap itself is still within the budget. It reads no cancel flag.
    pub fn spend(&mut self, units: u64) -> Result<(), LimitReached> {
        let attempted = self.spent.saturating_add(units);
        if attempted > self.cap {
            return Err(LimitReached { resource: Resource::Work, attempted, cap: self.cap });
        }
        self.spent = attempted;
        Ok(())
    }

    /// Reads the cancel flag now, whatever the units unread, and stops as cancelled when it is set:
    /// where a request starts, so one cancelled already stops there even when it does less than
    /// [`CANCEL_EVERY`] units of work. A budget that is never cancelled goes on.
    pub fn check(&mut self) -> Result<(), Stopped> {
        if self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Stopped::Cancelled);
        }
        self.in_time()?;
        self.unread = 0;
        Ok(())
    }

    /// Gives the work from now on `allowed` from `started`: past it, [`Budget::check`] and
    /// [`Budget::tick`] stop it as a limit reached on [`Resource::Deadline`], read where they read
    /// the cancel flag, so within [`CANCEL_EVERY`] units of it. A scene's drawing is given the part
    /// of its request's deadline that is left for it.
    pub fn until(&mut self, started: Instant, allowed: Duration) {
        self.until = Some((started, allowed));
    }

    /// Refuses the work once the time it was given has passed: the milliseconds taken, out of
    /// those allowed.
    fn in_time(&self) -> Result<(), LimitReached> {
        let Some((started, allowed)) = self.until else { return Ok(()) };
        let taken = started.elapsed();
        if taken < allowed {
            return Ok(());
        }
        Err(LimitReached { resource: Resource::Deadline, attempted: millis(taken).max(millis(allowed).saturating_add(1)), cap: millis(allowed) })
    }

    /// Counts a read that spends nothing, a value of an element already paid for, toward the
    /// units unread: at [`CANCEL_EVERY`] of them the cancel flag and the time are read, as
    /// [`Budget::tick`] reads them, so a loop of such reads hears a stop too.
    pub fn look(&mut self) -> Result<(), Stopped> {
        self.unread = self.unread.saturating_add(1);
        if self.unread >= CANCEL_EVERY {
            self.check()?;
        }
        Ok(())
    }

    /// Spends `units` as [`Budget::spend`] does, and stops as cancelled, with nothing spent, when
    /// they bring the units unread to [`CANCEL_EVERY`] and the cancel flag is set: a cancel is seen
    /// within that much work. There too it stops once the time it was given has passed
    /// ([`Budget::until`]). A budget that is never cancelled and given no time only spends.
    pub fn tick(&mut self, units: u64) -> Result<(), Stopped> {
        let unread = self.unread.saturating_add(units);
        let due = unread >= CANCEL_EVERY;
        if due && self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Stopped::Cancelled);
        }
        if due {
            self.in_time()?;
        }
        self.spend(units)?;
        self.unread = if due { 0 } else { unread };
        Ok(())
    }
}

/// `time` in whole milliseconds, as a cap or a count of [`Resource::Deadline`] is.
fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
