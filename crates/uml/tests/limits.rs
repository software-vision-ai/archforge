//! The limits of one request (AR-643): every cap the design names, each refused one past it and
//! never at it, naming the resource, the value attempted and the cap; smaller caps for tests; a
//! cancel seen within 256 units of work, which is never a limit reached; and a budget made as
//! before, which is never cancelled.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use archforge_uml::limits::{Budget, CANCEL_EVERY, LimitReached, Limits, MAX_WORK, Resource, Stopped};

/// Every resource but depth and work, with its word and the design's cap.
const NEW: [(Resource, &str, u64); 9] = [
    (Resource::SnapshotBytes, "snapshotBytes", 64 * 1024 * 1024),
    (Resource::SnapshotRecords, "snapshotRecords", 100_000),
    (Resource::SnapshotReferences, "snapshotReferences", 200_000),
    (Resource::ResultBytes, "resultBytes", 64 * 1024 * 1024),
    (Resource::ResultRecords, "resultRecords", 50_000),
    (Resource::ResultEdges, "resultEdges", 100_000),
    (Resource::CanvasCards, "canvasCards", 5_000),
    (Resource::CanvasLines, "canvasLines", 10_000),
    (Resource::CanvasBytes, "canvasBytes", 64 * 1024 * 1024),
];

/// Caps that differ from each other and from the design's, so each resource reads its own.
const SMALL: Limits = Limits {
    depth: 3,
    work: 5,
    snapshot_bytes: 7,
    snapshot_records: 11,
    snapshot_references: 13,
    result_bytes: 17,
    result_records: 19,
    result_edges: 23,
    canvas_cards: 29,
    canvas_lines: 31,
    canvas_bytes: 37,
    deadline: Duration::from_millis(50),
};

/// Every resource with its cap in [`SMALL`].
const SMALL_CAPS: [(Resource, u64); 11] = [
    (Resource::Depth, 3),
    (Resource::Work, 5),
    (Resource::SnapshotBytes, 7),
    (Resource::SnapshotRecords, 11),
    (Resource::SnapshotReferences, 13),
    (Resource::ResultBytes, 17),
    (Resource::ResultRecords, 19),
    (Resource::ResultEdges, 23),
    (Resource::CanvasCards, 29),
    (Resource::CanvasLines, 31),
    (Resource::CanvasBytes, 37),
];

/// Each new cap of the design passes one below it and at it, and refuses one past it, naming the
/// resource, the value attempted and the cap; the default caps are the design's, with its 10 s.
#[test]
fn each_design_cap_holds_at_the_cap_and_refuses_one_past_it() {
    let limits = Limits::default();
    assert_eq!(limits, Limits::DESIGN);
    assert_eq!(limits.deadline, Duration::from_secs(10));
    for (resource, word, cap) in NEW {
        assert_eq!((resource.word(), limits.cap(resource)), (word, cap));
        assert_eq!(limits.check(resource, cap - 1), Ok(()), "{word}");
        assert_eq!(limits.check(resource, cap), Ok(()), "{word}");
        assert_eq!(limits.check(resource, cap + 1), Err(LimitReached { resource, attempted: cap + 1, cap }), "{word}");
    }
}

/// Smaller caps for a test are each read for their own resource only, the cap still within it;
/// each resource is worded and counted apart from every other.
#[test]
fn smaller_caps_are_each_read_for_their_own_resource() {
    let words: BTreeSet<&str> = SMALL_CAPS.iter().flat_map(|(resource, _)| [resource.word(), resource.counted()]).collect();
    assert_eq!(words.len(), 2 * SMALL_CAPS.len(), "{words:?}");
    assert_eq!((Resource::Depth.counted(), Resource::Work.counted()), ("levels of ownership or nesting", "units of rule work"));
    for (resource, cap) in SMALL_CAPS {
        assert_eq!(SMALL.check(resource, cap), Ok(()), "{}", resource.word());
        assert_eq!(SMALL.check(resource, cap + 1), Err(LimitReached { resource, attempted: cap + 1, cap }));
    }
    let one = Limits { result_records: 3, ..Limits::DESIGN };
    assert_eq!(one.check(Resource::ResultRecords, 4), Err(LimitReached { resource: Resource::ResultRecords, attempted: 4, cap: 3 }));
    assert_eq!(one.check(Resource::ResultEdges, 4), Ok(()));
}

