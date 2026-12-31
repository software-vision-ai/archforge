# AR-144: model versioning in 0.14.0 — workflow and decisions

**Decided by the owner on 2026-11-08:** Restore is in, forward-only; branches are in; merging and
remote collaboration are out; the project format stays at 3; starting new work from a version means
creating a branch there, and viewing a version stays read-only; the menus are File, Edit, View, Model,
Versions and Help, plus the macOS application menu and an in-window menu on Windows and Linux; a
version records the name from Settings when one is set; every other recommendation as written.

**Nothing in this document is built yet.** It is the workflow the stories under AR-143 build. Line
references are to `main` at `48e9679`. Dolt behaviour marked *measured* was run on a throwaway database
on a real `dolt sql-server`, version 2.7.2. (Archforge accepted 2.6.0 or later within major version 2
then. Since 2026-12-24 it accepts Dolt 2.9.0 or later within major version 2:
`crates/dolt/src/binary.rs:10`.) Jira: AR-143 to AR-154 and AR-20. Design:
`ArchforgeUx.figcraft`, page 01, frame 813, as a reference for the review layout; section 11 lists
the journeys still to draw.

Short file names: `lib.rs` is `crates/ui-egui/src/lib.rs` unless a path says otherwise, `model.rs` and
`chat.rs` are in `crates/project/src`, `session.rs` in `crates/engine/src`, `control.rs` in
`crates/ui-egui/src`, `projects.rs` in `apps/archforge/src`.

## In one page

- **One history.** A version is a commit Save makes. Nothing new is stored; the project format stays 3.
- **Save and Save version… are one operation.** ⌘S makes a version at once with an automatic
  description, as today. Save version… reviews the changes and takes a description you type.
- **Autosave never makes a version; undo never moves between versions.** Both keep today's meaning.
- **Viewing an earlier version is a read-only preview.** Unsaved work is handed over to be written first, as
  on every way out of it (section 1). The preview does not wait for that, and work that could not be written
  is told of back at current work. The preview itself writes nothing, and Dolt's checkout is not used at all:
  it refuses a commit (measured). Back to current work returns to the same selection, tabs and undo history.
- **Restore is forward-only.** It makes a new version equal to an old one and first keeps any unsaved
  work as a version. It rewinds nothing.
- **Branches are separate lines of work.** Each keeps its own versions, its own unsaved work and its own
  conversations. Switching never loses unsaved work; it stays on the branch it was made on. Undo starts
  fresh on the branch you arrive at.
- **There is no merging.** The interface says so plainly. Compare shows how two branches differ.
- **A conversation belongs to the branch it was started on** and shows only there. A new branch starts
  with none.
- **The control is not a slider**: a version chip in the project bar with older and newer steps and a
  keyboard list, plus the existing left-rail entry, renamed **Versions**.

| Word in the interface | What it does | How it reaches Dolt |
|---|---|---|
| *(nothing: autosave)* | Each edit reaches the project a moment later | Working set of the current branch |
| **Save** (⌘S) | A version now, automatic description | `DOLT_COMMIT` |
| **Save version…** (⇧⌘S) | The same, after a review and a description | The same `DOLT_COMMIT` |
| **Undo / Redo** | Steps through this session's edits on this branch | Nothing directly |
| **History** | The versions of the current branch | Reads |
| **View this version** | The whole workspace shows that version, read-only | Reads |
| **Back to current work** | Leaves viewing | Nothing |
| **Compare…** | Before and After between two states | Reads |
| **Restore this version…** | A new version with that content | Writes and commits, forward |
| **New branch…** | A separate line of work, from current work or a version | `DOLT_BRANCH` and writes |
| **Switch branch** | Shows another line of work | Reads; moves the connection |

---

## 1. What exists today

### Autosave

- Each frame `Shell::write_changes` freezes the session's store (`Store::freeze`, a bulk copy that
  builds no rows) and hands it to the host when `session.revision()` moved and no drag runs.
- One writer thread keeps one model per project, builds its rows from the frozen copy, and writes them
  after 300 ms of quiet (`apps/archforge/src/projects.rs`, `write_waiting`). A model that can't be
  turned into rows fails like a write: it stays waiting with the reason, Save and closing say it, and it
  is tried again with the next change or Save.
- `Project::write_model` compares the model's rows with those its tables hold and writes the ones that
  differ in one transaction, with no commit (`crates/project/src/writing.rs`). The rows of the last
  version written again write nothing and leave `dolt_status` empty (`crates/project/tests/model.rs`).
- With them it writes five tables that make a merge in Dolt whole or refused
  (`crates/project/src/held.rs`): `model_part`, one row for every element, which every reference to an
  element and every list's owner is a foreign key to, with a digest of the element's owner and claim;
  and `model_claim`, one row for everything that may exist once, such as a name in its owner or a
  diagram's type. A merge that would keep a reference to an element the other branch removed, or two
  of what may exist once, is refused, and so is one of an element to which one branch gave another
  owner and the other a name or yet another owner, a name that changes only in case among them: the
  digest holds a claimed name as spelled, while the claim ignores case. `CALL DOLT_MERGE` over a
  connection that commits each statement then changes nothing. `dolt merge` on the command line
  stays in progress until `dolt merge --abort` on that branch: until then the branch is not opened, and
  after it both branches are as they were.
- What two branches add to one list merges. A list of parts has no table of its own: each element's row
  of `model_part` holds its owner and, in one cell, its place: the owner, the list and a rank. The
  entries of a list are read in the order of rank and id, so both directions of a merge give one order,
  and an addition to a list that takes additions changes no other row. In a list decided as a whole a
  rank is the entry's position, and a command that adds, moves or removes an entry writes each whose
  position changed: two branches that end with one such list have the same rows of it, whichever entries
  each of them moved. The third table, `model_order`, has one row for each mark
  (`crates/mof/src/places.rs`): of a list whose order was changed, or, where the list is decided as a
  whole, anything in it, and one of who owns whom. A mark is a digest of the one before it and of the
  step, so two branches that did the same agree and two that did different things conflict. So do two
  that both move the same entry to the end of a list that takes additions, when one of them had added
  another entry before: they give it different ranks. Each notation says of each list whether additions
  merge, whether it has an order, or whether it is decided as a whole (`lists.rs` of its model
  crate). Ranks and marks are taken in the command's own undo step, so undo and redo write back the rows
  that were there.
- The last two hold what one element says of another. `model_anchor` has the digest of `model_part`
  once more for each package and each stereotype, and `model_rest` one row for each element that is
  what it is by one of them: a primitive type called like a built-in one by its package, and an
  extension by its stereotype. The row refers to the id and the digest together, so where one branch
  renames or moves a package while the other adds the type Integer to it, Dolt refuses the merge. The
  notations say what rests on what (`claims.rs` of the model crate).
- A step that makes a thing only where there is none yet, or in the place of another, gives it an id
  fixed by the step (`Store::create_once`): the UML library and its metaclasses, a unique constraint
  made by a column's flag, and the relationship and the lines a mapping table is collapsed into. Two
  branches that take the step make one row. The id stands for exactly what the step acts on: a flag's
  constraint that gets other columns goes on under a new id (`er.unique.set`), and a mapping table that
  was restored and given other ends collapses into another relationship.
- A sixth table, `model_work`, keeps unsaved work whole beside a merge (`crates/project/src/work.rs`).
  Dolt refuses a merge beside unsaved changes only when a table they are in differs between the last
  versions of the two branches, so a merge could remove a class that an unsaved attribute has as its
  type. Every write that leaves the model with unsaved work puts a new random mark in the table, in the
  transaction of its rows. A merge that changes the model then changes that table too, and Dolt refuses
  it beside work. A write that leaves nothing unsaved, as an undo, puts back the marks of the last
  version. The mark is new each time because a project's folder can be copied with its work: with one
  mark kept, both copies could save different versions under it. Settings and conversations are no
  work.
- A merge is judged before a branch with it is read (`crates/project/src/judge/`): on opening, on
  switching, and on comparing with or branching from another branch. Section 8 says how.
- The rows are written with the database's foreign key checks off, after a look at the whole model that
  every element a row refers to is there: with them on, the database looks for the rows that refer to
  each row that goes, which took seconds for a large removal.
- A table first used since the last version is removed again with its last row, and its name from
  `model_tables`, so an edit and its undo leave nothing unsaved.
- Whether the project is unsaved is what a Save would commit, the working set against the last
  version: what a failed Save left staged counts for nothing (`dolt_diff_summary` is read when
  anything is staged). A model table the last version lacks and `model_tables` does not name is
  needed by nothing. A failed write leaves one empty and takes it away again; `dolt reset --hard` and
  `dolt stash` leave one with its rows. The next preparation of the model takes away what is left, once it
  has seen that no merge is unfinished and that every table under a name of the model's has the columns
  Archforge gives it. One `model_tables` does not name has to have Archforge's whole definition, key,
  types and defaults too, but for the foreign keys. So has one that is there under the name of
  `model_tables` or of a table that holds the model together before the model is prepared for the first
  time. Any other is somebody else's, and the project is refused as it is.
- A merge that leaves the model as it is, as one that brings a conversation, goes through beside
  unsaved work only while the branch has no version of the model of its own since the two parted. With
  one, `model_work` differs between the two, and Dolt refuses that merge too. Nothing changes, and it
  goes through once the work is saved.
- A conversation can stop a merge in the same way. A question is committed with its answer, so when
  Archforge ends in between, it is in the chat tables and in no version. Saving does not take those
  tables. Opening the project commits it on the branch it opens on, and closing the project or
  switching commits it on the branch that is left.
- Where a merge goes through beside unsaved work, Dolt drops the foreign keys of every table no version
  has. Preparing the model looks for each key by its name and puts back the missing ones. When a row
  refers to something that is gone, the project isn't opened, and the message says what kind of element
  it is and that the way back is before the last merge. Dolt checks no foreign key of unsaved work beside
  a merge, so this is looked at in the rows too, where the key is still there.
- So the Dolt working set is the current work.

### Changes from outside

Something else can change the database while the project is open (AR-1028): `dolt merge` refuses to run
beside the project's server, but `dolt sql -q "CALL DOLT_MERGE(…)"` and any database program get in.
Archforge writes nothing over such a change (`crates/project/src/outside.rs`).

