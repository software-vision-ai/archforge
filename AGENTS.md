# Archforge agent guide

Archforge is a desktop modelling tool written in Rust. A person describes a software system as a
model and draws it on UML structure and use case diagrams and ER diagrams. The interface is egui, a
project is a Dolt database, and an external agent drives the running app through a control channel
and an MCP server.

`CONTRIBUTING.md` is the contributor guide. This file adds what an agent needs on top of it: where
code goes, what the gate refuses, and the traps of an agent's checkout.

## Done means the gate is green

```sh
cargo xtask ci
```

The gate runs format, lint, docs, test, assets, layers, portable, generated, kinds, and deny, in
that order, and stops at the first failure. GitHub does not run it on a pull request, so your run is
the one that counts. `cargo xtask help` lists every verb.

- The gate needs `dolt` 2.9 or a later 2.x on the PATH or its absolute path in `ARCHFORGE_DOLT`,
  `cargo-deny` 0.20.2, and the network.
- For a short loop, run one crate's tests with `cargo test --locked -p archforge-<crate> <test>`,
  or one check with `cargo xtask layers`, `cargo xtask kinds`, or `cargo xtask generated`.
- Run the whole gate before you report a change as done. Name every step you did not run.
- Run the whole gate before you open a pull request, and again after every repair and every merge of
  `main`, always before you push. First bring in the newest `main`, bring craft-fonts up to date, and
  commit everything, so that the gate sees what gets merged.

## Traps of an agent's checkout

- **Fonts in a worktree.** `.cargo/config.toml` sets `CRAFT_FONTS_DIR` to `../craft-fonts`,
  relative to the checkout. A worktree under `.claude/worktrees/` has no such folder. The build
  then draws with egui's bundled faces, and tests that measure text fail and look like
  regressions. In a worktree, set the variable on every cargo command:

  ```sh
  CRAFT_FONTS_DIR="$(git rev-parse --path-format=absolute --git-common-dir)/../../craft-fonts" cargo xtask ci
  ```

- **One build directory per checkout.** The task runner refuses a checkout other than the one it
  was built for. Leave `CARGO_TARGET_DIR` unset, or give each checkout its own.
