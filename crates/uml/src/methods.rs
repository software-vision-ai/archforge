//! UML's control methods (ADR 0006): what an agent asks of UML's work that runs past one frame,
//! listed here beside UML's command table, so the command-line tool offers them before Archforge
//! runs, and answered by UML's screens through the shell's agent hook. Every one only reads: none
//! changes the model, its revision or its undo history.

use archforge_engine::MethodSpec;

/// `uml.package.effective.request`: asks for a package's effective contents as the project shows
/// them.
pub const EFFECTIVE_REQUEST: &str = "uml.package.effective.request";
/// `uml.package.effective.status`: how a request stands.
pub const EFFECTIVE_STATUS: &str = "uml.package.effective.status";
/// `uml.package.effective.cancel`: stops a request pending.
pub const EFFECTIVE_CANCEL: &str = "uml.package.effective.cancel";

/// The `request` parameter of the status and the cancel.
const REQUEST: &str = "request: integer; the request's number, as uml.package.effective.request gave it";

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
        label: "How a request for a package's effective contents stands: pending; ready, with what it was resolved from (project, package, revision or version), the receiving package's path, its counts and the handles of its first pages; or failed, with resourceLimit, deadlineExceeded, cancelled, unresolvedNamespaceResolution or expiredResult. A request the project no longer holds is refused as expiredResult",
        params: REQUEST,
        changes: false,
    },
    MethodSpec {
        name: EFFECTIVE_CANCEL,
        label: "Cancel a request for a package's effective contents while it is pending: it then reads failed with cancelled. Changes no model, revision or undo history",
        params: REQUEST,
        changes: false,
    },
];
