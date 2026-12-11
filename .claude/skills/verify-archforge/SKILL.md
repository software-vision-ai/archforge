---
name: verify-archforge
description: Drive a real, isolated Archforge desktop app (macOS) the way a user does and capture evidence that a change works. Use before calling any Archforge change done, to reproduce a bug in the running app, or when a plan's PR has a live check. Starts a throwaway instance with agent access on its own port and folders, drives it through the control channel, archforge-cli and computer-use clicks, screenshots the window, and cleans up without touching the person's own Archforge.
---

# Verify Archforge

Prove behaviour on the running application, not on a proxy. Unit tests and `cargo xtask ci` are
necessary; this is the live check that comes after them.

Everything goes through one helper, run from the repository root:

```sh
V=.claude/skills/verify-archforge/scripts/verify-archforge
$V            # prints its usage
```

It is macOS only (it builds a dev `.app`, uses `screencapture` and System Events). On Linux or
Windows, say the live check was not run and why.

## Never touch the person's instance

The person runs their own Archforge with agent access on port **47000** (`.mcp.json`), with their
settings in `~/Library/Application Support/Archforge` and their projects in `~/Documents/Archforge`.
The helper refuses port 47000 and gives every run its own HOME. Do not drive 47000, do not use the
session's `mcp__archforge__*` tools for verification (they are bridged to 47000), and stop only the
pid the helper recorded.

## Launch

```sh
$V launch                # builds archforge and archforge-cli, then starts the run; prints its folder
$V launch --no-build     # reuse target/debug when it is already built from the code under test
```

A run lives in `plan/verify/<stamp>-<port>/` (`plan/` is ignored by git); `plan/verify/latest`
points at the newest. Other commands act on `latest`, or on `VERIFY_RUN=<run folder>`. The run holds:

- `home/`, the app's HOME: settings and control token under `Library/Application Support/Archforge`,
  projects under `Documents/Archforge`.
- `tmp`, a link to the run's TMPDIR in the system temp folder (Dolt's server folders; see Gotchas).
- `Archforge Verify.app`, a dev copy of `target/debug/archforge` and `archforge-cli` with bundle id
  `dev.archforge.verify`, so computer-use can be granted it and click it.
- `run.env` (port, pid, commit, binary hash), `app.log`, and `evidence/`.

Launch picks a free port from 47100 to 47999 and returns once the control channel answers a
request. That is the ready signal; a token file is not, because a killed instance leaves one behind.

The app starts on Home with no project. No control method creates or opens a project, so the first
step of most journeys is clicks (see Drive, "Clicks").

## Doctor

Run it first, and again whenever anything looks off:

```sh
$V doctor
```

It checks that the recorded pid is alive, is this run's dev bundle and listens on the run's port;
that the control channel answers; and that any open project lives inside the run's HOME. It warns
when the checkout's HEAD or uncommitted files changed since launch: relaunch to test current code.
Any `FAIL` means: do not drive this instance. Clean it up and launch again.

## Drive

Three ways, from most to least preferred.

**Model and app state: the control channel.** Each request is one line through `archforge-cli`:

```sh
$V app document.inspect                        # project, branch, open diagram, tabs, undo/redo, unsaved
$V exec uml.package.add '{"name":"Shop"}'      # one command (engine.execute)
$V batch steps.json                            # several commands as one undo step; "$0.id" refers back
$V app engine.undo '{}' ; $V app engine.redo '{}'
$V app app.save '{}'                           # gives {"ticket": N}; then:
$V app app.saved '{"ticket":N}'                # until "saving": false
$V app ui.inspect '{}'                         # the controls drawn now: id, kind, rect in window points
```

Methods: `engine.commands`, `engine.describe`, `engine.execute`, `engine.batch`, `engine.undo`,
`engine.redo`, `document.inspect`, `ui.inspect`, `app.save`, `app.saved`, and the
`uml.package.effective.*` reads. An unknown method answers with the full list. Find commands and
their exact parameters offline with
`target/debug/archforge-cli commands <filter>` and `target/debug/archforge-cli describe <command>`.
A parameter whose default is `null` must be given; any other takes its default when left out. The
`uml.package.effective.*` methods are not commands: read their parameters from the MCP bridge's
`tools/list` (`uml_package_effective_request`, ...).

**Agent access: the MCP bridge.** `$V mcp` runs `archforge-cli mcp --bridge <port>` for the run on
stdin and stdout, so a journey can send JSON-RPC lines (initialize, `tools/list`, `tools/call`) and
check what an agent sees.

**Clicks: computer-use on the dev bundle.** Use this for what only the window does: creating or
opening a project, opening a diagram tab, dialogs, anything a user does that has no command.

