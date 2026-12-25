# archforge-project

**Purpose.** A project on disk: `<name>.archforge`, the data folder of a Dolt server with one
database, `project`, whose `settings` table says what the project is. Creates it, opens it, reads
its settings back, and closes it.

**Layer.** Host services, layer 13, above `archforge-dolt`: the application uses it, the interface
never depends on it.

**Binding rules.** A name follows `archforge-names`. A creation validates first, keeps a marker
file until it is finished, and undoes itself on failure, removing the new folder only while it is
still the one it made (same identity, marker or empty). A folder from elsewhere is never trusted:
others may not write to it, its own `.dolt` may hold nothing but what Dolt's server leaves there (its
lock, a lock it was killed while writing, and the folder `tmp` with its own temporary files), and its
settings are read with a cap on rows, keys and values; anything unexpected is refused, never changed.


The model's tables are the notations' generated storage, composed by `archforge-notations`;
a project's database holds only the tables rows have gone to, made with the first rows, and a table
it lacks reads as empty, so a notation the project does not use costs it nothing. The table
`model_tables` names every model table rows have gone to, written with those rows: one of them
missing is a loss, and the project is refused rather than read short. A project of an earlier
Archforge records the model tables it holds when it is brought up to date. Every table's shape
is looked at in two queries, whatever the number of tables. A project whose model fingerprint is an
earlier Archforge's is brought up to date when it opens, but only by adding the columns that come
after the ones a table has, empty or holding what a new object holds. A table
Archforge does not know, columns it does not write, or a list table of another shape keep the
project refused, unchanged, and so does the lack of one of the six tables below or of a column of one: a project
saved before they came (0.16.0 and earlier) is made anew. Opening refuses a project whose database holds triggers,
stored procedures or events, since Archforge's writes would set them off.