- **What is compared.** `DOLT_HASHOF_TABLE` of each table `model_tables` names and of the seven tables of
  Archforge's own, and whether a merge is unfinished. A version by hand of the very work that is there gives
  the same hashes. So do an edit and its undo, when nothing was unsaved before the edit. Conversations,
  `settings` and the newest version are not compared, as Archforge changes them beside the model.
- **What it goes by.** One state per project: those hashes, and a version proven to hold the work of then
  or an earlier state of it (below). It is taken over only with rows that go on screen, on opening and on a
  change of branch. The look, the rows and whether they are saved are of one state: all are read in one
  transaction, and the merges are judged for the version it was at. The places come over a second
  connection, whose transaction must see the same hashes, or both start again, five times at most. What
  comes in after that is not in the rows, and the next look finds it. When a table was missing for a
  moment, both are refused. Afterwards it follows Archforge's own writes. A reading for a restore or a new
  branch takes nothing over, and looks for a change in the transaction it reads in. So does opening a
  project that is open already: the window goes on showing the tab it has, so with the state taken over,
  the next edit there would be written over the change. The window hears of the change all the same, as
  when an edit finds it.
- **An edit** looks, writes its rows, reads the new hashes and commits, in one transaction. A transaction
  sees the database as it was at `START TRANSACTION`, the tables' hashes and `dolt_merge_status` too. When
  a table is missing, the look comes first, then the table is made, and the write starts again. Tables that
  go are named in one `DROP TABLE` at the end, which commits the transaction or is refused as a whole.
- **A row in a table of the model that `model_tables` does not name** is nobody's work here, as Archforge
  names a table with the first row it writes there. The hashes do not show it, so every write looks for one
  and is refused beside it. What a refused write or Don't save leaves is taken away by one rule: only tables
  that are there, hold no row and are not named, looked at and dropped in one transaction. Preparing the
  model on opening is the exception (AR-1039).
- **A save** looks, unstages, finds the changed tables, stages them by name and commits. Unstaging
  (`CALL DOLT_RESET()`) ends a transaction (measured on 2.9.0), so the save starts another one after it and
  looks again. Then it reads the hashes of the version it made, which the answer of `DOLT_COMMIT` names, over
  `project/<version>`. Only when they are the ones it looked at is the work saved, whatever came on top of
  that version since. After a commit that failed or whose answer was lost, a newest version that moved
  proves a save only with all of the work in it and none unsaved. With nothing unsaved on screen, Save does
  nothing and does not look: the work is in a version, and the next edit notices a change.
- **An answer that was lost.** Both states count until the next look, which keeps the one it finds. Before
  that look the connection is ended, and the server no longer lists it, so nothing arrives late.
- **Conversations** are written row by row over nothing. Their commit waits while a merge is unfinished,
  which it would finish. Until then they are only in the working set, and `merge --abort` puts that back to
  where it was when the merge began. A conversation that goes on above a merge from outside also makes the
  merge of a new branch conflict. So a new conversation, a question and a repeated question look in the
  transaction that writes them, and are refused as a save is. A merge begun after that look no longer takes
  them along when it is given up: Dolt forgets it as that transaction is committed (measured on 2.9.0). What
  a running answer writes goes on, and so do small changes such as a title.
- **Don't save** looks before it keeps the conversations and again in the transaction that goes back. In
  that one it empties the tables made since the last version that `model_tables` names, and Archforge's own
  if the version has none, as `DOLT_RESET('--hard')` leaves new tables in place. A second step drops the
  empty ones. Whatever becomes of that step, the model is back at its last save, and what is left is empty.
- **A new branch** is not looked at before Archforge writes to it, as nothing is on screen from it yet. The
  project goes by its state once the window goes there, as after any change of branch (section 8).
- **Restore** looks as it reads what it compares, and its save and its write each look. Stopped by a
  change from outside, it says so when it had kept the unsaved work as a version by then.
- **Leaving the current work.** What was handed over before may be gone from the project. So unsaved work is
  handed over whole once more at the moment something else takes its place, in one place
  (`Shell::hand_over_held`, `crates/ui-egui/src/hold.rs`): once per change, after a running answer and a
  running save have ended. A switch, a new branch, a restore and a version shown all go through it. **New
  branch…** from the current work hands it over earlier too, as the copy is made then, and waits for a
  running save before that. Of work with nothing unsaved it hands nothing over: the model goes along with the
  creation, for the new branch alone (`ProjectHost::create_branch_from_saved`), so nothing is left waiting
  where that branch is not reached. A project whose closing was refused shows again and hands over
  all of its work again, except one that was held until it is closed: that one is held again and hands over
  nothing. A switch and a restore write what waits first and are refused when they cannot. A version is
  shown without waiting for it.
- **When refused work is let go** (`checked_target`, `apps/archforge/src/projects.rs`). Only by a switch, and
  only when both hold: the change from outside was known before the switch wrote what waits, so that the
  window has said what becomes of the work, and the rows read from the target are the same. That is told by
  comparing the models, the order of their lists included, and not by the branch's name. Where the switch
  itself finds the change, or the write failed for another reason, it stops before the target is touched. A
  target that cannot be read gives its own reason.
- **The window** behaves as it does without a change from outside, unless the host says that there is one. It
  asks the host each time and keeps no note of its own about what is in the project. Three things it does all
  the same: unsaved work is handed over once more when it is left and after a closing that was refused,
  **New branch…** hands the work over or takes the saved model along (both above), and the reason a closing
  failed goes once a save has worked.
- **Quitting** goes by that too (`Shell::quit_asks`). It asks about a project with unsaved work, and about one
  that was changed from outside while something still waits to be written to it, as an undo back to the last
  save. All projects are looked at anew after each answer. It waits for nothing else: what is on its way to a
  project is written while Archforge ends. If that fails, the project opens with the edit still in it.
- **What the person has.** The host says that the project was changed from outside
  (`WriteError::ChangedOutside`), and the window puts it in words, in the status bar, the closing question
  and the one on quitting. Nothing of it is stored: every write looks again. While it holds, no dialog says
  that unsaved changes stay on the branch, and one that is open closes. Chat words it for itself under a
  question it did not send, as its panel is narrow. **New branch…** has the work on screen, and a merge of
  the two branches has both. The refused work does not stay on the branch left.
- **Where New branch… starts** (`Project::last_before_outside`): at the last version before the change from
  outside, conversations included. From the version remembered it goes along the first parents for as long as
  a version holds the same of the model as the one before it, or the state Archforge has stored. So it passes
  versions of conversations and one somebody made of the stored work. It stops before any other, and before
  one with a row in a table nobody named, beside which the work could not be written. It goes over 200
  versions at most. When the remembered version is not among them, the new branch starts right there, without
  the conversations kept since. In normal use the start is the newest version.
- **The version remembered** moves in one place (`Project::proven`), and only to a version that holds what is
  stored of the model. A save proves the version it made, once that is seen to hold the work. A look that
  passes proves the newest version when nothing of the model is unsaved. With unsaved work it proves none: a
  version by hand may hold a change that only the stored rows took back, and a branch that started there would
  lose it. Opening, a change of branch and Don't save take over the version they read.

What a look cannot rule out is a change that comes in after it, within milliseconds. Dolt compares again
at the commit, row by row and cell by cell. Changes to different places are both stored, and the next look
notices it. The same place, or a reference to what is gone, refuses the write. A version made by hand
during a save goes into Archforge's version, which then doesn't count as saved. A row put into a new table
while Don't save goes back stays, with its table. These cases are left open:

- a merge begun with `--no-commit` while an edit is written or a conversation is committed: its rows
  stay, and Dolt forgets the merge. When a conversation is committed they go into that version. Nothing is
  lost, and the next look notices it;
- a version by hand between the two steps of Don't save, which can be lost;
- `dolt reset --hard` by hand during a save;
- a table somebody made for themselves, which no look covers and the next save takes into its version;
- an answer still being written while somebody merges: it is kept above that merge, so merging a new branch
  back conflicts when its conversation is older than the branch (AR-1030);
- an edit that was stored and in no version, and is undone while Archforge has stopped. Once the changed
  project is committed, merging the new branch back brings the edit back without a conflict. No version
  holds that edit without the change from outside, so there is no better start. The manual says it;
- a version by hand that leaves the model alone and changes something else, such as a stored procedure or
  the settings. New branch… starts there and is refused with that reason, as any start is that cannot be
  opened. The work stays on screen, and it is written once the change is taken back.

### Save

- Entry points: ⌘S (`lib.rs:1411`), File ▸ Save on macOS (`apps/archforge/src/macos_menu.rs:40`), the
  close question (`crates/ui-egui/src/close_ask.rs:97`) and the agents' `save_project` tool through
  `app.save` (`crates/mcp/src/lib.rs:135-138`, `crates/ui-egui/src/control.rs:249`).
- The writer writes what waits and commits on one thread (`projects.rs:584-597`). `Project::commit`
  stages
  the changed tables by name, leaving out the chat tables (`model.rs:408-422`). With nothing changed it
  makes no commit and returns `false`. It looks for a change from outside first, also with nothing to
  save (above).
- The message is always `Saved <RFC 3339 UTC time>` (`projects.rs:679`); the author is always
  `Archforge <archforge@localhost>` (`crates/project/src/lib.rs:52`). The hash is not kept.

### What a commit holds

One line of commits, four kinds:

| Kind | Committer | Message | Tables |
|---|---|---|---|
| Dolt's root | The server's own identity | `Initialize data repository` (measured) | none |
| Creation | `Archforge` | `Create the project` | `settings` (`crates/project/src/lib.rs:369-376`) |
| **Save** | `Archforge` | `Saved <time>` | Every changed table but the chat tables: model and list tables (diagrams and skills included), `model_part`, `model_claim`, `model_order`, `model_anchor`, `model_rest`, `model_work`, `model_tables`, `settings` |
| Chat | `Archforge chat`, `chat@localhost` | `Chat N: turn n`, `Conversations kept…` | The seven chat tables, and `settings` when the format raise is its only change (`crates/project/src/chat.rs:915-932`) |

`prepare_model` runs after the creation commit (`projects.rs:298`), so no commit holds a model before the
first Save.

### Undo

In-memory deltas per open project (`crates/engine/src/session.rs:1-9`, `:162-163`, `:714-745`). Save
does not
clear them. Undo has no link to commits.

### History, diff, branches

Nothing in the product uses them: `dolt_log` and `dolt_diff` appear only in tests, `AS OF` only for
bringing
back a deleted conversation (`chat.rs:1535-1570`). What Dolt gives us, measured:

