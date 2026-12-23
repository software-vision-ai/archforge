# UML object diagrams

A person shows an object, an instance of their classes, on a UML structure diagram: a card headed
by the object's underlined header, such as `don : Person`, over the values it holds. They join
objects with links along the associations between their classes, and a link of an association class
is a link object, a link and an object at once. A value that names another object may be drawn as a
path instead of a row. Manual: `docs/manual/05-uml-class-model.md`, "Walk through five object
diagrams", "Objects on a diagram", "Links between objects", "Link objects" and "Slots drawn as paths";
and `docs/manual/07-agents.md`, "Rebuild the specification's object diagrams".

Last run 2026-12-15 in the window (AR-942): OD-1, OD-3, OD-6, OD-7, OD-2 at 100 % zoom, and Delete
of OD-4; and OD-11 and OD-12 (AR-953). 2026-12-16 in the window on 2a94e55e (AR-945): OD-8, OD-10,
OD-9 from the toolbars, and again OD-3, OD-6 and the MCP half of OD-7 with an object on several
diagrams; and on ec48c833 and 5db900ce (AR-954) OD-14, its *Replace…* on
a8064a99. Not run in the window: OD-2 below 50 % zoom, the rename and Shift+Delete of OD-4, OD-5, and
the Model menu and Escape of OD-9. Their window tests cover them. OD-13 ran 2026-12-16 on 8a76683f in the window and
through the MCP server, except the delete dialog, which Delete and a right click do not reach in the
background: `element.remove` stood in for it, and a window test covers its words. OD-15 (AR-963) ran
in the window on 2026-12-16, on a5a1e1b9, with another object selected in Models instead of on the
diagram. OD-16 ran in the window on 2026-12-16, on 8aaaa38b, which main has as 1e34fe85, with a
stereotype's value and an association end's role and multiplicity too, and quitting with Home in
front. Not run there: a project parked behind another project, the message while an earlier version
shows, and an agent changing the value meanwhile. Window tests cover them. OD-17 to OD-21, the links
(AR-965), and OD-22, their Properties (AR-966), ran in the window on 2026-12-17, on dd2ad186, OD-21
through the MCP bridge too. Not run there: the diamond's right click menu, a double click to finish a
link, and OD-22's press on the last of the three legs. Window tests in
`apps/archforge/tests/uml_window/links.rs` cover the first two. OD-23, what no longer fits (AR-939),
ran in the window and through the MCP bridge on 2026-12-17, on f85dec2f. Not run there: the badge's
hover text and German, which window tests in `crates/uml-ui/src/tests/` cover, and the last
comparison with `workspace-slot-editor`. OD-25, an object's value (AR-926), ran and passed on
2026-12-18, on 72ff0663. OD-28, data values (AR-949), ran and passed on 2026-12-18, on 5872a237.
OD-29 (AR-959) ran and passed on 2026-12-20, on 68adc5e6, in light. Not run there: a window sized
so that one zoom step passes 10 %, which `apps/archforge/tests/uml_window/large_snapshot.rs` covers,
and the class diagram's cards dragged on by hand, which an agent placed. OD-27, slots as paths
(AR-951), ran and passed on 2026-12-20, on 85dd91bf, in light and dark. Not run there: a key held
down physically, whose repeat the window test covers, an edge left by a merge, a link object drawn
without its card, and a card shortened by hand on a second diagram. OD-30, the golden run (AR-960),
ran and passed on 2026-12-20, on 68adc5e6, in light.

## Sub-features

- OD-1: `diagram.place` puts an object on a package's structure diagram as a card with room
  for its whole header, in one undo step; undo takes the card away and redo brings the same one back.
- OD-2: the header in its forms: `don : Person`, `: Person`, `jim : Person, Employee`, `:`, and the
  name alone for an object of no class; the name semibold, the classifiers after it muted, an
  abstract one's name slanted, one underline under all of it. On a narrow card the name is cut
  first. Below 50 % zoom the card shows its header alone, centred.
- OD-3: the card is saved and back after close and reopen.
- OD-4: renaming on the card edits the name alone; Delete takes the card off the diagram and keeps
  the object; Shift+Delete asks and deletes the object.
- OD-5: the search finds an object by its header and goes to its card on the open diagram.
- OD-6: a comparison lists a placed object as a layout change named by its header.
- OD-7: agents: `diagram.get` gives each card's `title`; a link between two objects as a card, and an
  object on a profile's diagram, are refused, each with its reason.
- OD-8: the Object tool of an object diagram's toolbar: a click on the canvas makes an object of no
  name and no class in the diagram's package with its card, its name open and empty, in one undo
  step. The card is 180 wide, so a short name and class given next are not cut.
- OD-9: the same tool on the other types. On a class diagram Object is the last row of the
  classifier tool's menu, and the button shows Object's icon and name until the object is placed
  or Escape puts the tool down. On a package diagram it is the last row of More tools. The Model
  menu has it on every type.
- OD-10: an object's row dragged from Models onto a diagram adds its card there, on as many diagrams
  as it is dragged onto; onto a diagram that shows it already, nothing is added and the canvas says
  so. Dragged onto a package's row, the object moves to that package and keeps its cards.
- OD-11: the card lists the object's values under its header, one row each: `name = "Don"`, `^` before
  an inherited attribute, several joined by `, `. The card grows to show a value set and keeps its
  width, a value too long is cut at its end, an attribute's name too long for both is shortened in its
  middle so the value stays in sight, and undo and redo take the row and its growth away and
  back. Without a value the card is its header alone.
- OD-12: `uml.slot.show-type` has one diagram show the type of one value, `age : Integer = 42`. The
  choice is saved, another diagram keeps its own, and a comparison lists it as the diagram's change.
- OD-13: a value of an attribute typed by a class, an interface or an association class names another
  object (AR-955): `owner = jim`, `owner = : Person`. It follows a rename, and deleting jim takes it
  along, the dialog naming it, in one undo step.
- OD-14: an object's Properties give it its values (AR-954). *Slots · n* lists every attribute its
  classes have or inherit, set or not, each with the control its type gives it, **null**, Clear, and
  *Show type on this diagram* while a diagram that shows the object is open. Each edit is one undo
  step; a refused value stays in its field with the reason.
- OD-15: such a value is picked in Properties from a list of the objects its attribute takes, each by
  its header (AR-963). Typing filters the list, the arrows and Enter pick, and Escape closes it.
  Objects that read alike say their package. A pick is one undo step.
- OD-16: a value typed and not kept, being typed or refused, is unsaved work: the status bar and
  `document.inspect` say so, and closing the project or quitting asks first, from a parked tab too.
- OD-17: the Link tool joins two objects by a drag along the association that fits: one is drawn at
  once, several are asked about in a menu at the target, none is said in words. One undo step, the link
  selected, Select back in hand. The drag's first object sits at the association's first end.
- OD-18: what a link shows (AR-965): its association's arrows and diamonds and its ends' roles, under a
  level line; no multiplicity, modifier or qualifier. Its name, `: frames`, is underlined at the middle
  while exactly one shown end has a role or a mark, and is never kept in the diagram.
- OD-19: a link of three objects or more is drawn by clicking them in turn, Enter or a double click to
  finish: a diamond with a leg to each. The hint bar counts the ends; Backspace drops the last one and
  Escape the drawing.
