---
name: verify-archforge
description: Drive a real, isolated Archforge desktop app (macOS and Linux) the way a user does and capture evidence that a change works. Use before calling any Archforge change done, to reproduce a bug in the running app, or when a plan's PR has a live check. Starts a throwaway instance with agent access on its own port and folders, drives it through the control channel, archforge-cli and real clicks (computer-use on macOS, an invisible screen on Linux), screenshots the window, and cleans up without touching the person's own Archforge.
---

# Verify Archforge

Prove behaviour on the running application, not on a proxy. Unit tests and `cargo xtask ci` are
necessary; this is the live check that comes after them.

Everything goes through one helper, run from the repository root:

```sh
V=.claude/skills/verify-archforge/scripts/verify-archforge
$V            # prints its usage
```

It runs on macOS and Linux. On Windows, say the live check was not run and why.

- **macOS**: a dev `.app` on the person's screen, clicked with computer-use. Someone has to have
  the Mac unlocked and grant the access.
- **Linux**: the app runs on a screen of its own that nobody sees, a headless `sway`, and the helper
  sends the clicks and keys. Nobody has to be at the machine, nothing appears on the person's
  screen, and computer-use is not needed. It wants `sway`, `grim`, `wtype`, `python3` and `lsof`.
  If `cargo` is not found, put `~/.cargo/bin` on the PATH.

## Never touch the person's instance

The person runs their own Archforge with agent access on port **47000** (`.mcp.json`), with their
settings in `~/Library/Application Support/Archforge` (Linux: `~/.config/archforge`) and their
projects in `~/Documents/Archforge`.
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
  projects under `Documents/Archforge`. On Linux the settings are under `.config/archforge`.
- `tmp`, a link to the run's TMPDIR in the system temp folder (Dolt's server folders; see Gotchas).
- `Archforge Verify.app`, a dev copy of `target/debug/archforge` and `archforge-cli` with bundle id
  `dev.archforge.verify`, so computer-use can be granted it and click it. On Linux, `bin/` with the
  two programs.
- `run.env` (port, pid, commit, binary hash), `app.log`, `evidence/`, and on Linux `screen.log`, what
  the virtual screen said.

On Linux the window fills the virtual screen, 1440x900 unless `launch --size WxH` says otherwise.

Launch picks a free port from 47100 to 47999 and returns once the control channel answers a
request. That is the ready signal; a token file is not, because a killed instance leaves one behind.

The app starts on Home with no project. No control method creates or opens a project, so the first
step of most journeys is clicks (see Drive, "Clicks").

## Doctor

Run it first, and again whenever anything looks off:

```sh
$V doctor
```

It checks that the recorded pid is alive, is this run's copy of the app and listens on the run's port;
on Linux, that its window fills the virtual screen, which has a mouse and a keyboard;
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

**Clicks.** Use them for what only the window does: creating or opening a project, opening a diagram
tab, dialogs, anything a user does that has no command. Read the result through the control channel
(`document.inspect`, a command's read), not only from the picture. Control ids come from
`$V app ui.inspect '{}'` and are the automation ids the code gives (`home.start.new-project`,
`new-project.name`, `new-project.create`, `workspace.explorers.diagrams`,
`workspace.header.project.0.close`, `home.recent.0`, ...).

*On Linux, the helper clicks.* Points are window points, which are the pixels of a `shot`:

```sh
$V click new-project.name                 # a control by its id
$V click 140 276 --double                 # a point, such as a tree row read off a shot
$V click 580 445 --right                  # its context menu
$V click 950 645 --with shift             # add to the selection
$V drag 950 445 950 645                   # move a card, draw a line, rubber-band
$V scroll 760 380 down 3                  # wheel notches; --with is for click and drag only
$V move 760 380                           # hover
$V type --replace "Bücher & Shop"         # into the focused field, any Unicode text
$V key ctrl+s ; $V key Return ; $V key F2 # shortcuts: ctrl where the Mac has cmd
```

The feature files are written with the macOS tools. Read them on Linux as:

| In a feature file | On Linux |
|---|---|
| `$V where <id> <w>` → `app_click` | `$V click <id>` |
| `app_screenshot`, then a click at a point | `$V shot <name>`, read the picture, `$V click X Y` |
| `app_type` (mode replace) | `$V type --replace "<text>"` |
| `app_drag`, `app_scroll`, `app_key` | `$V drag`, `$V scroll`, `$V key` |
| Cmd | ctrl |

*On macOS, computer-use on the dev bundle.*

1. `request_access` for `dev.archforge.verify` once per session.
2. `app_screenshot` the app; note the coordinate frame's width it reports.
3. `$V where <control-id> <frame-width>` prints the control's `app_click_coordinate`.
4. `app_click`, `app_type` (with `mode: "replace"` for fields) or `app_batch` at that coordinate.

Never synthesise clicks with AppleScript or `cliclick`: they move the person's pointer.

Creating a project, the step most journeys start with:

```text
$V where home.start.new-project <w>  -> app_click
$V where new-project.name <w>        -> app_click, app_type "<Name>" (mode replace)
$V where new-project.create <w>      -> app_click
then poll: $V app document.inspect until "open": true
On Linux: $V click home.start.new-project ; $V click new-project.name ;
          $V type --replace "<Name>" ; $V click new-project.create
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
run's TMPDIR and on Linux the virtual screen, removes the stale control token, then deletes `home/`,
the TMPDIR and the app's copy. It keeps `run.env`, the logs and `evidence/`. Use `$V stop` to stop without deleting. Release
computer-use (`app_release`) when done clicking.

After cleanup, check the evidence is still there before reporting. Delete old runs under
`plan/verify/` when they are no longer needed.

## Feature map

`features/README.md` indexes the journeys, one file per feature: what proves it, how to reach it,
the exact driving steps, and the traps. Drive the entry points a change touches. When a change adds
or alters a feature, update its file in the same change.

## Gotchas

- **Linux: a closed project does not reopen.** With `/tmp` on another disk than the project, as on
  Arch, where it is in memory, Dolt leaves an empty `.dolt/tmp` in the project folder, and Archforge
  then refuses the project: "carries server settings (.dolt/tmp) Archforge does not use". That is a
  bug of the app, seen 2026-12-23 on 830e459d: report it, do not work around it silently. To check
  what comes after a reopen anyway, launch with `TMPDIR=$HOME/.cache $V launch` and say so.
- **Linux: no file dialogs, no keyring.** The run has no session bus, so the system's file dialog
  (Open project..., Browse files, Pin a folder) and the secure store are out of reach. Report
  journeys that need them NOT RUN.
- **Linux is not the Mac.** The menu bar, the keychain, Cmd shortcuts and Metal drawing are only
  checked on macOS. When a change touches one of them, say that the Linux check does not cover it.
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
