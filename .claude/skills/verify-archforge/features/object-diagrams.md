# UML object diagrams

A person shows an object, an instance of their classes, on a UML structure diagram: a card headed
by the object's underlined header, such as `don : Person`. Manual:
`docs/manual/05-uml-class-model.md`, "Objects on a diagram".

Last run 2026-12-15 in the window (AR-942): OD-1, OD-3, OD-6, OD-7, OD-2 at 100 % zoom, and Delete
of OD-4. Not run in the window: OD-2 below 50 % zoom, the rename and Shift+Delete of OD-4, and OD-5.
Their window tests cover them.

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
- OD-7: agents: `diagram.get` gives each card's `title`; a link and an object on a profile's
  diagram are refused, each with its reason.

## How to get to it (user POV)

- No tool of the window places an object yet: an agent does, with `diagram_place`, or Chat with
  changes allowed. Objects themselves are made in Models (SD-9 of
  [structure-diagrams.md](structure-diagrams.md)).
- A placed card: double click its header to rename, Delete, Shift+Delete, its corners to resize.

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
- Agents (OD-7): `$V exec diagram.place` with a link's id (`uml.link.add`) is refused, saying the
  element is outside what this diagram shows, and with don's id on a profile's diagram
  (`uml.profile.diagram`) likewise; `diagram.get` of each is unchanged. Through `$V mcp`,
  `diagram_place` and `diagram_get` answer alike.

## Gotchas

- `app_click` on the canvas presses the canvas as a whole and selects no card. Use `app_drag` from a
  point to the same point. Two of them are too slow for a double click, and `app_key` refuses
  Shift+Delete.
- A card is sized once, when it is placed: renaming the object or adding a class later cuts the
  header instead of widening the card.
- Text stops shrinking at 50 % zoom. A new card has a quarter of its header's width to spare, so its
  header is whole down to 40 %; further out, or on a card made narrower, it is cut, its name first.
- `diagram.get` gives the whole header in `title`, never the cut one: only a picture shows a cut.