Dolt merges two branches row by row, so the tables themselves refuse what would not open. `model_part`
has one row for every element, by its id: every column and every list that refers to an element, and
every list's owner, is a foreign key to it, found from the metamodels, tag entries included. A merge
in which one branch removes what the other refers to is refused. `model_claim` has one row for
everything that may exist once, keyed by a digest of what it is, with the element that has it: a name
among elements of one kind in one owner, an object's slot for a feature, an element on a diagram, a
diagram's type, one relationship of a kind between the same two. The rules come from the crates that
own the lists (`archforge_mof::claims`, composed by `Notations::claims`). Two branches that each make
one conflict in its row. An element's row of `model_part` holds a digest of its owner and its own
claim, in one cell and also when it claims nothing, as an element without a name. So when one branch
gives an element another owner and the other a name or yet another owner, that cell conflicts. The
digest holds a claimed name as spelled, so a rename that changes only the case meets a move as well
(UML's package Types is known by its name exactly), while the claim ignores case. A name nothing
claims, as a dependency's, is in neither: no rule reads it with the owner, so its rename and a move
merge. These tables and the three below are made with the first preparation, written with the model's
rows, and part of its fingerprint. A merge refused on Dolt's command line stays in progress until
`dolt merge --abort` on that branch: until then the branch is not opened, and after it both branches
are as they were.

What two branches add to one list merges (AR-995). A list of parts has no table: an element's row of
`model_part` names its owner and holds its place in one cell, the owner, the list and a rank among
the entries, so an addition is a row of its own, and an element two branches put in two places is
refused. A list that refers to elements held elsewhere, or holds values, keeps its table, keyed by
owner and position; one without order, a tag's elements, by owner and value. `model_order` has one
row for each mark the store keeps (`archforge_mof::places`): of a list whose order, or whose content
where it is decided as a whole, only one branch may change unless both change it alike, lists that
share a mark having the row of one of them, and of who owns whom, so that two moves never close a loop.
The notations say which rule a list has (`Notations::list_rules`). Places and marks are read back, as
they are the only record of a list of parts: a place whose list, owner or rank cannot be is damage, and
the project is refused with the row. They are no content of the model.

Some elements rest on another: its name and its owner say what they are, or where they must be. A UML
primitive type called like a built-in one is built in while its package is Types, and an extension is
in its stereotype's profile. Were one branch to rename or move the other element while another branch
makes one that rests on it, every row would merge and the model would say what neither branch said. So
`model_anchor` holds the digest of `model_part` once more for each element others may rest on, a
package or a stereotype, and `model_rest` has one row for each element that rests on one: the other's
id and digest, by a foreign key to the pair. A rename or a move changes the digest, so what another
branch let rest on it refers to a pair that is gone, and the merge is refused. Branches that each
add what rests on an element neither changed merge. The notations say what rests on what
(`archforge_mof::claims::Rest`). Nothing is read from the two tables into a model, but they are looked
at as a project opens: a rest that is missing or wrong, or names an anchor that is not there as it is
now, is damage, since a later merge would take what it must refuse.

All of this holds where two branches have one newest common version. Branches that merged each other
before can have several, and Dolt then compares with a version it makes up of them, which may lose a
change without a word. So Archforge judges the merges a branch comes from before it reads the branch
(`src/judge/`, AR-995): on opening, on switching, on comparing with another branch and on making a
branch from one. A merge with several newest common versions is worked out again in memory, from the
versions themselves: the common versions become one state, and the two sides are merged from it, row by
row and cell by cell. Of three or more common versions a row of that state is the one that comes out
wherever the version that has it is merged with one of the others, so their order plays no part. An
element two of the common versions clash on, or with a row none of them wins like that, has to be alike
on both sides, nothing else may clash, no reference may break, and the rows have to be the ones Dolt
stored. Anything else is not taken, a merge that cannot be worked out again among it
(`Error::BadMerge`). The branch stays as it is, and the error gives the commands that take the merge back: a branch for each good version that
would be on none, then the reset. A merge with one common version is taken as Dolt made it. A merge
that is not finished (`Error::MergeUnfinished`) and a history that was cut, as by a shallow clone
(`Error::HistoryCut`), are refused as well. A version that is read, as to compare with it, is refused
like the branch the way back is for, so a merge not finished there is named before any reset. What
could not be read is an error of its own (`Error::MergesUnchecked`), told apart by where it failed
and never by the words of an error, and says nothing of the merge. The database is only read. What is
good is remembered in the file `judged` in the project folder, outside the database so that no merge
touches it: the number of the rule, and the newest commits whose whole history is good, 64 at most.
Lost or damaged, it costs the time to judge again. Only `dolt merge` is covered. A squash merge, a
cherry-pick, a rebase, a revert, an amended version and `dolt_squash_history()` leave no merge to
look at, are not supported, and are not noticed.

The sixth of these tables, `model_work`, keeps work that is not saved whole beside a merge
(`src/work.rs`). Dolt refuses a merge beside changes that are not committed only when a table they are
in differs between the last versions of the two branches, so one could remove a class that an unsaved
attribute has as its type. So every write that leaves the model with unsaved work puts a new random
mark in the table, in the same transaction, and one that leaves none puts back the marks of the last
version, two after a merge. Each version that changes the model has a mark of its own then, a merge
that brings it changes the table, and Dolt refuses that beside other work. It is a new mark at each
write because a project's folder can be copied with its work, and the copies must not save two versions
under one mark. Settings and conversations are no work, but a question that is not committed yet can
stop a merge by the same rule, until the project is opened and closed. A merge that leaves the model
alone still goes through while the branch has no version of the model of its own since the two parted,
and Dolt then drops the foreign keys of the tables no version has. Preparing the model puts back each
that is missing. When a row refers to what is gone the branch is refused (`Error::Dangling`), nothing
is written, and the manual has the way back. Dolt does not check the foreign keys of unsaved work
beside a merge, so reading the model looks at every reference itself, whether its key is there or not.

While a project is open, something else can change its database: a merge over the server, a version made by
hand, a changed row. Archforge writes nothing over it (AR-1028, `src/outside.rs`). The project goes by one
state of its branch: Dolt's hash of what each table of the model holds, those `model_tables` names and the
seven of Archforge's own, and the version a branch for that work starts from. Opening, a change of branch
and Don't save remember the newest version there, the first two also beside unsaved work. After that only a
version proven to hold the work takes its place, by a save that made it or a look that found nothing
unsaved. The project takes a state over only with the rows that go on screen, in `open_model` and
`move_to_branch`, and after its own writes. Every write, every save and Don't save looks first, in its own
transaction, and answers `Error::ChangedOutside` when the branch holds anything else or a merge is not
finished. So do a new conversation, a question and a repeated question. Conversations, the settings and the
newest version are not compared. The rows, and whether they are saved, are read in the transaction that
looks, and the places, which come over a second connection, only when that one sees the same hashes, so
nothing that comes in meanwhile is in them. A project that was not prepared is not written
(`Error::NotTaken`). A table of the model with a row that `model_tables` does not name stops every write
too, as the hashes do not show it. A save counts only when the version it made, which the answer to the
commit names, holds exactly the work, whatever is on top of it by then. After a write whose answer was lost
either state counts, and the next look waits until the server has dropped that connection
(`Error::Unanswered`), so the write cannot arrive later. A chat commit waits while a merge is not finished,
as it would finish it. What comes in after the look Dolt compares itself as the transaction is committed:
another place stays beside the write, the same place refuses it. Work that cannot be written goes to a
branch that starts at the last version before the change (`create_branch_from_work`), so that a merge of
the two has both. A new branch is looked at as well before anything is written to it. One whose creation
failed or stopped goes only while it is exactly its start, with nothing uncommitted and nobody on it
(`src/creation.rs`).

A write compares the model's rows with those the tables hold and writes only the ones that differ,
all of them or none. A table of which more rows go or change than stay, once they are many, is
emptied and filled again. The rows are written with the database's foreign key checks off, because
with them on a large removal takes seconds. Rows that refer to an element that is not among them are
refused before anything is written. A table first used since the last version goes again with its
last row, and its name from `model_tables`, so an edit and its undo leave nothing unsaved. One the
last version has stays. This holds after a step that failed, too, whatever it left. What is staged
counts for nothing outside a Save: a Save unstages first and commits what the working set changed
since the last version, and that is what tells whether the project is unsaved, so a table first used
that a failed Save left staged goes with the undo as any other. A table of the model that the last
version lacks and `model_tables` does not name, staged or not, is needed by no version and by no work,
as rows and their table's name are written together. A failed write leaves one empty, as the database
keeps a table's making whatever becomes of the transaction, and takes it away again; `dolt reset --hard`
and `dolt stash` leave one with its rows. Preparing the model takes away what is left, after it has
looked for a merge that is not finished, and writes nothing when there is none. A table the last version
has and one that is not the model's stay. A name alone does not say that a table is the model's: when
one under such a name is not as Archforge makes it, somebody else's rows may be in it, so opening and
writing refuse the project (`Error::Damaged`) before anything is taken away, put back or written. Of a
table `model_tables` names the columns are looked at. One it does not name has to be what the database
makes of Archforge's own definition, with its key, types and defaults and nothing beside them, but for
the foreign keys, which a merge may have dropped. The same is asked of a table that is there under the
name of `model_tables`, or of one that holds the model together, before the model is prepared for the
first time.

The project's conversations (AR-206; the signed-off schema is `docs/design/chat-storage.md`) live in
seven tables of its own, `chat` and `chat_*`, outside the model's tables and fingerprint; no model
table may take such a name. They are made with the first conversation, and a project of format 1 or
2 becomes format 3 only then. They are committed in chat commits of their own (author
`Archforge chat`), staging only the chat tables, at a turn's end and when a conversation is made,
renamed or deleted; Save stages every changed table but them, by name, and they never make the
project unsaved. Don't save commits what of them waits and refuses when it cannot, so its reset never
puts them back. The settings go into a chat commit only when they hold no other change, so a model
fingerprint is never committed without its tables. A question is capped and refused when it holds a
kept API key (`archforge-secrets`); what an agent or tool produced is cut and marked; everything read
back is shape-checked, capped and refused with its reason, and a damaged chat table never blocks the
model.

**Public API.**

| Item | Signature |
|---|---|
| `Project::create` | `pub fn create(dolt: &Dolt, opts: &ServerOptions, folder: &Path, name: &str, created_by: &str, now: &str) -> Result<Project, Error>` |
| `Project::create_with` | the same with `Hooks` (a step after the server starts, a cancel flag) |
| `Project::open` | `pub fn open(dolt: &Dolt, opts: &ServerOptions, path: &Path) -> Result<Project, Error>` |
| `Project::{settings, path, server, close}` | the open project's facts, its server, and closing it |
| `Settings` | format, name, created by, created at |
| `timestamp` | `pub fn timestamp(unix_seconds: u64) -> String` (RFC 3339, UTC) |
| `ModelSchema::{new, tables, junctions, fingerprint, references}` | a model's tables and list tables, with what may exist once in them and what two branches may do to each list (a rule the tables cannot hold is refused); `references`: each column that refers to an element, after its table |
| `Project::{prepare_model, write_model, read_model, has_unsaved, commit}` | the model's tables; a model larger than `read_model` reads back is refused as it is written; Save commits every changed table but the conversations' |
| `Project::{save_version, save_with, save_with_steps}`, `Saved`, `SaveFailure`, `AfterFailure` | Save, saying the new version, which holds exactly the work, or, when it failed or took in a change from outside, whether a version exists all the same; `save_with` takes the commit step and `save_with_steps` the staging too, so a test can fail them or lose their reply |
| `Project::check_history`, `Looked` | refuses a branch that comes from a merge not to be trusted, an unfinished one or a cut history, reading only; what was looked at: the versions, the merges with several newest common versions, those of them whose common versions clash, and how often several common versions were worked out as one state, each two of three or more counted as well. All that reads another branch or a version of one asks it first, and `prepare_model` does for the current one; `read_model` does not |
| `Project::check_branch_settings` | what `check_branch` checks first, writing nothing: the branch's database is usable, its settings read cleanly, and it holds no triggers, procedures or events |
| `Project::{unknown_diagram_kinds, branch_named}`, `MOST_UNKNOWN_KINDS` | the kinds of a branch's diagrams outside the known ones, at most `MOST_UNKNOWN_KINDS`, read raw from `diagram_diagram.kind` on every shape it has had, as UTF-8 text whatever its character set and cut to 256 bytes, before the project is prepared and writing nothing (no table, no diagrams; a generated `kind` is damaged, as the shape check finds it; held while a rename is unclear); the branch a stored name means, only looked up: what a host checks before an opening writes anything |
| `Project::discard` | `pub fn discard(&self, now: &str) -> Result<(), Error>`: Don't save; the conversations are kept, and this session's change links go back to their state at the last save; refused beside a change from outside |
| `Project::check_outside`, `Error::ChangedOutside` | whether something else has changed the model since this project last read or wrote it, or a merge is not finished; only looks. `write_model`, `save_version`, `discard`, `create_chat`, `start_turn` and `rerun_turn` look themselves |
| `Work` | what an opening, a move to a branch and a comparison read: the model's rows and whether they are saved, of one state |
| `Project::open_model` | `prepare_model` and the work for the screen; refused as changed from outside when a table was missing as the project was looked at, or it went on changing meanwhile |
| `Project::read_work` | the work the project goes by, for a comparison or a copy: refused beside a change from outside, and nothing is taken over |
| `Project::{take_branch, move_to_branch}`, `Taken` | what `check_branch` does, as `Work` and with the state it is of; the move that puts exactly those rows on screen and goes by that state from then on. `set_current_branch` alone knows no state, so nothing is written until `prepare_model` |
| `Project::create_branch_from_work` | a branch at the newest version, or at the last before a change from outside, with the work's rows: those given, which the project does not hold, or those stored, refused when something else changed them (`BranchCreationError::ChangedOutside`). When a step fails, the answer says so if the branch stays |
| `Project::{create_chat, start_turn, append_reply, append_tool_call, end_turn}` | make a conversation (its title refused when it holds a kept key); start a turn with its question (refused over 64 KiB or holding a kept key); both refused beside a change from outside; append replies and tool calls; end it with what it changed, then a chat commit |
| `Project::{set_change_states, rename_chat, set_chat_model, commit_chats, open_chats}` | change links after undo or redo; rename; the next turn's model; commit what waits; on opening, interrupt turns left running |
| `Project::{delete_chat, restore_chat}`, `Deleted` | delete a conversation in one chat-only commit, what waited committed first, giving its label and the commit before (it stays in that commit); bring it back from that commit, every row in one chat-only commit, refused when listed, the commit is not the project's or lacks it, its label is taken, or the project is full |
| `Project::{list_chats, load_chat}` | the conversations newest first with provider and message count (`Listed`); one conversation whole (`Conversation`) |
| `TurnSpan` | a turn's session revisions before and after; `moved(state, revision)` says whether undo or redo undid or applied it |
| `CHAT_TABLES`, `CHAT_AUTHOR`, `limits` | the seven tables, the chat commits' author, the size limits |
| `FORMAT`, `EXTENSION`, `DATABASE`, `MARKER` | the format written and read, the folder's extension, the database, the unfinished marker |
| `Error` | one enum; every variant names the value it is about |

**Features.** `testing`: steps for tests to halt, fail or look, among them `fail_judging` and
`judging_goes_well`, which make one read of the judging fail (`JudgingFault`), `meanwhile`, which acts
between two steps of a write, a save, Don't save or an opening (`Moment`), and `lose_the_answer`, which
loses the answer of a write that arrives, does not, or is still on its way (`Unheard`, `on_its_way`).

**Tests.** `tests/project.rs`, `tests/model.rs` and `tests/chat.rs` (the conversations) against a real dolt 2.9 or later within major version 2. They run on macOS and Linux;
the Windows run is still to be done. Merges and the judging of them are tested with real models in
`apps/archforge/tests/saved_model/`.

**Non-goals.** The Open screen and the recent list; the chat panel and the agent runtimes' private
folders.
