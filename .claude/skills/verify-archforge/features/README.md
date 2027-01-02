# Archforge verification map

The maintained source for verifying Archforge's user-facing behaviour on the running app. Read this
index, then use the matching feature file as the recipe. The steps are written with the macOS click
tools; SKILL.md, "Clicks", says what each is on Linux. `$V` is
`.claude/skills/verify-archforge/scripts/verify-archforge`, run from the repository root.

| Feature | File | Last proven |
|---|---|---|
| UML structure diagrams: packages, classes, relationships on a diagram, diagram types, objects and links in Models | [structure-diagrams.md](structure-diagrams.md) | 2026-12-10, end to end; SD-6 2026-12-13, headless with Release 0.15.0, not in the window; SD-9 2026-12-14, objects, Instances and links in Models in the window, on main ed150900, except Delete's dialog; SD-7 not run yet (its steps are written from the code and its window tests) |
| UML use case diagrams: one made of a package, a classifier or the project's root, its group in Diagrams, notes on it, the question before one or several elements it is of go, actors in Models, in Properties and as figures on several diagrams, use cases in Models, in Properties, through an agent and as ellipses on several diagrams, their includes through an agent and as dashed arrows, drawn and moved by hand, with the dialog where one would close a circle, and chosen by keyboard in the dialog that lists those of the diagram, moving a use case by hand through the dialog Move, components in Models, in Properties and through an agent, the line of an association between an actor and a use case, classes and components as system boundaries, typing that ends with its diagram, whether the diagram or Models has the keys, the Actor, Use case and System boundary tools with their form and the dialog that lists the systems, the systems that offer a use case, added and removed by hand | [use-case-diagrams.md](use-case-diagrams.md) | 2026-12-25, in the window on Linux: UC-1 to UC-7, light only, with save and reopen; UC-9 to UC-13 with the prepared project, saved and opened again, the list in dark too; UC-19 2026-12-28, in the window on Linux, with save and reopen, the rows in dark too, except the comparison; UC-20 2026-12-28, in the window on Linux at 1280 x 800, with save and reopen, the comparison and the earlier version, in dark too; UC-21 2026-12-29, in the window on Linux, with save and reopen and the comparison, in dark too; UC-22 and UC-23 not run yet (their steps are written from the code and its window tests); UC-24 2026-12-31, in the window on Linux, with save and reopen; in dark at 1000 x 600 a name taken, the list, the busy project and Create; UC-25 and UC-26 2026-12-31, in the window on Linux, with save and reopen, in dark too and at 1440 x 400 with the interface at 130%, the comparison light only; UC-27 2026-12-31, in the window on Linux with a project of 87 use cases, with save and reopen, an earlier version and the comparison, in dark too; UC-28 2026-12-31, in the window on Linux: the list, a class as owner, the refusals, the busy project, another branch, an older version and another project in light, a long and a scrolled list with save and reopen in dark at 1000 x 600; UC-29 2026-12-31, in the window on Linux, with save and reopen, an earlier version and a switch to another branch, in dark too; UC-30 2027-01-01, in the window on Linux, with save and reopen, an earlier version, the search, the comparison, two branches merged and Effective contents, in dark too, its menus also at 1000 x 420; UC-32 2027-01-01, in the window on Linux with associations that a file brought, with save and reopen, an earlier version and the comparison, the drawing, the refusals and the moved ends in dark; its ends at the stick figure from every side in both themes, the bends while they are dragged, the tool taken again where a line ends, a class diagram opened with it taken, and the hints at 1000 x 600 2027-01-01, in the window on Linux; UC-33 2027-01-01, in the window on Linux at 1000 x 600, an association that a file brought with it: the picks, a pick removed meanwhile, the refusal, Apply, and an earlier version, in dark too; UC-34 2027-01-01, in the window on Linux, English only, with save and reopen: Skills and the question in light, Properties and Working changes in dark too; UC-35 2027-01-02, in the window on Linux, with save and reopen, an earlier version, the comparison and an agent over MCP, in dark too; UC-36 2027-01-02, in the window on Linux, English only, with save and reopen: the drawing, a second one, the refusals, the dialog by Close, Enter and Escape, the moved ends and an agent's change during a drag in light, the dialog, the right-angled and curved lines and use cases dragged in from Models in dark, the longest names at 1000 x 600; Arrange, the word between use cases close together and under a name, the includes in, across and nested in a system boundary, what an agent reads of them and the curved lines of a class and an ER diagram, with save and reopen, in dark too; not the earlier version, the comparison and the Model menu; UC-37 2027-01-02, in the window on Linux, with 10,000 classes, another branch, an earlier version, double clicks and long names that differ only in the middle, in dark too; UC-38 2027-01-02, in the window on Linux, English only, with save and reopen: **+** and × by mouse and by keys, the dialog and an agent's change under it, and batches in light, the form, its list, a boundary removed meanwhile and an earlier version in dark, long names in both at 1000 x 600; UC-39 2027-01-02, in the window on Linux: by keys alone from an empty hand, the include and undo, the Enter that keeps a name, ends a filter or finds the menu open, and one during a drag in light, the refused ones, the keys that stay in the dialog, what an agent removes meanwhile and a diagram with one use case alone in dark, in German at 1000 x 700 and 640 x 400 |
| UML object diagrams: an object's card, its header and its values, the Object tool, dragging an object from Models, renaming and comparing it | [object-diagrams.md](object-diagrams.md) | 2026-12-16, in the window, the tool, the drag, reopen and comparison (2026-12-15 the rest), except zoomed out, the rename, Shift+Delete, the search and the Model menu; OD-13 2026-12-16, in the window, except the delete dialog; OD-15 2026-12-16, in the window; OD-27 2026-12-20, in the window; OD-29 and OD-30, the golden run of UML 2.5.1's Figures 9.28 to 9.32, 2026-12-20, in the window |
| Undo, redo, save, close and reopen | [save-and-reopen.md](save-and-reopen.md) | 2026-12-10, end to end |
| Branches merged on the command line: a merge that is not taken, the way back | [merged-branches.md](merged-branches.md) | 2026-12-23, in the window on Linux |
| A project changed outside Archforge while it is open: nothing written over it, the work kept in a new branch | [changed-outside.md](changed-outside.md) | 2026-12-24, in the window on Linux |
| Agent access over MCP | [agent-access.md](agent-access.md) | 2026-12-13, initialize, tools/list (with AA-6), inspect_document; AA-7 objects and links 2026-12-14, on main ed150900; AA-9 2026-12-28, on Linux, with the move and the description; AA-11 2027-01-01, on Linux; AA-13 2027-01-01, on Linux, with two branches merged to a circle |
| Package import, merge and Effective contents | [package-relationships.md](package-relationships.md) | not yet driven |
| ER diagrams: schemas, tables, columns, keys, relationships | [er-diagrams.md](er-diagrams.md) | not yet driven |

