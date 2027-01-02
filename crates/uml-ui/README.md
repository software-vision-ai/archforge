# archforge-uml-ui

**Purpose.** UML's screens (`forge-ux/adr/0002`, "Notations are plugins"): what UML brings to the
shell through the shell's interfaces (`archforge-shell-api`), and nothing of the shell itself. Its
screens part, `UML`, gives the shell UML's notation (`NotationUi`: its packages, classes,
interfaces, enumerations, data types and primitive types in Models and the search, Properties'
bodies and editors for members, ends, constraints, qualifiers, template parameters and bindings,
nested classifiers, generalization sets, profiles and the stereotypes applied, its actors, rows of
their package after the packages it holds and before its classifiers, made, renamed and deleted
there, which the search finds by name with their whole path (AR-1071), dragged onto the package or the class
they go to, with Properties for their name, description and Owner (AR-1072), its use cases
(`uml_use_cases`, AR-973), rows of the package or classifier that owns them, after a package's actors and before a
classifier's nested classifiers and members, at any depth, made by `+` in a package and by New inside in every element that may own one,
found by name with their whole path, with Properties for their name, description, Owner
and their subjects, each a row that selects it, with a `+` that opens `uml_choose` on the classes and components and a button that removes
one (`uml_subjects`, AR-975), or the dialog `uml_subject_depicted` with the diagrams that draw the use case inside it, each a row that opens
it, a dragged use case taken by a use case diagram and by the row of an owner, the owner
picked or dropped on proposed in the dialog Move (`uml_move_use_case`: both say what stays, what deleting that owner would do or why
it cannot own the use case, read from the model at every frame, shorter where it would not fit, so that the sentences on the
deletion are always drawn whole, and only its Move changes it), its components (`uml_components`, AR-974), rows of their
package among its classifiers, which open onto the use cases they own, made, renamed, dragged onto a package and found as an
actor is, with Properties for their name, Owner, description, the use cases they own and those they offer, each a row that
selects it, and refused by every canvas but a use case diagram's, where it is a system boundary, its objects, rows
of their package after its classifiers and generalization sets, each its header, `don : Person`,
which the search finds it by (AR-936), opening onto its slots, with Properties for its name,
package and classifiers (AR-969), its value, typed and written as its field is left, a refusal kept
under it with the text (AR-926), and its Slots, a line for each attribute its classifiers have or
inherit, set or not, with the control its type gives it, null, Clear and the open diagram's choice to
show its type (AR-954) and, for a value naming an object that diagram shows, to draw it as a path
(AR-951), a value that is an object picked by its header from a list that filters as it
is typed into (`uml_object_pick`, AR-963), a data value filled field by field under its attribute's
line, each field a line of its own, `Add value` making one (AR-949), and a classifier's instances at the end of its Properties, a
click selecting one (AR-970), its links,
rows of their package after its objects, each by its ends, `don —father/son— jim`, which the
search finds it by (AR-934), named so in Properties under their kind line and never renamed
(AR-968), with Properties for the association each is a link of and the object at each of its ends,
picked from the same list as a value (AR-966), a link object, an association class's link, an object
in all of these, its row, its search entry and its Properties an object's, each end one object picked from the list, never a list
of values whatever the end's multiplicity, labelled as a link's Properties label its ends, by role or else type, numbered where two
read alike (`uml_links::end_labels`), the search bringing its
card, else its line, else as a link's the object of its first end that a diagram has a card of, else of its first end that names one, a line the canvas cannot draw counting as none (`archforge_diagram::drawable`), and a drag from Models sizing its card
once its line is drawn, without the ends that line says (AR-946), its problems,
the stored merges that make a model invalid as stored for the shell's banner, each on its merge
(`invalid_stored`, AR-632), refusals and words), the UML use case diagram's kind (`uml_use_case`,
AR-991: its card and words, and how New diagram makes one, of any element the model's
one rule takes (`archforge_uml::contexts`), each with its icon and the word for its kind, AR-992, which
the question before one goes names with it; what New diagram says once the one chosen is removed,
AR-993; its figures, `uml_figures`, each a `Figure`, the one table of the step that places it, its shape and where its name goes: an actor on it as a stick figure with its name under it, both where
`archforge_diagram::figure::stick` has room for them, which is where a note's link ends, the name broken by
`stick_lines` as wide as the font really draws it, the figure and each line drawn a `CardPart`, by which a press
takes what is seen, dragged from Models,
moved, resized, renamed on its name and selected like any card, AR-1073; a use case on it as an ellipse with its name
inside, broken by `archforge_diagram::figure::inscribed` at the widths the font has at a zoom of 1, its `CardPart` in the shape
of the curve, so that a press beside it is the canvas's, AR-973; a class or a component on it as a system boundary, a
rectangle with its keyword and its name on one line, cut at the rectangle's edge and whole on hover, without a `CardPart`, so that
what stands in it and the lines over it are pressed first, an actor in several in the ink for the fill of the uppermost, as the
words and the border of one without a fill of its own, and without any control of a class's card, as the use case diagram's kind
draws no card controls and opens no member editor, AR-974; its Actor, Use case and System boundary tools, whose click opens one form,
`uml_new_element`, New actor (AR-972), New use case (AR-973), New class or New component (AR-974), what differs between them in one `Kind`
each: the words, the ids, the command, who may own one, any package or classifier for a use case and a package for the others, and what a
person can do instead where the name is taken. The System boundary tool, `uml_system`, makes what the menu of its chevron says, kept in
`UmlState::system`; that menu and the classifier tool's are one, `uml_tool_menu`. Its first choice, Existing system, opens the dialog
`uml_choose`, which lists elements of the model by their paths and picks one: whoever opens it implements `Choice`, its words, the
elements it offers, each with the reason where it cannot be taken, when it is over and what a pick does, and hands it to
`uml_choose::open`. Without `Words::asks` a click on a row or Enter picks it at once. With it the dialog asks: a row is the name with the
owner's path and the reason after it, a click only reaches it, and Enter or the button confirms; Cancel and Escape give the keyboard
back to where it was. `uml_choose_target` opens it so for the use case to include (AR-978), from the `keys` of the use case diagram's
kind and from its `tool_entered`, and a pick makes what a drag makes, through `uml_use_case_lines::draw`. What is reached in it is an element, whatever
an agent adds or removes beside it, and no two rows with different paths read the same as far as a row has room: it tells `ux::cut_around`
which parts tell a row from others and which names those have there. It reads the names anew when the model or the language changes, and
builds what a row shows only for the rows in sight. The form's name,
suggested or typed, and its owner, chosen or gone, are followed in the model on each frame, and Create makes the element and
its figure in one undo step. New use case has a field more, its subject (`uml_new_subject`, AR-975), which only it holds: the system whose
boundary is around the place clicked, read anew with the model, or one picked where there is none, and the sentence where the use case
will stand, which says too when that system is gone. Its list of owners, `uml_panel::OwnerList`, read anew when the model or the language
changes, has rows that are each a path with a kind and an icon where the elements offered are of several kinds and with the reason where one
cannot own it, folds each name once for what is typed, and is the one list that a use case's Owner, the dialog Move, an
actor's Owner, a component's Owner and an object's Package open too; Properties of a relationship between two roles,
`uml_roles`: a select for each role, opened by the same list, each with the button that
goes to its element, what the two do in a sentence or why the pair is refused, Cancel and Apply over a `Pick` that
holds the ends picked and sends only those, brought into view after each pick, and that an end of the line can be dragged too. A `Kind`
tells it the roles, the candidates with their reasons, the sentence and the ids, and draws what is its own above and below: `uml_participation`,
an association of an actor and a use case, draws its name and the direction or the aggregation that a file gives it, in words with the
button that removes it, and `uml_inclusion`, an include, asks `inclusions::Choice` once for the use case at the other end; `uml_related::section`, the one section Relationships of an actor's and a use case's
Properties, a row for each association and each include with what it says of the element at the other end; its Relationship tool, which is the structure
diagram's in `uml_relate` with what a diagram offers, and the kind chosen on it, said once in `uml_relate::On`: here
Association, drawn between an actor and a use case, and Include, from a use case to the one it includes (AR-978).
`uml_use_case_lines` holds how each is drawn: one `Landing` says what letting a line or a moved end go would do, so the
preview, the words while dragging and the release agree: make it, draw or select the line of the one that is there,
move the end, nothing and why, or for an include that would close a circle the dialog of `uml_include_cycle`, which names
the use cases on the way. The rule on includes is asked once for the use case that a drag starts at and kept until the
model changes, so that a frame over a thousand use cases walks none of them again, AR-977) and the UML structure diagram's kind
(`DiagramKind`: the classifier, Package, Relationship, Object and Link tools and their gestures, its
cards, lines, n-ary associations, links between objects (`uml_link_draw`, AR-965: dragged between two
or clicked in turn, the associations that fit asked about in a menu when there are several, a link of
three or more sharing `uml_nary`'s diamond, its preview, leg handles and menu; an association class's
link object drawn with its card above its line, where an association class's card goes, or beside its end
cards where a card stands there, tied to the line as an association class's is by `uml_relate`'s line extras, its title at the line's
middle while its card is not there being the line's own, and its card dragged from Models bringing its line, AR-946), a slot drawn as a path
(`uml_slot_paths`, AR-951: selected, its Properties say *Slot size of : Window*, under *Slot as a path · to medium : Area ·
this diagram* while the open diagram draws it and *Slot · model* while it does not (`NotationUi::words_on`), with rows for the
object and the value and the check, a check box ticked while the open diagram draws that value, that lists that value
alone on the card again or draws it alone, the slot's other paths kept as they are, and Delete takes every selected path off the
diagram in one undo step, keeping the values and the rest of the selection, else selecting nothing, while a value not
drawn leaves the key to the shell, which never removes it (`NotationUi::line_is_layout`);
the slot editor gives each object it keeps by that value's own id, so of two
that say the same the one removed or edited is that one, the other keeping its path, and its check shows a dash while the
diagram draws some of an attribute's values as paths and not the rest, a click drawing the rest), adornments and overlays, package navigation with its way back, and its types, class, package and object, each
with its words and the sketch New diagram draws on its card, keyed by `archforge_uml::STRUCTURE_TYPES`,
AR-957, and its toolbar: a class diagram's classifier tool, with Object in its menu, Package and
Relationship, with Link in its menu, a package diagram's Package and Relationship, an object diagram's
Object, Link and classifier tool, the rest in the toolbar's More with the face of each row, AR-961, AR-945). Each
screen reaches the shell through the narrow context (`archforge_shell_api::cx`), never the whole
shell, and draws through the design, `ux`: the shell's interfaces' design, re-exported with the icons only UML draws (`ux::icons`).
Every text it says goes through the catalogues; the rows only UML's screens name are its own, in
`src/i18n/uml/<code>.tsv`, embedded, handed to the shell with the notation
(`NotationUi::catalogues`), and checked at build time by the interfaces' row check
(`build.rs`). Its modules are private but one, `effective`: a package's effective contents, resolved
on one background worker per open project, which UML's state holds and parks with the project
(`effective::worker::Worker`, on craft-host's job queue, keyed by the project's working revision or
the commit of the version shown, with the design's 10-second deadline measured from egui's input
time), its published results kept for the project (`effective::cache::Cache`: four results, 64
MiB, least recently used first; a working result never outlives its working state, a version's is
read again for its commit), the worker handed from one view of the project to the next, for UML's
view of them and the agents' requests. The app registers `UML`, and behind the `snapshot`
feature `snapshot` lists what the app's screenshot tool (`apps/archforge/src/offscreen.rs`, with
its sample builders in `apps/archforge/src/offscreen/uml_samples.rs`) and the app's tests (those
across every catalogue and the ER and UML window tests) reach in them. The app is the only crate
that links it, in production or in tests (rule 2 of `xtask/src/notation_rules.rs`, run in the
gate's `layers` step; `forge-ux/adr/0004`), so the shell's tests never reach it: they run on the
fake notation. Its tests run against the shell's
interfaces' test context (`archforge_shell_api::testing`, `forge-ux/adr/0005`, "Tests follow the
plugin"), without the shell: what UML's own code draws or decides (its refusal words, its hooks,
its Properties bodies and editors) in `src/tests.rs`, drawn in both appearances, the cards UML
measures counted by `archforge_uml::testing`. Its window tests
(the canvas, its tools and tabs, and relationships; Properties, Models, profiles and stereotypes,
Chat, the menus, the rail's panels and the views of a version) drive the whole window with the
notations the app registers, so they are the app's: `apps/archforge/tests/uml_window/`, one module
for each area beside `main.rs`.

**Layer.** 10, the notations' screens' layer: above the shell's interfaces (9), below the shell
(11). It takes `archforge-uml` (7), UML's model, `archforge-shell-api` (9) and the crates below
them: `archforge-notations` (8), which copies the model for the effective-result worker and rebuilds
it on the worker's thread, and on whose store and session the sample builders make the sample model,
`archforge-diagram` (6), `archforge-core` (5), `archforge-mof` (4) and `archforge-engine`
(3), with egui, serde_json and craft-host (`queue::JobQueue`, the worker's queue, without its `ui`
feature).
Builds for the portable target; holds no process or network code (the gate's `layers` step scans
it as it scans the shell). The same step's notation rules (`xtask/src/notation_rules.rs`) let it
link `archforge-uml`, its own model crate, and no other notation's crate (rules 1 and 2), and
refuse UML's model crate without this screens crate or this crate without its model crate (rule 4:
"a notation is a model part and a screens part", `forge-ux/adr/0002`).

**Public API.**

| Item | Signature |
|---|---|
| `UML` | `pub const UML: ScreensPart`: UML's screens part, its `NotationUi` with the kinds of the UML structure diagram and the UML use case diagram, which the app registers (`static SCREENS: ScreensRegistry = ScreensRegistry::new(&[ER, UML])`) |
| `effective::{shown, request, poll}` | `pub fn shown(cx: &CtxRef) -> Option<(Uuid, Inspected)>`: what the project shows, its model root's UUID and its working revision or the commit of the version shown (`Ctx::shown_commit`); `pub fn request(cx: &mut Ctx, egui: &egui::Context, package: Uuid) -> Option<u64>`: the effective contents of `package` asked of UML's worker as the project shows them, within `Limits::DESIGN`, failed at once as `Failure::InvalidStoredModel` with no job while the session is marked an invalid stored model (`Session::invalid`) and the model still breaks those rules (`Worker::invalid_stored`; 398-N); `pub fn poll(cx: &mut Ctx, egui: &egui::Context)`: the worker's answers taken and its deadline checked, each frame they are read in |
| `effective::{View, VIEW}` | what a UML structure diagram's tab shows as Effective contents (`EffectiveContents`, which `UmlKind::effective` gives the canvas, 399-A): the context is the package that owns the diagram (`uml_package_nav::package_of_diagram`); `request` is `effective::request`; `read` publishes what finished (`poll`), then gives the request as the worker holds it, a ready result by its receiving package's `path`, its names unjoined, with what its scene draws (its cards and lines: `Scene`, the `Published` result shared as `Arranged`, 399-C1, 399-C2: each card and line the render gave, keyed by the `LocalKey` of the result it shows, shared, each card with its place and its origins in UML's words in the language shown, `origin_words`, from rows of their own, context `origin`, so each language's agree with one another; its `counterpart` of a key from an earlier scene is `archforge_uml::effective::counterpart` in its result, once that is drawn, 399-F; no cards: `Empty`; a `Scene::CanvasLimit`: its counts and the cap passed; one stopped at its deadline: a transient failure, drawn again when asked again) and how far it is verified (399-E2: its `Status`, with the count of its findings `Unresolved`, or `Violation` when it has violations, `merge.general.C5` left out as it only repeats the worst of the others; each record whose type is unresolved, the first three, said as Type unresolved for its path with what each source's owner gives, a type by its path or none, `EffectiveResult::alternatives`), a failure by what asking again can do (a limit other than time: `Limit`, what it counts in UML's words; a model invalid as stored: `InvalidModel`, what it breaks as the invalid-model banner says it; an import cycle without one stable answer: `Undecided`, how many elements it leaves unsettled and the first; another resolver refusal: `Unresolvable`; the rest: `Transient`); `inspect`, 399-D: a card's or line's result by its name, or its line's cards' names, "Effective result · Read only", after the metatype of a generic card (`render::has_kind`), and its first `pages` hundreds (`PAGE_MAX`) of the sources `LocalKey::sources` counts, read from pages of routes of `pages::sources` (398-G) by the cursor the page before gives, bound to no agent's request, until a source past them begins or none follows; a source's routes, consecutive there, are one row, its origin from the import and merge edges its routes take (none: Local), its path as resolved, and the card's rows whose sources are by one of its packages and routes, each without its visibility mark, a row whose type no rule settles with what that source alone gives it (399-E2: This source gives its type's path, or This source gives no type, by `EffectiveResult::given`), a row with no type with none; `cancel` is `Worker::cancel`; `source_path` gives the path of an element, or of what a node or line shows, as the names of its namespaces and its own, outermost first and unjoined, as the resolver's package path reads; the shell joins them with ` › ` (399-B, 399-L); `source_at`, 399-H: a source as the live model has it, current while the window shows the project and `Inspected` the result was read in, the diagrams with its own figure or the card of what shows it (`NotationUi::shown`), and its owning package's default diagram when bound |
| `effective::agent::answer` | `pub fn answer(cx: &mut Ctx, egui: &egui::Context, agent: Agent) -> Option<Result<Value, CommandError>>`: UML's agent hook (ADR 0006, 398-K1). `uml.package.effective.request {package, request?}` asks the worker for a package of the model shown as the project shows it (the version shown, by its commit, else current work), answering at once; with `request`, that earlier request as it stands while the worker holds it for this package as shown, starting nothing. `.status {request}` publishes what finished and answers `pending`, `ready` (the context, the receiving package's `path`, `status`, `counts` and `pages`, the first page's cursor of members and of findings) or `failed` with `reason` (`resourceLimit`, `deadlineExceeded`, `cancelled`, `unresolvedNamespaceResolution`, `invalidStoredModel` (also for a type reference to no element), `expiredResult`) and `message`. `.cancel {request}` cancels it while pending, changing no model, revision or undo history. A request the worker no longer holds is refused as `expiredResult`. `.members` and `.findings {request, cursor?, page_size}` and `.sources {request, cursor, page_size}` (398-K2) answer a page of a ready request's result, as `archforge_uml::effective::pages` (398-G) gives it, from the project's cache (`Worker::kept`): `request`, `total`, `complete`, `offset`, `page_size`, the entries and `next_cursor` while more follow (none for a page of sources a cap cut short with no route found, which would walk to the same cut again). A member gives its `names`, `metatype`, owning `path`, `origins`, the ids of its authored `sources` and `pages.sources`, the handle of its sources' first page; a finding is `Finding::json`; a source's route gives `source`, `package`, `path`, `inspected` and `route`, the ids of the imports and merges it enters by. A request not held, resolved for another revision or version than the project shows, or whose result the cache keeps no more (evicted, or dropped by an edit, an Undo or a Redo) is refused as `expiredResult`, and so is a cursor that does not read or is of another request or revision; a cursor of another list is refused; a pending request has no pages yet, and a failed one none, refused with its failure's reason. Each frame (`Agent::Frame`) a request pending is polled, so its deadline falls due when only an agent asked |
| `effective::cache::{Cache, Key, Resolved, Published, Counts, MAX_ENTRIES, MAX_BYTES}` | one project's published results, `MAX_ENTRIES` (4) and `MAX_BYTES` (64 MiB of `EffectiveResult::accounted_bytes`) at most, the least recently used dropped first, none on disk: `observe(inspected, changes)` (a request's or a page's working state, the session's token and `Store::changes`; another drops every working result, so Undo's recurring revision number never reads one), `get(key)` (now the most recently used), `put(key, published)` (one over the byte ceiling alone not kept), `holds`, `kept() -> (results, bytes)`, `clear`. `Key::new(context, store)`: the `ResultContext`, `RESOLVER_VERSION` and the store's metamodels' content hashes (the schema). `Resolved::new(result, scene)`: what a job answers, its bytes counted on the worker's thread. `Published::new(resolved, language)`: the result and its `Counts` (elements, members, relationships, findings, sources, and the bytes the worker counted); 398-M adds the scene |
| `effective::worker::{Worker, Job, Failure, Answer, Progress, resolve_frozen}` | one project's worker: `Worker::new(resolve)` (a thread per lane run, which starts with the first request), `Worker::on(resolve, jobs, refused)` (a test's jobs), `request(egui, context, store, limits) -> u64` (the model copied by `freeze_within`; the same context pending gives its request, any other is dropped and its job cancelled), `invalid_stored(inspected, store)` (what the model shown breaks of the rules no edit can break, by `archforge_uml::package_relationships::invalid_stored`, checked once for each state shown), `refuse(context, failure) -> u64` (failed at once, with no copy and no job, the request pending dropped), `cancel(request) -> bool`, `poll(egui, project, inspected)` (an answer published only for the request still wanted and its context as the project shows it; the deadline from egui's input time, a repaint asked for by then while pending), `progress(request) -> Progress` (`Pending`, `Ready(&Published)`, `Failed`, `Unknown`), `context(request)` (its context while held, pending or the last answered), `pending`, `counts`, `cache`, `kept(context, store)` (the result kept for what the project shows, for a page: observed at the store's changes first, so one an edit, an Undo or a Redo left behind is none), `park()` (the request pending cancelled, the cache kept), `clear()` (requests, answers, cache and the model's check dropped, for a new session generation); a request the cache holds is ready at once with no job, and a result published goes into the cache; dropping it cancels its job. `Failure`: `Limit`, `Resolve`, `DeadlineExceeded`, `Cancelled`, `Expired`, `InvalidStoredModel`, `Unavailable`. `resolve_frozen(notations, job, cancel)`: the store rebuilt from the copy (`Notations::store_from_frozen`), then UML's resolver, on one cancellable budget; the scene's drawing stops at nine tenths of the deadline from the request (`Job::asked`, read through the `effective::clock` seam), a `Scene::CanvasLimit` naming `deadline`, so the records resolved are still published; a result whose scene stopped there is kept for its pages but drawn again when asked again (`Published::out_of_time`) |
| `snapshot::{uml_ui, uml_state, uml_classifier, uml_panel, uml_inline, uml_relate, uml_nary, uml_sets, uml_constraints, uml_qualifiers, uml_templates, uml_bindings, uml_nesting, uml_profiles, uml_stereotypes, uml_slots, uml_package, uml_package_nav, uml_nav_route, icons}` | feature `snapshot`: the items of UML's modules the app's screenshot tool and the app's tests reach, each under its module's name: the sample builders over the narrow context (`uml_ui::open_sample`, `put_payment_kinds`, `uml_profiles::put_profiles` and the rest), UML's state and menus, the editors they open and the items their tests name |
| `snapshot::word_lists` | feature `snapshot`: `pub fn word_lists() -> Vec<(&'static str, Vec<&'static str>)>`: every word a module hands `tr` through a table rather than as a literal, each list with the name of its module (`src/<name>.rs`), for the app's tests across every catalogue |

**Non-goals.** The shell's own screens, panels and canvas, which UML's screens are drawn inside;
ER's screens (`archforge-er-ui`); the catalogues of the shell and of its interfaces; anything that touches the file
system or the operating system, which the host does through `Services`.
