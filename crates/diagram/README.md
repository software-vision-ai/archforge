# archforge-diagram

**Purpose.** The diagram metamodel for every notation (decision): a `Diagram` of some
element shows model elements as `Node`s and relationships as `Edge`s, with `Label`s that name a text
slot of their element and `Style`s over the shipped style sheet; our own, in the spirit of OMG DI,
with UMLDI export a later task. Generated from `diagram.xmi` by `cargo xtask generate diagram`;
the rules, the generic commands, the cascades and the spatial index are written here.

**Layer.** 6, above the shared core (5), whose Model holds the diagrams, `archforge-mof` (4) and `archforge-engine` (3); pure,
builds for the portable target. Knows no notation: everything a view shows is typed Any, and a
view brings the policy through `DiagramView`. The project's view, `ProjectView`, answers it by
asking the notation that owns a diagram's kind or an element's class (`Notation`). The notations
(7) depend on it.

**Binding rules.** A node or a label carries no model text; it draws its element's, so a rename
shows everywhere at once. Coordinates are doubles in one logical unit, absolute in the diagram's
space (a child's too); the grid and the zoom live in the view. The MOF core enforces types, bounds,
containment and the derived union `ownedElement`; the rules here (`rules`) add: coordinates finite
and within ±1,000,000; widths and heights between 20 and 10,000; kinds, slot names and sheet style
names plain identifiers of at most 64 characters; a diagram's name at most 128 characters, a note's
text at most 4,096; colours `#rrggbb`; a line width between 0 and 100 (0: the sheet's); nodes nest
at most 16 deep; at most 256 waypoints and 16 labels on an edge; an edge's ends are nodes of its
own diagram; a node shows an element or carries text, never both. The commands add, with the
notation's policy: a diagram's kind is one the notation knows and its element one the kind is of; a
node's element is one the kind shows, once per diagram; an edge's element is one the kind connects,
once per diagram, and its ends show the relationship's ends in order (`DiagramView::ends`); an edge
without an element is an anchor and has a note at one end; a label's slot is one the element has.
A notation may require an element (`needs_element`) and keep a diagram to its scope (`may_show`,
such as a schema's own entities). Removing a model element removes, for it and everything it
contains, the default-diagram bindings they own (with no replacement, AR-577), the diagrams of
them, the edges that show them and the nodes that show them with the edges on those nodes
(`remove_views_of`); a notation calls it before it destroys an element. A
diagram goes with the skills on it, whether `diagram.remove` or its element's removal takes it.
A `DefaultDiagramBinding` names a package's default diagram (AR-552): a member of the core's Model,
whose `ownerElement` (typed Any) and `defaultDiagram` are both required and own nothing. Destroying
it leaves both alive; while it stands, the store refuses to destroy either. Its table,
`diagram_default_diagram_binding`, is a storage upgrade only: a project saved before it gets the
table through the project crate's `EARLIER_MODELS`, and no diagram kind is migrated.
`defaults::{bindings_of, bindings_to, bindings}` find the bindings naming an element as their owner,
naming a diagram as its default, and all of them, without judging them; UML's resolver says what a
binding may name (AR-575). `remove_views_of` takes the bindings it finds along (AR-577).
`diagram.remove` of a diagram a binding names is refused before anything changes, typed as
`Reason::DefaultDiagramOf` with the binding's owner, and with `BindingFault::WrongOwner` when that
owner is not the diagram's element (`defaults::diagram_removal_problem`), its `own` false where the
owner has no other diagram to choose, so one is made first (AR-1015), unless it names a
`replacement_diagram` on the `expected_revision` read (AR-640): another live diagram of the same
element and kind, to which one step retargets the binding, keeping its id, before the diagram goes;
or a `create_replacement`, `{name}`, instead (AR-641): the same step makes a diagram of that element
and kind (`commands::new_diagram`, in the view's home) and the binding names it; both at once are
refused as `OneReplacement`, a blank name as `NameEmpty`, one that is no text as `NameNotText` and any other as a diagram's name is;
an element with several bindings keeps the first by id and loses the others in that step, as UML's
`uml.package.default.set` mends them. The diagram itself is refused as `ReplacementIsRemoved`,
another element's diagram or another kind as `NotReplacement`, a replacement for a diagram that is no default as `ReplacementNotNeeded`, and a
revision absent with a replacement, or stale whenever given, as `StaleRevision`; a `WrongOwner`
binding is refused still. It answers `{removed, diagram, replacement, binding, bindings_removed,
created}`: `removed` the count of objects that went, `binding` the one kept, `bindings_removed` the
ids of the others, and `created` whether the replacement was made in that step; the replacement and binding are null and no binding goes for a plain removal; a notation asks
`defaults::views_removal_problem` before it removes an element whose diagram a binding of an element
that stays names, judged against everything the removal takes, and `defaults::remove_bindings_of`
takes the bindings of all of it before any diagram goes, so the order of selection does not matter
(AR-578). A notation whose `Notation::binds_default` says so for a diagram's kind and its element's
class (UML: a package's class diagram) gets the element's first diagram of that kind bound as its
default as it is made: `defaults::new_diagram_bound`, which `diagram.add` calls, makes the diagram
and a binding beside it in its home as one change, but only while the element has no diagram of
that kind and no binding (`defaults::is_first`); an element with diagrams but no binding stays
without one, its default diagnosed as missing, never bound silently (AR-579). UML's
`uml.package.default.set` makes and retargets a binding (AR-580); Properties and the window's way to
replace a default as it is removed come later (AR-396, AR-397). A comparison lists a binding among the model's elements, not
the diagrams, worded by its package and diagram (`Sales → Sales overview`) under the kind word
Default diagram (AR-553).
A diagram has a type within its kind where its notation names types for the kind
(`Notation::types`, the default first; UML's structure diagram: class, package, object; AR-956),
kept in core tags so a release without types still opens the project (`types`): one tag per type,
held by the Model and named `archforge.diagram-type.<key>`, lists the diagrams of that type, and a
diagram no type tag lists (made without a type, or by a release without types) is of the kind's
default. The tags are kept so that a merge of two branches, row by row as Dolt merges, never loses
a type change unseen. Setting a type lists the diagram in that type's tag alone, the default's
included (`types::set`, which `diagram.add` with a type and `diagram.set-type` call), so a change
from a listed type is one listing gone and one added. A diagram's one type is claimed
(`claims::LISTED`), so a merge of two branches that give one diagram different types is refused. A
diagram two tags list all the same, as rows edited by hand in the database may have it, reads as the
first of them in the kind's order of types and is reported as the project opens
(`types::open_problems`), until its type is set again.
A diagram leaves its tag only as its type changes and as it is removed, by `diagram.remove` or with
its element (`remove_views_of`).
The tags are one `marked::Family`, shared with what a notation keeps about a diagram the same way,
such as the slots whose type a UML diagram shows (AR-953). A tag stays once made, listing nothing or
not, so no branch lists an element in a tag another removed, nor is it changed as a diagram its key
names is removed. A merge in which one branch lists an element the other removes is refused, as with
every reference. An element both branches added is listed once as the merged rows are read, and a
place a merge left out is closed (`marked::mended`), so the project opens. A tag is made under an id
fixed by its name, a version 8 UUID of FNV-1a hashes of it, so the tag two branches each make is one
row once merged and never two tags of one name; a tag found by its name and mark is used whatever
its id.
Two branches adding to one tag's list at once still conflict in Dolt, as any two additions to one
list do. No diagram field and no kind word changes, so the saved model's fingerprint stays. A
comparison lists a type change as the diagram's, never as its tag's, and no change at all for a
class diagram the class tag comes to list.

**The metaclasses.** `Diagram` (kind, name, element, node, edge, style), `Node` (element, kind,
text, x, y, width, height, child, style), `Edge` (element, source, target, waypoint, label, style),
`Point` (x, y), `Label` (kind, at, dx, dy), `Style` (name, fill, stroke, text, line, routing,
avoid), `DefaultDiagramBinding` (ownerElement, defaultDiagram) and the enumerations `LabelPlace` (source, middle, target) and `Routing` (asDiagram,
straight, rightAngled, curved); `Element` abstract above them. A diagram's style is the look its
lines take unless their own says otherwise; a new diagram's lines run at right angles around the
tables.

**Public API.**

| Item | Signature |
|---|---|
| `DiagramView` | the view's policy, asked of the view: the open diagram and selection, `kinds`, `types` (a kind's types, the default first, none by default), `layout` (how `diagram.arrange` places a diagram of a kind and type, `arrange::Layout::Layers` by default, AR-959), `routing` (how a new diagram of a kind runs its lines, right-angled around the boxes in their way by default, AR-977), `home`, `of_problem` (why a diagram of a kind cannot be of an element, none when it can, as `Notation::of_problem` says), `needs_element`, `binds_default`, `shows`, `may_show`, `connects`, `line_problem` (why a diagram of a kind draws no line for an element whose class it does draw, none when it does, so that `diagram.connect` refuses it and `diagram.connect-all` leaves it out, AR-977), `ends`, `text_slots`, `default_size` of a class, `new_size` of an element's new node on a diagram (its class's by default) the `card` its node draws there (none by default), `card_on` that card where it is known whether a line of the diagram says a card's row, the line its edge draws there, `line_on` (none by default), `line_role` what an edge's line is to the cards there (a `LineRole`, a line of its own by default) and `line_hidden` whether it is kept but neither drawn nor hit, so that `diagram.get` gives it without a title or texts and `diagram.arrange` does not read it (AR-951), the `card_rows_given_back` it is drawn taller than its node by (none by default), and the `own_card` its node is sized for, those rows left out (the card by default), `fitted_size` the size a node of it is stored at to show those rows whole where the notation sizes it by them (none by default, AR-946), `node_depth` how deep a node lies (`Front` by default) and `node_outline` what its drawing fills of it (none by default), by which `diagram.arrange` tells whether a line runs behind it (AR-978) |
| `PreviewTokens`, `SpentToken`, `TOKENS_KEPT` | the preview tokens of a session, in `ProjectView::previews`, each usable once: `give` numbers a preview's token and keeps the number with its digest, the last 64; `vouches_for` tells whether a number was given for a digest and is above the highest number forgotten as applied; `spend` keeps a token applied, by its number and digest, with the ids its apply mapped, the last 64, raising that highest number as it forgets one; `spent` gives the apply that used a number with that digest, none for another digest. Not compared by the view's equality, as a preview, a query, gives a number; undo never touches them, a project opened again starts with none, and none is saved (AR-713) |
| `KeptResult`, `RESULTS_KEPT` | the results queries worked out last from the model, in `ProjectView::kept`, for their next pages on the same model: for one model alone, the session's history and the store's change count, one result per element it is about, the last 8; `keep` stores one where `get` gave none, forgetting every result of another model and the earliest past 8; `get` gives one only for that model, element and type, so a change of the model never answers one. Not compared by the view's equality, never saved (AR-628, merges' checked findings) |
| `LineRole` | what an edge's line is to the cards of its diagram: `Own`, a line of its own; `Row`, one that says a row of a card there, which leaves the row out, as a UML slot's path does; `Hidden`, one kept but neither drawn nor hit, as a slot's path a merge left at another card (AR-951) |
| `Notation`, `ProjectView`, `Removed`, `Standing`, `OpenProblem` | what a notation answers for its own kinds and classes (the diagram policy, `new_size` among it, the size of a new node by what its element says rather than by its class alone, its class's `default_size` by default, AR-942; the types of its kinds (`types`, none by default), how `diagram.arrange` lays out a diagram of a kind and type (`layout`, in layers by default, AR-959), how a new diagram of a kind runs its lines (`routing`, right-angled by default, AR-977), where skills sit, `remove`, `takes_description` whether an element takes a description, none by default, so that nobody is asked for one that would be refused, `describe`, and `open_problems`: what is wrong in a model as a project opens, reported and never repaired, each an `OpenProblem` naming the notation, the element it concerns, a code, the objects it names and its English words, none by default, AR-782; `open_step`, the change it makes to a model just opened to bring a shape an earlier version saved up to date, an `OpenStep`: one of its commands, its parameters and what it does for the log, none by default; and what the canvas asks of an element's figures, AR-784: `selects_as` what a click on one selects, the element itself by default; `drawn_selected_with` the element whose figures, its line and its card, draw selected with it while the gestures take the selection alone, none by default, AR-803; `line_handles` whether its selected line shows end handles, by default when no node shows it; `card_rows_given_back` how much taller than its node its card is drawn, for rows a line of it would say but, as a merge or a file leaves it, does not, none by default, and `own_card` the card its node is sized for, those rows left out, the card by default, AR-946; `fitted_size` the size a node of an element is stored at to show its own rows whole, none by default, the node keeping the size it has (AR-946); `drawn_as_card` whether one of its kinds shows it as a card, by default when one shows its class as nodes; `outline` what its drawing fills of its node, a `grid::Outline`, where that is less than all of it, worked out without a font and none by default, AR-1073; `depth` how deep its node lies on a diagram, a `grid::Depth`: `Front` by default, `Behind` drawn and hit under the other figures, `Ground` under the lines too and there the larger of two under the smaller, and `is_label` whether its node holds a label drawn with its lines, not by default; `line_role` what an edge of it is to the cards there, `LineRole::Own` by default, AR-951); what a removal took and handed up, which `element.remove` answers beside `removed` (`moved_elements`, `moved_diagrams`, `bindings`, `relationships`, AR-675), the bindings and relationships among it counted by `Standing` from what stood before; the view of a project holding several notations, which asks the right one (`of_kind`, `of_class`, `of_element`; `selects_as`, `drawn_selected_with`, `line_handles` and `drawn_as_card` of an element, `node_outline`, `node_depth` and `node_is_label` of a diagram node, by the element it shows; `line_handles` by the default rule where no notation holds the element) and implements `DiagramView` and `SkillHost`: a diagram carries skills too and inherits those of the element it shows |
| `figure::{Card, CardTitle, TitleClassifier, TitlePart, Row, Lead, Line, End, EndMark, Text, Tone, CARD_HEADER, CARD_FIRST_ROW, CARD_ROW, COMPARTMENT_GAP, CARD_FOOT, CARD_INSET, CARD_TEXT, CARD_ROW_SIZE, LINK_ROOM, CARD_TITLE_SIZE, CARD_VALUE_SIZE, VALUE_LEAD, VALUE_GAP, STICK_SIZE, STICK_LINE, STICK_NAME_GAP, STICK_NAME_SIZE, STICK_NAME_LINE, STICK_NAME_LINES, STICK_HEIGHT, stick_name_lines, stick_lines, Stick, stick, Limbs, limbs, stick_scale, ELLIPSE_LINE, BOUNDARY_LINE, Inscribed, inscribed}` | what a notation draws, without a toolkit: a node's card (eyebrow, title, compartments of rows, the title an element's name or an instance's name and classifiers, `don : Person`: `CardTitle::parts` its one spelling, which `text` joins, `width` measures without a font and the canvas draws, and an instance's value after it, `streetName : String = "S. Crown Street"`, `CardTitle::value` and `with_value`, at `CARD_VALUE_SIZE` after `VALUE_LEAD`, `VALUE_GAP` ems from the title and counted in `text` and `width`, AR-926, `Card::height` the height that shows them all by the card layout the canvas draws by, `Card::drawn_height` the height a card is drawn at on a node whose lines give back rows, AR-946, `Row::width` how wide a card is to show a row whole, worked out without a font from where its `Lead` starts it (`CARD_TEXT` past a mark's room), set at `CARD_ROW_SIZE` with `LINK_ROOM` after a linked one, and `Card::rows_width` the widest, AR-946, a row with its `Lead`, the mark before it, a mark's room or the card's inset, and whether it is cut at any character, AR-953, its tone: tinted, plain, tabbed, a constraint note, braces, an n-ary association's diamond or a stick figure over its name, whose sizes `STICK_SIZE`, `STICK_LINE`, `STICK_NAME_GAP`, `STICK_NAME_SIZE`, `STICK_NAME_LINE` and `STICK_NAME_LINES` give, with `stick_lines(name, width, most, wide)` the lines its name stands on and whether the last is cut, by one rule for every script: after a space or a hyphen where a line has one, else between two characters as a person sees them, by the widths `wide` gives, which are the font's where the name is drawn; `stick(name, at)` the room for the two in a node at `at`, reckoned without a font, a `Stick`: the figure's box, a box for each line of the name, how small the name is set and the width its lines have, which a notation answers its outline from and the window draws into, on no more lines than there are boxes; `Stick::letters` the boxes of the lines as the font likely breaks and draws them, without the air above and below the letters and joined as wide as the narrower of two lines one under the other, where a line of the diagram ends (AR-977); `limbs(figure, scale)` the head, the neck, the hip, the hands and the feet of a stick figure, the one geometry it is drawn by and a line ends at (AR-977); and `stick_name_lines(name, width)` how many lines are reckoned, so a name that just fits, or one in letters whose widths are not known here, may be drawn on fewer (AR-1073); `Tone::Ellipse` an ellipse as large as its node with its name inside, in a curve `ELLIPSE_LINE` wide unless the node's style says otherwise, whose name `inscribed(name, at, border, wide)` breaks by the same rule, each line as wide as the curve leaves it there, on the fewest lines that hold it, else on as many as fit with the last cut, an `Inscribed`: the lines, whether the last is cut, where the first starts from the middle and how small the name is set in a node with no room for one line, so that no size loses it (AR-973); `Tone::Boundary` a rectangle as large as its node in a line `BOUNDARY_LINE` wide, with the eyebrow as its keyword and the name at its upper left, and no fill unless the node's style gives one (AR-974); and a template's signature rows, drawn in a dashed box over its top-right corner), an edge's line (end marks and texts, roles, dashes, status, a note, the keywords at its middle and, for an instance drawn as a line, a UML link, its underlined title there, AR-965); `Notation::card`, `line` and `slot_text` give them, `line_on` the line on one diagram, `line` by default, where what else the diagram draws changes it (a UML link's name beside a slot's path), and `card_on` the card on one, `card` by default, each told once per diagram whether one of its lines says a card's row (`Grid::row_lines`), so a diagram without one looks for none card by card or line by line (AR-951); the canvas draws them alike; `Notation::nested_in` gives the element a node's element is nested in on that diagram, whose node the canvas ties it to by a line ending in ⊕, never stored (a nested classifier's owner) |
| `project::specs`, `project::{ELEMENT, NOTATION_ELEMENT}` | the shared commands: `view.select`, `element.remove` (each notation removes its own) and `element.describe`; the kinds their typed refusals name |
| `commands::specs` | `pub fn specs<V: DiagramView>() -> Vec<CommandSpec<Store, V>>`: the diagram commands for a notation's registry |
| `commands::grow_back` | the one rule a node that nothing sizes by its own rows follows as a line that said some of them goes (AR-951): `grow_back(store, n, was, now)`, its card asking for more height `now` than it `was`, grows the node to that where it is shorter, no more than `rules::MAX_SIZE` |
| `commands::{fit, fit_node}` | the one rule a node sized by its own rows follows as they change (AR-946): `fit(stored, was, now)` the size a node `stored` at takes, its rows having asked `was` and asking `now`, per dimension: as it is where they ask what they did, `now` where it was at what they asked, else `now` and the room it was given beyond them, `stored - was` when more, so a node made larger by hand keeps that room as its rows grow and shrink, no more than `rules::MAX_SIZE`; `fit_node(store, n, was, now)` writes it |
| `commands::{Placement, placement, check_line, draw_line, edges_showing, nodes_showing}` | a relationship's line drawn by a command that adds or reuses the relationship (AR-700): `placement(store, params)` reads the `diagram`, `source` and `target` a call names, none without a diagram; `check_line` checks that the nodes show the relationship's ends and `draw_line` draws its line with its name, each as `diagram.connect` refuses one, typed; `edges_showing(store, diagram, element)` the lines that show it, `nodes_showing(store, diagram, element)` the nodes that do, nested ones included |
| `metamodel`, `universe_with`, `with_slabs` | the metamodel; a universe of it and others; the slabs joined to a `CompositeSlabs` |
| `remove_views_of`, `destroy_node_with_edges`, `views_of`, `edges_on`, `node_tree`, `diagram_of` | the cascades and the walks they rest on |
| `drawable`, `end_node` | whether the canvas draws an element's line: `drawable(store, edge)` the two nodes it joins where both its sides are at a node of its own diagram, nested or not, none where a file or a merge left a side at nothing, at a line or at another diagram's node; `end_node` one side's node by that rule. The one test of a drawn line, which the search and a notation's reads share (AR-946) |
| `marked::Family` | the marked tags of one kind of fact about a diagram, each with a key, named `<mark>.<key>`, its value the mark, held by the Model (AR-956, AR-953): `new(mark)`; `key` of a tag, none for any other object and for a tag named alike without the mark; `tags` all of them with their keys; `listed` what one lists; `listing` those that list an element; `list` an element in the tag of a key, made in the Model under its fixed id when there is none (a fresh one when a live object holds that id), and `unlist` it, the tag staying, each changing nothing when it is so already |
| `marked::mended(rows, tables, junctions, marks)` | the rows with each list of a tag of `marks`, each a mark with what is a key of it, as one branch would write it: without the elements no table holds, none twice, its places counted from 0; borrowed when all are so already; any other lost reference stays and is refused as the rows are built (AR-953) |
| `types::{TAG_PREFIX, TAG_MARK, tag_key, type_of, set, open_problems}` | a diagram's type in core tags (AR-956): the start of a type tag's name; the value that marks a tag as a type tag; the key a marked tag of the Model stands for, none for any other object, a tag named alike without the mark included; `type_of(store, diagram, types)` the type of the kind's `types` a type tag lists the diagram under, the first of them in that order when two or more do, else the default, none for a kind without types; `set(store, diagram, key) -> Result<(), Invalid>` lists it by the tag of `key` alone, the default's included, or by none, as a diagram is removed, a tag it leaves staying and the listing it has changing nothing; `open_problems(store, view)` each diagram two or more type tags list as its kind's notation's `OpenProblem`, code `diagram_type_conflict`, naming the tags in the kind's order of types, in the order of the diagrams' ids |
| `claims::{CLAIMS, LISTED}` | what a diagram may hold once, as a merge of two branches keeps it (`archforge_mof::claims`): an element as a node and as a line, a note's link to one target, the diagram's type |
| `lists::{LISTS, LEAVES}` | what two branches may do to each list of a diagram: both add nodes and lines, a line's route and its labels are one branch's (`archforge_mof::places`) |
| `Grid`, `Hit`, `Rect`, `grid::Visible`, `grid::{Depth, Figures, Outline, Shape, chord, note_link, exit_point}`, `grid::{drawing_order, larger_first}`, `grid::{bounds_of, drawn_bounds, drawn_height, stored_height, drawn_nodes}` | `Grid::build(store, diagram)`, `Grid::build_with(store, diagram, depth)` (the top-level nodes in the order of the `Depth` that `depth` gives each, those of one depth in the order placed, and every node on the `Ground`, nested ones too, before the rest, the larger of two behind the smaller by `grid::larger_first` and those of one size in the order placed, AR-974: `grid::drawing_order`), `Grid::build_by(store, diagram, depth, role, bounds)` (the edges `role` says are `LineRole::Hidden` left out with the note links ending on them, `row_lines()` whether it says one is a `LineRole::Row`, and each node at the rectangle `bounds` gives, an avoiding line routed around every other node there, nested ones too, but those on the `Ground`, which it crosses, AR-974), `Grid::build_drawn(store, view, diagram)` (all of that as a `ProjectView` says, and each node's `Outline`: the one index the canvas and a comparison draw from and hit, AR-1073), `depth(n)`, `hit(x, y)` (the topmost node whose outline holds the point, one on the `Ground` left out, else the nearest line, else the topmost node on the `Ground`, else the topmost node by its empty margin), `fills(n)` (whether the node's drawing fills its rectangle, as a card's does and a figure's without a card does not), `outline(n)` (what of its rectangle the node's drawing fills: a `body` with its `shape`, a `Shape::Box`, for a use case a `Shape::Ellipse` or for an actor a `Shape::Stick`, and for a figure without a card the `name` under it, a box for each line it is reckoned to take; `Outline::whole` for a card or a note, `Outline::ellipse` for an ellipse as large as the node, `Outline::stick(figure, name)` for a stick figure over its name, `holds(point)` whether the point lies in the body's shape, in the name or, at a stick figure, between its feet and the end of its name, where a straight line keeps no bend, `exit(toward)` where a line from the body's middle leaves it, at a stick figure the hand, the head or the foot on that side, `first_met(from, to)` the first thing drawn of it on the way, a stroke, the curve or the name, `cut` the same as the end of a line, and nothing for a card, `across(y)` and `down(x)` how far its strokes reach at a height and at an x, `covers` whether a point lies in the head, the curve or the name, `meets(area)` whether a rectangle touches what is drawn of it (AR-978), `extent()` the rectangle around the body and the name, `is_card` whether it is the node's own box (AR-977), `outlined_loop` the line of an element to itself on it, and `note_link(source, target)` both ends of a note's link by it), `Shape::{contains, meets, exit}` and `chord(rect, y)`, how wide the ellipse in a rectangle is at a height, the one geometry an ellipse is drawn, filled with its name, pressed, framed and linked by (AR-973), `reaches(n, x, y)` (whether a press there may take the node: anywhere in its rectangle, and for an ellipse only inside its curve), `meets(n, area)` (the same for a frame drawn over the canvas), `rect(n)` (the rectangle the node was indexed at, which a frame drawn from the index reads in place of measuring it again, AR-946), `nodes()` (every node indexed with that rectangle, nested ones included, in drawing order, which a frame reads its extent and its minimap from, AR-946), `any_figure_in(area, counts)` and `any_line_in(area, counts)` (whether a rectangle meets the outline of a node, nested ones too, or the route of a line that `counts`, which a word beside a line asks of each place it might take; `Figures::placed(figures)` and its `any_in(area, counts)` ask the same of figures that are not where the index has them, such as those a gesture moves, and like it look only at those near, AR-978), `spread(e)` (the `Lane` of the line as the index routed it, which a frame reads while no node is moved, AR-946), `sort_drawn(nodes)` (nodes put in the drawing order), `hit_keeping(x, y, keep)` (looking through the nodes `keep` leaves out), `visible(rect)`: the spatial index of one diagram, its lines routed as drawn; `bounds_of` a node's stored rectangle, which commands read and write, and `drawn_bounds` the one an interface reads, taller by the rows its lines give back (`DiagramView::card_rows_given_back`, `drawn_height` at a scale, `stored_height` its inverse, which a resize dragged from the drawn card writes when it changes the drawn height, a drag that leaves it keeping the stored one, AR-946); `drawn_nodes` every node of a diagram, nested ones included, with its drawn rectangle, the one walk an interface takes over all of a diagram's cards where it holds no index of them |
| `arrange::{arrange, graph, Layout}` | `arrange(sizes, lines) -> Vec<(f64, f64)>`: boxes in layers along their lines, crossings few, groups side by side, lone boxes in rows; `graph(sizes, lines)`, the same input and output, for lines that rank nothing, a snapshot's links (AR-959): each group of joined boxes laid out by forces (Fruchterman and Reingold from a breadth-first snake, at most 300 rounds and 150 million pair evaluations over all the groups) and put in a grid as near square as its boxes allow, so the boxes a line joins stand near and none overlaps, the groups in rows as wide as the whole is tall, lone boxes in rows below; `Layout::{Layers, Graph}` and `Layout::arrange`, the one a notation names for a diagram's kind and type |
| `route`, `Way`, `Lane`, `route::{between, way_of, spreads}` | `route(way, from, to, at, via, boxes) -> Vec<(f64, f64)>`: a line straight, at right angles, around the other boxes, or curved; `between` the same from one node's `Outline` to another's: it ends at the first stroke, curve or name it meets, a bent one where its bends lead to without turning back, and two figures side by side or one above the other are joined without a step wherever one line can end at both (AR-977); `way_of` reads an edge's routing (its own, else its diagram's); `spreads(store, diagram, hidden, rect)` places every line but those `hidden` takes, once per diagram: each gets a `Lane`, where its two ends sit along their boxes' sides and, where two or more lines join the same two nodes, how far beside the middle it runs, so that no two of them lie on each other however they are routed (AR-978) |
| `rules::{problems, kind_problem, text_problem, colour_problem, coord_problem, size_problem, depth_of}` | the rules, for commands and for a whole store; `text_problem` and `kind_problem` typed as a `Problem` |
| the generated constants, structs, `LabelPlace`, `TABLES`, `JUNCTIONS` | as every generated metamodel |

Commands: `diagram.{add, rename, set-type, remove, place, note, set-text, move, resize, unplace,
connect, connect-all, disconnect, route, label, unlabel, style, arrange}`, `view.open-diagram`, and
the queries `diagram.{list, get}`. `diagram.add` takes an optional `type` and `diagram.set-type`
changes it in one step; a type the kind does not have, any on a kind without types, is refused
under `type` as `NotOneOf` of the `WordPlace::DiagramType` with the types the kind has, and a word
that is no plain identifier as a kind word is. `diagram.list` and `diagram.get` give each diagram's
`type`, its kind's default when no tag lists it and null for a kind without types (AR-956). `diagram.get` gives each
node's `title`, the title of the card it draws as one line, null for a note and a node that draws no card (AR-942), and, when that title names an instance, its `rows`, what the card lists from top to bottom, and `rows_fit`, whether its height shows them all, both null for any other node (AR-953). Each edge has a `title` too, the underlined name its line writes at its middle on that diagram, null for none, and `texts`, what it writes at its source end and at its target end, an end's role then its own text, null for nothing, as for an edge kept but not drawn (`line_hidden`, AR-951); the boxes a line draws at an end, as an association's qualifiers are, are not in `texts`. `diagram.move` takes the nodes with what they contain and the waypoints of
the edges between them, so a multi-node drag is one step (the engine's `coalesce` key joins the
steps of one drag); `diagram.style` sets a style as a whole and a call naming nothing removes it;
`diagram.connect-all` adds an edge for every relationship whose both ends the diagram shows and
which it does not show yet. A node its notation sizes by its own rows (`DiagramView::fitted_size`),
as a link object's card, which lists the ends its line does not say, follows them by one rule,
`commands::fit` (AR-946): `diagram.connect`, `diagram.connect-all` and `draw_line` read the size its
rows ask before the line is drawn, `diagram.disconnect` and `diagram.unplace` before the lines go,
and `commands::fit_node` writes it after: a node at the size its rows asked follows them, wider or
narrower, taller or shorter, one made larger by hand keeps the room it was given beyond its rows, each
of its width and height on its own. Every other node keeps its size, but the card a line said a row of
grows to show it as that line goes (`commands::grow_back`), as an object's card lists a value again once
its path is gone (AR-951). A refusal of an id, an element of the wrong kind, a place, a size, a
name or a note's text, an element placed where it is not shown or shown already, a box on another
diagram or nested too deep, a note's link routed or a line bent too often, and a notation's elements
it does not remove carries its reason typed for an interface to say (AR-439); so does a kind word
that is no plain identifier or none the notations or a line's element take: a diagram's kind, a
box's kind, a label's slot and a style's name (AR-512); and a new diagram's element missing where
its kind needs one or of a class its kind cannot be of (AR-513).
The lists of `diagram.move`, `diagram.unplace` and `diagram.style` carry their reasons typed too: an
empty list, an item that is no string, no id, of no element or of the wrong kind, an item given
twice, and boxes of different diagrams moved together (AR-514).
The rules of `diagram.connect`, `diagram.link-note` and `diagram.label` carry their reasons typed as
well (AR-515), as the engine's `Reason::{NoRelationship, LacksEnd, NotAtEnd, NotLinkable,
TargetOtherDiagram, LinkUnlabelled, Labelled}` and reasons it had: a line between two elements that
names no relationship, one the diagram's kind does not connect (`NotShown`), one that lacks an end,
a box at either end that does not show that end, and one shown already (`ShownAlready`); a note's
link from a box that shows an element (`NotA` a `commands::NOTE`), to itself (`Itself`) or twice
(`Again`, which `diagram.connect` with no element refuses too, AR-1000), both of the relationship `commands::NOTE_LINK`, to what no note links to, and onto another
diagram; a label on a note's link, and one of a text a label of the line shows already. A line's
labels are of distinct texts, never as many as `rules::MAX_LABELS`, and the engine refuses a place
other than `source`, `middle` or `target` before the command runs, so those two refusals stay
untyped.
`diagram.arrange` places the boxes as the notation of the diagram's kind lays out its type
(`Notation::layout`): in layers by default, and as a graph where the lines rank nothing, as UML's
object diagram (AR-959); either way in one step. A box that a line not its own would run behind then
steps sideways off that line, in its row, and those beside it make room (`arrange::aside`, AR-978):
only for lines that are drawn without going around the boxes, and never for a figure on the
`Ground`. An arrangement that hides no line stays as the layout made it, and no step is kept that
hides as many as before.
The colours of `diagram.style` and the rules of `diagram.arrange` carry their reasons typed too
(AR-516), as the engine's `Reason::{NotAColour, ArrangedTooFar}` and `TooFew`: a fill, stroke or
text colour not of the form `#rrggbb` (`NotAColour` with its part), a diagram that shows no box
(`TooFew` of `commands::ARRANGED`), and boxes that, arranged, would land farther from the origin
than `rules::MAX_COORD`. The engine refuses a line width outside 0 to `rules::MAX_LINE` and a
routing none of the four before the command runs, so those two refusals stay untyped.
The shared commands carry theirs typed too (AR-517), of the kind `project::ELEMENT`: the lists of
`view.select` and `element.remove` with an item that is no string (`IdsExpected`), no id
(`IdEmpty`), of no element (`NoElement`) or given twice (`NamedTwice`), and an empty list to remove
(`TooFew`); `element.describe`'s id none or of no element likewise; an element of no notation the
project holds, as a diagram, removed or described (`NotA` a `project::NOTATION_ELEMENT`); and a
notation's elements it does not describe yet (`NotDescribable`). A list longer than the store's
limit stays untyped, as the engine's limit on a call's size refuses one that long first.

**Tests.** `archforge-notations/tests/diagram_types.rs` holds the types', over UML's, as the toy
metamodel has no core tags; `apps/archforge/tests/saved_model.rs` has a real Dolt refuse the merge of
two branches' type changes, and merge what does not concern one diagram's type. `tests/diagram.rs`, over the MOF core's toy metamodel with a test notation of classes and
generalizations: the registry and the metamodel; every command's round trip; refusals that name
their key and change nothing, with their reasons typed; the cascades on the store with the delta inverted back; the grid's
topmost node, nearest edge and viewport; the rules over hand-made data; the sweep; seeded random
sequences with the rules and the store's validation checked after each step and undo back to the
start; a default-diagram binding as a Model member read back from its rows under the same ids and
references, its creation undone and redone exactly, its ends required and owned by nothing, and
found from either end. `archforge-er/tests/diagram.rs` runs the commands with the ER policy.

**Known lacks.** The project crate persists diagrams; they do not load lazily. The style
sheet's contents and the drawing come with the canvas. Arrange is a layered layout without dummy boxes for long lines, whose boxes step off such a line afterwards in at most twelve rounds, so a diagram with many long lines can still hide some, or for a diagram whose notation says so a grid by forces whose cost grows with the square of a group's boxes, so past about 17,000 joined boxes the groups keep their breadth-first snakes; routes are worked out when drawn, never
stored, and an avoiding route that finds no way round takes the plain right-angled one; `visible`
culls edges by their bounds, so a long diagonal edge is drawn in more viewports than it
crosses, and a viewport wider than 4,096 cells is answered by a scan of the items. The grid is
rebuilt from the store, not maintained incrementally.

**Non-goals.** Rendering, UMLDI export, storage, any notation's own rules.