- **The person's running app.** `.mcp.json` bridges the session's `archforge` MCP tools to the
  Archforge the person runs on port 47000. Those tools change the project the person has open.
  Use them only when the person asks for work on that model. To check a change, use the live
  check under [Making a change](#making-a-change).
- **Scratch output.** `plan/` is ignored by git. Screenshots, screens, and live-check runs go
  there.

## Where code goes

Dependencies between workspace crates point strictly down the layers. `TABLE` in
`xtask/src/layers.rs` is the source of truth. `cargo xtask layers` prints it and checks it.

| Layer | Crates | Holds |
|---|---|---|
| standalone | `names` | the rules for a name that becomes a file name |
| 3 | `engine` | the command engine and undo |
| 4 | `mof` | the MOF core: the object store and change sets |
| 5 | `core` | the shared core metamodel: the Model, folders, comments, tags, skills |
| 6 | `diagram` | the diagram metamodel and the generic diagram commands |
| 7 | `uml`, `er` | a notation's model crate: its metamodel, rules, and commands |
| 8 | `notations` | the notations composed, the one library crate that names them all |
| 9 | `shell-api` | what a notation's screens implement and may use from the shell |
| 10 | `uml-ui`, `er-ui` | a notation's screens crate |
| 11 | `ui-egui` | the shell: Home, the workspace, the canvas |
| 12 | `dolt`, `control`, `secrets` | host services, desktop only |
| 13 | `project`, `agents`, `mcp` | host services, desktop only |
| exempt | `apps/archforge`, `apps/archforge-cli`, `xtask` | the desktop app, the command-line tool with the MCP bridge, the task runner |

A library crate `<name>` is the package `archforge-<name>` in `crates/<name>/`. Its `README.md`
states its purpose, layer, binding rules, and public API. Read that README before you change the
crate. Update it in the same change when one of those four changes.

## No comments in code

Write none, doc comments included, in every language and file type but Markdown. The code itself is
the memory, and an old comment can lead to new faults. What a reader needs beyond the code goes into
the crate's `README.md` or `docs/`. Only lines that a tool acts on may stay:

- a `#!` line, and a linter or editor directive such as `# shellcheck disable=…`;
- the mark `// not a diagram kind: <what it is>`, which `cargo xtask kinds` reads;
- a doc comment that holds nothing but a code example, which `cargo test` runs;
- the `# Provenance:` line of a translated catalogue, which a test holds to its exact text.

## Rules the gate enforces

Each rule fails a gate step. Write to it from the start.

- **Production code never panics.** `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, and
  `unimplemented!` are denied outside tests, and `unsafe` is forbidden. Return a typed error.
  Every member's manifest says `[lints] workspace = true`.
- **Shared crates name no notation.** `ui-egui`, `shell-api`, `project`, and `archforge-cli` link
  no notation crate and hold no notation command name such as `uml.class.add`. Their tests use the
  fake notation, `archforge-notations` with the feature `testing`. Only `notations`, a notation's
  own screens crate, and the app link a model crate. Only the app links a screens crate.
- **The interface starts no process and opens no socket.** `shell-api`, `uml-ui`, `er-ui`, and
  `ui-egui` hold no `std::process` or `std::net` code. The host does that work through `Services`.
- **Every crate up to the shell builds for `wasm32-unknown-unknown`.** Clock, process, network,
  and environment access stay in the platform seams that `xtask/src/wasm.rs` lists.
- **Generated code comes from the XMI.** `crates/<name>/src/generated/` is written by
  `cargo xtask generate <name>` from `crates/core/core.xmi`, `crates/diagram/diagram.xmi`, or
  `crates/er/er.xmi`. Change the XMI and regenerate. UML's XMI is OMG's file in the folder
  `ARCHFORGE_SPECS_DIR` names. Without that folder the gate skips UML's generated check.
- **A diagram kind is written once.** Use the constant of the crate that defines the kind, such
  as `archforge_uml::STRUCTURE_DIAGRAM`, in place of the literal `"uml.structure"`. A literal with
  the same value that means something else carries the comment `// not a diagram kind: <what it
  is>`.
- **`Cargo.lock` moves only on purpose.** Every gate command runs `--locked`. Commit the lock
  with the dependency change that needs it. craft-libs moves only through `cargo xtask bump`, in a
  pull request of its own. A lock change that belongs to no feature gets a row in
  `docs/dependency-updates.md`. A new dependency must pass `deny.toml`.
- **Every interface string has a row in every language.** The catalogues are the TSV files in
  `crates/ui-egui/src/i18n/`, `crates/er-ui/src/i18n/er/`, and `crates/uml-ui/src/i18n/uml/`,
  keyed by the English text. The tests name the missing rows. Put a new row beside related rows.
  Say in the commit message which languages you machine-translated.
- **Assets carry attribution.** A file under `assets/` needs its row in `ATTRIBUTION.toml`.
  `cargo xtask assets` rewrites `ATTRIBUTION.md` from it.
- **Rustdoc warnings fail the docs step.** A broken or ambiguous doc link is a failure.

## Making a change

1. Make one focused change, with a test that fails without it.
2. For a change to the interface, run `cargo xtask shot` and `cargo xtask shot dark`, then look at
   the pictures under `plan/shots/`.
3. Run the gate until it is green.
4. For a change to behaviour, run the live check in `.claude/skills/verify-archforge/SKILL.md`.
   It drives an isolated copy of the app on its own port and folders, on macOS and Linux. On Linux
   it needs nobody at the screen. On Windows, report that the live check was not run. When the change
   adds or alters a feature, update that feature's file under
   `.claude/skills/verify-archforge/features/`.
5. Write the commit subject as `type(scope): summary (AR-123)`. The type is a Conventional
   Commits type, the scope is the crate's short name, and the issue key goes in when the work has
   one. Fill in `.github/pull_request_template.md` for the pull request.

## Where to read more

- **`CONTRIBUTING.md`.** The pull request flow, the two tiers of AI review, raising the Rust
  version, and the lock file rules in full.
- **`docs/manual/`.** The user manual, one chapter per area of the app. Read the chapter for the
  screen you change. `cargo xtask manual` renders it with its pictures.
- **`docs/design/`.** The design of chat storage and of versioning.
- **`docs/agent-runtimes/README.md`.** How Archforge runs Claude Code and Codex as child processes.
- **`docs/releasing.md` and `docs/release-checklist.md`.** Cutting a release.
- **Decision records.** Code and READMEs cite them as `forge-ux/adr/NNNN`. They live in the
  forge-ux repository, outside this checkout. The crate READMEs and `xtask/src/layers.rs` restate
  the rules that bind code.