- OD-20: a selected link's end, or a leg's, drags onto another object and follows on every diagram.
  Delete on a line takes the link with an offer to undo; the diamond has Reconnect end, Remove from
  this diagram and Delete from the model. An object taken off a diagram takes its links' lines, and
  dragged back from Models brings them again.
- OD-21: agents draw links with `diagram_connect`, `diagram_place` and `diagram_connect_all`; a drawn
  link is saved and back after close and reopen with its route and its moved roles.
- OD-22: a link's Properties (AR-966): `Link of frames · in package Snapshots · model`, an Association
  row that selects the association, and under *Ends · n* a field for each end with its object, picked
  from a list of the objects that the end takes. A pick moves the end and its line on every diagram in
  one undo step. The line, the diamond and each of its legs show the same panel.
- OD-23: what an object or a link has provably wrong against its classes is badged on its card or line,
  and listed under Problems of its diagram and its package (AR-939). Retyping or narrowing an attribute
  that objects set goes through. What cannot be checked, a missing value and too few values show nothing.
- OD-24: the class model strands no object (AR-940). Removing a class, an association or an end that
  objects or links are instances of, or a generalization through which alone an object inherits a
  value it sets, is refused naming them: an object by its name or header, a link by its text. Moving
  an end with links under it is refused alike. A refusal adds no undo step and no change.
- OD-25: an object's own value (AR-926), UML 2.5.1's `streetName : String = "S. Crown Street"`
  (Figure 9.28): set with `uml.object.set`'s `specification` or the Value field in its Properties,
  read in the form of its first classifier that reads it and refused, typed, when none does. The card
  writes it after its header, `= "S. Crown Street"`, small and in the secondary ink and not
  underlined; a narrow card cuts the name before the value. A card placed after the value is set fits
  both. One undo step; saved; a comparison names it. A value of none of its classifiers, which only a
  file holds, is a finding, `object.value.type`, and badged as OD-23's are.
- OD-26: a link object (AR-946): the Link tool between two objects an association class joins draws its
  line and its card above it, *LINK OBJECT* over `: Job`, tied to the line by a dashed line, in one undo
  step. Its Properties are an object's, each end one object picked from a list, labelled by its role or
  else its type, numbered where two read alike: a value set on an attribute shows on its card, whole, the card
  widening for it as it grows taller, in the value's undo step, and an end set
  on another object moves its line; an end cleared keeps its line where it is, badged, until it is set
  again, as if set directly from the object at the line's card: onto the new object's card, or gone where
  the diagram has none. Its card follows its own rows: placed as wide and tall as they ask, narrower and shorter once
  its line is drawn, wider and taller once it goes, and for any rename, type shown or value that changes a row; one made larger by hand
  keeps the room it was given beyond its rows both ways. Removing an
  object at its end takes it and every link at it. Models lists it once, as an object; dragged from there onto a
  diagram that shows its ends, it brings its line and a card no taller than its own rows, an end's card
  nested in a package's card too, and the search brings its line to the centre where no card shows it. Saved and reopened, its card,
  tie and values are back; a comparison lists it as one link, its values in it. Agents make it with
  `uml_link_add` and give it values with `uml_slot_set`.
- OD-27: a slot drawn as a path (AR-951, UML 2.5.1 Figure 9.32): *Show as path on this diagram* in
  the object's Slots draws a value that names an object the diagram shows as a solid line to that
  object's card, an open arrow and the attribute's name there, nothing at its middle, and the card
  stops listing it. One undo step, no model change: undone, the row is back. A link between the same
  two objects writes its name, `: frames`, while the path is drawn, though no end of it is adorned,
  cut to stay clear of the two cards where they stand close. Selected, the path's Properties say
  *Slot size of : Window*; Delete takes every selected path off in one step and keeps the values,
  and what else is selected stays so for the next Delete, else nothing is, so Delete held or pressed
  again, with Shift or without, takes no card off and opens no dialog; a value not drawn takes no
  Delete from a link selected beside it and never goes itself. A value set to another object on the
  diagram keeps its path's edge, labels and style; a value kept keeps its paths, one taken off
  staying off, and keeps its path, bends and labels when given in another order or when the value
  before it is removed. Taking the path off grows the object's card on that diagram to show the row
  again, as does removing the package whose card holds the named object's while the object itself is
  in another package; a card of the object shortened by hand on another diagram keeps its height. A
  link object's card, sized by its own rows, narrows and shortens as a path takes a row off it and
  follows its rows back once the path goes, by `uml.slot.show-path`, Delete or its target's card
  taken off. A link object drawn without its card, no end adorned, writes `: Frame` on its line
  while the path joins its objects, and nothing once its card is placed on the diagram. Two
  attributes of one name from two classes, both drawn as paths, say `Framed::size` and `Sized::size`
  at their arrows, as the card's rows, the paths' Properties and the toast of Delete do; with one
  drawn, the row left keeps its name, `^Sized::size`. An attribute that is not unique holding medium
  twice, both drawn: the first value's remove in Slots keeps the second's line where it was, with
  its bend. Taking one of two paths off reads in Compare by its own value, `panes = small`, and
  leaves the attribute's check in Slots with a dash; a click draws the other again and keeps the
  first's line. A path taken off, its value still selected, says *Slot · model*, never *this
  diagram*. Of two paths of panes, unticking *Show as path on this diagram* in one path's Properties
  takes that path alone off, the other kept with its bend; ticked again with that value selected, it
  draws that value alone. A path edge a merge left at another card is not drawn, a click where it
  runs selects nothing, Appearance offers no look for it, the card lists the row again, drawn high
  enough for it, and `uml.slot.list` names no path, until `uml.slot.set`, `uml.slot.show-path` or
  *Show as path on this diagram* on the slot runs it to the card its value names, or takes it away
  where that card is off the diagram; of two edges of one value the one drawn is left, with the
  other's note links. Saved and reopened, the path is back; a comparison lists it as the diagram's
  change alone, *size = medium*. Agents switch it with `uml_slot_show_path`, and `diagram_get` gives
  the path as an edge of the value, `texts` `[null, "size"]`, and the link's `title` `: frames`.
