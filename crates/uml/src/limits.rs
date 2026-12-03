//! The traversal limits of one request (design, "UML audit corrections", the limits table): at
//! most 256 ownership or nesting levels and 2,000,000 units of rule work. They are named here once
//! and come back in a [`LimitReached`] with the resource, the value attempted and the cap; reaching
//! one is a failure of the request, never a result that passes for complete.

/// The deepest ownership or nesting level a traversal enters.
pub const MAX_DEPTH: u64 = 256;

/// The units of rule work one request may spend.
pub const MAX_WORK: u64 = 2_000_000;

/// Which limit a request reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    /// Ownership or nesting levels, [`MAX_DEPTH`].
    Depth,
    /// Units of rule work, [`MAX_WORK`].
    Work,
}

impl Resource {
    /// The resource as a refusal names it ([`archforge_engine::ResourceLimit`]): `depth` or `work`.
    pub fn word(self) -> &'static str {
        match self {
            Resource::Depth => DEPTH,
            Resource::Work => WORK,
        }
    }
}

/// [`Resource::Depth`] as a refusal names it.
pub const DEPTH: &str = "depth";
/// [`Resource::Work`] as a refusal names it.
pub const WORK: &str = "work";

/// A limit reached: the resource, the value the request would have reached and the cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitReached {
    pub resource: Resource,
    pub attempted: u64,
    pub cap: u64,
}

/// Refuses a `level` deeper than [`MAX_DEPTH`]; the level at the cap is still entered.
pub fn depth(level: u64) -> Result<(), LimitReached> {
    if level <= MAX_DEPTH {
        return Ok(());
    }
    Err(LimitReached { resource: Resource::Depth, attempted: level, cap: MAX_DEPTH })
}

/// The work one request has spent, out of [`MAX_WORK`]; every step of every resolver it runs
/// spends from the same budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    spent: u64,
}

impl Default for Budget {
    /// A budget with nothing spent.
    fn default() -> Self {
        Budget::new()
    }
}

impl Budget {
    /// A budget with nothing spent.
    pub fn new() -> Budget {
        Budget { spent: 0 }
    }

    /// The units spent so far.
    pub fn spent(&self) -> u64 {
        self.spent
    }

    /// Spends `units`, or refuses when they would take the spending past [`MAX_WORK`], with nothing
    /// spent: the cap itself is still within the budget.
    pub fn spend(&mut self, units: u64) -> Result<(), LimitReached> {
        let attempted = self.spent.saturating_add(units);
        if attempted > MAX_WORK {
            return Err(LimitReached { resource: Resource::Work, attempted, cap: MAX_WORK });
        }
        self.spent = attempted;
        Ok(())
    }
}