/// A cancellable budget spends from its limits' work, and one past it is a limit, not a cancel.
#[test]
fn a_cancellable_budget_spends_from_its_limits_work() {
    let flag = AtomicBool::new(false);
    let mut budget = Budget::cancellable(&SMALL, &flag);
    assert_eq!((budget.tick(4), budget.tick(1), budget.spent()), (Ok(()), Ok(()), 5));
    let reached = LimitReached { resource: Resource::Work, attempted: 6, cap: 5 };
    assert_eq!((budget.tick(1), budget.spend(1), budget.spent()), (Err(Stopped::Limit(reached)), Err(reached), 5));
}

/// A cancel set before any work is seen on the tick that brings the work to 256 units, with
/// nothing of that tick spent; one set mid-run, within 256 units of it.
#[test]
fn a_cancel_is_seen_within_256_units() {
    assert_eq!(CANCEL_EVERY, 256);
    let flag = AtomicBool::new(true);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &flag);
    for _ in 0..255 {
        assert_eq!(budget.tick(1), Ok(()));
    }
    assert_eq!((budget.tick(1), budget.spent()), (Err(Stopped::Cancelled), 255));

    // 300 units unset: the flag is read at 256 and 44 units go unread before it is set.
    let flag = AtomicBool::new(false);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &flag);
    for _ in 0..300 {
        assert_eq!(budget.tick(1), Ok(()));
    }
    flag.store(true, Ordering::Relaxed);
    let mut after = 0;
    while budget.tick(1).is_ok() {
        after += 1;
    }
    assert_eq!((after, budget.spent()), (211, 511));
    assert!(after < CANCEL_EVERY);

    // A tick of more than 256 units reads the flag at once.
    let flag = AtomicBool::new(true);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &flag);
    assert_eq!((budget.tick(1_000), budget.spent()), (Err(Stopped::Cancelled), 0));
}

/// A check reads the cancel flag at once, with nothing spent, and starts the units unread again; a
/// budget never cancelled always passes it.
#[test]
fn a_check_reads_the_cancel_flag_at_once() {
    let flag = AtomicBool::new(false);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &flag);
    assert_eq!(budget.tick(200), Ok(()));
    assert_eq!(budget.check(), Ok(()));
    flag.store(true, Ordering::Relaxed);
    assert_eq!(budget.tick(200), Ok(()), "200 units unread since the check");
    assert_eq!((budget.check(), budget.spent()), (Err(Stopped::Cancelled), 400));
    assert_eq!(Budget::new().check(), Ok(()));
}

/// Cancelled is not a limit reached: it names no resource, and a cancel due at the work cap
/// stops as cancelled while one not yet due lets the cap be reached.
#[test]
fn cancelled_is_not_a_resource_limit() {
    let words: Vec<&str> = SMALL_CAPS.iter().map(|(resource, _)| resource.word()).collect();
    assert!(!words.iter().any(|word| word.eq_ignore_ascii_case("cancelled")), "{words:?}");

    let flag = AtomicBool::new(true);
    let mut budget = Budget::cancellable(&Limits { work: 300, ..Limits::DESIGN }, &flag);
    assert_eq!(budget.tick(256), Err(Stopped::Cancelled));
    let mut budget = Budget::cancellable(&Limits { work: 100, ..Limits::DESIGN }, &flag);
    let reached = LimitReached { resource: Resource::Work, attempted: 101, cap: 100 };
    assert_eq!((budget.tick(100), budget.tick(1)), (Ok(()), Err(Stopped::Limit(reached))));
}

/// A budget made as before spends out of 2,000,000 units and is never cancelled, however much it
/// ticks.
#[test]
fn a_budget_made_as_before_is_never_cancelled() {
    for mut budget in [Budget::new(), Budget::default()] {
        for _ in 0..1_000 {
            assert_eq!(budget.tick(1), Ok(()));
        }
        assert_eq!(budget.tick(MAX_WORK - 1_000), Ok(()));
        let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
        assert_eq!((budget.tick(1), budget.spend(1), budget.spent()), (Err(Stopped::Limit(reached)), Err(reached), MAX_WORK));
    }
}

/// A read that spends nothing still counts toward the next cancel check: a cancel set after the
/// request started is seen at the `CANCEL_EVERY`th such read, with nothing spent, so a loop of
/// them, as over an operation's parameters' directions, hears it.
#[test]
fn a_cancel_is_seen_within_256_reads_that_spend_nothing() {
    let flag = AtomicBool::new(false);
    let mut budget = Budget::cancellable(&Limits::DESIGN, &flag);
    budget.check().unwrap();
    flag.store(true, Ordering::Relaxed);
    for _ in 1..CANCEL_EVERY {
        assert_eq!(budget.look(), Ok(()));
    }
    assert_eq!(budget.look(), Err(Stopped::Cancelled));
    assert_eq!(budget.spent(), 0);
}