- OD-28: a data type's value, given field by field (AR-949). The card writes `home = (street = "…",
  city = "…")`; Properties list a line for each field under the attribute's line, stood in, and
  `Add value` makes one. Edits keep every id; what takes the value, its slot or its object away takes
  its fields along; a refusal and a finding name the holder's path, `don.home.street`.
- OD-29: Arrange diagram on an object diagram lays its cards out in a grid, each object near the
  objects it links to, no card over another, no taller than three times its width; a class diagram
  showing the same objects stays in layers (AR-959). One undo step, back whole after close and
  reopen. Whole diagram then shows every card, below 10 % when needed, down to 1 %; a diagram too
  large even there shows the card nearest its middle and the canvas says *This diagram is too large to show whole
  even at 1 %, so what is nearest its middle is shown.* While Whole diagram's zoom is below 10 %, zooming out from
  any zoom steps down to it, no further, never stopping at 10 %; reaching it is the package's least
  zoom, where zooming out leaves the package.
- OD-30: the golden run (AR-960). An agent builds UML 2.5.1's Figures 9.28 to 9.32, each in one undo
  step, and each says what the specification prints. They undo, redo and reopen whole, and two
  versions compare.

## How to get to it (user POV)

- A new object: the Object tool. On an object diagram it is after Pan; on a class diagram in the
  menu of the classifier tool's chevron; on a package diagram in More tools; on each in the Model
  menu. Models makes objects without a card (SD-9 of
  [structure-diagrams.md](structure-diagrams.md)).
- An existing object: drag its row from Models onto the canvas. Agents use `diagram_place`.
- A placed card: double click its header to rename, Delete, Shift+Delete, its corners to resize.
- A link: the Link tool. On an object diagram it is after Object; on a class diagram the last row of
  the Relationship tool's chevron menu; on a package diagram in More tools; on each in the Model menu.
  Or drag the Connect handle of a selected object's card onto another object.
- A link's Properties: click its line, its diamond or a leg, or its row in Models.
- A link object: the Link tool between objects of an association class's ends; its Properties by a
  click on its card or its line, or its row in Models.
- A slot as a path: select the object, then *Show as path on this diagram* on the attribute's line
  under Slots; the path's Properties by a click on the path.
- Arrange: **Arrange diagram**, the last tool on the toolbar (`workspace.tools.arrange`); agents use
  `diagram_arrange`. Whole diagram: the minimap's footer (`workspace.minimap.fit`) or View ▸ Whole
  diagram.

## Driving it with verify-archforge

Preconditions: a run with a project open (README, baseline). Build the model first, and keep the ids
each call answers:

- `$V exec uml.package.add '{"name":"Snapshots"}'` as `P`; `uml.class.add` in it for Person as `C`,
  Employee as `E` and Party as `Y`, and `$V exec uml.class.set "{\"class\":\"$Y\",\"abstract\":true}"`.
- `$V exec diagram.add "{\"kind\":\"uml.structure\",\"element\":\"$P\",\"name\":\"Family\",\"type\":\"object\"}"` as
  `D`. Open it by a double click on its row in the Diagrams explorer.
- `$V exec uml.object.add "{\"package\":\"$P\",\"name\":\"don\",\"classifiers\":[\"$C\"]}"` as `DON`.

Then:

- Place (OD-1): `$V exec diagram.place "{\"diagram\":\"$D\",\"element\":\"$DON\",\"x\":80,\"y\":120}"`.
  `$V exec diagram.get "{\"diagram\":\"$D\"}"` lists one node with `"element"` don's id, `"title":
  "don : Person"` and a `height` of 66; `$V shot object-placed` shows the card, *OBJECT* over the
  whole underlined header, not cut, and no line under the header.
- Undo and redo (OD-1): `$V app engine.undo '{}'`: `diagram.get` lists no node and
  `uml.object.list` still lists don. `$V app engine.redo '{}'`: the same node id, place and size.
- The forms (OD-2): add and place `""` of Person, `jim` of Person and Employee, `acme` of Party,
  `""` of none and `rex` of none. `$V shot object-forms` in Light and, after the theme switch
  (`strip.theme`), in Dark: *Party* alone is slanted, the underline runs unbroken under each
  header. Compare with the offscreen screens `workspace-object-cards`, `-afar`, `-small`, `-large`
  and `-selected` (`cargo xtask shot --screen workspace-object-cards`).
- Narrow (OD-2): `$V exec uml.object.add` for `theCustomerAccountOfTheYear` of Person and Employee,
  placed with `"width": 330`: the card reads `theCusto… : Person, Employee`, and `diagram.get` gives
  the whole title. Zoom out below 50 %: each card shows its header alone, in two inks and
  underlined.
- Save and reopen (OD-3): save, close and reopen ([save-and-reopen.md](save-and-reopen.md));
  `diagram.get` answers the same nodes, and the window shows the same cards.
- Rename (OD-4): double click the header on don's card: the field holds `don`, not the header. Type `donald` and
  Enter: the card reads `donald : Person`, cut if it no longer fits, and `document.inspect` gives
  `"undo": "Rename object"`. Clear the name the same way: `: Person`.
- Delete (OD-4): with the card selected, Delete: `diagram.get` lists one node fewer and
  `uml.object.list` as many objects. Undo it. Shift+Delete: the dialog asks, and its Delete takes
  the object and its card.
- Search (OD-5): with `D` open and don's card panned out of view, click `workspace.header.search`,
  type `don` and click `workspace.header.search.result.0`: don's card is selected and in view.
- Compared (OD-6): save, place one more object and look at Versions, Working changes: *Family* lists
  the placed card by the object's header, as a layout change.
- Agents (OD-7): `$V exec diagram.place` with the id of a link of two objects (`uml.link.add`) is
  refused, saying the element is outside what this diagram shows, and with don's id on a profile's diagram
  (`uml.profile.diagram`) likewise; `diagram.get` of each is unchanged. Through `$V mcp`,
  `diagram_place` and `diagram_get` answer alike.
- The tool (OD-8), with `D` open, an object diagram: click `workspace.tools.object`, then empty
  canvas. `document.inspect` gives `"undo": "Add object"`; `diagram.get` of `D` lists one node more,
  `"title": ":"`, `"width": 180`; `uml.object.list` on `P` lists one object more. Type `ann` and
  Enter, then add Person with `workspace.properties.object.classifiers.add`: `$V shot object-tool`
  shows `ann : Person` whole at 100 %. `$V app engine.undo '{}'` three times, for the class, the name
  and the placing: the object and its card are gone.
- A class diagram (OD-9): add one with `"type":"class"` as `K` and open it. `ui.inspect` lists no
  `workspace.tools.object` and no `.more-tools`. Click `workspace.tools.classifier-kinds`:
  `workspace.classifier.object` is last. Click it: `$V shot object-armed` shows the object's icon in
  the accent on the classifier button. Click empty canvas: `diagram.get` of `K` lists the object,
  and the button shows Class again.
- A package diagram (OD-9): the same with `"type":"package"`, `workspace.tools.more-tools`, then
  `workspace.tools.more-tools.model.object`.
- The drag (OD-10): open Models (`workspace.explorers.models`) and `P`'s row, with `K` open. Drag
  don's row to empty canvas with `app_drag`: `document.inspect` gives `"undo": "Place object"` and
  `diagram.get` of `K` lists don, as that of `D` does. Drag it again: the canvas says *Already on
  this diagram* and `diagram.get` is unchanged. Delete the card on `K`: `D` still shows don, and
  `uml.object.list` still lists don. Add a package `Archive` and drag don's row onto its row:
  `"undo": "Move object"`.
- Values (OD-11): give Person `name` of String and `age` of Integer (`uml.attribute.add`), make
  Employee specialize Person (`uml.generalization.add`), and place `sue` of Employee. After
  `$V exec uml.slot.set "{\"object\":\"$DON\",\"feature\":\"name\",\"values\":[\"Don\"]}"` don's node has
  `"rows": ["name = \"Don\""]`, a greater `height` and the same `width`, and `$V shot object-values`
  shows the row under a line below the header. The same on `sue` reads `^name = "Don"`. Set a value
  longer than the card: the row is cut at its end, the name still readable; on a card made narrower
  (`diagram.resize`) the name is shortened in its middle and the value's start stays. `$V app engine.undo '{}'` and
  `engine.redo` take the row and the height away and back.
- Types (OD-12): `$V exec uml.slot.show-type
  "{\"diagram\":\"$D\",\"object\":\"$DON\",\"feature\":\"age\",\"show\":true}"` once `age` is set: its row reads
  `age : Integer = 42` and `name`'s is as it was. `uml.slot.list` with `"diagram"` gives `type_shown`
  true for `age` alone. Place don on a second diagram: there the row has no type. Refused, changing
  nothing: a diagram that does not show don, and an attribute don has no value for. After a save, Versions,
  Working changes lists a further `show-type` as *Family: type of don.name shown*, with nothing
  under Model elements. Save, close and reopen: the rows are the same.
- An object as a value (OD-13): add a class Dog with `owner` typed by Person and `walkers` typed by
  Person with `"multiplicity": "*"`, place `rex` of Dog, and add `jim` and an object without a name,
  both of Person. `$V exec uml.slot.set
  "{\"object\":\"$REX\",\"feature\":\"owner\",\"values\":[\"jim\"]}"` answers `values`
  `[{"id": <jim>, "name": "jim"}]` and rex's card reads `owner = jim`; by the id of the object without
  a name it reads `owner = : Person`. Set `owner` to `jim` again and `walkers` to `["jim", "don"]`.
  `uml.object.rename` jim to `james`: the card and rex's rows in Models say the new name, and
  Models filtered by `owner = james` shows the row. Refused, changing nothing: `["nobody"]`,
  `["rex"]`, Person's id, and `["james", <james's id>]` for `walkers`. `uml.object.set` of james to Dog is refused, naming
  rex.owner. Delete james from Models: the dialog says *2 values go with it: rex.owner,
  rex.walkers.*, the card keeps `walkers = don` alone, and one undo brings all of it back. After a
  save, Versions, Working changes names a value changed by its object, and the
  change opened says *What it shows changed from james to ann.* above the two cards.
- Editor (OD-14): select don's card and open Properties (`workspace.rail.properties`). The controls are
  `workspace.properties.slot.<attribute id>.` and `value.0`, `null`, `clear`, `add`, `type`; the ids
  are those `uml.slot.list` gives. Click age's field, type `43`, Enter: `diagram.get` gives `age : Integer = 43`,
  `document.inspect` names one undo step, undo gives 42 back and redo 43. Type `old`: the field keeps
  it, ringed, with the reason, and `uml.slot.list` still says 43; Escape gives it up. **null** on
  `name`: the row reads `name = null`; again: the row goes. Give an attribute `tags` of String `[0..*]`
  the value `good with children, cats`, then one more with *Add value*: `uml.slot.list` gives two values, the first
  with its comma. Clear `tags`: no row. *Show type* on age, off and on: the row loses and regains
  `: Integer`. Save, close, reopen: the lines and rows are the same, and Versions lists each value changed.
- Compare OD-14 with `workspace-slot-editor`, `-typing`, `-replace` and `-narrow`.
- Pick an object (OD-15): with the model of OD-13 before james is renamed, add `""` of Person once
  more and a class Vet without an object, give Dog `vet` typed by Vet, clear rex's `owner` and
  `walkers`, and select rex. Click `workspace.properties.slot.<owner's id>.value.0`: the list reads
  *Type to filter*, *not shown*, then each Person and Employee by its header, the two without a name
  with *Snapshots, 1 of 2* and *2 of 2*, and no id. Type `jim` and press Enter: `uml.slot.list` gives
  jim's id, the card reads `owner = jim`, `document.inspect` names one undo step, and undo clears it.
  Open it and press Escape: nothing changed. Press the row `….value.0.<id>` of the second without a
  name: `uml.slot.list` gives that id. Pick it again: no step. *not shown*, `….value.0.not-shown`,
  takes the row off the card. On `walkers` pick don, then jim after *Add value*: the second list has
  no don, and `uml.slot.list` gives both in that order. Change the first to the one without a name:
  jim stays second. Remove it: jim is left. On `vet` the list says *No object is an instance of Vet
  yet.* and has no row. Open `owner`'s list, then click another object on the diagram: the list is
  gone, and neither object changed. Open it again and give `owner` another object with `$V exec
  uml.slot.set`: the list closes, the panel says *This changed while you were choosing, so nothing was
  written. Choose again.*, whole and under no control, and the value is the one just given.
- Not kept (OD-16): save, type `old` for age, Enter. `document.inspect` gives `"unsaved": true` and the
  status bar *Unsaved changes*. Click `workspace.header.project.0.close`: the question shows
  (`close-ask.save`, `.cancel`, `.discard`). Save keeps the tab, the status bar saying that a value
  typed in Properties is not kept yet. After Cancel, press into the field and Escape: `"unsaved":
  false`, and the tab closes without a question. The same holds for a stereotype's value on a class
  (`workspace.properties.stereotypes.applied.<stereotype>.value.<property>`) and for an association
  end (`workspace.properties.end.0.role`, `.multiplicity`); press the line on the diagram to select
  the association.
- A link (OD-17). With `D` open and empty but for don and jim of Person, on
  one level and 300 apart: `$V exec uml.association.add "{\"from\":\"$C\",\"to\":\"$C\"}"` as `A`, its
  ends named father and son (`uml.association.set-end` with `end` 0 and 1 and `role`). Click
  `workspace.tools.object-link`, then `app_drag` from don's card to jim's. `uml.link.list` gives one
  link with don at `father` and jim at `son`, `document.inspect` gives `"undo": "Add link"`, and
  `$V shot link-figure` shows Figure 9.30 of UML 2.5.1: both roles under the line, no name. Undo takes
  the link and its line; drag from jim to don, and jim is the father. Undo it, add a second association
  *mentoring* from Person to Person and drag again: `workspace.canvas.link.association.0` and `.1` list
  *father/son* and *mentoring*, each with its objects. Escape adds nothing; again, and click `.1`: the
  link is of mentoring. From don to rex of Dog, which no association joins: the canvas says *No
  association joins don : Person and rex : Dog. Draw one between their classes first.*, and
  `uml.link.list` is unchanged.
- Its look (OD-18). An association *frames* from Window to Area, its second
  end `outline` and navigable, and a link from `""` of Window to `medium` of Area: an open arrow and
  *outline* at medium, `: frames` underlined over the line's middle. Name the first end too: the name
  goes. Clear it: the name is back, and `diagram.get` lists no label of it.
- Three objects (OD-19). `uml.association.add-nary` with three classes, an
  object of each on `D`. The Link tool, then a click on each: the hint bar reads *Link · 1 end*, *2 ends*,
  *3 ends*. Backspace: *2 ends*. Click the third again and press Enter: `diagram.get` lists one node
  more, of the link, and three edges, each of one of its slots. Again with Escape instead of Enter:
  nothing added.
- Changed and removed (OD-20). Select the link of don and jim by a press on
  its line and drag `workspace.canvas.line-end.target` onto a third Person: `uml.link.list` names them
  as the son, and a second diagram with both shows the line moved. Drag it onto rex: refused with the
  reason. Click the diamond, then drag `workspace.canvas.leg-end.1` onto another object. An agent's change during
  either drag makes the drop say *The model has changed since it was read …* and write nothing; a window
  test covers it, as a background drag has no moment for one. Right click
  the diamond: `workspace.canvas.menu.reconnect-end`, `.remove` and `.delete`, and no `.add-end`. Delete
  don's card: its lines go and `uml.link.list` is unchanged. Drag don from Models again: the lines are
  back, in one step.
- Agents and saving (OD-21). `diagram.connect` with a link's id between the
  wrong cards is refused; between the right ones it draws the line. Bend the line and drag *son* off its
  place, save, close and reopen: both are where they were.
- Properties (OD-22). With the link of don and jim, father and son, on `D`, a
  third Person `tom`, an `amy` of Employee, which specializes Person, and rex of Dog: press on the
  line. The kind line reads `Link · in package Shop · model`, the row
  `workspace.properties.link.association` *father/son*. `uml.relationship.rename` with the name
  *parenthood*: the kind line reads `Link of parenthood · in package Shop · model`, the row *parenthood*.
  Click `workspace.properties.link.end.1`: the list has don, jim ticked, tom and amy, and no rex. Type
  `tom`, Enter: `uml.link.list` gives tom as the son, the line goes to tom's card, `document.inspect`
  gives `"undo": "Reconnect link"`, and Working changes lists one model row, the link, **C**. Undo: jim,
  and the line is back. Open the list again and pick jim: nothing to undo is added. Open it and run
  `$V exec uml.link.reconnect "{\"link\":\"$L\",\"end\":1,\"object\":\"<amy>\"}"`: the list closes, the
  panel says *This changed while you were choosing, so nothing was written. Choose again.*, and the son
  is amy. Click the Association row: the association is selected. On the link of three of OD-19, click
  the diamond, then each leg: every time *Ends · 3*. Save, close and reopen: the panel reads the same.
  View an earlier version: the fields read and open nothing.
- What no longer fits (OD-23). With don of Person and his card on `D`, add
  `age` of Integer and `tags` of String `0..*` to Person, set don's `age` to `["42"]` and leave `tags`
  out: `$V exec uml.object.findings '{}'` gives `"total": 0` and no card has a badge. Then
  `$V exec uml.attribute.set "{\"attribute\":\"<age>\",\"type\":\"Boolean\"}"`: it goes through, and
  `uml.object.findings` gives one finding, `object.slot.type`, `violation`, don first. don's card has the
  badge `workspace.canvas.problem.<card>`. Point at it: *… › don sets … › Person › age to 42, which is no
  Boolean*. Select the package in Models: its Properties say *Problems · 1* and the same; click
  that row, and don is selected. Undo: the badge and the list go. Set `tags` to `["a","b"]` and
  `uml.attribute.set` its `multiplicity` to `0..1`: *… sets more values of … than its multiplicity 0..1
  allows*. A link: with father and son between Persons, set the son's end to `0..1`
  (`uml.association.set-end`) and link don to two sons: don's card is badged, *More links join … don to …
  son than its multiplicity 0..1 allows*, and the links' lines are not. Not reported: an attribute typed
  by a data type with any text in it: `uml.object.findings` gives it as `unresolved`,
  its upper bound too when the attribute has one, and no badge shows.
  With German chosen in Settings the problem reads in German. Save, close and reopen: the same badges.
  Compare with the offscreen screen `workspace-slot-editor`: rex's card is badged for `chip`, which no
  class of his has, and not for `risk`, an expression.
- A value (OD-25). Give Person `age` of Integer so the built-in types are in the model, find
  String's and Integer's ids with `$V exec uml.type.list '{}'`, and add `streetName` of String as `S`
  and `n` of Integer as `N`. `$V exec uml.object.set "{\"object\":\"$S\",\"specification\":\"S. Crown Street\"}"`
  answers `"specification": "S. Crown Street"`, as `uml.object.list` does; place `S` on `D` without a
  width: `diagram.get` gives `"title": "streetName : String = \"S. Crown Street\""` and a `width` of
  about 420, and `$V shot object-value` shows the value after the underlined header, smaller and
  muted. `$V app engine.undo '{}'` twice takes the card and the value; redo brings both. `abc` for
  `N` is refused, saying *"abc" is no value of any of the object's classifiers, Integer*, and changes
  nothing; `42` is kept, and `""` clears it. Select `N` and open Properties: type `three` in
  `workspace.properties.object.value` and Enter: the field keeps it with
  `workspace.properties.object.value.refusal` under it; `7` and Enter writes it. Reclassify `N` to
  String with `uml.object.set`: `7` is kept, now a String. `$V exec uml.object.findings '{}'` lists no
  `object.value.type` all along, as no command makes one; window tests cover its badge. Save, close and reopen: the value and the
  card are back. Change the value and save again: Versions, comparing the two versions, lists the
  object changed and reads the value's text, the old and the new. Through `$V mcp`,
  `uml_object_set` with `specification` answers alike, and `uml_object_list` gives it back.
- Compare OD-25 with the offscreen screens `workspace-object-value`, which is Figure 9.28 of UML 2.5.1,
  `workspace-object-values` and `workspace-object-value-refused`.
- Link object (OD-26). An association class: `$V exec uml.class.add` Company in `P` as `CO`,
  `$V exec uml.association-class.add "{\"from\":\"$C\",\"to\":\"$CO\",\"name\":\"Job\"}"` as `J`, its
  ends `employee` and `employer` by `uml.association.set-end`, and `uml.attribute.add` salary : Integer
  on `J`; don and `acme` of Company on `D`. The Link tool from don to acme: `diagram.get` lists one node
  and one edge more, both of the link object, `document.inspect` gives `"undo": "Add link"`, and
  `$V shot link-object` shows the card *LINK OBJECT* `: Job` above the line, tied to its middle. Undo:
  both go in one step; redo. `$V exec uml.slot.set "{\"object\":\"<link>\",\"feature\":\"salary\",\"values\":[\"52000\"]}"`:
  the card says `salary = 52000` whole, and `diagram.get` gives its node a `width` wider than the 120 it
  was placed at; one `engine.undo` takes the value and the width, redo gives both back. `diagram.disconnect`
  its line: `diagram.get` gives the card the rows `employee = don`, `employer = acme` and `salary = 52000`
  and a greater `width` and `height`; `engine.undo`: both as they were. Select it: *employee* and
  *employer* each pick one object, with no *Add value*. `$V exec uml.slot.clear` its `employee`: the
  line stays where it was and gets a badge; `uml.slot.set` it to don: the badge goes and the line is
  where it was. Save, close and reopen: card, tie and row are back. Working changes
  lists one model row for the link object, named `don —employee/employer— acme`. Through the MCP
  bridge, `uml_link_add` with `J` and two objects answers its id and slots, and `uml_slot_set` gives it
  a salary. `diagram.unplace` its card, which takes its line too, then drag its row from Models onto
  empty canvas with `app_drag`: `document.inspect` gives `"undo": "Place object"`, `diagram.get` lists
  its line again and its card at a `height` of 106, its one row `salary = 52000` and no end's. `$V exec
  uml.object.rename` it `gig`, `diagram.unplace` the card again, `diagram.connect` its line alone
  between don's and acme's cards, pan the line out of view, search `gig` and click
  `workspace.header.search.result.0`: the line is at the canvas's centre and the link object selected.
  Place its card on a second object diagram and search `gig` again from `D`: `D` stays open, its
  line at the centre. Unplace its card on the second diagram, and on `D` don's card, which takes its
  line, then search `gig`: acme's card is at the centre, as the first end a diagram shows. Place don on
  `D` again, a package card on `D`, take acme's card off and place acme nested in the package card
  (`diagram.place` with `parent`), and drag the link object's row from Models: its line joins don's
  card to acme's nested one. Drag acme's row from Models onto `D`:
  the canvas says *Already on this diagram*. Compare with the offscreen screen `workspace-link-object`.
- Slot as a path (OD-27). The model of Figure 9.32: `$V exec uml.class.add` Window as `W` and Area
  as `A` in `P`, `$V exec uml.attribute.add "{\"class\":\"$W\",\"name\":\"size\",\"type\":\"$A\"}"`,
  `$V exec uml.association.add "{\"from\":\"$W\",\"to\":\"$A\",\"name\":\"frames\"}"` as `F`, the
  objects `""` of Window as `WIN` and `medium` of Area as `MED`, both placed on `D`, and `$V exec
  uml.slot.set "{\"object\":\"$WIN\",\"feature\":\"size\",\"values\":[\"$MED\"]}"`; then
  `uml.link.add` of `F` between them and `diagram.connect` of the link from `WIN`'s card to `MED`'s.
  `diagram.get`: the link's edge has `"title": null`. Select `: Window`, then tick *Show as path on
  this diagram* on size's line (`workspace.properties.slot.<size>.path`): the card loses `size =
  medium`, a second line runs to medium with an arrow and *size* at medium, `diagram.get` lists an
  edge whose `element` is the value's id with `"texts": [null, "size"]`, the link's edge has
  `"title": ": frames"`, and `document.inspect` gives `"undo": "Show slot as path"`. `$V shot
  slot-path`. Undo: the path and the name go, the row is back, in one step; redo. Click the path:
  Properties say *Slot size of : Window* over *Slot as a path · to medium : Area · this diagram*,
  with the rows Object and Value and the ticked check. Press Delete: the path goes, the toast says
  the value stays, `uml.slot.list` still gives `size` `[{id, "medium", value}]`, and the card lists
  the row again; undo. Save, close and reopen: the path is back. Working changes lists one diagram
  row, *size = medium*, and no model row. Through the MCP bridge, `uml_slot_show_path` with `"show":
  false` lists the row again, and with `"show": true` answers the path's id in `paths`;
  `diagram_disconnect` on it keeps the value. Move the path's *size* label, place `small` of Area on
  `D` and pick small for size in the slot editor: the same edge (`diagram.get`) runs to small with
  its label where it was. With a second Window object whose size is drawn too, select both paths
  (`$V app view.select` with both values' ids) and press Delete: both go in one step, and one undo
  brings both back. Give Window `panes : Area [*]`, set it to medium and small, both placed, tick
  its check, then `diagram.disconnect` the path to small: the check shows a dash (`ui.inspect`:
  toggled mixed), and a click draws the path to small again in one step, the path to medium keeping
  its id. Select the path of size, then take it off with `uml.slot.show-path` `"show": false`:
  Properties say *Slot · model* under *Slot size of : Window*. Compare with the offscreen screens
  `workspace-slot-path`, `-properties`, `-check` and `-mixed`. Delete held: with the path alone
  selected, hold Delete for a second, then the same with ⇧Delete: the path goes in one undo step,
  the Window object's card stays and no dialog opens; undo each time. Delete beside other things:
  select the path and the link (`$V app view.select` with both ids) and press Delete twice: first
  the path goes and the link stays selected, then the link goes. With the path off again, select its
  value and a link and press Delete once: the link goes, `uml.slot.list` still gives the value. The
  value's id for `uml.slot.show-path` is `values[0].value` in `uml.slot.list`.
- Data values (OD-28). With don of Person and his card on `D`, add the data type
  `$V exec uml.data-type.add "{\"package\":\"$P\",\"name\":\"Address\"}"` as `A`, its attributes
  `street` and `city` of String and `zip` of Integer `0..1` (`uml.attribute.add` with `"class":"$A"`),
  and to Person `home` of `A` `0..1` and `homes` of `A` `0..*`. Select don: under *Slots* the line
  *home : Address* has *Add value*. Click it: one undo step, and under the line, behind a rule, a line
  each for *street*, *city* and *zip*, each with its own null and Clear. Type `Crown Street 14` into
  street and press Enter, then `Springfield` into city: don's card reads `home = (street = "Crown Street
  14", city = "Springfield")`, and `$V exec uml.slot.list "{\"object\":\"$DON\"}"` gives home's value
  as `{id, fields}`. Keep that id as `H`. Type `abc` into zip and press Enter: refused in the field, the reason
  naming `don.home.zip`. Change the street: `H` and each field's slot keep their ids
  (`uml.slot.list` again). Undo and redo each step: the card and the panel follow. Through the MCP
  bridge, `uml_slot_set` on don with `home` and `[{"fields":{"street":"x","town":"y"}}]` is refused,
  naming `town` and the fields there are; with `"object":"$H"`, `feature` `street` and `["Elm"]` it sets
  the street alone, and `uml_slot_set` on `$H` with `zip` `["abc"]` names `don.home.zip`. Give homes two
  values with *Add value* twice, a street in each: each sits under *Value 1* and *Value 2* with its own
  remove button; remove *Value 1*: the second keeps its id. `$V exec element.remove
  "{\"ids\":[\"<street attribute>\"]}"` is refused, *home.street is set on the object don; clear it
  first*. Clear home: `uml.slot.list` on `$H` says no element has that id, and the version comparison
  lists one change, don's slot home. Retype street to Integer with `uml.attribute.set`:
  `uml.object.findings` gives `object.slot.type` with `path_names` ending `don`, `home`, `street`, and
  don's card is badged. Save, close and reopen: the card, the panel and the ids read the same. With a primitive
  type of the model's own, `Sku`, as the type of `code` on Person, the line is a text field as before.
- Arrange and Whole diagram (OD-29). Build the render spike's snapshot in `P`: a class Person `C`
  with attributes `name: String`, `age: Integer` and `email: String`, an association `knows` from
  Person to Person as `K`, an object diagram `S`, then 500 objects `p0` … `p499` of Person, each with
  three `uml.slot.set` values and placed with `diagram.place` at `x = (i % 25) * 340`,
  `y = (i / 25) * 220`, width 260, and 1,000 links, `uml.link.add` with `{"association": K, "ends":
  [p_i, p_j]}` for j = i + 1 and i + 25, round the end; then `diagram.connect-all` on `S`. Give both
  ends of `K` the multiplicity `*`, or a problem's badge covers every card. Put the 3,500 steps in
  `$V batch` files of at most 256 steps, a batch's limit, with the ids that earlier ones gave. Open `S` and click
  `workspace.tools.arrange`. `diagram.get` on `S`: 500 nodes whose extent is no taller than three
  times its width, and none over another; today's layers made one column 260 wide and 132,886 tall.
  Every card is on the canvas, the minimap's footer reads 10 % or less, and no notice shows. (At 1280
  points the minimap has room only with a side panel closed.)
  `document.inspect` gives `"undo": "Arrange diagram"`; `engine.undo` once: every card back at its
  place. Redo, save, close and reopen: the cards where arrange put them. Working changes lists layout
  changes only, no model row. Whole diagram again, note the percentage, press `workspace.zoom.in`
  twice and `workspace.zoom.out` once: no notice; once more: the noted percentage again, and the
  package's way out answers as at its least zoom; once more: the percentage stays. Size the window
  so Whole diagram reads between 8 and 10 % (about 1440 by 900 points), press Whole diagram, then
  `workspace.zoom.in` once, which passes 10 %, and `workspace.zoom.out` once: the noted
  percentage again, not 10 %. Make a class diagram of `P`, drag the same objects onto it, or
  `diagram.place` them, `diagram.connect-all`, and arrange it: one column, as before. Through the MCP bridge,
  `diagram_arrange` on `S` gives `{"arranged": 500}` and the window shows what the toolbar did. For
  the notice, place two notes 400,000 apart on a diagram (`diagram.note` at `x: 0` and
  `x: 400000`) and press `workspace.minimap.fit`: 1 %, one of the two notes in the middle, and the
  notice in amber at the top left of the canvas (`workspace.canvas.notice`).
- Compare OD-17 to OD-19 with the offscreen screens `workspace-link-figure`, `-adorned`, `-nary`,
  `-choosing` and `-drawing`, and OD-22 with `workspace-link-properties`, `-nary-properties` and `-end`.
- Compare OD-28 with the offscreen screens `workspace-slot-editor-nested` and
  `workspace-slot-editor-nested-typing`.
- Compare OD-15 with `workspace-object-picker`, `-filtered`, `-several`, `-none`, `-alike` and
  `-narrow`.
- Compare OD-11 and OD-12 with the offscreen screens `workspace-object-slots`, which is Figure 9.29 of UML
  2.5.1, `workspace-object-slots-cut` and `workspace-object-slots-afar`.
- Nothing stranded (OD-24). With don of Person, give Person `age` of Integer, add Employee
  specializing Person as `G` (`uml.generalization.add`), and `jim` of Employee with `age` set to
  `["40"]`. Through `$V mcp`, `element_remove` with Person's id is refused: *Person classifies the
  object don; remove it or change its classifiers first*. `element_remove` with `G` is refused: *age
  is set on the object jim, which would no longer inherit it; clear it first*. After each,
  `document.inspect` gives the same `undo` as before, and after a save Versions, Working changes
  lists nothing new. With father and son between Persons and a link of don and jim,
  `uml.relationship.reconnect` of son onto a class Cat is refused naming the link
  `don —father/son— jim`. Clear jim's `age` (`uml.slot.clear`): `G` goes in one undo step, and undo
  brings it back. Save, close and reopen: the refusals read the same.

### The golden run (OD-30)

UML 2.5.1's Figures 9.28 to 9.32, built through the MCP bridge in a new project of its own. Run the
blocks from the repository root, in this order. The first writes functions that each of the others
starts by reading:

- `tool` calls one agent tool and prints its answer.
- `made` prints the id that a step of a figure's batch made.
- `drawn` prints a figure's whole diagram, as `diagram_get` gives it.
- `texts` prints what is written on it: a list for each card, its `title` then its `rows`, and one
  for each line, its `title` then its two `texts`.

```sh
cat > "$(readlink plan/verify/latest)/evidence/golden.sh" <<'EOF'
V=.claude/skills/verify-archforge/scripts/verify-archforge
E=$(readlink plan/verify/latest)/evidence
FIGURES=(9.28 9.29 9.30 9.31 9.32)
tool() {
  printf '%s\n' \
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"verify","version":"0"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
    "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":$2}}" |
    $V mcp | python3 -I -c 'if True:
      import json, sys
      answer = [json.loads(line) for line in sys.stdin][-1]["result"]
      print(answer["content"][0]["text"])
      sys.exit(1 if answer.get("isError") else 0)'
}
made() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["results"][int(sys.argv[2])]["id"])' "$E/$1-made.json" "$2"; }
drawn() { tool diagram_get "{\"diagram\":\"$(made "$1" 1)\"}" | python3 -I -c 'import json, sys; print(json.dumps(json.load(sys.stdin)["result"]))'; }
texts() {
  drawn "$1" | python3 -I -c 'if True:
    import json, sys
    d = json.load(sys.stdin)
    said = [[n["title"], *n["rows"]] for n in d["nodes"]] + [[e["title"], *e["texts"]] for e in d["edges"]]
    print(sys.argv[1], json.dumps(said))' "$1"
}
EOF
```

One batch for each figure, in a package and on an object diagram of its own. Figure 9.32 is
Figure 9.31 with the row drawn as a path:

```sh
. "$(readlink plan/verify/latest)/evidence/golden.sh"
cat > "$E/9.28.json" <<'EOF'
{"label": "Figure 9.28", "steps": [
 {"command": "uml.package.add", "params": {"name": "Figure 9.28"}},
 {"command": "diagram.add", "params": {"kind": "uml.structure", "type": "object", "element": "$0.id", "name": "Figure 9.28"}},
 {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Address"}},
 {"command": "uml.attribute.add", "params": {"class": "$2.id", "name": "streetName", "type": "String"}},
 {"command": "uml.class.get", "params": {"class": "$2.id"}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "streetName", "classifiers": ["$4.attributes.0.type.id"]}},
 {"command": "uml.object.set", "params": {"object": "$5.id", "specification": "S. Crown Street"}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$5.id", "x": 60, "y": 60}}
]}
EOF
cat > "$E/9.29.json" <<'EOF'
{"label": "Figure 9.29", "steps": [
 {"command": "uml.package.add", "params": {"name": "Figure 9.29"}},
 {"command": "diagram.add", "params": {"kind": "uml.structure", "type": "object", "element": "$0.id", "name": "Figure 9.29"}},
 {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Address"}},
 {"command": "uml.attribute.add", "params": {"class": "$2.id", "name": "streetName", "type": "String"}},
 {"command": "uml.attribute.add", "params": {"class": "$2.id", "name": "streetNumber", "type": "Integer"}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "myAddress", "classifiers": ["$2.id"]}},
 {"command": "uml.slot.set", "params": {"object": "$5.id", "feature": "streetName", "values": ["S. Crown Street"]}},
 {"command": "uml.slot.set", "params": {"object": "$5.id", "feature": "streetNumber", "values": ["381"]}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$5.id", "x": 60, "y": 60, "width": 310}},
 {"command": "uml.slot.show-type", "params": {"diagram": "$1.id", "object": "$5.id", "feature": "streetNumber", "show": true}}
]}
EOF
cat > "$E/9.30.json" <<'EOF'
{"label": "Figure 9.30", "steps": [
 {"command": "uml.package.add", "params": {"name": "Figure 9.30"}},
 {"command": "diagram.add", "params": {"kind": "uml.structure", "type": "object", "element": "$0.id", "name": "Figure 9.30"}},
 {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Person"}},
 {"command": "uml.association.add", "params": {"from": "$2.id", "to": "$2.id"}},
 {"command": "uml.association.set-end", "params": {"association": "$3.id", "end": 0, "role": "father"}},
 {"command": "uml.association.set-end", "params": {"association": "$3.id", "end": 1, "role": "son"}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "Don", "classifiers": ["$2.id"]}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "Josh", "classifiers": ["$2.id"]}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$6.id", "x": 60, "y": 90, "width": 200}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$7.id", "x": 440, "y": 90, "width": 200}},
 {"command": "uml.link.add", "params": {"association": "$3.id", "ends": ["$6.id", "$7.id"]}},
 {"command": "diagram.connect", "params": {"diagram": "$1.id", "element": "$10.id", "source": "$8.id", "target": "$9.id"}}
]}
EOF
cat > "$E/9.31.json" <<'EOF'
{"label": "Figure 9.31", "steps": [
 {"command": "uml.package.add", "params": {"name": "Figure 9.31"}},
 {"command": "diagram.add", "params": {"kind": "uml.structure", "type": "object", "element": "$0.id", "name": "Figure 9.31"}},
 {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Area"}},
 {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Window"}},
 {"command": "uml.attribute.add", "params": {"class": "$3.id", "name": "size", "type": "$2.id"}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "", "classifiers": ["$3.id"]}},
 {"command": "uml.object.add", "params": {"package": "$0.id", "name": "medium", "classifiers": ["$2.id"]}},
 {"command": "uml.slot.set", "params": {"object": "$5.id", "feature": "size", "values": ["$6.id"]}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$5.id", "x": 60, "y": 90, "width": 180}},
 {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$6.id", "x": 440, "y": 90, "width": 180}}
]}
EOF
sed -e 's/Figure 9.31/Figure 9.32/' -e '$d' "$E/9.31.json" > "$E/9.32.json"
cat >> "$E/9.32.json" <<'EOF'
 ,{"command": "uml.slot.show-path", "params": {"diagram": "$1.id", "object": "$5.id", "feature": "size", "show": true}},
 {"command": "diagram.resize", "params": {"node": "$8.id", "width": 180, "height": 66}}
]}
EOF
```

Build each figure, undo it and redo it, and compare the texts. `expected.txt` holds the
specification's own texts as Archforge writes them, with straight quotes, a space on each side of
the colon, and 9.28's value after `=`:

```sh
. "$(readlink plan/verify/latest)/evidence/golden.sh"
cat > "$E/expected.txt" <<'EOF'
9.28 [["streetName : String = \"S. Crown Street\""]]
9.29 [["myAddress : Address", "streetName = \"S. Crown Street\"", "streetNumber : Integer = 381"]]
9.30 [["Don : Person"], ["Josh : Person"], [null, "father", "son"]]
9.31 [[": Window", "size = medium"], ["medium : Area"]]
9.32 [[": Window"], ["medium : Area"], [null, null, "size"]]
EOF
rm -f "$E/built.txt" "$E/redone.txt"
for f in "${FIGURES[@]}"; do
  tool batch "$(tr -d '\n' < "$E/$f.json")" > "$E/$f-made.json" || cat "$E/$f-made.json"
  texts $f >> "$E/built.txt"
  tool undo '{}'
  tool diagram_get "{\"diagram\":\"$(made $f 1)\"}" && echo "FAIL: $f is still there"
  tool redo '{}'
  texts $f >> "$E/redone.txt"
done
diff "$E/expected.txt" "$E/built.txt" && diff "$E/expected.txt" "$E/redone.txt" && echo PASS
```

No line says `FAIL` and the last one is `PASS`. Undo and redo each answer with the figure's label,
such as `Figure 9.28`, so a figure is one step, and between them `diagram_get` is refused, as the
diagram is gone.

Open each *Figure* diagram by a double click on its row in the Diagrams explorer, take
`$V shot golden-9.28` and so on, and set each beside the specification's figure (§9.8.5, printed
page 129). Only the house style may differ: the rounded card, *OBJECT* over the
header, text at the left. No text is cut, and 9.32's line has its open arrow and *size* at medium's
card. The offscreen screens to compare with are `workspace-object-value`, `workspace-object-slots`,
`workspace-link-figure`, `workspace-slot-row-figure` and `workspace-slot-path-figure`.

Keep each whole diagram, then save. `save_project` answers with `"saved":true`:

```sh
. "$(readlink plan/verify/latest)/evidence/golden.sh"
for f in "${FIGURES[@]}"; do drawn $f > "$E/$f-saved.json"; done
tool save_project '{}'
```

Close and reopen the project ([save-and-reopen.md](save-and-reopen.md)), then compare. It prints
`PASS` five times:

```sh
. "$(readlink plan/verify/latest)/evidence/golden.sh"
for f in "${FIGURES[@]}"; do
  drawn $f > "$E/$f-reopened.json"
  [ -s "$E/$f-saved.json" ] && diff "$E/$f-saved.json" "$E/$f-reopened.json" && echo "$f PASS"
done
```

Change one value and save a second version. `texts` gives `streetNumber : Integer = 382`:

```sh
. "$(readlink plan/verify/latest)/evidence/golden.sh"
tool uml_slot_set "{\"object\":\"$(made 9.29 5)\",\"feature\":\"streetNumber\",\"values\":[\"382\"]}"
texts 9.29
tool save_project '{}'
```

Compare the two versions. Open Versions (`workspace.explorers.source-control`), click the older of
the two rows under History (`workspace.versions.row.…`, the newest first), then
`workspace.version-details.compare`. Choose the newer version for After:
`workspace.version-compare.after`, then `workspace.version-compare.list.row.1`. The page says
*1 difference*. Its one row is `382`, marked **C**, and the path under it ends with
`Figure 9.29 / myAddress : Address / streetNumber = 382`. Take `$V shot golden-compared`.

The test in `apps/archforge/src/offscreen/object_figures.rs` compares the same texts in the suite.

## Gotchas

- `app_click` on a field sets its cursor without giving it the keyboard, so Escape does nothing. Press
  into it with `app_drag` from a point to the same point. The panel moves as a line gains or loses its
  type check: run `ui.inspect` again before the next click.
- `app_click` on a value's select opens its list and then reports that the pop-up's options could not be
  read. Take it in a call of its own and go on in the next: letters, the arrows, Enter and Escape
  reach the list with `app_key`.
- `app_click` on the canvas presses the canvas as a whole and selects no card. Use `app_drag` from a
  point to the same point. Two of them are too slow for a double click, and `app_key` refuses
  Shift+Delete.
- A card is sized once, when it is placed: renaming the object, adding a class or giving it a value
  later cuts the header instead of widening the card. The Object tool's card is placed with its header still empty,
  so it is 180 wide, and a longer header is cut on it.
- Text stops shrinking at 50 % zoom. A new card has a quarter of its header's width to spare, so its
  header is whole down to 40 %; further out, or on a card made narrower, it is cut, its name first.
- `diagram.get` gives the whole header in `title`, never the cut one: only a picture shows a cut.
- At the zoom Whole diagram takes on the 500-object snapshot, under 10 % and lower with Models
  and Properties open, a card is some 20 points across: judge OD-29's arrangement from
  `diagram.get` and the minimap, and its neighbours at 50 %, not from the fitted picture. Release
  builds arrange it in well under a second; a debug build of the dev bundle takes longer.
