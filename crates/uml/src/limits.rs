use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAX_DEPTH: u64 = 256;

pub const MAX_WORK: u64 = 2_000_000;

pub const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SNAPSHOT_RECORDS: u64 = 100_000;
pub const MAX_SNAPSHOT_REFERENCES: u64 = 200_000;

pub const MAX_RESULT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_RESULT_RECORDS: u64 = 50_000;
pub const MAX_RESULT_EDGES: u64 = 100_000;

pub const MAX_CANVAS_CARDS: u64 = 5_000;
pub const MAX_CANVAS_LINES: u64 = 10_000;
pub const MAX_CANVAS_BYTES: u64 = 64 * 1024 * 1024;

pub const DEADLINE: Duration = Duration::from_secs(10);

pub const CANCEL_EVERY: u64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Depth,
    Work,
    SnapshotBytes,
    SnapshotRecords,
    SnapshotReferences,
    ResultBytes,
    ResultRecords,
    ResultEdges,
    CanvasCards,
    CanvasLines,
    CanvasBytes,
    Deadline,
}

impl Resource {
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

pub const DEPTH: &str = "depth";
pub const WORK: &str = "work";
pub const SNAPSHOT_BYTES: &str = "snapshotBytes";
pub const SNAPSHOT_RECORDS: &str = "snapshotRecords";
pub const SNAPSHOT_REFERENCES: &str = "snapshotReferences";
pub const RESULT_BYTES: &str = "resultBytes";
pub const RESULT_RECORDS: &str = "resultRecords";
pub const RESULT_EDGES: &str = "resultEdges";
pub const CANVAS_CARDS: &str = "canvasCards";
pub const CANVAS_LINES: &str = "canvasLines";
pub const CANVAS_BYTES: &str = "canvasBytes";
pub const DEADLINE_WORD: &str = "deadline";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitReached {
    pub resource: Resource,
    pub attempted: u64,
    pub cap: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    Limit(LimitReached),
    Cancelled,
}

impl From<LimitReached> for Stopped {
    fn from(limit: LimitReached) -> Stopped {
        Stopped::Limit(limit)
    }
}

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
    fn default() -> Self {
        Limits::DESIGN
    }
}

impl Limits {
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

    pub fn check(&self, resource: Resource, attempted: u64) -> Result<(), LimitReached> {
        let cap = self.cap(resource);
        if attempted <= cap {
            return Ok(());
        }
        Err(LimitReached { resource, attempted, cap })
    }
}

pub fn depth(level: u64) -> Result<(), LimitReached> {
    Limits::DESIGN.check(Resource::Depth, level)
}

#[derive(Debug, Clone)]
pub struct Budget<'c> {
    spent: u64,
    cap: u64,
    unread: u64,
    cancel: Option<&'c AtomicBool>,
    until: Option<(Instant, Duration)>,
}

impl Default for Budget<'static> {
    fn default() -> Self {
        Budget::new()
    }
}

impl Budget<'static> {
    pub fn new() -> Budget<'static> {
        Budget { spent: 0, cap: MAX_WORK, unread: 0, cancel: None, until: None }
    }
}

impl<'c> Budget<'c> {
    pub fn cancellable(limits: &Limits, cancel: &'c AtomicBool) -> Budget<'c> {
        Budget { spent: 0, cap: limits.work, unread: 0, cancel: Some(cancel), until: None }
    }

    pub fn spent(&self) -> u64 {
        self.spent
    }

    pub fn spend(&mut self, units: u64) -> Result<(), LimitReached> {
        let attempted = self.spent.saturating_add(units);
        if attempted > self.cap {
            return Err(LimitReached { resource: Resource::Work, attempted, cap: self.cap });
        }
        self.spent = attempted;
        Ok(())
    }

    pub fn check(&mut self) -> Result<(), Stopped> {
        if self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Stopped::Cancelled);
        }
        self.in_time()?;
        self.unread = 0;
        Ok(())
    }

    pub fn until(&mut self, started: Instant, allowed: Duration) {
        self.until = Some((started, allowed));
    }

    fn in_time(&self) -> Result<(), LimitReached> {
        let Some((started, allowed)) = self.until else { return Ok(()) };
        let taken = started.elapsed();
        if taken < allowed {
            return Ok(());
        }
        Err(LimitReached { resource: Resource::Deadline, attempted: millis(taken).max(millis(allowed).saturating_add(1)), cap: millis(allowed) })
    }

    pub fn look(&mut self) -> Result<(), Stopped> {
        self.unread = self.unread.saturating_add(1);
        if self.unread >= CANCEL_EVERY {
            self.check()?;
        }
        Ok(())
    }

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

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