1. `request_access` for `dev.archforge.verify` once per session.
2. `app_screenshot` the app; note the coordinate frame's width it reports.
3. `$V where <control-id> <frame-width>` prints the control's `app_click_coordinate`. Control ids
   come from `$V app ui.inspect '{}'` and are the automation ids the code gives (`home.start.new-project`,
   `new-project.name`, `new-project.create`, `workspace.explorers.diagrams`,
   `workspace.header.project.0.close`, `home.recent.0`, ...).
4. `app_click`, `app_type` (with `mode: "replace"` for fields) or `app_batch` at that coordinate.
5. Read the result through the control channel (`document.inspect`, a command's read), not only from
   the picture.

Never synthesise clicks with AppleScript or `cliclick`: they move the person's pointer.

Creating a project, the step most journeys start with:

```text
$V where home.start.new-project <w>  -> app_click
$V where new-project.name <w>        -> app_click, app_type "<Name>" (mode replace)
$V where new-project.create <w>      -> app_click
then poll: $V app document.inspect until "open": true
```

## Evidence

Every proof goes to the run's `evidence/` and survives cleanup:

```sh
$V shot <name>                      # the window as evidence/<name>.png
$V note <name> <method> [json]      # one request's answer as evidence/<name>.json
$V exec ... > "$(readlink plan/verify/latest)/evidence/<name>.json"
```

Standards:

- Drive the path a user or an agent takes: commands, MCP tools, clicks. Never set state in a way a
  user cannot, and never call test-only code.
- Capture the action and the resulting state: the request or click, then a read of the result
  (a second, read-only view such as `diagram.get`, `uml.class.list` or `document.inspect`).
- For anything stored, prove it after a save, a close and a reopen, comparing `result` before and
  after. The undo history is empty after reopening, so leave it out of the comparison.
- For anything drawn, add a `shot` and look at it.
- Report each journey as PASS, FAIL or NOT RUN with the evidence paths. A journey that could not
  reach its starting state is a FAIL with the reason, never a pass by another route.

## Cleanup

```sh
$V cleanup
```

It sends SIGTERM to the run's own pid (SIGKILL after 10 s), stops any Dolt server started from the
run's TMPDIR, removes the stale control token, then deletes `home/`, the TMPDIR and the dev bundle.
It keeps `run.env`, `app.log` and `evidence/`. Use `$V stop` to stop without deleting. Release
computer-use (`app_release`) when done clicking.

After cleanup, check the evidence is still there before reporting. Delete old runs under
`plan/verify/` when they are no longer needed.

## Feature map

`features/README.md` indexes the journeys, one file per feature: what proves it, how to reach it,
the exact driving steps, and the traps. Drive the entry points a change touches. When a change adds
or alters a feature, update its file in the same change.

## Gotchas

- **Socket path limit.** Dolt's socket lives under TMPDIR; macOS refuses a Unix socket path longer
  than 103 bytes, and project creation fails with "the socket path ... is N bytes long". The helper
  keeps TMPDIR in the short system temp folder for this reason. Do not move it into the run folder.
- **No keychain in the run.** The run's HOME has no login keychain, so anything that reads the
  secure store fails with "A default keychain could not be found": a save *with a description*
  (it is checked against saved API keys), API keys in Settings, and Chat with an API key. Save with
  `app.save '{}'`. Journeys that need the secure store cannot run isolated yet; report them NOT RUN.
- **`view.open-diagram` opens no tab.** Through the control channel it answers OK, but with no tab
  open the window shows nothing and `document.inspect` reports `"diagram": null`. Open a diagram by
  double-clicking it in the Diagrams explorer.
- **`ui.inspect` lists only what is drawn**, and not every row: the explorer's tree rows have no
  ids. Home's recent list is below the fold in an 800-point-high window: scroll Home
  (`app_scroll`) before `where home.recent.0`. Click tree rows from a screenshot.
- **Click frame vs points.** `app_screenshot`'s coordinate frame can differ from the window's size
  in points (a 1316-wide frame for a 1422-point window). Always pass the frame width to `where`.
- **Positions move.** Dialogs and panels sit differently at other window sizes. Run `where` again
  after anything that resizes or relayouts the window.
- **The footer says "Agent access off"** even though the run has agent access; it is not a failed
  launch. The doctor is the check.
- **Shared bundle id.** Every run's app is `dev.archforge.verify`. With two runs at once, address
  the window by the `window_id` its `app_screenshot` gives, and check `document.inspect` on the
  right port.
- **Launch output after a crash.** If the app exits during start-up, launch prints the last lines
  of `app.log`; the run folder stays for reading.