| Mechanism | Result |
|---|---|
| ``USE `project/<hash>` `` | That commit, read-only: the server refuses writes. `information_schema` filtered on `table_schema = database()` shows that commit's table shapes |
| ``USE `project/<branch>` `` | That branch's working set, writable, separate from every other branch's |
| `CALL DOLT_CHECKOUT('<hash>')` | Refused: "dolt does not support a detached head state" |
| Unsaved work on a branch | Kept per branch, and survives a server restart |
| `DOLT_RESET('--hard')` | Affects only the branch of that connection |
| `dolt_log` on a branch | That branch's own line. 1,500 commits filtered and paged: about 48 ms including client start-up |
| `dolt_branches` | Names, heads and a `dirty` column, which counts any uncommitted table, a chat table included |
| `dolt_diff` on a list table | Inserting at the front reports every later position as modified; a list without order, a tag's, has no positions, and an entry of it is one row; a list of parts has no table, and an addition to one that takes additions is one row of `model_part` |
| `dolt_diff` after a column was added | Every row reports modified, changed or not |
| `DOLT_BRANCH('-m')` and `'-D'` on `main` | Refused: it is the default branch |
| `DOLT_BRANCH('-d', name)` | Refused while any other session is on the branch, by its database or by a checkout, and only then unless merged. `-D` skips both; no flag skips only the second (measured on 2.7.7, and so in 2.7.5's source) |
| Trigger on a branch | Not visible from `main`'s `information_schema` |
| A new branch at `HEAD` before the first Save | Holds only what the creation commit holds: no `model_tables`, none of the tables that make a merge whole, no fingerprint |

What `read_model` (`model.rs:318-394`) must change to read history:

1. `USE project` and `table_schema = 'project'` are fixed (`:178-182`, `:671`, `:750`).
2. Shape checks are exact (`:784-791`), but a commit from before an upgrade has older shapes, since
   `prepare_model` upgrades only the working set (`:201-230`, `EARLIER_MODELS` at `:44-49`).
3. It requires `model_tables` (`:644-646`), which the creation commit lacks.

### How Chat and agent writes reach the document

- Every agent write goes through the control channel into `shell.session`, whichever session that is
  at the
  time (`control.rs:301-302`, `:324`). Commands are the only way in.
- A Chat turn's requests run only while the turn runs in the project shown (`control.rs:169`,
  `crates/ui-egui/src/chat_panel.rs:1701`). Leaving a tab stops the turn (`lib.rs:847-848`).
- A token that is not a Chat turn passes that gate with no origin (`chat_panel.rs:1704`).
- Every conversation write names the project by path and runs on the writer
  (`apps/archforge/src/chats.rs:491-505`,
  `:539`) against whatever connection `model_connection` gives.

---

## 2. The control

| Need | Slider | Stepper chip and list (chosen) | Timeline strip |
|---|---|---|---|
| Discrete versions | Implies a continuum | Exact by construction | Good |
| Long histories | About 40 usable stops in 200 px | Paged list; step or jump | Needs its own scrolling and row |
| Cost per stop | Each stop is a full model read and a session build, so scrubbing is the worst case | One read per deliberate step | One read per step |
| Keyboard | Arrows only; no jump to a known version | ↑/↓, type to filter, ⌥⌘← ⌥⌘→ | Arrows only |
| Narrow windows (minimum 640, `apps/archforge/src/lib.rs:301`) | No room | One icon | A whole row |
| Says what you are looking at | Needs a label anyway | The chip is the label | Needs a label |

**The chip** sits in the project bar, left of search (`crates/ui-egui/src/workspace.rs:158-169`,
`crates/ui-egui/src/home.rs:305-308`).

| State | Chip shows |
|---|---|
| One branch, current work | Clock, `Current work`, a dot when unsaved |
| Two or more branches, current work | Branch icon and name, `Current work`, a dot when unsaved |
| Viewing | Tinted, branch name when there are two or more, `‹ 8 Nov 14:02 ›`, and `Back to current work` |

Clicking the chip opens a popover: Current work, then that branch's versions newest first, paged, then
**New branch…**. With two or more branches a branch row comes first (the current branch, opening the
branch list); a one-branch project never sees the word.

The left rail's entry keeps its existing branch glyph. Its unsaved state is a count badge: the number of
working changes, shown when above zero.

Narrowing order: the branch name truncates, then the label goes, then search hides as today. At 640
px the chip
is one 32 px icon, with the full label in its tooltip and accessible name.

Keys: ⇧⌘H opens the list; ↑/↓ moves, Enter views, Esc closes it; while viewing ⌥⌘← is older, ⌥⌘→
newer (Ctrl+Alt with the arrows on Windows and Linux; the arrows, since a bracket's key follows the
keyboard layout), ⇧⌘H returns;
⇧⌘B opens the branch list. Esc does not return, so a stray Esc cannot drop your place. That ⇧⌘H both
opens the list and, while viewing, returns is intended. AR-154's shortcut audit confirms it and checks
all of these for clashes.

Stepping: from Current work, ‹ goes to the latest version when there are unsaved changes, otherwise
to the one
before it, which is the first that differs. In the list that latest row reads "Same as current work".

A step past the versions read so far reads the next page and goes on, by the one read the list and
the steps share, so a press while it runs starts no other; ‹ says "No older version" only at the end
of the history. A read that fails says so in the toast over the canvas, or above what covers the
canvas, and the version in view stays. The next step reads again. A step waits only until the person
moves, and coming back does not revive it.

---

## 3. Viewing an earlier version

| Option | Verdict |
|---|---|
| Dolt checkout | Refused for a commit |
| Hard reset to the old commit | Destroys unsaved work and moves HEAD behind chat commits. Rejected |
| Copy old rows into the working set | Every step would rewrite current work. Rejected |
| **Read-only preview over a revision connection** | Touches nothing; the server itself refuses writes. **Chosen** |

Viewing is read-only in the engine: a flag at the check that refuses a poisoned session
(`session.rs:602-604`,
`:716`) refuses undoable commands, undo and redo, and lets view commands through. Editing controls
are disabled too,
so nobody meets an error on a click.

| Action | How | Effect |
|---|---|---|
| Enter | Chip, list, **View this version**, or ‹ from Current work | Current state is set aside, the version loads and shows, on the diagram that was showing if it has it, otherwise its first |
| Apply | None: moving between versions is only looking | Stays on the diagram in view if the next version has it, otherwise that version's first |
| Cancel | A load can be overtaken or dropped | The last valid state stays |
| Return | **Back to current work** | The set-aside state returns as it was: selection, tabs, pan, zoom, undo history |
| Restore | Separate, explicit, confirmed (section 7) | Never reached by navigating |
| Start a branch | **Start a branch here…** in details and in the banner (section 8) | Viewing ends on the new branch |

In viewing a banner over the centre says "Viewing the version of 8 Nov 14:02 · Read only", with
Compare with current work and Back to current work, and **Restore this version…** and **Start a branch
here…** as icon buttons with tooltips. The status bar says the same.

`shell.session` has about 490 uses, so the preview takes its place and the real session is set
aside; `Parked`
(`lib.rs:288-304`) lists what to keep. Then each path that means "the real project" needs a guard
and a test:

| Path | Why it matters |
|---|---|
| `write_changes` (`lib.rs:1028`) | The one route from a document to the database. Unguarded, a preview overwrites current work |
| `save` (`:1061`), ⌘S | Would make a version of the wrong state, so Save is refused while viewing |
| `tab_unsaved` (`:584`) | Would report the preview as clean, so closing would skip the Save question |
| `keep_view` (`:1005`) | Would keep the preview's tabs as the ones to resume |
| `retain_valid` calls (`:1424-1429`) | Would drop your selection against the old document unless set aside |
| `control::engine` and `save` (`control.rs:249`, `:301`) | Agents would write into the preview |
| Each notation's open step on adopting (`Notations::open_steps`: UML's `uml.model.root`) | Adopting edits on open, so a preview does not adopt |

One read of a version runs at a time, for a step or an entry alike, with the newest version wanted
behind it, and only that one applies; the version in view stays until the next has arrived. An
answer overtaken is never shown, and goes into a small cache under its project and hash, as does
every answer read for viewing (`version_load.rs`, limited in entries and in bytes, least recently
used going first). A restore or a branch switch empties it when it starts, and the read then
under way stays out of it. A load does not run on the writer or hold `inner.open`, which the writer
holds while it writes (`projects.rs:647-657`).

---

## 4. Autosave, Save, undo: one history

| Question | Decision |
|---|---|
| Does autosave make versions? | No: working set only |
| Is Save a version? | Yes, unchanged |
| Is check-in a second thing? | No. Save version… is Save with a review and a description; both are one call to `Project::commit` |
| Must Save ask for a description? | No: ⌘S stays one key |
| Does "check in" appear in the interface? | No |
| Does undo interact with versions? | No. Undo after a save makes the project unsaved again |
| Is undo kept across viewing? | Yes: the real session is only set aside |
| Is undo kept across a branch change? | No: section 8 |
| Are chat commits versions? | No: left out of History, still in the log |
| Do existing `Saved <time>` commits count? | Yes, listed with their date and "No description" as the meta line. The exact `Saved <RFC 3339>` shape is matched, so "Saved the day" stays a description |

**What a version is, in code:** a commit on the current branch whose committer email is not the chat
committer's
(`chat@localhost`), leaving out the two oldest commits of the line, which are Dolt's root and the
creation. The email
decides, not the name, because a person's Settings name could be anything. The **previous version**
is the nearest
earlier version in that list, not the Dolt parent, which is often a chat commit. For "changes since
the last version",
`HEAD` is the right baseline: a chat commit's model tables equal those of the last Save. Before the
first Save there is no version and no model at `HEAD`, so the Before side is empty (section 10).

**Save version…** ties its review to `session.revision()`. If that moves, the dialog refreshes and
says so before Save
is enabled again. A failure compares HEAD before and after, so the message says truthfully whether a
version exists; when HEAD cannot be read it says it cannot tell. A
description is required there (an empty one is what ⌘S is for), is one line of at most 200
characters, and is refused
when it holds a kept API key, as a chat question is (`chat.rs:744`), since it stays in history.