Objects and links in Models and Properties are SD-9 of structure-diagrams.md. Links between
object cards are in object-diagrams.md.

## Baseline preconditions

- A run started with `$V launch` and a clean `$V doctor`.
- A project created by clicks (SKILL.md, "Creating a project") and `document.inspect` reporting
  `"open": true` with a path inside the run's `home/`.
- computer-use granted `dev.archforge.verify` for the steps that click.
- Never the person's own instance on port 47000.

## Driving conventions

- Model changes go through `$V exec` or `$V batch`, one undo step per user-level action.
- Reads that prove a change are separate requests made after it (`diagram.get`, `uml.class.list`,
  `document.inspect`), saved with `> evidence/<name>.json` or `$V note`.
- Clicks use `$V where <control-id> <frame-width>` for coordinates. Tree rows have no ids: take
  them from a fresh `app_screenshot`.
- Restart from a new run rather than repairing a run another journey changed.

## Proof and skip reporting

- Each journey ends in PASS, FAIL or NOT RUN, with the evidence files named.
- Stored state is proven after save, close and reopen, comparing each read's `result`.
- Drawn state is proven with `$V shot` and looked at.
- A journey that cannot reach its preconditions is a FAIL with the unmet precondition. Do not
  report an entry point as verified through a different one.

## Feature entry contract

Each feature file starts with an H1 and one paragraph on the user-visible behaviour, then exactly
these H2s in order: `Sub-features`, `How to get to it (user POV)`, `Driving it with verify-archforge`
(starting with `Preconditions:`, then labelled steps pairing an action with its exact command and
the observable result), and `Gotchas`.
