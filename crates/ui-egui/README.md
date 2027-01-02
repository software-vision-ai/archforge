# archforge-ui-egui

**Purpose.** The user interface: Home, the start screen, the New project dialog over it, and the
workspace once a project is open (`workspace`: the project bar, the activity rail and the Models
explorer over the session (`explorer`: each notation's rows, ER's schemas, tables, columns and
skills; `+` adds what the selection's notation offers, the rows of its menus lower where the window is too low to hold
them (AR-973), and, before they get lower than 24, the menu nearer to the window's edges and New inside without its heading (AR-974), a name is typed in place, Delete asks when
other things go with it; `notation_ui::NotationUi` is what a notation brings to the tree (it and
the data types it hands across are `archforge-shell-api`'s `notation_ui`, re-exported under their
old paths), the search, the problems and Properties, how a row dropped on another runs, what it says of a
removal of its own elements, in the question before it and in the toast after
(`notation_ui::Removal`: words for what the removal was seen to do), what Delete and a
chord of its own on the canvas do to its selected elements, what it draws over the canvas
whatever diagram shows, each layer at its one place in the canvas's order (`notation_ui::Layer`:
drafts, rows, menus, offers), what a problem badge that offers a way out says and does, and what an
opening puts right in its own layout before the session starts (`open_repair`, which runs every
notation's in turn), ER's screens crate (`archforge-er-ui`) ER's schemas, tables and columns, and UML's screens crate (`archforge-uml-ui`) UML's packages, classes, interfaces, enumerations, data types and primitive types;
`notation_ui::NotationState` (`archforge-shell-api`'s too) is what a notation keeps between frames for its own editors, menus,
drawings and tools, each notation's own in its screens crate, which the shell holds, parks with the
project, starts fresh with each project opened and each version shown, and asks only through that
trait: whether something is being edited, whether a field holds text the model hasn't got, which a close or a quit asks about (`unkept`), which editors are open, what to drop, what to close,
whether something of its own holds the canvas's keys (an open menu holds them without being an
edit), whether a menu of its own takes the keys, to end a drawing under way when its project
is set aside, to drop its browsing state and what it keeps for Properties when the session is replaced by one of another history
(a branch switch, a restore, a replace: `history_replaced`), to hand the next view of the project
(a version shown, the next stepped to, back to current work: `hand_over`) what of its own belongs
to the project rather than the view, what of its own belonged to a tab
as it closes (`tab_closed`), what of its own a press or Escape on the canvas closes, and the row typed in place
on a card that the card is drawn with; the shell keeps one open-menu slot, which holds a `panels::MenuId` (`archforge-shell-api`'s
`notation_ui::MenuId`, re-exported under its old path): the shell's own
menus (Home's, the Versions panel's) in their scope, each notation's by its metamodel in its own,
with a key and an index, so a notation opens, recognises and closes only its own (each in its
screens crate, UML's with the class diagram's classifier tool and its menu of kinds)),
the Diagrams explorer (`diagrams`: the model's folders and diagrams, each diagram of a kind with
types saying its type, the model behind the open diagram, the New diagram dialog from its `+` and
the tab strip's, asking the kind, then the type for a kind with types, then the name and the owner,
picked from a list (`new_diagram_owner`, AR-992: the names alone, or, where the diagram kind tells its
owners apart, each one's icon, path and kind (`archforge-shell-api`'s `owner_names`), filtered as the list is typed into; once an agent removes
the one picked, another is asked for where the kind asks, AR-993, else a new one takes its place;
Properties show such a diagram's owner by the same path and kind, with the way to its row in Models,
`diagram_context`),
a diagram row's menu and Delete
key, which delete a diagram that is no package's default and on a default open the default-deletion
dialog, `diagram_delete`: the diagram and its owner named, the diagrams that may replace it offered,
or a new empty one by its name,
nothing written until it is confirmed, then the replacement and the deletion as one undo step, and
the keyboard kept in it, Tab going round its own controls alone; its facts read again each frame
and at Confirm, which sends the revision shown, so an agent's change keeps it open and says why, and
a diagram deleted meanwhile closes it with a notice), the
centre (`canvas`: the
diagram tabs, the open diagram drawn read-only from the diagram metamodel in the design's style
with each notation's cards and lines as it describes them (`archforge_diagram::figure`: ER's
table cards and crow's foot lines; a card drawn taller than its node by the rows its notation says
its line would say but does not, `Notation::card_rows_given_back`, in the rect `Drawing::node_rect` gives, the one every hit, ring and placement reads, AR-946; its geometry that names no shell, the view's mapping and where lines, marks, handles and end texts sit, is `archforge-shell-api`'s `canvas`), notes, links and labels, pan and zoom, the minimap with the zoom control, the canvas
toolbar, whose tools after Select and Pan are the open diagram kind's for its type, with More tools
opening the Model menu's rows of the tools that neither a button of the type's bar nor its chevron's
menu arms (AR-961, AR-945) (`kinds::DiagramKind`, the interface in `archforge-shell-api`'s `kinds` with the data types it hands across, what one frame's
drawing reads (`canvas::Drawing`) and what a press asks for (`editing::Action`), re-exported under
their old paths, while the shell keeps the kinds of the screens parts it is given (`Shell::new`) and
asks them through thin forwarders over the whole shell (`kinds::kind_of`, `kinds::active_kind`, `kinds::active_type`,
`kinds::popover_takes_keys`): its tools, each placing or connecting, and the hooks the gestures run: place, connect, a line dropped
on empty canvas, a drop from Models of a class it shows (the canvas refuses any other itself, `diagram.place`'s reason on it, AR-1073), rename in place (a double click, or F2 on the one card selected; `editing::show_field` brings the field into view by the shortest way, clear of what lies over the canvas, as it opens, as its text, its caret, its figure or the canvas changes and as the name is refused, with the reason under it, and leaves a view that a person scrolls or zooms; of a field wider than the canvas it brings the start and the caret, or the caret alone where both have no room, and the field is drawn on the canvas alone, AR-974; the reason a name is refused for stands under its field, and for a figure whose `Outline` is an ellipse on a card of its own, under the field or where the canvas has room beside it, AR-973; a name or a note still typed ends in `editing::end_away_from` once its diagram is not the one drawn, whatever took its place, also as an agent removes the diagram or the figure, and a drag there ends too; while the project is held its text waits in the hold, and a branch switch or a Restore ends what is typed over the session it replaces, also in sight and in Models, and quotes it, `editing::end_typing`, AR-1083) and where the name typed goes on a card it draws, open at a card's row, its adorner, the rows its element menu adds
with what each does, the live line, a
press and a right click it reads first, the keys a drawing under way takes, whether its popover's
menu takes the keys, what Select all takes in beside the boxes and lines, and where a label of
its own figures is let go, and whether a double click anywhere on a card opens its editor; and
the hooks the canvas runs as it draws: before and after a diagram is drawn, where a line starts,
where a line's ends move to and what goes over the line there, what goes with a line, what goes
over its labels by its name, the links between nodes, the figures of no one node or line, a card
it draws itself, what goes over a card and its ring, and the hint
bar, through which UML draws its association classes' ties and names, its generalization sets,
its package cards with their tabs, owning paths and thumbnails, its qualifier boxes, line
stereotypes and template signatures, its constraints' braces and notes with the notes' dashed
links, opened whole by a double click, its
n-ary diamonds, legs and hint,
and runs its package navigation, whose state is UML's own; and its rows of the Model menu, as
data (`kinds::ModelRow`: the row's id, its word, the tool it arms and the choice of the tool's
popover it makes first), from which `model_menu` makes the menu's entries, a row two kinds offer under one id being the
open diagram's, Note after them, and Link note where a diagram of the kind can show something to link a note to;
and ER's, in its screens crate (`archforge-er-ui`), whose entity menu adds a table's related
tables, new column and collapse); a click
selects what it hits; `effective_view` (399-A): on a diagram whose kind shows Effective contents
for it (`DiagramKind::effective`), the toggle at the canvas's top right that enters and leaves
them, and in their place of the diagram the band at its top left (what shows, Whole package, Read
only, the owning path as the last result published for the tab read it, its names joined with
` › ` (`panels::PATH_SEP`), the heading and the path wrapping whole however narrow the band, 399-L,
the scope sentence, and how
far the result is verified, `.verification`, 399-E2: Not checked yet, No unresolved checks, Not
fully verified with the count of unresolved checks, or Violations found with the count of known
violations, which dominate them, then the first three things the result leaves unsettled and how
many more, a line cut at its third row whole on hover (399-L); findings pending while a request updates, even over the last scene, unavailable after it
failed, whatever is selected), the grid, the cards and lines of the scene the notation arranged for
that result (399-C1, 399-C2, `Arranged`, drawn by `canvas::draw_result` through the card painting
and the line, mark and end word painting the authored cards and lines use, a nested package as a
package card, each card under its origin in the notation's words), fitted into view under the band
on the tab's first entry and by View ▸ Whole diagram, never moved by the authored diagram's
geometry, under the band what the request stands at when it draws no current result (399-E1:
`.refreshing`, over the last scene drawn, its cards and lines dimmed, while a newer request updates,
`.empty`, `.unavailable` for a canvas limit with its counts, a limit with its count and cap, a
transient failure with Try again, `.retry`, or a model that gives none; 399-E2: an invalid model
with what it breaks, or a case the notation cannot settle, each in its own words), never the last
result as current while a newer request updates or after it failed, the toast and the toolbar with
its tools that change the model off; a change of the project's revision while they show (an edit, an
agent's change, an Undo or a Redo; 399-F) asks again at the revision shown and updates over the last
scene, dimmed, a request asked at another revision never read, so an edit while one is pending stays
updating and a late result for an earlier revision never shows, and a project parked while a tab
updates asks again once it shows again; View ▸ Whole diagram taken while a tab updates fits the last
scene and the next one published again unless the view moved (`Fit::Stale`); in the scene published,
and never in the last one drawn while a newer request updates, a click with Select picks the card or
line under it (`canvas::result_at`) or nothing, and Tab, Shift+Tab, the arrows and a screen reader's
focus reach each card and line in view, named with its kind as Models words it (never the card's
eyebrow), name and origin, each a control for automation by its tab and its result's written `Key`
(`workspace.canvas.effective.result.<tab>.<key>`, a card a node and a line an edge), the arrows staying
among them and stopping at the ends, and the one in focus is picked: the tab's effective selection,
a result's `Key` (`Standing::Published`), ringed in the accent, apart from the authored selection
set aside, which it never touches, held while the tab updates or after a failure and kept in the
next scene published only by its `Arranged::counterpart`, else cleared with "The selected result
changed." under the band; Tab goes from the toggle to the band, one stop named by its status
(`workspace.canvas.effective.status`), then to each result, never to the canvas itself, Escape lets
go of the result selected, and the keys and notation chords that would change the model
(`NotationUi::canvas_chord`) are refused in the read-only sentence on the canvas, a result's stop
and the band (399-L); the keyboard's stops are known by their tab and their results' keys, so a
result that outlasts a change gets the focus back when nothing else took it, and the focus never
carries into another tab; Properties shows one of the two (`effective_sources`, 399-D): a result
picked clears the authored selection, and anything but the tab's own diagram selected since, from
Models or an agent, drops the result and the keyboard's focus on it, while the diagram a tab's
opening or a switch back to it selects keeps it; the result selected shows in Properties read only,
its name, what it is and its sources as the notation answers them from the published result
(`Arranged::inspect`), each its origin, its path wrapped whole beside Open editable source (described
by that origin and path for a screen reader, 399-L) and what
it contributes, a row the result leaves unsettled with what that source alone gives it under it
(399-E2), listed under `workspace.canvas.effective.sources` with each source at
`workspace.canvas.effective.source.<id>` and its `.open`, under their count, a page of the
notation's at a time with Show more (`panels::State::sources`, back to the first page whenever
another result is picked), read from the scene once for the result, its pages and the language and
not again on a frame that changes none of them (`panels::State::inspected`), still paged while a
version shows; with no result selected, nothing of the authored diagram, only how to see a result's
sources; under either, for a result not fully verified, its unresolved checks in the Problems
section's words (`workspace.canvas.effective.unresolved`, FigCraft E2); Open editable source (`effective_open`, 399-H) goes where `source_destination` says, from
the tabs by recency and what the notation reads of the source in the live model
(`Arranged::source_at`), the tab it is pressed on keeping the result: a tab focused, back on its
authored diagram first when it shows Effective contents itself, or the diagram opened in a tab of
its own, the source selected there and its card brought to the centre; with no diagram, the source
selected in Models and Properties, both shown, and the canvas saying why, and, when only the tab's
own diagram shows it, Leave Effective contents offered under the band
(`workspace.canvas.effective.leave`), the scene whose top it would cover moved down from under it when
it first shows (399-L); a source several diagrams show, none open or the default,
opens the chooser among them at the canvas's right, under the band (`canvas::State::source_choice`,
399-I, FigCraft E12): the shared headed menu (`workspace.canvas.effective.chooser`), titled, the
source and its path, a note, then a row per diagram by its name and, at its end, its owning path (`.row.<diagram
id>`) and Cancel (`.cancel`); each time it opens, the scene's selected card it would cover moves
left out from under it (`effective_view::clear_of`). It takes the arrows, Enter and Escape before the canvas and
Properties, its arrows never moving the keyboard's focus; Cancel, Escape or a press outside closes
it with the view and the selection as they were, the press selecting nothing on the canvas. Its rows
are read anew each frame (`source_destination::offered`), so a diagram that no longer shows the
source goes from them and the chooser says why, never another diagram in its place, and with none
left the source goes where the rule sends it; while the result updates after a change the rows are
off. The agreed order focuses an open tab first, so the chooser opens saying no suitable diagram is
already open; a tab that comes to show the source while it is open, as after Undo or an agent's
change, is a row marked Already open at its end, in its accessible name too, and the sentence goes;
a result read in another revision goes nowhere and the tab asks again, which only a change made in
one frame between the canvas's read and Properties comes to, as the tab asks again at each new
revision before Properties draws (399-F). A tab a source went to
keeps the way back (`canvas::State::returns`) while the tab it came from shows Effective contents:
Return to Effective contents (`workspace.canvas.effective.return`), named for that tab, left of the
toggle, and the sentence under the path that it remains open (`workspace.canvas.effective.retained`,
FigCraft E7, a polite status, 399-L), the tab it came from saying "· Effective" after its name, to a
screen reader too, and Properties on the source's tab saying above its fields where its edits go; it
and the tab's header show the result at the pan and zoom it was left with, an edit
made meanwhile updating it there, never fitted into view again (399-F), and none of it makes an undo
step, except that a name typed in Models that is still open as a source is shown there is written
then, as one undo step (`explorer::show`); while a version shows (399-J), the band names it and says it is read only and that its
sources stay in it (`workspace.canvas.effective.revision`, FigCraft E10) in the scope sentence's
place, its sources open read only in its own tabs, which current work never sees and which go with
it on leaving, and the sentence under a source's path and Properties' caption under its name name the version
(FigCraft E11); the
notation keeps its results by the version's commit, apart from current work's; entering is refused
while an edit is open (`Shell::editing`), sets the authored pan, zoom and selection aside and asks
for the context's contents, leaving restores them from the diagram as it is now, and neither makes
an undo step or changes the revision; only the active tab asks, and a tab that leaves or closes
cancels its request only when no other tab shows the same context, and so does a tab put in a
deleted default's place (`canvas::open_in_place_of`) or gone with its diagram
(`effective_view::retain_valid`, before `canvas::retain_valid`); while a tab shows them (`canvas::State::inspecting_effective`, 399-B) a press or drag with a tool that makes things, an element let go from Models, a key that edits, a Model menu row, an Appearance change and any canvas command that changes something (`editing::run`) are refused with one sentence, while pan, zoom and selection stay and a source revealed in Models or Properties edits; Undo and Redo step the project's history there, say the step and the source path it touched, and ask again; `editing`, shared by every kind: Select drags, resizes, marquees, nudges and
arranges nodes, the element menu opens in Models, hands the element to an agent, removes it from
the diagram or deletes it from the model after the dialog; in ER's screens crate, the Entity tool places a
table named in place, a relationship dropped on empty canvas makes a new table, a table dragged
from Models lands with its lines, and a table's boxes grow with its columns; the
Relationship tool and the connect adorner drag a line from table to table with the cardinality
popover's ends, the relationship, its edge and its label as one step and the foreign key when the
parent has a key, lines coloured by key status, a mapping table offered for many to many, Delete
with a toast's Undo; a relationship's Properties — Identifying, the ends with their
cardinality buttons and roles, the Foreign key switch that adds or removes the key with its
columns in one step, Points to, the key pairs with a child column chosen among those of the same
type, On delete / On update, More with Deferrable and Match, and the card for a parent without a
key with Add id column; a table's Properties — name, kind, the columns with the
in-place column editor (type with its length or precision and scale, default, generation with the
expression of a computed column, collation under More), then its keys, checks, indexes, subtypes
and problems; a table's keys with the key editor — name, the columns in key
order, Add a column, Nulls distinct; a table's check constraints (name, expression) and indexes
(name, Unique, the columns in index order with a direction button and a nulls order from the row's
menu, an expression typed in place, Where and Method under More) with their editors; `problems`: those problems by element, badged on the canvas, each notation asked for its own (`NotationUi::problems`) once a change of the model or the language and never once a frame (AR-912); `invalid_model`: the banner over the centre while the session was opened on a model invalid as stored and the model still breaks what made it so, what each notation finds (`NotationUi::invalid_stored`) asked once a revision, the first three findings each going to the element it comes from, keyboard reachable, in the band the version shown's banner draws too (`workspace::band`), AR-632), the right rail between the
canvas and its panel with Properties (`panels`: the body the selection's notation draws, a scroll kept
while the selection moves within what its notation calls one page (a column and its table) and that
goes down to the last control or text drawn there, a diagram's name and schema,
the Problems section that lists what the rules find on the selection, and a description under
the heading of each element whose notation takes one for it (`Notation::takes_description`; a diagram's
heading has none), as a draft that would be refused for good keeps the project from being saved: an ER element's is the text DDL
writes as its comment, a UML element's a Comment it owns) and Skills (the skills on the
selection, the inherited ones, the skill editor) following the selection, the status bar), drawn
from the design with its own palette, type and icons (`ux`, the design of `archforge-shell-api` re-exported with the shell's app icon and its fonts); its colours are `ux::Colour` values, which only `ux` makes. Icons are drawn crisp: each is rasterised once per size into an alpha mask at the screen's own pixels, its
strokes a whole number of pixels on the pixel grid (`ux::raster`), and drawn at the standard size
each icon carries, by role, with one stroke weight (`ux::Icon::standard_size`, drawn by
`ux::icon_weighted`: chrome 15-17 pt, rows 13-15, small actions 10-14, chevrons 8); rows, fields
and bars centre their content on their middle line (`ux::text_mid`,
`ux::icon_mid`, `panels::field_inner`), and the macOS title strip is 32 pt tall with its controls
78 pt in, clear of the traffic lights. An open project has an in-memory session of the notations the shell was handed (`Shell::session`); nothing reaches the
project's database yet, and the status bar says so once there is something unsaved. A notation's
screens and the shared controls reach the shell through the narrow context (`archforge-shell-api`'s
`cx`, re-exported crate-private under `cx`, where the shell builds it; `forge-ux/adr/0002`): `cx::Ctx`, the parts they change, each borrowed apart by `Shell::cx` (the
session, the panels' and the canvas's state, the automation registry, the notations and each
one's own state, the problems, the frame count, the menu bar's hold on an inline editor, whether a
version shows), its read-only twin `cx::CtxRef` (`Shell::cx_ref`: the session, the canvas's
state, the notations and their states, whether a version shows), and `cx::Request`, what lies
outside it, which the shell carries out once the call returns, in order, each once: the Models
tree's rows opened over a selected element, the centre leaving a version's details for what was
opened (`canvas::open` opens at once), a panel of the right side shown, an explorer of the left
side shown, a new element's name opened for typing in Models, and the delete dialog opened on a
removal. ER's and UML's screens take the context, each in its own crate (`archforge-er-ui`, `archforge-uml-ui`).
The interfaces hand a
notation the context, not the shell: each method of `NotationUi` and `DiagramKind` that reaches
the shell takes `&mut cx::Ctx`, or `&cx::CtxRef` where it only reads (a tool's face and hint,
where a line starts, the live line, a press and a right click), and so do a row of an element's
menu (`kinds::MenuRow::run`) and what a kind makes of a press (`editing::Action::Own`). The shell
builds the context at each call (`Shell::cx`, `Shell::cx_ref`) and carries out its requests once
the method returns, so ER's and UML's kinds and Properties, each in its screens crate, build
none. The controls that take it end in `_cx` (`panels::section_cx`, `panels::control_cx`,
`menu_bar::ends_cx`, `notation_ui::say_after_cx` and the rest); their old names over the whole
shell forward to them for the shell's own screens, and `home::control` stays the shell's own way
to `panels::control_cx`. The shared controls (the `_cx` controls of `panels`, from `section_cx`
and `control_cx` to `name_field_cx` and `reveal_cx`, with their geometry `PAD`, `FIELD`, `ROW` and
`PATH_SEP`), the problems a selection shows (`problems::of`) and the key presses they take
(`actions::{Keys, take, take_alone, held_exactly, plain_press, take_plain, chord_press}`) are
`archforge-shell-api`'s, re-exported crate-private under their old paths where the shell uses them
(`actions::Keys` public, as `actions::Action` names it). So are the actions on a diagram the
context runs at once (`canvas::open_cx`, `skill_tab::open_cx`, `editing::{select_cx,
place_with_lines_cx, unplace_cx, ask_delete_cx}`, `menu_bar::ends_cx`), the card geometry and the
drawing helpers a notation's figures share with the canvas (`canvas::{CARD_ROW, card_height, look_of,
edge_points, line_mark, …}`), `explorer::fresh_name`, `editing::diagrams_showing`,
`skill_tab::is_skill` and the compact button with the focus ring (`settings::{button_in,
focus_ring}`). The refusal words (`panels::refusal`, `panels::said`, `panels::a_kind`
and `engine_said::disabled`, `archforge-shell-api`'s) ask the notations they are handed for their
own: the context's or the shell's (`notation_uis`), those of the screens parts the shell is
given.

**Layer.** 11, the top of the interface's layers, above the shell's interfaces
(`archforge-shell-api`, 9) and the notations' screens (10); over `archforge-notations` (8),
`archforge-diagram` (6), `archforge-core` (5), `archforge-mof` (4),
`archforge-engine` (3) and `archforge-names`. It links no notation crate (`archforge-er`,
`archforge-uml`, 7; `archforge-er-ui`, `archforge-uml-ui`, 10), in production or in its tests, and
none of its files names a notation's command: the gate's `layers` step refuses both (rules 3 and 5
of `xtask/src/notation_rules.rs`; `forge-ux/adr/0004`, `forge-ux/adr/0005`). It is handed the
notations as values (`Shell::new`), and its tests hand it the fake notation's model
(`archforge_notations::fake`, feature `testing`) and screens part (`SCREENS` in `src/tests.rs`).
With the shell's interfaces and the notations' screens, the only library crates that may use the toolkit (egui). The shell never reads
the clock or the file system: the ids of a model's elements come from the host (`Services::ids`).

**Binding rules.** The shell rules, the localisation rules (`i18n/`), and the layering rule that
the shell never touches the file system: the host injects `Services`. Controls whose screens are
not built yet are drawn as designed, take no click and say "Not available yet" on hover; a panel
or explorer with nothing to show says so in one line, never with a help text.

**Public API.**

| Item | Signature |
|---|---|
| `Shell::new` | `pub fn new(services: Services, notations: &'static Notations, screens: &'static ScreensRegistry) -> Shell`: on Home, making its projects of the notations the app composed (`archforge_notations::Notations`; the app hands it `archforge_notations::NOTATIONS`), with the notations and diagram kinds of the screens parts the app registered (`archforge_shell_api::screens`), each notation's state made from them and their catalogues registered |
| `Shell::logic` | `pub fn logic(&mut self, ctx: &egui::Context)` (once per frame, before drawing) |
| `Shell::ui` | `pub fn ui(&mut self, ui: &mut egui::Ui)` (draws the whole window) |
| `Shell::request_quit` | `pub fn request_quit(&mut self)` (closes the window at the next frame) |
| `Shell::open_project`, `Shell::close_project` | `pub fn open_project(&mut self, opened: Opened)`, `pub fn close_project(&mut self)`: the workspace replaces Home and back |
| `Shell::project`, `Shell::session`, `Shell::session_error` | the open project, its session (made once per project through the composition of notations the app handed `Shell::new`), why none could be made |
| `Shell::location` | `pub fn location(&self) -> Option<String>`: where the project lives, as the status bar says it |
| `state::{Explorer, Panel}` | the workspace's explorer and right panel, part of `UiState`; `archforge-shell-api`'s `state`, re-exported under their old paths, as the narrow context's requests name them |
| `Shell::attach_control` | `pub fn attach_control(&mut self, requests: Receiver<control::ControlRequest>, generation: control::SessionGeneration)`: the requests of every opening of agent access (the person's own and Chat's); the shell answers once per frame, as each request's token allows |
| `Shell::set_own_agent_access` | `pub fn set_own_agent_access(&mut self, on: bool)`: whether the person turned agent access on for this start, which File ▸ Generate… reports; the queue and Chat's access don't change it |
| `control::{ControlRequest, SessionGeneration, answer, answer_from, answer_request, abandon, only_reads, notation_methods, Access, ACCESS, REVOKED, VIEWING, CHANGED, HELD, WAITING, TAKEN, ABANDONED, METHODS, READS, MAX_STEPS, MAX_REFERENCED, MAX_RESULTS}` | a request carries its token's role (`read_only`) and liveness (`live`): `answer_request` refuses a revoked token's request with `REVOKED` and, for a read-only token, anything that may change (`only_reads`: `ACCESS` classifies each method once; `engine.execute` and `engine.batch` read only when every command they run is a query by the engine's own test; a batch past `MAX_STEPS` is refused before its steps are looked at); a request carries `state`: one given up (`abandon`) before the shell takes it is never run; it carries `origin` too, the label `archforge-cli mcp --origin` set (a conversation's token gives its own, bound when it was granted), and `conversation`, the key the channel bound that token to, by which the chat gate knows the conversation, never by its label (AR-230); `answer_from` puts the origin on the undo steps the request makes (`<origin>: <label>`), in the result and in `document.inspect` (`undo_origin`, `redo_origin`); `document.inspect` also gives `invalid_stored_model`, the mark of a session opened on a model that breaks, as stored, rules no edit can break (`total` and the first `violations`, each a rule's id, its route of package paths and `omitted`), null for any other (AR-631); `READS` names the methods that only read (`engine.commands`, `engine.describe`, `document.inspect`, `ui.inspect`, `app.saved`); a batch step's references bring in at most 1 MiB and its results at most 8 MiB in all; the control channel's methods (`engine.commands`, `engine.describe`, `engine.execute`, `engine.batch`, `engine.undo`, `engine.redo`, `document.inspect`, `ui.inspect`, `app.save`, `app.saved`) answered through the open session; beside them the control methods the notations list beside their command tables (ADR 0006): the notation found by those lists (`Notations::methods`), never by a name's prefix, the parameters checked against the list (unknown keys refused naming those it takes, values by their documented types), the shell's own checks in front unchanged, then the call handed to that notation's agent hook (`NotationUi::agent`); `notation_methods` refuses a list that declares a change, so they only read and a read-only token, the hold and a version in view let them run; each frame `frame` hands the hook `Agent::Frame`, so the work its calls started is looked after with no input; no network code here |
| `Shell::widgets` | `pub fn widgets(&self) -> &[widgets::Entry]` (the controls of the last frame, by automation id) |
| `widgets` | the automation registry of `archforge-shell-api`, re-exported under the path the shell's code and its tests name it by |
| `canvas::self_loop` | `pub fn self_loop(rect: Rect, z: f32) -> Vec<Pos2>`: a self relationship's loop on a card's right side, from the canvas geometry of `archforge-shell-api`, which the shell re-exports in `canvas` under the paths its code names it by |
| `ux` | the design of `archforge-shell-api` (colours, type, icons and the helpers that draw them), re-exported under the path the shell's code and its tests name it by, with what needs the shell: `ux::app_icon_rgba` and `ux::scale_rgba` (the app icon built in), the installing of the design's fonts |
| `Shell::top_inset` | `pub top_inset: f32`, a field: the logical pixels at the top the host draws over (the macOS title bar) |
| `Shell::in_window_menu` | `pub in_window_menu: bool`, a field: whether the window draws its own menu bar in the title strip, set by the application everywhere but macOS |
| `actions::VERSIONS_MENU` | `[&[&str]; 4]`: the Versions menu's rows by section, on every system; `actions::{label, available, run}` answer for them |
| `actions::FILE_MENU` | `[&[&str]; 5]`: the File menu's rows by section, the same groups on every system, Settings… and Exit last; read through `actions::file_menu` |
| `actions::file_menu` | `fn(&Shell) -> Vec<Vec<&'static str>>`: File's rows on this system, by section: the native bar leaves out Settings… and Exit, which its application menu holds, and no section is left empty |
| `actions::file_title` | `fn(&Shell) -> String`: the File menu's title on this system, the native bar's own word where a language has one (German Ablage, Datei in the window's bar) |
| `actions::ticked` | `fn(&Shell, &str) -> Option<bool>`: whether a row that shows and hides something is ticked now (`view_menu::ticked`: the minimap, an explorer or a panel shows); `None` for a row with no tick |
| `view_menu::VIEW_MENU` | `[&[&str]; 4]`: the View menu's rows by section, on every system, with their ids beside it; `actions::{label, available, run}` answer for them |
| `model_menu::sections` | `fn(&Shell) -> Vec<Vec<&'static str>>`: the ids of the Model menu's rows now, by section: the rows the open diagram's kind answers as data (`DiagramKind::menu_rows`), then Note and, where a diagram of the kind can show something to link a note to, Link note; `actions::{label, available, run}` answer for them, through the entries `model_menu` makes from that data |
| `Services` | host functions: the installed fonts, the account's name, the folder new projects go in, the projects host, the id source for a model's elements, the AI Agents and Chat host (`agents`), the project's kept conversations (`chats`) and the time with the local offset Chat shows times in (`clock`) |
| `ai_agents::{AgentHost, Look, Keys, Program, Key, Store, KeyText, CodexAccount, AccountError, LoginWay, LoginEvent, AgentPrefs, Provider, need_account, reread_account, sign_in_expired, approved_browser_page}` | AI Agents' and Chat's one host service, `AgentHost`: it finds the programs (`look`, at start), reads and keeps the keys in the secure store (`read_keys`, first when the page needs them, never at launch), sends the test message, reads Codex's account (`codex_account_read`: first when a Codex conversation starts, `need_account`, and again each time the page shows, on Check connection and on a Codex conversation's Sign-in expired card, `reread_account` and `sign_in_expired`; never at launch), runs its ChatGPT sign-in (a browser page opens only on `approved_browser_page`) and sign-out, and runs Chat's conversations (`connect`, `start`, `send`, `stop`, `end`) and removes a deleted one's private folder (`forget`, its program ended first, a bounded wait); every call answers at once, on a channel from the host's own thread; `CodexAccount`'s and `LoginEvent`'s `Debug` show an email, a code or an address by length only; `fake::Fake` (tests and feature `testing`) answers what it was set up with and counts the calls |
| `chat::{ChatStart, ChatRefusal, ChatEvent, TurnEnd, ChatFailure, FailureKind, HostEvent, EventSink, Ticket, start, send, stop, end, take_events, valid_id, check_id, MAX_SESSIONS, MAX_WAITING, MAX_RUNNING}` | Chat's conversations as the shell knows them (`ChatFailure` carries a rate limit's `reset`): an id is a conversation's lowercase UUID, checked before the host is asked; at most `MAX_SESSIONS` (64) kept, each with at most `MAX_WAITING` (4096) events waiting, past which an event is dropped and the first drop logged, an end never dropped; the host's events and agent access's changes (`HostEvent::Access`) come on one channel with a repaint; `Shell::chats.holds_access()` drives the status bar's Agent item (`workspace.status.agent`), which opens Settings on AI Agents |
| `chat_store::{ChatStore, Write, Answer, Refusal, Listed, Row, Stored, ToolFacts, Anchor, next_origin, …}` | where Chat's conversations are kept: the host's service over the open project (AR-206), every write on the project's writer and a question checked against the kept API keys before it is written; `Write::Delete` answers with the commit before the deletion (`Answer::Deleted`) and `Write::Restore` brings the conversation back from it (AR-217); a new conversation's label skips those `Write::Create` names; `Refusal::ChangedOutside` when something else changed the project, for a new conversation, a question and a repeated one; `fake::Memory` (tests and feature `testing`) keeps them in memory by the same rules |
| `chat_panel::{Panel, Chat, Turn, Item, send, stop, retry, set_allow_changes, choose, new_conversation, toggle_history, open, undo_turn, set_up, chips, context_line, QUESTION_BYTES, REPLY_BYTES, MAX_HELD, MAX_ROWS}` | the Chat panel of a project (`Shell::chat_panel`, parked with its tab): a question kept before the agent gets it, a turn's edits one undo step of the history (`Chat N: Turn n`) unless another change lands during the turn, its card undoing a turn of one step while it is on top, tool rows worded from the control channel's answers for the conversation's origin, Stop keeping the reply so far, Send again running a failed turn in place, no silent switch of agent or model; leaving the tab stops a running turn, closing the project ends its program; drawn by `chat_view` (page 07, B1 to B7), whose conversation follows the keyboard and scrolls by Page Up, Page Down, Home and End while it (a Tab stop of its own) or one of its links or buttons has it, and whose history follows the keyboard, the page keys moving it through the rows |
| `chat_markdown::{render, plain, web_link}`, `chat_words::{Clock, when, clock_time, date_and_time, seconds_of, badge, named_model, tool_words}` | a reply rendered from its Markdown at 13 on 19 (an image as its alt text, HTML as plain text, a link only to a web address that shows what it is, through the confirmation); times local with short translated months, the provider badge, a tool row's words, the elements it names counted as the notations it is handed count them (`NotationUi::chat_kind`, `chat_count`) |
| `settings::{open, open_at, Section}` | Settings over the window, on Profile or AI Agents |
| `ProjectHost` | `fn create(&self, folder: &Path, name: &str) -> Receiver<Result<Opened, CreateError>>` (the host creates on its own thread) |
| `Opened`, `CreateError` | an open project; why a creation or an opening failed, in the kinds the dialog explains; `UnsupportedKinds` names a project's diagram kinds Archforge does not support, worded on Home and in the status bar |
| `Writing`, `WriteError`, `SaveError` | how the host's writing of a project stands; why it fails: `WriteError::ChangedOutside`, which the window words itself for as long as the host says it (`WriteError::changed_outside`: what happened and what to do), or the host's own reason; why a save failed |
| `UiState` | the stored appearance, language, Home's closed banner, the workspace's explorer and panel and their widths |
| the title strip's controls | `strip.home`, `strip.open-project`, `strip.theme` on every screen; on the workspace `strip.home` closes the project |
| `i18n::{tr, tr_ctx, trn, set_language}` | catalogue lookups at draw time: the translations machinery of `archforge-shell-api`, re-exported under the path the shell's code and its tests name it by, with the shell's catalogues (`i18n::CATALOGUES`, `src/i18n/<code>.tsv`; the rows only the shell's interfaces' code says are in theirs, which their lookups register) and each notation's (`NotationUi::catalogues`: each in its screens crate, the rows only that notation's screens name), which `Shell::new` registers from the screens parts it is given (`ScreensRegistry::catalogues`), so nothing the shell's interfaces say is looked up before them, and `tr`, `tr_ctx` and `trn` before their first lookup |
| `model_words::{words, property_label, literal_label, kind_label}` | the labels for what the metamodel names, looked up in the catalogues on the interface thread, each taking the notations the shell was given: every card property and literal of the core and of their metamodels, a notation's words in its own catalogue, the kinds the core and they create, in each notation's own word (a table, a column, a subtype), and `Element` for the rest |
| `testing::{harness, click, ids, said, unnamed, cx, adopt_project, cx_ref, notation_states_of, notation_states, notation_uis, kinds, registry, open_menu, menu_held, letting_go, comparing, reading_element, opened_change, details_open, compare_found, branches, branch_offered_at, shown_unsaved, why_model_menu_off, off_words, models_rows, unplace, description_now, skill_target_word, search_index, search_holds, search_hits, chat_gate, fresh_rename, build_session, install_session, clear_to_leave, replacement_comparing, word_lists, model_words, access_keys, run, now, open_home_search, show_create_failure, ZOOM_RANGE, active_diagram, colour, chat_delete_frame, open_version_list, view_version, version_when, version_dated, open_version_details, compare_from_menu, compare_open, open_change, ask_restore, versions_page, changes, changes_settled, reading_versions}` | what the app's window tests and its screenshot tool (`apps/archforge/src/offscreen.rs`, run by the app's `snapshot` example) reach in the shell, behind the feature `testing` (and in tests), so they can be built outside the crate: the whole window in a harness given the notations' screens, its click and its automation ids (the shell's own tests take these three from it too), what a screen reader says of a control and the controls it finds with no name, the narrow context over a shell (`Shell::cx`) and its project's session made, the shell's parts they read or set (the context's read-only twin, the notations' states and screens, the kinds, the registry, the bar's open menu and held editor, the Chat conversations let go of, whether a comparison or an element's read is on its way, and the Versions explorer's open change, a version's details, the Compare page's findings, the branches, whether a branch is offered at a version, whether the project shown holds unsaved work, the versions read, the changes of current work and whether they or the versions are still being read) and the steps of its own they call (a command run by its id, the time now, why the Model menu is off, what an off control says, the Models tree's rows, taking nodes off the diagram, a description, a skill's target, the search's index, whether the one held lists a label, and its hits, Chat's request gate, a fresh rename, building and installing a replacement session, the guards before leaving current work, whether a replacement still waits for its comparison, and those that take the shell's own screens to what a picture shows: Home's search, New project's failure, the canvas's zoom range, diagram and colours, Chat's deletions' step of a frame, the version list, a version's details and its Compare page, a change, the restore question), and the words the shell hands its lookups through a table, which the app's tests across every catalogue read (each module's word list, the model words' keys, the menu bar's access-letter keys); each hands over to the shell's own code unchanged. With `chat_fixture` and the shell's interfaces it is all those tests and the tool reach. What a notation's screens reach is not in it |
| `chat_fixture::{Rig, rig, settle, ask, key, emit, call, element, history, sample, NOW, OFFSET, NAMED, KEY}` | the Chat panel's states as the shell's tests, the app's window tests and the screenshot tool build them, behind the feature `testing` (and in tests): the fake agents host (`ai_agents::fake`), conversations kept in memory (`chat_store::fake::Memory`) and a fixed clock, a state reached through the panel's own steps; `sample` opens a sample model by the opener its caller gives, a notation's, and selects the element it names, so the fixture names no notation |
| `explorer::{State, Menu, MenuOf, add, remove_selection, rows, fresh_name, Row, Tree}` | the Models explorer's state (the one menu open in it with its one mark, the `+`'s or a row's own, AR-132, AR-1071) and the actions the tests and the host drive; Models has the arrows, Delete and F2 while exactly one element is selected, its row is in Models, folded away or not, and either Models was used last, by a click in it or by typing in its filter, or the canvas has no claim on it, else the canvas has them once it was used or shows what is selected (AR-1083): a row that the filter hides, or that comes after the last one Models draws, is not in Models, and the canvas claims what the diagram it draws shows selected (Effective contents draw none), what is selected once it was used after Models, and what Delete just took off its diagram; a press beside Models counts as leaving it only where it lands on the window itself below the header, not on the title strip, the header, a dialog, its veil, a menu or a list that lies over the window; Enter opens the name of its row only when it is pressed anew, not as one held down on another control repeats; none of these keys reaches a row while a menu is open elsewhere (`editing::menu_open`), nor the diagram while that is a menu of the right panels, More tools or More (`editing::keyboard`), while Select all of the Edit menu is off only for More tools and for a menu that takes what is typed (`kinds::popover_takes_keys`, `editing::canvas_busy`), and a menu of an explorer, the toolbar or Chat closes once it is not drawn, and every menu left open closes as the person picks a result of the search or creates a diagram (`editing::close_menus`), but not the question that a line just drawn waits for; that question, a menu or a field open on the diagram in sight keeps the keys from what the search or an agent selects then (`editing::waits_on_the_diagram`); `Row`, a row of the tree as drawn, and `Tree`, what a notation's rows are made with, are `archforge-shell-api`'s `notation_ui::Row` and `notation_ui::Tree`, re-exported under their old paths |
| `panels::{State, draw, retain_valid, SkillEdit, Applies, MenuId}` | the right panels' state and body, each notation asked what of its own ends as the selection moves on, whichever panel shows (`NotationUi::selection_moved`), and in Properties whether it draws its own panel in place of the selection's (`NotationUi::properties_in_place`); every change to the model goes through the shared commands (`diagram.rename`, `element.describe`), the notations' commands and the `skill.*` commands, and `view.select` selects the element a row names: a problem row whose problem is on another element than the one shown, and a row a Properties list shows (`select_element`); the Properties and Skills bodies scroll under the pinned heading and description, an editor that opens or is refused and a control the keyboard moves to are brought into view, a refusal to leave opens Properties on the edit it means, at the element it belongs to and with Models or Diagrams folded where both have no room (`show_edit`, AR-1083), Page Up, Page Down, Home and End scroll the body while one of its controls has the keyboard, and a thin thumb shows while the content overflows (`widgets::Registry::reach` measures how far the controls go, `laid_out` says where each is, in view or not); `State` (with what it holds: `NameEdit`, `DescriptionDraft`, `ReachedRows`, `MenuOrdinals`, and `appearance::Picker`) is `archforge-shell-api`'s `panels::State` and `MenuId` its `notation_ui::MenuId`, re-exported under their old paths |
| `diagrams::{State, RowMenu, rows, open_new, retain_valid, diagram_name, owner_of}` | the Diagrams explorer's state, its rows, a row's menu and the New diagram dialog |
| `diagram_delete::{DeleteDefault, open}` | the default-deletion dialog's state and its opening on a default, which the app's window tests and screenshot tool reach |
| `versions::State` | the Versions explorer's state: what it has read, how its sections are folded, and what the keyboard has just moved to, which its list brings into view |
| `save_version::Dialog` | the Save version dialog: the description typed, the revision its summary is of, and how its save went |
| `canvas::{State, Tool, Toast, open, close_tab, retain_valid}` | the centre's state: the tabs, the view (pan, zoom), the tool, the toggles and the editing state (what a notation types, draws and opens there is its own state); the toast with Undo at the canvas's foot; `open` shows a diagram through `view.open-diagram`; `State`, `Tool` and `Toast` are `archforge-shell-api`'s `canvas::State`, `canvas::Tool` and `canvas::Toast`, re-exported under their old paths |
| `editing::{diagrams_showing, NodeRename, Gesture, ElementMenu}` | canvas editing: how many diagrams show any of some elements, the name typed in place, the gesture and the element menu's state; `NodeRename`, `Gesture` and `ElementMenu` are `archforge-shell-api`'s `editing` types, re-exported under their old paths |
| `open_repair` | what an opening does to a project's model before its session starts: every notation's own layout put right (`NotationUi::open_repair`, nothing by default), in the order of the notations, without an undo step; the shell opens, restores and compares models with it and hands it to the host for a restore |
| `problems::{Problem, all, by_element}` | the problems the shell shows, on the element the user would fix them on; `Problem` is `archforge-shell-api`'s `notation_ui::Problem`, re-exported under its old path, and what a selection shows is its `problems::of` |
| `new_project::{open, name_problem, file_name}` | the New project dialog: open it, a name's problem in words, the file a name gives |
| `Folder` | a folder as the shell shows it: its path and its names for people, from the top |
| `Picked` | how a folder pick ended (the folder, nothing, or why no picker could appear), sent once on the channel `Services::pick_project` and `Services::pick_folder` answer with; the shell takes it on a later frame, one pick at a time, with New project, Open project (Home's Open card, title-strip button and pinned folders, which act only while Open can), Home's recent projects, the search's projects and pinned folders, Pin a folder and Create project off while it waits, no other opening starting meanwhile, and no Open project pick starting while an opening runs or waits for a hold, nor any other folder pick while an opening waits for a hold, which a pick waiting would turn away; closing New project lets its Change… pick go, a quit asked for keeps the answer waiting until it is called off and lets the pick go once it goes ahead, a pick let go of is withdrawn from the host (`Services::withdraw_pick`), so a picker for it not yet shown never shows, while one already on screen stays until the user closes it, its answer unused, and the host shows a pick asked meanwhile once it closes, and a host gone without answering is a cancel; `Picked::at_once` is a pick already answered |

**Non-goals.** The screens behind Home's other controls, opening a version from the Versions explorer,
the Agent and Appearance panels, relationships and foreign keys in Properties, key editing beyond
key editing past name, columns and Nulls distinct, the drawing
tools' menus, folders and renaming in the Diagrams tree: their own rows.
