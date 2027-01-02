# archforge-notations

**Purpose.** The notations a project holds, composed, as a value (`Notations`). Each metamodel
brings what it adds to the store as a `Part`: its metamodel, its index and slabs, and the tables and
list tables its objects are stored in (the shared core and the diagrams first, then the notations').
Each notation brings what it answers in the project's view as a `Notation`, and its own commands.
So one universe, one store, one database, one view and one command table hold the notations side
by side. The product's composition is `NOTATIONS`: ER, and UML's structure and use case diagrams.
The app and the command-line tool hand it to what makes projects (`forge-ux/adr/0003`, "Two registries"), and none
of those names a notation: the shell takes it as a value, `Shell::new(services, notations,
screens)`, from the app (`apps/archforge/src/lib.rs`), with the screens registry; the app's
projects host (`apps/archforge/src/projects.rs`) and the agent's tools in the command-line tool
(`apps/archforge-cli/src/main.rs`) use it.
The gate holds this true: its `layers` step refuses a link from the shell, its interfaces, the
project store or the command-line tool to a notation crate, in production or in tests (rule 3 of
`xtask/src/notation_rules.rs`, `forge-ux/adr/0004`), and a notation's command name in any of their
files (rule 5); only this crate, a notation's own screens crate and the app link a model crate
(rule 1). The shell's and the project store's tests hand them a composition of their own, the fake
notation (`fake`, feature `testing`, `forge-ux/adr/0005`, "Tests follow the plugin").

**Layer.** 8, the one crate above the notations (7) that names them all; below the shell's
interfaces (9) and the shell (11).
Pure, builds for the portable target.

**Binding rules.** The tables are stored in the order of a composition's parts, and the project's fingerprint
is taken over them in that order: a metamodel joins at the end, and the fingerprint the tables had
goes to the project crate's `EARLIER_MODELS`, so a project of the earlier list is brought up to date.
A metamodel that gains a table changes the fingerprint the same way: the diagrams' table of packages'
default diagrams (`diagram_default_diagram_binding`, AR-552) put 0.14.0's on that list. Such an
upgrade only adds the tables and columns that came since, as storage always has; it migrates no
diagram kind and rewrites no row. A project's database holds only the tables rows have gone to, so a
notation's tables cost nothing until the project uses it. A session starts with its composition's `view()`, never
the empty default view, which holds no notation and so knows no diagram kind. A model holding a
diagram of a kind none of its composition's notations knows, such as one an earlier version stored, is refused as it opens,
with the typed `UnknownKinds` naming every such diagram and the kinds known, before anything is
built from its rows; nothing in it is migrated, renamed or removed, and it is never shown under
another kind. A default-diagram binding (Decision 12) that names an owner or diagram the rows do
not hold, or names none, refuses the model the same way, with the typed `BrokenBindings`. One that
names the wrong thing (a package with two, none, or a diagram of another kind or package) opens as
it was stored and is reported, never repaired: the rows read back unchanged, and a repair that
would change a binding, compared by ids, is refused. A version opened to be looked at reports its own.

**Public API.**

| Item | What it is |
|---|---|
| `Notations`, `Notations::new` | a composition: the parts its notations' metamodels bring after the shared core's and the diagrams', the notations its view asks, their own commands, and the commit check their changes pass, if any; every item below but `Session`, `OpenError`, the bindings' check and `differences` is one of its methods |
| `NOTATIONS` | the composition the product ships: ER's and UML's parts, notations and commands, every change checked against the UML merges it affects (`archforge_uml::revalidation::commit_check`, 401-16), every model opened checked against UML's stored merges (`archforge_uml::package_relationships::invalid_stored`, AR-631) |
| `stored_check`, `StoredCheck`, `invalid_stored` | the composition with the check a model passes as it opens: what it breaks of the rules no edit can break, as an `archforge_engine::InvalidStoredModel`, none when it keeps them; what that check finds in a store, none for a composition without one (AR-631) |
| `Part`, `parts` | what a metamodel brings to the store, its name rule, its claims, what rests on what and the rules of its lists among it; the shared core's, the diagrams' and the notations' parts a project holds, in the order their tables are stored |
| `Part::methods`, `methods` | the control methods a part's notation answers through the shell's agent hook, listed beside its command table (ADR 0006): UML's `archforge_uml::methods::METHODS`, ER's and the shared parts' none; `methods()` gives each with the index of the metamodel whose part lists it, so the shell finds a method's notation by the list and the command-line tool lists their MCP tools before Archforge runs |
| `notations` | the notations a project's view asks |
| `name_kind` | the kind an element is told apart within by name in its owner, by its metamodel's rule (UML's is `archforge_uml::names::kind`, ER's `archforge_er::names::kind`): the check as a project opens refuses only two of one kind named alike (AR-208, AR-209) |
| `view`, `kinds` | a `ProjectView` of the notations; the diagram kinds they know |
| `universe`, `store` | the universe of every notation; an empty store over it with the host's ids |
| `storage` | every metamodel's tables and list tables, in the order of `parts` |
| `claims` | what may exist once in a model, every part's rules and `name_kind`'s, and what rests on what (`archforge_mof::claims::Claims`), for the host to hold in those tables |
| `list_rules` | what two branches may do to each list of a model, every part's rules (`archforge_mof::places::ListRules`): `store` gives them to the store it makes, and the host stores the lists by them |
| `registry`, `Session` | the edit area, the shared element commands, every notation's own, the diagrams' and the skills', with the composition's commit check; a project's session, `Session<Store, ProjectView>` |
| `registry_checked` | the commands of `registry` with a commit check run on every change before it is kept, in place of the composition's, whose refusal takes the change back whole; for tests of an operation's atomicity (AR-641) |
| `new_project_session` | a session with the project's Model root named `name`; the host supplies the ids |
| `session_from_rows`, `session_from_rows_repaired` | a session rebuilt from a project's rows and checked (by `check_kinds_in_rows`, `check_bindings_in_rows`, then `name_kind`), saved as it is; the second runs a repair on the store first; refused with an `OpenError` |
| `session_from_rows_diagnosed`, `Opened` | the second, with the problems of the store the session gets, after the repair (`open_problems`), beside it; a store that breaks rules no edit can break (`invalid_stored`) opens as it was stored, its session marked with `Reason::InvalidStoredModel` (`Session::mark_invalid`), whether the project is opened, a version is loaded in the work's place or one is looked at (AR-631) |
| `open_problems` | what every notation of the composition reports wrong in a store as a project opens (`Notation::open_problems`), each an `OpenProblem` of the diagram crate, in the order of the notations: UML's default-diagram binding problems today; then each diagram two type tags list, as rows edited in the database can hold (a merge that would leave it is refused), as its kind's notation's (`archforge_diagram::types::open_problems`, AR-956) |
| `open_steps` | what every notation of the composition changes in the model of a project just opened, to bring a shape an earlier version saved up to date (`Notation::open_step`, an `OpenStep` of the diagram crate: one of its commands, run as one step written with the next change and undone like any), in the order of the notations; what a refused step could not do, in English: UML's root package today (`uml.model.root`, owner 2026-11-04), which the shell takes as it adopts a project |
| `OpenError` | why rows do not open: `UnknownKinds` or `BrokenBindings`, which callers match, or any other reason in English |
| `check_bindings_in_rows`, `BrokenBinding`, `BindingEnd` | the default-diagram bindings in rows whose owner or diagram is no row of any table, or none |
| `check_kinds`, `check_kinds_in_rows`, `UnknownKinds`, `UnknownDiagram` | the diagrams of kinds no notation knows, in a store or in rows of any shape whose diagram table has its `id` and `kind` columns, read by name alone, so a host checks a project before it brings its tables up to date |
| `fake::{NOTATIONS, KIND, OUTLINE, TYPES, PART, part, MAX_NAME, Sketch, measured}` | feature `testing`, never shipped: the fake notation, Sketch, on archforge-mof's toy metamodel, composed alone (`fake::NOTATIONS`): packages, classes, their attributes, operations, generalizations and associations, descriptions in owned comments (an association takes none, so a test has a kind that does not), its two diagram kinds, a sketch (`KIND`, `test.sketch`) with two types, `rough` (the default) and `neat` (`TYPES`), and an outline (`OUTLINE`, `test.outline`) of a package or a class, without types, which shows no element, its `sketch.*` commands and its control methods (`fake::METHODS`, `sketch.job.request`, `.status` and `.cancel`, which the shell's tests answer); for the tests of the shell and the project store, which name no real notation; its rows survive a save and a reopening (`tests/fake.rs`); a class named `PART` fills only a `part` of its node, for the tests of what is seen past a figure (AR-1073); `measured` counts how often a card of it was measured where it is drawn on the thread, for the shell's tests of what a frame measures (AR-946) |
| `freeze_within`, `store_from_frozen`, `SnapshotError` | an effective-result worker's input copy of one authored revision (398-C): `freeze_within(store, limits)` takes the copy (`Store::freeze`) on the interface thread only when the handles the store has given out (`Store::len`) are within UML's snapshot records (`archforge_uml::limits::Limits`), refusing one over the cap before the copy is taken; `store_from_frozen(frozen, limits, budget)` on the worker counts the copy's reference edges and accounted bytes without building its rows (`Frozen::account`), refuses one past its cap, then builds the rows and restores them into an empty store, the request's `Budget` ticking two units per object, so a cancel stops it; `SnapshotError` is a limit reached or a cancel (`Stopped`), or rows that did not build. The session is untouched (`tests/notations.rs`) |
| `differences` | what differs between two states of a project, classified and named (`classified`), and one element's or one diagram's two sides (`element_sides`, `diagram_sides`), each taking the composition the project is of first; a diagram whose type changed is one `Changed` diagram with what it had and has (`Difference::retyped`, `Retyped`), its type tags never listed (AR-956), and one that shows the types of other values is one `Changed` diagram with those it shows and hides by name, `don.age` (`Difference::value_types`, `ValueTypes`), its objects' boxes changed in its layout and the tag never listed (AR-953); on the card of an element a relationship's row says whether it leads to that element (`ListRow::incoming`), and the sides of a relationship say whether it joins other elements than before (`CardLists::ends_moved`), none for an association, whose ends are members of it (AR-978); an object goes by its header, `don : Person`, as Models writes it (AR-967); a link is one difference, named by its objects and ends, `don —father/son— jim`, its slots and their values never listed (AR-938), an actor, a component, an include or a use case moved to another owner is one difference, its own, while of any other element moved its owners are listed (AR-1072, AR-973, AR-978), a use case's subject added or removed is the use case's difference alone, and drawn it is one change of its diagram's model, its line named as it is and an n-ary one's legs by their ends and objects, `father = don` (AR-965) |