**Author.** `Project::commit` gets an author: the Settings name (`state.user_name`) when one is set,
with the email
`archforge@localhost`. A save an agent asked for uses `agent@localhost` and the agent's origin
label, or `Agent` when it
has none, and reads "Saved by an agent". Dolt takes non-ASCII names but refuses parentheses in one
("Author not formatted
correctly", measured), so the name is cleaned first, and a name that cannot be used falls back to
`Archforge`: a name never
stops a Save. An older version, whose author is `Archforge`, shows no author. Anyone given a copy of
the project can read
the names in it.

---

## 5. What a version contains

| In a version | Outside a version |
|---|---|
| Model elements, relationships, members, ownership, every notation | Conversations: their own commits (section 9) |
| Diagrams, layout, routing, style (`diagram_*` tables) | Undo history |
| Skills | Pan, zoom, open tabs, selection, panel widths (`prefs.json`) |
| Project settings (`format`, `name`, the model's fingerprint), kept with the commit; Restore does not bring them back (section 7) | Theme, language, your name, agent setup and keys |

Pan and zoom are not in the project (`crates/diagram/src/generated/schema.rs:10-50`,
`crates/ui-egui/src/state.rs:121-150`), so they cannot look like a model change.

---

## 6. Leaving current work: viewing and switching

One rule set for both. A version is read from its commit, and another branch's work stays in that
branch's working set, so
what is set aside is whatever exists and nothing is transformed.

| Situation on leaving | Behaviour |
|---|---|
| Unsaved edits | Stay in the working set. Viewing keeps them in the set-aside session too |
| Autosave waiting | Handed over first. Viewing does not wait for the write. The switch does, and is refused if it fails, but for a branch that has the work (section 1) |
| A save under way | Waits for its answer: `poll_save` marks the session shown as saved (`lib.rs:255-289`) |
| Autosave failing | Viewing allowed. The status bar says that the version is read only, and the failure again back at current work. Switching refused, as the work could not be kept, but for a branch that has it (section 1) |
| Description or skill text being typed | Committed to the document first (`lib.rs:849-850`). A refused description blocks leaving and shows the refusal |
| Inline editor, a drawing under way, an open dialog, a drag | Refused: "Finish or cancel your edit first." The reason is the toast over the toolbar (frame V2.4); on the details, Compare and a change it stays under their way back. A name, a note or a member still open on the diagram, a name still open in Models and an editor open in Properties are shown again (`Shell::show_open_field`, AR-1083): the diagram moves until nothing lies over the field, or Models or Properties opens; while a mouse button is down, nothing moves until it is up, and then only if the reason still stands (`editing::show_field`). This reason goes in the frame in which `Shell::editing` no longer holds, on every page that says it (`Shell::end_refusal_with_its_edit`, AR-1083). It also goes once its field was in sight and no part of it is any more, while the edit stays open (`Shell::end_refusal_out_of_sight`, AR-1083): what the last frame drew decides (`widgets::Registry::edit_in_sight` for Models and Properties, `editing::field_in_sight` for the diagram, where a field that something covers whole is out of sight), and a drag, a drawing or a dialog keeps the reason until it ends. The other reasons in this table stay. What is typed or drawn on a diagram ends once that diagram is no longer the one drawn (`editing::end_away_from`, AR-1083), so an edit on a diagram out of sight never refuses |
| Chat requests on their way | Settled first (below): a question answered later would start a turn on what replaced the session |
| Chat turn running | Asks: "Chat is still changing the model. Stop it and go on?" **Stop and go on** / **Keep working** |
| Agent with its own token, while viewing | `engine.*` and `app.save` are refused with an error naming the state and how to return. `document.inspect` reports what is shown. Nothing is queued |
| Agent with its own token, while the project is held (below) | Changing requests are refused until the hold has ended |

During viewing, switching project tab returns to current work first, and closing or quitting returns
first and then asks the
usual question from the real session's state. A version is checked just before loading: the shape of
its hash
(`is_commit`, `chat.rs:769`) and that it is an ancestor (the check at `chat.rs:1511-1519`).

### Holding the project still

Entering viewing, Restore and a branch change (a switch or a new branch) replace the session, and each
follows one order. Stepping between versions and returning have nothing to protect, and do not.

1. Only one runs at a time; the others are unavailable until it has ended.
2. The refusals above are checked, and a running Chat turn is asked about.
3. The hold starts.
4. Chat settles: the turn is ended and written, and requests still on their way are answered (questions
   waiting on a key check, queued writes, deletions and restorations), within a time limit. Past it the
   operation is refused and the hold ends.
5. A save under way answers, and the latest rows are handed over.
6. The replacement is read, checked and built into a session. One that cannot be built ends it here,
   with nothing written. Whether building repaired it is found off the interface thread: the frame
   freezes the built session (`Store::freeze`), and its rows are built and compared with those read
   on a worker while the job runs. Step 8 waits for its answer without stopping the window; one that
   cannot finish, or none within 30 seconds of the build, counts as a repair.
7. The operation's writes run as one job on the writer. Viewing has none.
8. The replacement takes the session's place, and the hold ends.

| While held | Why |
|---|---|
| The session is read-only; undo and Save are refused | An edit made now would be replaced |
| `write_changes` is stopped once step 5 has handed over | Rows handed over later would reach the replaced state |
| Control requests that change anything are refused, naming the state | An agent's change would be lost the same way |
| Properties, Appearance and Skills are only read, as at an earlier version, and an open menu or the colour picker closes. The control that had the keyboard gets it back if the hold ends with the same session, unless a click or another control took it meanwhile. Keys pressed until then do nothing, and a text an accessibility program sets is not taken | What is typed for one state must not reach the other, whose element may have the same id |
| A name, a note or a member can still be typed on a diagram. Once its diagram is no longer the one drawn, the field closes and its text waits in the hold (`Holding::when_free`, AR-1083). It is taken as the hold ends with the same session, also when a version shows next, which sets that session aside. A branch change or a Restore does not write it, and neither does a hold that only closing the project ends; the canvas then says so. A field still open as a branch change or a Restore takes the session's place, on the diagram or in Models, closes then, and the canvas quotes its text (`editing::end_typing`), after the reason where the session replaced refuses it. A drag and a line being drawn go on | As above: the text belongs to the state it was typed for |
| The Chat composer is off, and a question answered under another session starts no turn | A turn must not start on what replaced the session |
| Showing another project or Home, opening a project, closing and quitting wait for the answer | The session being replaced must still be there, and the job is still writing |

| When it goes wrong | Result |
|---|---|
| Steps 1 to 6 | Nothing is written; the hold ends and the session is as it was |
| A commit or branch operation gives no clear answer | `HEAD` or the branch list is read, and what it shows is what happened: the step counts as finished or failed by that |
| Those cannot be read either | Archforge says it could not tell. Nothing is written back, and the project stays held until it is closed; reopening reads what is stored |
| Archforge stops partway | Reopening reads what is stored. A Restore before its commit shows the restored rows as unsaved, with earlier work in its `Before restoring` version; a switch reopens where it was; a new branch that did not finish is removed on reopening (section 8), and its source is unchanged; a rename may leave both names, with the work still on the old one |

A control request can wait its turn after it is accepted: `control::drain` takes 32 a frame
(`control.rs:126`, `:149-160`). So each request carries the window's session generation, taken when the
channel accepts it, beside its token's liveness (`control.rs:37-59`). The window moves that counter whenever
it replaces the session: viewing a version, returning, a branch change, Restore, showing another project's
tab. A request from an earlier generation is refused, so it cannot land on a session it was not sent to.

### Comparisons

| Comparison | Before | After |
|---|---|---|
| Working changes against the last version | `HEAD` rows | Live session snapshot |
| A version against the previous version | Read at revision | Read at revision |
| Two chosen versions on this branch | Read at revision | Read at revision |
| A version against current work | Read at revision | Live session snapshot |
| Current work or a version against another branch's latest version | Read at revision | Read at revision or live snapshot |

Another branch is chosen in either select, under frame V3.1's **Another branch** after this branch's
versions: one row per other branch that has a version, "Latest version" beside its name; the branch in
use and a branch with no version are left out, and a list the host cut short says so beside the
heading, as Branches does. The frame does not show the select once one is picked:
it says "Latest on {branch}". The row stands for the latest version the Branches section last listed,
and that version is read on its own branch's line, as the current line does not hold it; a branch
deleted or renamed since, under none of the names listed now, can't be shown, as a version of no
line can't. Two branches, or a branch and a version, compare as two versions do.

The live side comes from the session, not the database, so a comparison is pinned to one
`session.revision()` and
refreshes when that moves, an agent's edits like the person's. One comparison runs at a time: revisions that
move while it runs fold into the next, which reads the newest rows, and an answer for rows that have moved on
stays on the list until it does, so a steady stream of edits never freezes it. A save, or a restore or branch
change that ended without replacing the session, may have made a version: nothing is compared until a read begun
afterwards has answered, and if that read fails the list says the changes could not be compared. Direction is
Before → After, shown in the header; Swap reverses it deliberately. One
comparison engine feeds the lists, element cards and diagram cards, so counts agree.

Under an element's cards, related changes link to the other model elements connected to it that the
same comparison lists: what it or its members refer to on either side, what refers to them, and its
owner. What it contains is on its cards instead. A link moves along the list held, so the pair stays
and nothing is read. Tab reaching a link out of sight brings it into view. While a link has the
keyboard, or no control and not the explorer has it, and no menu or dialog is open, Page Up and Page
Down scroll the cards by what shows less a row, never less than a row, and Home and End to their
ends; with nothing holding the keyboard, the arrows scroll them by a row too, as they scroll a
version's changed items (AR-486).

Differences are found by comparing rows by identity, not from Dolt's diff output:

- Object tables have `id BINARY(16) PRIMARY KEY`, so rename and move stay one element.
- Lists are compared per owner by their values, in order, which leaves out how they are stored: ranks,
  marks and positions are no change of the model.
- `dolt_diff_summary` is a cheap "are these identical?" check between two saved versions only, once the
  chat tables and `settings` are left out of its rows. Anything involving current work compares the live
  session's rows, since an edit may not have reached the database yet.
- `session_from_rows_repaired` fits table boxes on open (`crates/notations/src/lib.rs:169-178`). The
  same repair is applied to the
  Before side, or a false "layout changed" shows after opening.
- `diagram_*` tables and style are presentation; the rest is model. A node's `element` column links
  the two, which gives "model
  changed, layout did not".

A diagram's two sides are each drawn from their own state in one framing: the zoom and pan that fit
every box, line and line label on either side, wherever a label was put, from neither the project nor
the canvas, so how someone last looked at it is never a difference. A box or line on one side only is
Added or Removed; one on both is Changed when it or what it draws differs: its element, a member listed
on it, a parameter of one, or a part of it such as a bend, a label or its style. A marked box has an
outline in the change's colour and the change in words above it, without frame V3.4's tint, as a box's
own fill is opaque; a marked line is drawn over in the change's colour, with the words at its middle.
Words that would run past a pane's right edge are moved left to stay inside it, while what they mark starts inside it.

That framing is where both sides start, and the two move together: a drag or the wheel over either
side pans both, a pinch or the wheel with the command key zooms both about the pointer, and a side
with the keys pans both by the arrow keys, zooms both by + and − and fits both again by 0. Opening
the diagram again from the list fits it again too. Where the person has moved them stays only while
the diagram is open, never in the project or the canvas. A mark on a box or line whose element the
same comparison lists is a link to that element's change: a click, or Enter once Tab reaches it,
opens the element along the list held, as the related changes under an element's cards do, and Tab
reaching a mark out of sight moves both sides to it. A side the diagram is not on (an added diagram's
Before, a removed one's After) is a pane that says so and does not move.

Above the two sides, frame V3.4's **Model** and **Layout** cards say the same differences apart.
Model counts the elements a box or line draws, on either side, that were added, changed or removed,
themselves or a member listed with them, and names them. Layout counts the boxes placed, moved,
changed or taken off and the lines drawn, changed or taken off: a box is moved when its place
differs, and changed when only another part of its own does, such as its size, a bend, a label or
its style. A card with nothing says so and that the other alone changed: "The layout didn't change.
Only the model changed." When no box or line differs but the diagram's own row or the order of its
boxes or lines does, Layout says the diagram's own details changed; when an empty diagram was added or
removed, Layout says that. The frame names each element's kind
("1 class changed") and each box's change ("Order moved"); the cards count elements and boxes and
list names, as a count for every kind would not translate.

---

## 7. Restore

Restore makes a new version whose content equals an old one, on the current branch. It is offered in
version details and in the viewing banner, after a confirmation that names the version. It follows
section 6's order, and viewing ends first.

At that order's step 6 the version is built and compared with current work, with the same repair on
both sides. A version whose model is the same as current work is not offered. If that is only found when
it runs, it says "This version is the same as your current work." and makes no version, an empty commit
included.

Step 7 is one writer job:

1. What waits is written, and any unsaved changes are saved as a version first, `Before restoring <date>`:
   the time the restore was asked for as History says it (`8 Nov 15:42`), the date the question quotes.
   Earlier versions named with a stored time keep their name; History shows that time as it shows dates.
2. The version's model rows, in today's table shape, are written to the working set.
3. They are committed as `Restored the version of <date>`. `Project::commit` returning `false` means
   nothing differed, and is reported as above.

| Question | Decision |
|---|---|
| What comes back? | The model tables: elements, relationships, diagrams, skills, and the root element's name |
| What stays as it is? | The `settings` table: `format`, `model_schema`, `name`, `created_by`, `created_at`. None is a setting a person changes. Keeping `format` and `model_schema` means an older version cannot lower the format of a branch that holds conversations |
| Why forward-only? | Rewinding would drop later chat commits, and deleted-conversation Undo needs its commit to stay an ancestor of `HEAD` |
| Undo across a Restore? | No: undo starts fresh after a Restore that finished. Chat cards say the undo history no longer holds their change, wording that exists. After a failure undo is as it was |
| An older version needing opening's repairs | The restored project may read as unsaved at once, as opening it does |
| Reading, building or step 1 fails | Nothing has changed |
| Writing the rows fails | The write is one transaction, so the working set is unchanged. A version from step 1 stays, the message says so, and the project reads as saved |
| The commit fails | Section 6 decides from `HEAD`. If the commit landed, Restore has finished. If not, the session stays, its rows are written back as autosave writes them, tried again with the next change if that fails too, and the message says so |
| Restoring from another branch? | Not offered: History lists only the current branch |

---

## 8. Branches

A branch is a separate line of work in the same project. In the interface: "A branch keeps its own
versions, unsaved work and
conversations." Each Dolt branch has its own working set, so unsaved work needs no new storage.

### Storage and format

- `Project` gains a current branch, and `model_connection` (`model.rs:178-182`) uses ``USE
  `project/<branch>` ``. Every model and
  conversation read and write then follows it. Shape checks use `database()` instead of the fixed name.
- The current branch per project is kept in `prefs.json` beside the project's saved view, outside
  the project. A copy of a project
  opens on `main`.
- **Format stays 3.** No table or column is added. An older Archforge opens `USE project`, which is
  `main` (measured), and does not see
  other branches.
- A branch switch runs the checks an opening runs on the target: format, model fingerprint and
  upgrade, and refusal of triggers,
  procedures and events. These checks today see only `main`, and a trigger on another branch is
  invisible from it (measured), so a
  foreign project must be checked per branch. Reopening on a stored branch runs them too. Arriving on a
  branch whose tables are upgraded reads as unsaved, as opening such a project does today.
  Before the checks that may upgrade the target's tables, the switch runs those that write nothing
  (`check_branch_settings`) and reads the target's diagram kinds raw, as an opening does: a branch
  holding kinds no notation knows, or whose kinds cannot be read, is refused with nothing written
  to it (AR-761, after AR-394's first decision).

### Merges made on the command line

Archforge has no merge of its own. A person can bring branches together with `dolt merge`, which Dolt
runs only with the project closed. The rows of section 1 make such a merge whole or refused as long as the two branches
have one newest common version. Branches that merged each other before can have several. Dolt then
compares with a version it makes up of them, in which a clash is settled without a word, so a change
can get lost or a removed element come back although Dolt reports nothing (AR-1024).

- **Judging (AR-995).** Before a branch is read, Archforge looks at every merge it comes from that was
  not looked at before. One with several newest common versions is worked out again from the real
  versions, in memory (`judge/again.rs`). The common versions become one state first, and then the two
  sides are merged from it. Two of them are merged from their own common versions. Of three or more,
  each two are merged like that, and of every row the state has the one that wins against each of the
  others: merged with any other version, the version that has it gives that row. So the state does not
  depend on the names of the versions, as it would were they merged one after the other. An element is
  *open* when any two of the common versions clash on it, when no version wins one of its rows, or when
  a reference to or from it breaks in that state. That refuses a few harmless merges, where two of three
  or more common versions changed different parts of one element. The merge is taken when
  every open element is alike on both sides, nothing else clashes, no reference breaks, and the rows
  of the model and the settings are the ones Dolt stored. So nothing rests on how Dolt makes its
  version up. Conversations are not judged, nor are the marks of unsaved work and the views a person
  made in the database: Dolt lists those with every version, whether it had them or not.
- **Not taken.** A bad merge, one that cannot be worked out again (other columns, an unknown table,
  more than two parents), a merge that is not finished, and a history with a version missing, which is
  what `dolt clone --depth` leaves. The branch stays as it is and says why, in the lines the app has
  for a project or a branch that does not open. What Dolt could not read is told apart from a bad
  merge: it gives no commands and is not remembered.
- **The way back** (`judge/way_back.rs`). A version is good when neither it nor one it comes from is a
  bad merge. The message goes back to the first good version on the way from the newest one, always by
  the first parent. It first makes a branch, `kept-` and eight characters of the version, of every other
  good version right before one that is not good, so following it leaves no good version on no branch.
  A branch of that name that holds the version and opens needs no command; one that does not makes
  the new one take a free name. Then the person goes on with one of the branches and makes there again
  what only the others have. Merging them once more is not the way out: marks, places and ids differ
  though the elements look alike. The message also names the merge that is taken back, which the
  person needs to see what was done after it. While another merge is not finished on the branch, no way
  back is given, as its reset would throw that merge away: the message says to finish it or give it
  up, also where only a version of the branch is read, as in Compare. Every command that changes a
  branch names it, as the command line may be on another one: without `--branch` it would act there,
  and `dolt checkout` carries unsaved work from one branch to another. The words can be selected and
  copied, but for Compare, which shows them while the pointer is on its line (AR-1029). Once a branch is
  renamed or deleted in Archforge, Compare no longer shows them, nor does a read still under way then
  bring them: it reads the version again, by the names of now.
- **What goes with it.** What came after the bad merge goes too. The message says so before the commands
  and names those versions, newest first and 20 at most, also one that a second merge brought in.
  Whatever is not committed counts as unsaved work, a conversation included. The manual says how to
  keep all of it on a branch and how to look at it there.
- **What is remembered.** The file `judged` in the project folder holds the number of the rule and the
  newest commits whose whole history is good, 64 at most. It is outside the database, so no merge
  touches it, and a commit never changes, so an entry never becomes wrong. Without it everything is
  judged again. A cut copy that carries it opens as long as it names the copy's newest version.
- **What it costs.** A history that was looked at costs one short query on opening, about half a
  millisecond with 1,500 versions. A merge with several common versions is worked out once, which reads
  whole versions: about a second for a model of 55,000 elements (Linux, release build). What several
  common versions come to is kept while a history is judged, as branches that keep taking one another
  come from the same ones by twice as many ways every time.
- **Only `dolt merge`.** A squash merge, a cherry-pick, a rebase, a revert, an amended version and
  `dolt_squash_history()` drop or rewrite the history the judging looks at. They are not supported and
  not noticed (decided by the owner on 2026-12-23). A merge Archforge makes itself one day is a normal
  one and is judged before it is made.
- **Unsaved work is saved only in Archforge.** `dolt commit -A` after a merge that dropped foreign keys
  saves a version without them, and the next merge can remove what the work refers to. The project then
  stays closed with the message of section 1, and the manual has the way back.
- **While the project is open** a merge made by hand, over the project's server, is a change from outside:
  nothing is written over it (section 1, "Changes from outside").
- **Conversations** (AR-1030): a new branch removes those it inherited, so merging it back removes them
  from the target, or conflicts when one of them went on after the version the branch starts at. Those that
  began after that version stay.

### Names

Dolt refuses spaces and non-ASCII in branch names (measured), and the interface has seven languages,
so a name is typed as ordinary text
(one line, at most 60 characters) and stored through a reversible encoding into letters, digits,
`-`, `.` and `_`, decoded for display. A
name not made by Archforge shows as it is when it is in that safe set. One outside it (a quote or
backtick, in a folder from elsewhere) is
listed and cannot be opened, with the reason: such a name goes into a ``USE `…` `` statement. Dolt
refuses a name shaped like a commit
hash itself (measured). `main` keeps its name, and cannot be renamed or deleted, since Dolt refuses both.

### Operations

All run on the writer, in order with every model and conversation write.

| Operation | Where | What happens | On failure |
|---|---|---|---|
| **Create from current work** | Versions panel `+`, chip list, Versions menu | Writes what waits; checks the name is free and writes the creation record (below); `DOLT_BRANCH` at the newest version, or at the last before a change from outside (section 1); prepares its model tables (`prepare_model`, since that version may be the creation commit, which has none); copies the current working rows to it, or the rows that could not be written; removes inherited conversations and commits that; removes the record; switches. The source branch keeps its unsaved work as well, but not work that was refused there | You stay where you were. The new branch is deleted, then the record is removed. If the deletion fails too, the record stays: the branch stays out of the list, and the next new branch or opening removes it. A branch that has its last commit is finished and stays, also when only the answer to that commit was lost. When Dolt refuses to make the branch, as something else made one of the name first, only the record goes |
| **Create from a version** | **Start a branch here…** in details and the viewing banner | The creation record; `DOLT_BRANCH` at that hash; removes inherited conversations; removes the record; switches. Viewing ends | The same. Not offered on a version that cannot be read |
| **Switch** | Branch row, chip list | Section 6's rules, then: writes what waits, runs the opening checks on the target and builds its model, commits waiting conversations, moves the connection, reloads. Work that could not be written stops it, unless the target holds that work (section 1). A conversation commit that fails does not stop it: those rows wait in that branch's working set for the next chat commit | Connection and session stay on the current branch |
| **Rename** | Branch row menu | `DOLT_BRANCH('-m')`. Allowed on the current branch; the connection and the stored current branch follow. Dolt refuses while any other session has the branch as its database, idle or not, so the project lets go of it first (below) | Name stays. Another program's session on the branch: refused by its own reason (`RenameBranchError::InUse`, *Another program is using this branch*), not Dolt's words |
| **Delete** | Branch row menu, not on `main` or the current branch | Confirmation names the versions only on this branch, its conversations and whether it holds unsaved work (found as the branch row's dot is); the project lets go of its own sessions on the branch (below); then `DOLT_BRANCH('-d')`, and `'-D'` only once that refuses the branch as not merged; once the branch is seen gone, conversation folders are let go through `chat_delete::settle`'s host path | Branch stays. Another program's session on the branch: refused by its own reason (`DeleteBranchError::InUse`, *Another program is using this branch*), as for a rename |

Every connection of a project is a session it knows by its connection id, with the databases it
may be using (`crates/project/src/sessions.rs`). A session leaves its database for
`information_schema` before it closes: Dolt drops a closed session some time after its quit, and
also after a `KILL`, and a session it still holds on the branch made renames fail now and then
(AR-771, measured on dolt 2.7.5). Before a rename or a delete, the project ends its own sessions
still on the branch, a read in flight there included, which then fails as it would after it, waits
until the server's process list no longer holds them (go-mysql-server removes a session from the
list the in-use check walks before it leaves the process list), and holds new sessions off the
branch until the answer is read. Ending them and waiting for the server takes at most 10 seconds,
whatever the server does: its requests run over a connection of their own, on a thread of their
own, and once the 10 seconds are spent no further request is sent, the thread starts none it was
sent, and the rename or delete fails, nothing renamed or deleted (a request already running ends at the server's
answer or at the connection's 30-second timeout; a `KILL` among them may still end its session). A new
session waits at most 10 seconds too, and then goes on. A rename never uses `--force`: it skips the
check for every session, another program's too, and overwrites a branch of the new name (measured).
A delete's force, `-D`, skips that check too, and Dolt has none that forces only past a branch not
merged, so a delete asks `-d` first, which looks at the sessions before the merge, and `-D` only
once `-d` has refused the branch as not merged. That leaves one race: a session of another program
that moves to the branch between the two is passed over, and its branch goes. A refusal that
remains is another program's, unless a session of the project's own went on to the branch during
the hold, whether it is still there or not: that fails the rename or delete with Dolt's words. Cleaning up
after a creation uses `-D` alone, once the project's own sessions have let go of the branch: it goes with
all that is in it, also while another program is on it (measured on 2.9.0).

Creating a branch keeps a record in the project folder, beside the `.creating` marker: the branch being
made and the branch it was made from. The record is written atomically and flushed to disk, its folder included, once
the name is checked as free, before `DOLT_BRANCH`. It is removed last, and that removal is flushed too,
folder included, before the hold ends: a record that came back would hide a finished branch from the list
until it is cleaned up. When that removal fails, the branch is made all the same and its record stays. An
older Archforge ignores the file. While a record names a branch,
the branch list leaves it out. While a record remains, the next creation cleans up first, and is refused only when
that fails too. So does a rename of the branch it names, or to that name. Opening a project deals with the record in
the same way, before anything lists or reads branches:

| Cleaning up | Result |
|---|---|
| A record names a branch that exists | That branch is deleted while its newest version is the one recorded as its start, then the record is removed. With a newer version it is finished, and only the record goes. Never `main`, the record's source branch, or the branch the project opens on: for those only the record goes, and the status bar says so |
| A record names a branch that does not exist (stopped before `DOLT_BRANCH`) | The record is removed |
| A record cannot be read, or names something outside the safe set of names | Nothing is deleted. It is set aside under a new name, as a damaged preferences file is, and the status bar says so. Archforge cannot tell which branch it meant, so that branch stays listed |
| Archforge stops during this cleanup, or it fails | The next one repeats it; a branch already gone is the second row |
| No record | No cleanup, so a branch made outside Archforge is never touched |

A delete cannot be undone in 0.14.0. The confirmation says the branch leaves the project's list and
that its contents may remain in the
project folder's storage, as a deleted conversation does in the project's saved history.

A branch change holds the project still (section 6), because rows handed over during it would reach
the new branch. The target is read and checked over its own connection first; only then does
the current branch change.

Every job handed to the writer names the switch generation it was made under, a counter a switch moves
and a rename does not. The generation is taken when the job is asked for, before any key check. A job
of another generation is refused with an error saying so, and is not applied to the branch now shown.
Reads off the writer (the version list, a preview) carry it too, and an answer from another generation
is dropped.

### Switching

| Situation | What you see |
|---|---|
| No unsaved changes | Switches at once |
| Unsaved changes while the project is changed outside (section 1) | Nothing is asked, as they cannot stay on the branch: the switch is refused with that reason, unless the branch holds them already. A question that is open closes |
| Other unsaved changes (the model's, as `has_unsaved` counts them) | "{branch} has unsaved changes. They stay on {branch} and are there when you come back. You won't be able to undo earlier steps." **Save version and switch** (an ordinary Save with the automatic description, inside the hold) / **Switch** / **Cancel** |
| Editor open, turn running, description refused | Section 6 |
| Viewing a version | Back to current work first, then the above |

**Undo starts fresh on every branch change, creation included.** Keeping a session per branch would
double the memory, and steps carry
`Chat N` labels that a new conversation on the other branch could reuse, so that conversation could
undo another's step (`session.rs:286-293`).

Closing or quitting asks only about the current branch. Other branches keep their unsaved work for the
next time they are shown.

### History on a branch

History lists the current branch's line, including versions from before it split off (measured),
with a divider "Shared with main up to here" at the
merge base (`DOLT_MERGE_BASE`). Dolt does not record which branch a branch came from, so the divider
does not claim it. The chat commit that removes inherited conversations is a chat
commit, so it is not a version.

### Where it shows

| Place | What |
|---|---|
| Chip | Section 2: the name appears once a second branch exists, so a one-branch project never sees the word |
| Versions panel | Sections **Branches**, **Working changes**, **History**. Branches is folded while there is only `main` |
| Branch row | Name, current mark, unsaved dot, date of its latest version. The dot counts only the model's changes: `dirty` is a quick first look, and where it is set, that branch's `dolt_status` is read without the chat tables, as `has_unsaved` does. The date is that of its latest version, not of its latest commit, which may be a chat commit; Enter switches; menu has Switch, Rename, Delete |
| Status bar | "On {branch}" beside the save state, once a second branch exists |
| Tab and title dot | The current branch's unsaved state |
| Merging | One line under Branches: "Branches can't be merged yet." Compare shows how two branches differ |

Agents have no branch commands in 0.14.0. `document.inspect` reports the current branch, and
`save_project` saves on it.

---

## 9. Conversations on branches

A conversation belongs to the branch it was started on and shows only there. The history header says
"Conversations stay on the branch where
they started."

The chat tables are ordinary tables on each branch, so a new branch would inherit every
conversation. It does not: creating a branch deletes
the inherited rows on the new branch only, in one chat commit. No table or column is needed.

| Moment | What happens |
|---|---|
| A conversation is started | Its rows and chat commits are on the current branch |
| New branch | Starts with none: "No conversations on this branch yet." The source branch keeps its own |
| Switch | The running turn ends as closing a tab ends it (`lib.rs:758-765`), its reply so far kept and written before the switch; the requests still on their way are settled first (section 6); the program is let go of; the panel reloads from the new branch |
| Numbering | `Chat N` is per branch, so a new branch starts at Chat 1 |
| Rename a branch | Conversations unaffected |
| Delete a branch | Its conversations go with it; the confirmation counts them; their private folders are let go once the branch is seen gone, the program of any still running ended first. A delete refused or failed keeps them, and so does a folder a project open here still shows. A delete whose outcome is still unknown when its project closes, or not answered when Archforge quits, leaves its folders on disk, unused, and nothing removes them later |
| Change links | The session's ledger (`Project::changes`) is reset on a switch, as on opening |
| Viewing a version | Chat stays on the live branch with its composer off: "Back to current work to chat" |
| A link to an element absent from the viewed version | Says so |

Checks against what exists:

| Mechanism | Result |
|---|---|
| Deleted-conversation Undo: `DOLT_MERGE_BASE(from, 'HEAD')` must be `from` (`chat.rs:1511-1519`) | Holds. The commit before a deletion is on that branch's own line. A switch settles the toasts (`chat_delete::settle`), as closing does, so Undo cannot run from another branch |
| A conversation's rows at a branch point | The removed rows remain in the new branch's ancestor commits, the same statement as for a deleted conversation |
| Restore | Touches no chat table, and forward-only keeps every chat commit an ancestor |
| Save and Don't save | Work per connection, so per branch (measured for `DOLT_RESET`); chat commits come first as today |
| Requests still on their way | A question in `Step::Creating`, `Asking`, `Rerunning` or `Keeping` waits on a key check off the writer (`apps/archforge/src/chats.rs:505-530`), and writes, chip writes, deletions and restorations may still be queued. Section 6's step 4 waits for them (`chat_panel::waiting`, `chat_delete::waiting`) |
| Writes arriving after a switch | A chat write names only the project path, so without more one arriving late would reach the new branch. Each carries the switch generation (section 8) and is refused on any other |
| `format` raised on a branch | Per branch, and checked on switching. `main` can stay at an older format |

---

## 10. States

| State | Where | Behaviour |
|---|---|---|
| No version yet | Versions panel | "No versions yet. Save version records your first one." The creation commit is not listed |
| Before the first version | Working changes | No baseline: everything is Added, except the root Model element |
| First version | Details, Compare | "First version: there is nothing earlier to compare it with." Before shows the absent state |
| No changes | Working changes | "No changes since the last version." Save version… disabled, with the reason in its tooltip |
| Nothing unsaved: the status bar says Saved (an untouched new project, or nothing changed since the last version) | ⌘S, File ▸ Save, an agent's save without a description | No version is made and the host is not asked. Text still being typed, or a failed save or write, is not Saved, so ⌘S keeps the text or tries again. A save with a description is still the host's to decide (AR-383, AR-413) |
| Text typed and not yet kept (a skill's text before its typing pauses or refused, a description being typed or refused) | Working changes, status bar, chip, the close and quit questions, shown or parked | Unsaved work, never "No changes": Working changes lists what was kept, the status bar says Unsaved changes, and with nothing listed Save version… is off with "What you're typing isn't kept yet" |
| Unsaved only in `settings` or `model_tables` (an upgrade) | Working changes, status bar | Working changes lists nothing; the status bar keeps Unsaved changes, and ⌘S saves them. Save version… stays disabled |
| A branch with no version | Compare | That branch is not offered as a side of a comparison |
| Identical pair | Compare | "These two versions are the same." |
| Restoring a version equal to current work | Details, banner | Not offered; found only when it runs: "This version is the same as your current work." No version is made |
| Loading | Chip, list, centre | Skeleton rows; the previous state stays usable |
| Version unavailable | Row | "This version can't be shown", with the reason behind a "Why?" in the meta text. Stays listed; stepping skips it and says so in the toast over the canvas, naming the first passed, under the reason for a text refused as the version showed (AR-1083). What is known holds of a branch: showing another version keeps it, and a project change, a restore or a branch switch ends it |
| Newer or foreign model shape | Row | "Made with a newer Archforge." |
| Read failed | Banner in History | The previous state stays, Retry offered; never half a model. It ends when any version is asked for, on going back from a version, and with a restore or a change of branch or project |
| Step's read of the versions failed | Toast over the canvas | "The next versions couldn't be read.", or "The versions couldn't be read." before any were. The version in view stays. A later read ends it, as does the next action |
| Save failed | Status bar, dialog | Says whether a version was made, then Retry |
| The project was changed outside Archforge | Status bar for as long as a look finds it, where a failed opening is shown first, the closing question, also when quitting, and the dialogs of Restore and Switch. Chat has words of its own under a question it refuses | "Archforge stopped saving, because the project was changed outside it." and "New branch… keeps your work. To go on with the changed project, close it and open it again." Closing with unsaved work offers **Close without writing** and **Keep open**, as Save and Don't save would both be refused. New branch says that the branch left stays as it was changed. Without room for both lines in the status bar, a card shows them whole |
| Long history | List | Pages of 50, selection held by hash, Show more, filter All / With a description |
| Metadata missing | Details | The row is left out; no invented author |
| Very large model | Compare | The read budgets hold (`MAX_TABLE_ROWS`, `MAX_READ_CELLS` and `MAX_READ_BYTES` in `crates/project/src/model.rs`), and so does the comparison's (`MAX_COMPARED`). Over them: "Too large to compare", no partial list and no Retry; it stays for that pair, edits or not. Viewing or stepping to a version over them marks its row unavailable, with "Its model is larger than Archforge reads." as the reason |
| Version unavailable or newer | Compare | "This version can't be shown" and the reason, no Retry; it stays for that pair, edits or not |
| Comparison under way | Compare | Bars, and **Stop** under them; when an earlier answer stays on screen, as after an edit, **Stop** is above it. Stop says "The comparison was stopped." with Retry, and nothing starts again until Retry; a read that fails meanwhile does not take its place. The comparison runs on to the end of its budget with its answer dropped, and none other starts before it ends; a read under way finishes and its rows are kept for Retry |
| Only `main` | Branches | Folded; New branch… offered |
| Name empty, too long, or taken | New branch dialog | Under the field, Create disabled |
| A creation record remains | New branch, or a rename to the recorded name | Cleaned up first. When that fails, refused, saying the last new branch is not cleaned up yet; the next opening does that |
| Branch can't be opened | Row | Damaged, newer format, or holds scripts: the reason, and you stay on the current branch |
| Name can't be used | Row | Listed, disabled, with the reason |
| Stored branch is gone on reopening | Status bar | Opens `main` and says "The branch {name} is no longer in this project" |
| Stored branch can't be opened on reopening | Status bar | Opens `main` and gives the reason |
| Restore failed | Dialog over the window | The question again, saying why, with Retry unless the version is the same as current work. Its words are fixed when the restore ends. Behind another question it waits until that one closes and its project shows again with the session it ended on; it is dropped once another session shows for that project. While it waits, Restore in another open project is off with the reason, so no new failure takes its place |
| Switch failed | Dialog over the window (frame V5.9's words) | The reason, then that the project stayed on its branch and what became of the work: unchanged, or saved by **Save version and switch** before the switch failed |
| Delete refused | Dialog | The reason; the branch stays |

---

## 11. Names, menus and journeys

Names: rail and panel **Versions** (the automation id stays `source-control`); **Working changes**,
**History**, **Branches**; Save version…, View this
version, Back to current work, Compare…, Restore this version…, New branch…, Start a branch here…,
Before, After, Added, Changed, Removed. Hashes, "commit",
"uncommitted" and "checkout" stay out of the main journey. The design's branch selector gives way to
the Branches section, and its remote row,
graph line and "Changed by" go.

Menus (AR-154, deciding AR-20): **File**, **Edit**, **View**, **Model**, **Versions**, **Help**, the
macOS application menu, and an in-window menu on Windows and
Linux. A group appears only with real actions. **File** holds Save, and **Versions** holds Save version…. **File**
has the same groups on every system (AR-454, `actions::FILE_MENU`): New project…, Open project…, Close project | Save |
Generate…. On Windows and Linux Settings… and then Exit end it, each set apart, and About is under Help; macOS keeps
Settings… and Quit Archforge in its application menu, and File leaves them out without a divider at its end
(`actions::file_menu`). That application menu follows the system's usual order (AR-489): About Archforge… |
Settings… | Services | Hide Archforge (⌘H), Hide Others (⌥⌘H), Show All | Quit Archforge; Services and the
three between are the system's own rows, in the catalogues' words, which Archforge never turns off; whether
each can act is the system's to say. On macOS a **Window** menu follows Versions (AR-463), holding the system's own Minimise
(⌘M) and Zoom; it is the application's windows menu (AR-509), so macOS adds its own rows below them, as in every
application there (among them the window's own row and Bring All to Front). The in-window bar
has none, as the window's frame minimises and maximises it there.
On macOS a **Help** menu ends the bar after Window (AR-490). It is the application's help menu, so macOS adds its own
search field to it, which finds the bar's rows; it has no rows of Archforge's own yet (a row that opens the manual is
its own ticket). The in-window bar's Help holds About Archforge…, which macOS keeps in its application menu.
An in-window menu shrinks its rows to fit the window, down to a line of text; one longer still scrolls with the wheel,
a row the arrow keys move to is brought into sight, and it opens at its top again (AR-867).
Wording that follows the system (AR-454) is decided in one place, by whether the bar is the system's own
(`actions::native_bar`): Quit Archforge and Exit; Select All in the native bar and Select all in the window's; and in
German the File menu's title, Ablage in the native bar and Datei in the window's. Open project… reads the same in File, the
strip and the search. An ellipsis marks a row that opens something asking for more before it acts. **Model** holds the create-element and
create-relationship actions through the same commands as the diagram tools (`workspace.tools.*`,
`crates/ui-egui/src/canvas.rs:2714-2750`): Note, Link note and the open diagram's own kinds, for UML those
of the existing relationship and classifier lists. **Versions** also holds History…, Compare…, New branch…,
Switch branch…, Back to current work, and older and newer. **View**'s Minimap and its explorer and panel rows are nouns,
ticked while theirs shows (a checked check box to a screen reader); choosing one shows it, or hides it while ticked. Close project has each system's close key (AR-488): ⌘W,
and Ctrl+W in the in-window bar. New project, the zooms and the tool picks show no shortcut, as none exists today.

Menu audit (AR-307), every menu in Home, an open project, a text field, a canvas selection and
viewing a version. Checked in: **app**, the running macOS build (the native bar, on Home and with
About open only); **harness**, the in-window bar in the test harness (macOS is the only system the
app was run on, so the Windows and Linux bar was never seen in a real window); **code**, by reading.

| Check | In | Result |
|---|---|---|
| Esc, F10, the open title, a press elsewhere, a row and a dialog close the menu | harness | Fine: `an_open_menu_holds_the_keys_and_escape_a_press_or_a_dialog_close_it`, `only_bare_f10_opens_the_bar`, `a_click_moves_the_menu_or_closes_it`, `a_row_runs_its_action_and_a_row_off_takes_no_click` |
| A press elsewhere only closes | harness | Fixed by AR-452 (it also acted on what it landed on; with Note armed it placed a note): the press and its release reach nothing behind the menu, a name the Edit menu held open is committed as by any press away, and the next press acts: `a_press_outside_an_open_menu_only_closes_it`, `a_press_outside_the_edit_menu_commits_the_held_name_and_nothing_else` |
| The window losing the focus closes the menu | harness | Fixed by AR-452 (the menu stayed open): it closes as Esc closes it, the keyboard going back and a name typed in place staying open: `the_window_losing_the_focus_closes_the_menu_as_esc_does` |
| The keyboard returns after Esc and F10, to a field with its selection | harness | Fine: `the_menus_keys_stay_from_the_window_behind_and_esc_returns_the_focus`, `rows_chosen_by_the_pointer_act_on_the_fields_selection` |
| The keyboard returns after a click on the open title | harness | Fixed here: `a_menu_closed_by_its_title_gives_the_keyboard_back` |
| The canvas keeps its selection and its keys (Delete) after a menu | harness | Fine, probed by hand; the keys held meanwhile: `the_menus_keys_stay_from_the_window_behind_and_esc_returns_the_focus` |
| A name, note or member typed in place survives Edit and ends for another menu | harness | Fine: the `edit_menu` tests of AR-378. Fixed by AR-519 for the native bar's Close project, which runs with the field still holding the keyboard and closed a saved project without the name: Close lets the field go first and runs a frame later (`actions::follow_close`): `the_native_close_finds_the_name_typed_in_place_committed`; ⌘W (Ctrl+W, AR-488) takes the same route: `the_close_key_finds_the_name_typed_in_place_committed`. AR-520 checked the other ways of leaving: Quit (the native row, ⌘Q and the window's close button) quit a saved project without the name, and Open project… (⌘O, the native row) and the bar's Home and project tabs parked it with the name still open for typing, uncommitted; the close button of the tab shown closed without it. All now take the same route (`actions::after_field`, `actions::let_go`): `quitting_finds_the_name_typed_in_place_committed`, `open_finds_the_name_typed_in_place_committed`, `the_tabs_find_the_name_typed_in_place_committed`. New project…, Settings… and History… were fine, as their dialog or list takes the keyboard and the field commits; Older version, Newer version, Switch branch and a restore refuse while a name is open (`an_open_editor_stops_every_way_of_leaving`) |
| Titles and rows are named menu items, the open title marked, a row off disabled with its reason | harness | Fixed here (titles and rows that can act had no role): `rows_are_named_and_a_row_off_says_why_when_pointed_at` |
| The bar and its menu are containers a screen reader knows, and its focus follows the keys | harness, code | Fixed by AR-453 (there was no menu-bar or menu node, the keys' row was only marked selected, and the arrows skipped a row off, so its reason needed the pointer): the titles sit in a menu bar and the rows in a menu under the open title, without the parts that swallow a press away; the row under the keys is the active descendant of what has the keyboard, which stays where it was; the arrows reach a row off, which shows and says why and takes no Enter: `the_bar_is_a_menu_bar_and_the_open_menu_a_menu_of_its_rows_alone`, `a_screen_readers_focus_follows_the_keys_and_the_keyboard_stays_put`, `a_row_off_is_reached_by_the_keys_says_why_and_runs_nothing`. Checked in the harness's tree only; no screen reader was run, and that the system's adapters report the active descendant as the focus is from reading them |
| Titles and rows have access letters | harness | Built by AR-537 (the audit found none; AR-454 chose Alt mnemonics): a letter of its own per title across the bar and per row within its menu, in all seven languages, underlined while Alt alone is held or the keys walk an open menu and gone once it closes, the AccessKit access key of its node (which the Windows and Linux adapters do not report to a screen reader yet): `every_title_and_row_has_its_own_letter_in_every_language`, `the_letters_are_underlined_while_alt_is_held_or_the_keys_walk_a_menu`, `the_letters_go_when_the_keys_menu_closes`. Built by AR-538, the keys that use them, seen in the harness only (Windows and Linux were never run): Alt with a title's letter opens its menu, a row's letter alone or with Alt runs it, and a letter no title or row has, a row off, AltGr (Ctrl+Alt), Shift and a held key's repeat do nothing; a letter alone in a field, and every key on macOS, stays text; the press and its text are taken where acted on: `alt_and_a_titles_letter_opens_its_menu`, `a_rows_letter_runs_it_alone_or_with_alt`, `a_letters_press_is_taken_with_its_text_only_with_alt_or_bare`, `the_letters_reach_the_name_typed_in_place_and_another_menus_row_finds_it_committed`. The Alt chords the application had keep acting with the bar drawn: Ctrl+Alt+← and → (`a_version_chord_is_never_a_plain_arrow`), Ctrl+Alt+G (`generalization_sets_are_made_from_the_menu_the_shortcut_and_properties`), Alt+↓ (`alt_down_opens_a_multiplicity_menu_only_with_alt_alone`) |
| Each row off says the first true reason, in all five states | harness | Fixed here for Compare…, which said No versions yet before the list was read or when it couldn't be, and Loading with its page open; an empty list counts only while it is current: `a_versions_row_off_says_why`, `compare_opens_the_newest_version_against_current_work`. The rest fine: `a_row_off_says_why`, `every_row_is_off_where_its_tool_cannot_be_used`, the `view_menu` tests |
| No chord runs two actions | code, harness | Fine: only History and Back to current work share one, never on together (`only_history_and_back_share_their_keys`, `the_rows_follow_viewing_a_version`) |
| A chord matches its modifiers exactly | harness | Fixed here for Redo's second key, which Shift also ran: `with_no_field_the_keys_step_the_model`. The table's own: `every_shortcut_runs_its_action`, and every row in both key shapes, a Mac's Control included: `every_chord_is_matched_exactly_in_both_shapes` |
| A text field keeps the chords it needs | harness, code | Edit's keys and ⌘K fine (`on_a_field_the_rows_and_the_keys_change_the_field_and_not_the_model`, `the_rows_find_zoom_and_fit`). Defects, own tickets: on Windows and Linux the toolkit's field reads Ctrl+K, Ctrl+H, Ctrl+U and Ctrl+W as deletions, so Find…'s chord, off in a field, wipes to the end of the line; a skill's text takes ⌘B, ⌘I and ⌘K with Shift too |
| Chords the system keeps | app, code | ⌘H, ⌘Q and ⌘, are the system's own uses, and ⌥⌘H too since Hide Others joined the application menu (AR-489); no reader of ours takes ⌥⌘H, as History… and Back to current work match ⇧⌘H exactly; reading found no other chord of ours that the system keeps. Fixed by AR-462: Older version and Newer version were ⌘[ and ⌘], which follow the keyboard layout (on a German one the native bar showed ⌘Ö and ⌘Ä; the in-window bar wrote Ctrl+[), and are now ⌥⌘← and ⌥⌘→ (Ctrl+Alt+← and Ctrl+Alt+→). macOS keeps neither for itself; on Windows and Linux some graphics drivers turn the screen and some desktops change the workspace on Ctrl+Alt with an arrow, and where one takes the press, the window never sees it. While its row is off the press stays in the input, and no reader of a plain arrow takes a step's chord for its own: the canvas does not nudge and the tree does not fold or move (`a_version_chord_is_never_a_plain_arrow`), a pair of choices does not flip (`generalization_sets_are_made_from_the_menu_the_shortcut_and_properties`), and a text field only moves its caret by a word (`a_version_chord_in_a_field_steps_or_moves_the_caret`) |
| macOS and the in-window bar hold the same rows with the same keys | app, harness | Fine: `the_menus_are_the_tables_with_the_designs_keys`, `the_bar_is_drawn_when_told_and_opens_a_menu_at_the_designs_sizes`. macOS's Help menu (AR-490) holds only the system's search field (`the_bar_ends_in_a_help_menu_in_the_catalogues_words`, `window_and_help_get_their_roles_once_the_bar_is_installed`; the field itself is seen by hand), where the in-window bar's Help holds About; its application menu holds the system's Services, Hide Others and Show All beside Hide (AR-489, `the_application_menu_has_the_systems_rows_in_their_usual_order`; what they do is seen by hand), which the in-window bar has no use for; Close project has ⌘W in both (Ctrl+W in the window's bar, AR-488), off on Home as every row of a project is; its Window menu (AR-463) holds the system's Minimise and Zoom, and the system's own rows below them as its windows menu (AR-509, `window_and_help_get_their_roles_once_the_bar_is_installed`; the rows themselves are seen by hand), which the in-window bar leaves to the window's frame. File's order differed between the two; decided in AR-454 and built in AR-472, it is one table with the same groups on both (`file_has_the_same_groups_on_every_system`) |
| Behind a dialog only About, Hide and Quit stay on | app | Fine on macOS, seen with About open; Services, Hide Others and Show All (AR-489), the system's own, are never turned off by Archforge, as they act on the applications and not the project (whether each can act is the system's to say); Window's Minimise and Zoom (AR-463), the system's own, stay on too, as they act on the window and not the project; the in-window bar closes instead (harness) |
| Every label goes through the catalogues, with its ellipsis kept in all seven | code | Fine, by a scan of the catalogues and `every_action_keeps_its_name`; labels fit the menu in English, German, Spanish, French and Portuguese (harness, probed by hand on an ER project; Japanese and Chinese are not drawn there, a class diagram's Model rows were not measured) |
| An ellipsis on every row that asks for more, one verb per action | code | Decided in AR-454 and built in AR-461: History… and Switch branch… have one; View's panel rows and Minimap are nouns with a tick while shown (`a_row_with_a_tick_is_a_check_box_checked_while_its_thing_shows`); Open project… in File, the strip and the search; Exit and German Datei on Windows and Linux, Select All in the native bar (`the_wording_follows_the_systems_bar`, `the_bar_in_the_window_says_its_systems_words`) |

Journeys to draw in `ArchforgeUx.figcraft`, from page 02's components, in light and dark, with real
content:

1. **Review → Save version.** Unsaved state on the chip and rail; Working changes; element
   Before/After; the dialog; changed-after-review; after saving; no-changes and failure variants.
2. **Browse → inspect → return.** Chip list; version details; viewing with banner and read-only
   Properties; refusals (editor open, Chat running); Back to current work; unavailable and
   long-history variants; 640 px.
3. **Compare two versions.** Selector with Swap; list with the pair in the header; element
   comparison with a related link; diagram comparison with model and layout apart; identical,
   first-version and too-large variants.
4. **Restore.** Confirmation; unsaved work kept; the new version; failure.
5. **Branches.** New from current work and from a version; Branches section and chip with two
   branches; switch with unsaved changes; a new branch's empty Chat; rename; delete confirmation;
   `Can't be merged yet`; failure states; 640 px.

Stories and PR-sized subtasks are under AR-143.
