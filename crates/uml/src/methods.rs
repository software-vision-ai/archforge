//! UML's control methods (ADR 0006): what an agent asks of UML's work that runs past one frame,
//! and the pages of what it gave, listed here beside UML's command table, so the command-line tool
//! offers them before Archforge runs, and answered by UML's screens through the shell's agent
//! hook. Every one only reads: none changes the model, its revision or its undo history.

use archforge_engine::MethodSpec;

/// `uml.package.effective.request`: asks for a package's effective contents as the project shows
/// them.
pub const EFFECTIVE_REQUEST: &str = "uml.package.effective.request";
/// `uml.package.effective.status`: how a request stands.
pub const EFFECTIVE_STATUS: &str = "uml.package.effective.status";
/// `uml.package.effective.cancel`: stops a request pending.
pub const EFFECTIVE_CANCEL: &str = "uml.package.effective.cancel";
/// `uml.package.effective.members`: a page of a ready request's members.
pub const EFFECTIVE_MEMBERS: &str = "uml.package.effective.members";
/// `uml.package.effective.findings`: a page of a ready request's findings.
pub const EFFECTIVE_FINDINGS: &str = "uml.package.effective.findings";
/// `uml.package.effective.sources`: a page of the routes by which one member's sources contribute.
pub const EFFECTIVE_SOURCES: &str = "uml.package.effective.sources";

/// The `request` parameter of the status and the cancel.
const REQUEST: &str = "request: integer; the request's number, as uml.package.effective.request gave it";

/// The parameters of a page: `request`, then `$cursor`, the cursor's line, then `page_size`.
macro_rules! page_params {
    ($cursor:literal) => {
        concat!(
            "request: integer; the number of a ready request, as uml.package.effective.request gave it; refused as expiredResult when the project no longer holds it or no longer keeps its result: a later request replaced it, or the project shows another revision or version than it was resolved at, an edit, an undo or a redo since included\n",
            $cursor,
            "\npage_size: integer = 100, 1..100; the most entries the page holds"
        )
    };
}

/// UML's control methods, in the order an agent uses them.
pub const METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: EFFECTIVE_REQUEST,
        label: "Ask for a package's effective contents (its own, imported and merged elements and members, with their sources) as the project shows them: the version shown, else current work. Answers at once with the request's number and its state, pending, ready or failed; ask uml.package.effective.status until it is ready or failed",
        params: concat!(
            "package: string; the package's id, as the reads give it\n",
            "request: integer?; a request's number given earlier: while the project still holds it for this package as shown now, it is answered as it stands and nothing starts again; one it no longer holds is refused as expiredResult"
        ),
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_STATUS,
        label: "How a request for a package's effective contents stands: pending; ready, with what it was resolved from (project, package, revision or version), the receiving package's path, its counts and the handles of its first pages; or failed, with resourceLimit, deadlineExceeded, cancelled, unresolvedNamespaceResolution, invalidStoredModel (the model shown is an invalid stored model that still breaks its rules, so nothing ran) or expiredResult. A request the project no longer holds is refused as expiredResult",
        params: REQUEST,
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_CANCEL,
        label: "Cancel a request for a package's effective contents while it is pending: it then reads failed with cancelled. Changes no model, revision or undo history",
        params: REQUEST,
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_MEMBERS,
        label: "A page of the members of a ready request's elements (attributes, operations and literals; own, imported and merged), by owning path, then their sources' ids: each with its names, metatype, owning path, origins (local, imported, merged), the ids of its authored sources and pages.sources, the handle of the first page of its sources. With the total, the offset, the page size and next_cursor while members follow",
        params: page_params!(
            "cursor: string?; pages.members as uml.package.effective.status gave it, or the next_cursor of an earlier page of members, passed back as it was given; one of another request or revision is refused as expiredResult, one of another list refused; left out or null, the first page"
        ),
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_FINDINGS,
        label: "A page of a ready request's findings, by their first path, then their subjects: each with its rule, status, subjects (the sources' ids), paths and the revision it was read at. With the total, the offset, the page size and next_cursor while findings follow",
        params: page_params!(
            "cursor: string?; pages.findings as uml.package.effective.status gave it, or the next_cursor of an earlier page of findings, passed back as it was given; one of another request or revision is refused as expiredResult, one of another list refused; left out or null, the first page"
        ),
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_SOURCES,
        label: "A page of the routes by which each source contributes to one member of a ready request: each with the source's id, its package's id, its path, the revision it was read at and its route, the ids of the imports and merges from the receiving package to the source's package, in order. With the total, complete (false when a cap of the work cut the routes short, so more may follow than counted), the offset, the page size and next_cursor while routes follow or may follow; not complete with no next_cursor, a cap stopped the routes there, and asking again stops at the same place",
        params: page_params!(
            "cursor: string; a member's pages.sources as uml.package.effective.members gave it, or the next_cursor of an earlier page of its sources, passed back as it was given; one of another request or revision is refused as expiredResult, one of another list refused"
        ),
        changes: false,
    },
];
