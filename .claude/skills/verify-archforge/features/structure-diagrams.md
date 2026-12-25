# UML structure diagrams

A person models packages, classes and the relationships between them, and shows them on a UML
structure diagram: cards placed on the canvas, lines for the relationships, the diagram listed in the
Diagrams explorer and opened in a tab. Manual: `docs/manual/05-uml-class-model.md`.

## Sub-features

- SD-1: add a package and a UML structure diagram of it.
- SD-2: add classes to the package.
- SD-3: add an association between two classes.
- SD-4: place classes on the diagram and show their relationships.
- SD-5: open the diagram from the Diagrams explorer and see the cards and the line.
- SD-6: a structure diagram's type, class, package or object, kept in the Model's tags under the one
  kind `uml.structure`: set when it is added, changed in one undo step, read back, saved, and kept
  when Archforge 0.15 opens and saves the project.
- SD-7: the type in the window (AR-957): New diagram asks a UML structure diagram's type after its
  kind (an ER diagram skips it), the Diagrams explorer says each diagram's type on its row, and
  Properties shows a diagram's type and changes it in one undo step.
- SD-8: one toolbar per type (AR-961): a class diagram's toolbar holds the classifier tool, with
  Object in its menu, Package and Relationship; a package diagram's Package and Relationship; an
  object diagram's Object and the classifier tool. On a package or object diagram More tools
  (three dots and a chevron) opens every tool the bar leaves out, by kind. A tool picked there
  places as from its own button, in one undo step. The Object tool is OD-8 of
  [object-diagrams.md](object-diagrams.md). Agents are not affected: `diagram.place` places any
  structure element on any type.
- SD-9: objects in Models and Properties (AR-969): a package's objects are rows of the package after
  its classifiers and generalization sets, each its header (`don : Person`, `: Person`, `jim :
  Person, Employee`, `:`), opening onto its slots (`name = "Don"`); the filter matches the whole
  row; New ▸ Object adds an anonymous, unclassified object named in place; Properties rename it,
  move it and add or take away its classifiers, each one undo step; Delete removes it with its
  slots, the dialog counting them, and with the values that name it, the dialog listing them. A
  package's links are rows after its objects, each by its ends
  (`don —father/son— jim`), which the filter matches; selected, a link is titled so under `Link ·
  in package … · model`, and it has no name to rename (AR-968). The search in the bar finds an
  object by its header, `Object · <package>` beside it, a class's name listing the class before
  its objects; Enter selects it and shows its row in Models (AR-936). It finds a link by its ends,
  `Link · <package>` beside it, after the objects, and Enter selects the link the same way
  (AR-934). Object cards on a diagram are [object-diagrams.md](object-diagrams.md).

## How to get to it (user POV)

- Diagrams explorer (left rail, first icon) → **+** beside "UML structure diagrams", or the tab
  strip's **+** → New diagram → UML structure diagram → Class, Package or Object diagram.
- A diagram's type: its row in the Diagrams explorer (muted, at the right), and Properties → Type
  with the diagram open and nothing selected.
- The canvas tools at the bottom (classifier tool, relationship tool) on an open diagram; which of
  them show depends on the diagram's type, and More tools (`workspace.tools.more-tools`) opens the
  rest.
- Models explorer → **+** for a package; a package's row → right click → New ▸ Object, or **+**
  with something of the package selected, for an object (SD-9).
- Agents: the `uml_*` and `diagram_*` MCP tools, which run the same commands.

## Driving it with verify-archforge

Preconditions: a run with a project open (README, baseline). Write the batch to the run's evidence
folder so the steps are part of the proof.

- Build the model and the diagram as one undo step (SD-1 to SD-4):
  ```sh
  R=$(readlink plan/verify/latest)
  cat > "$R/evidence/shop-batch.json" <<'EOF'
  {"label": "verify: shop", "steps": [
   {"command": "uml.package.add", "params": {"name": "Shop"}},
   {"command": "diagram.add", "params": {"kind": "uml.structure", "element": "$0.id", "name": "Domain"}},
   {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Order"}},
   {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Customer"}},
   {"command": "uml.association.add", "params": {"from": "$3.id", "to": "$2.id", "name": "places"}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$2.id", "x": 120, "y": 120}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$3.id", "x": 520, "y": 120}},
   {"command": "diagram.connect-all", "params": {"diagram": "$1.id"}}
  ]}
  EOF
  $V batch "$R/evidence/shop-batch.json" > "$R/evidence/01-batch-result.json"
  ```
  Result: `"undo": "verify: shop"` and 8 results; `results[0].id` is the package,
  `results[1].id` the diagram, `results[7]` is `{"added": 1}`.
- Read the classes back (SD-2): `$V exec uml.class.list '{"package":"<package id>"}'` lists
  `Order` and `Customer`.
- Read the diagram back (SD-4): `$V exec diagram.get '{"diagram":"<diagram id>"}'` has 2 nodes at
  (120, 120) and (520, 120) and 1 edge whose `element` is the association.
- Open it in the window (SD-5): `$V where workspace.explorers.diagrams <w>` → `app_click`; in a
  fresh `app_screenshot` double-click the diagram's row under "UML structure diagrams". Then
  `$V app document.inspect` shows the diagram id in `tabs` and `diagram`, and `$V shot
  diagram-open` shows both cards joined by a line.
- Diagram types (SD-6), after the batch, with the package's id as `P`:
  - Add: `$V exec diagram.add "{\"kind\":\"uml.structure\",\"element\":\"$P\",\"name\":\"Shop packages\",\"type\":\"package\"}"`;
    `$V exec diagram.list '{}'` gives it `"type": "package"` and the batch's `Domain` `"type": "class"`.
  - Undo and redo: `$V app engine.undo '{}'` takes the diagram and its tag entry; `engine.redo`
    brings both back.
  - Change: `$V exec diagram.set-type '{"diagram":"<id>","type":"object"}'` is one undo step
    labelled "Set diagram type"; the type it is listed under already changes nothing. Setting
    `class` on `Domain`, which no tag lists, lists it in the class tag in one undo step, and
    Versions shows no type change for it.
  - Refusal: `"type":"sequence"`, or any type on an `er` diagram, is refused under `type` naming
    the kind's types, and changes nothing.
  - Kept: save, close and reopen (save-and-reopen.md); `diagram.list` gives the same types.
  - Compared: save before and after a `diagram.set-type`; Versions → the newer version lists
    `Shop packages: type Class diagram → Package diagram` on the diagram's row, and no tag row.
  - Archforge 0.15: build Release 0.15.0 (`dc4eb3f2`) in a folder and target directory of its own,
    open the saved project with it, move a card, save, and reopen it here: every type is as it was.
    The 2026-12-13 run (AR-956) did this headless, through each build's own project host and
    opening repair, with no window.
- Diagram types in the window (SD-7), with a project open:
  - New diagram: `$V where workspace.tabs.add <w>` → `app_click`; `where
    workspace.new-diagram.type.uml.structure` → click; `where workspace.new-diagram.continue` →
    click. `$V app ui.inspect '{}'` lists `workspace.new-diagram.diagram-type.class`, `.package`
    and `.object`, and `$V shot new-diagram-type` shows the three cards with their sketches. Click
    `workspace.new-diagram.diagram-type.package`, then Continue: the title says "New package
    diagram". Click `workspace.new-diagram.name`, `app_type` a name (mode replace), click
    `workspace.new-diagram.create`. `$V exec diagram.list '{}'` gives it `"type": "package"`.
  - ER skips it: the same with `workspace.new-diagram.type.er` goes from Continue straight to the
    name (`workspace.new-diagram.name` in `ui.inspect`, no `diagram-type` cards).
  - Explorer: click `workspace.explorers.diagrams`; `$V shot explorer-types` shows each structure
    diagram's type, muted, at its row's right.
  - Properties: with the diagram open and nothing selected, `where workspace.properties.type` →
    click; `ui.inspect` lists `workspace.properties.type.0` to `.2`; click `.2` (Object diagram).
    `document.inspect` gives `"undo": "Set diagram type"`; `diagram.get` gives `"type": "object"`.
    `$V app engine.undo '{}'` once: `diagram.get` gives the type before, and the undo label is the
    step before it.
  - Kept: save, close and reopen; the explorer's rows say the same types.
- Toolbars by type (SD-8), with a package `P` holding a package diagram `D` (made through
  `diagram.add` with `"type":"package"`) opened by a double click in the Diagrams explorer:
  - The bar: `$V app ui.inspect '{}'` lists `workspace.tools.package`, `.relationship` and
    `.more-tools`, and no `workspace.tools.classifier`; on a class diagram it lists
    `.classifier`, `.package` and `.relationship` and no `.more-tools`; on an object diagram
    `.object`, `.classifier` and `.more-tools`. `$V shot toolbar-package` shows the package
    diagram's bar.
  - More: click `workspace.tools.more-tools`; `ui.inspect` lists the menu's rows as
    `workspace.tools.more-tools.model.class` to `.model.primitive-type`, then `.model.object` (on
    an object diagram `.model.package` and `.model.relate.*`). `$V shot more-open` shows them with their icons.
  - Place from More: click `workspace.tools.more-tools.model.class`, then the empty canvas;
    `document.inspect` gives `"undo": "Add class"` and `diagram.get` one more node.
    `$V app engine.undo '{}'` once: the class and its node are gone (`uml.class.list` on `P`).
    Redo it, then save, close and reopen: `diagram.get` and `uml.class.list` still have it.
  - Compared: save before and after placing; Versions → the newer version lists the class as
    added.
  - Agents: `$V exec diagram.place '{"diagram":"<D>","element":"<a class id>","x":300,"y":300}'`
    places a class on the package diagram, and on an object diagram likewise: the type limits the
    toolbar, never what a diagram may hold.
- Objects in Models and Properties (SD-9), after the batch, with the package's id as `P` and
  Order's and Customer's ids as `O` and `C`:
  - Add: `$V exec uml.object.add "{\"package\":\"$P\",\"name\":\"don\",\"classifiers\":[\"$O\"]}"`,
    the same with `"name":""`, and once with `"classifiers":["$O","$C"]` and `"name":"jim"`. Click
    `workspace.explorers.models` and open `Shop`'s row by its arrow; `$V shot models-objects`
    shows `Order` and `Customer`, then `don : Order`, `: Order` and `jim : Order, Customer`, each
    with the object icon, below the classes.
  - Filter: click `workspace.explorer.filter`, `app_type` `jim`: the tree keeps the root, `Shop`
    and `jim : Order, Customer` only. Clear it.
  - Search (AR-936): fold `Shop`'s row, click `workspace.header.search` and `app_type` `Order`:
    the list shows `Order` with `Class · Shop` first, then `: Order`, `don : Order` and `jim :
    Order, Customer`, each with `Object · Shop`. Type `don` in its place and click
    `workspace.header.search.result.0` (Enter, with full-screen control): `$V shot search-object`
    shows `don : Order` selected in Models, `Shop`'s row open again, and its Properties. It opens
    no diagram: none shows don here (with his card on the open diagram, OD-5 of
    [object-diagrams.md](object-diagrams.md)).
  - Rename in place: click `don`'s row (`workspace.explorer.row.<id>`), then press F2; the field
    opens with `don`, not the header. Type `donald` and Enter: the row reads `donald : Order` and
    `document.inspect` gives `"undo": "Rename object"`. An anonymous object's F2 opens empty.
  - New ▸ Object: right click `Shop`'s row, `workspace.explorer.contextMenu.newInside` →
    `.newInside.object`: a row `:` appears with its name open, empty; Escape keeps it anonymous.
  - Properties: with `jim` selected, the panel's title is `jim : Order, Customer`, its kind line
    `Object · in package Shop · model`. `workspace.properties.object.classifier.<C>.remove` takes
    Customer away in one undo step; `workspace.properties.object.classifiers.add` opens the
    model's classifiers, each with its kind, and a pick adds it after the others;
    `workspace.properties.object.package` → a package moves it there, keeping its id. Clearing
    `workspace.properties.name` and Enter makes it anonymous. Each step is one
    `$V app engine.undo '{}'`.
  - Slots: set a value in Properties (OD-14 of [object-diagrams.md](object-diagrams.md)) or with
    `uml.slot.set` (AA-8 of [agent-access.md](agent-access.md)): the object's row opens onto it, `age = 42`, and the row
    goes with `uml.slot.clear`. The offscreen screen `workspace-objects`
    (`cargo xtask shot --screen workspace-objects`) shows don open onto `name = "Don"` and
    `age = 42`, and Delete's dialog saying `2 slots go with it.`
  - Instances (AR-970): select `Order` in Models; its Properties end with `Instances · 3`, a row
    for each of the three objects Order classifies, reading as its row in Models does, with the
    object icon; an object of another package says that package's path, muted, after its header.
    Click `workspace.properties.class.instance.<jim>`: jim is selected and its row shows in Models.
    While jim is a Customer, Customer's lists him alone. Take Customer from him on his panel:
    Customer's reads `Instances · 0` and `No object is an instance of Customer.`, and
    `$V app engine.undo '{}'` lists him again. The offscreen screens `workspace-instances` and
    `workspace-instances-many` show 3 and 60.
  - Links (AR-968): `$V exec uml.association.add "{\"from\":\"$O\",\"to\":\"$C\",\"name\":\"placedBy\"}"`
    as `A`, then `$V exec uml.link.add "{\"association\":\"$A\",\"ends\":[\"<don>\",\"<jim>\"]}"`:
    `Shop`'s rows end with `don —placedBy— jim`, with the link icon, after the objects.
    `$V exec uml.association.set-end "{\"association\":\"$A\",\"end\":1,\"role\":\"buyer\"}"` makes
    it `don —/buyer— jim`; filtering `buyer` keeps the root, `Shop` and the link. Clear the
    filter and fold `Shop`'s row; in `workspace.header.search` type `buyer`: the list shows `don
    —/buyer— jim` with `Link · Shop`. Type `don`: `don : Order` comes first, the link after it.
    Click the link's result (`workspace.header.search.result.1`): it is selected and its row shows
    in Models, `Shop` open again (AR-934). Click its row:
    Properties' title is `don —/buyer— jim`, its kind line `Link of placedBy · in package Shop ·
    model`, its Association row `placedBy`, and F2 opens nothing. Its ends are OD-22 of
    [object-diagrams.md](object-diagrams.md). `$V app engine.undo '{}'` twice takes the role away,
    then the row. The offscreen screen `workspace-links` adds a link to itself, a 3-ary link and a
    link in a second package.
  - Compared (AR-925): give the end the role `buyer` again and save. Add an object `ann` of Customer
    and the link of `don` and `jim` again, as `L`, then save: Versions → the newer version lists two
    rows, `ann : Customer` and `don —/buyer— jim`, each **A**, and no row for a slot or its value.
    `$V exec uml.link.reconnect "{\"link\":\"$L\",\"end\":1,\"object\":\"<ann>\"}"`: Working
    changes lists one row, `don —/buyer— ann`, **C**. Click it: Before reads `don —/buyer— jim` and
    After `don —/buyer— ann`, and only `buyer = jim` and `buyer = ann` are marked under Members.
    Save: the newest version lists the same one row. `element.remove` on `ann`: Working changes
    lists two rows, `ann : Customer` and `don —/buyer— ann`, each **R**.
  - Agents: `$V exec uml.object.list "{\"package\":\"$P\"}"` lists what Models shows, and
    `$V exec uml.object.instances "{\"classifier\":\"$O\"}"` what Order's Instances show.

## Gotchas

- `view.open-diagram` through the control channel answers OK but opens no tab: open diagrams by
  clicking (SKILL.md, Gotchas).
- `diagram.connect` needs `source` and `target` nodes; `diagram.connect-all` is the simple way to
  draw every relationship between the placed elements.
- An association's name is not drawn on the line by default; check it with a read, not the picture.
- `uml.class.list` needs `package`.
- An object's row reads its header, but its name field holds its own name: type the name alone. A
  slot's row is not deleted on its own; Models says it goes with its object.
- A link's row reads its ends and has no name: F2 and a second click open no field on it.
- The model's root package is not deleted: Delete on its row asks nothing and says under the tree, in
  the language chosen, that it holds the whole model (`workspace.explorer.notice`).
- Driving the window in the background (computer-use `app_*` tools), F2 and Delete reach no
  window: check rename with a second click on a selected row, and the delete dialog only with
  full-screen control (or its uml-ui test). A click on a row already selected opens its name: press
  Escape before the next step.
- `workspace.explorers.models` toggles the explorer: clicking it while Models is open closes it.
  After a reopen the tree is folded; open the model's and the package's rows by their arrows.
- A diagram's type is not its kind: the kind stays `uml.structure`, and an ER diagram's `type` is
  null. A diagram made without a type is a class diagram in no tag; one given a type, class
  included, is in the `archforge.diagram-type.<type>` tag of the Model, which stays once made,
  under an id fixed by its type. A merge of two branches that retype one diagram apart is refused.
  A diagram two tags list in rows edited by hand reads as the first in class, package, object order
  and is reported as the project opens (AR-956; covered by `saved_model.rs`, not shown in the
  window).
- New diagram's kind cards keep their old ids, `workspace.new-diagram.type.<kind>`; the type cards
  are `workspace.new-diagram.diagram-type.<type>`.
- Properties shows the open diagram only while nothing is selected: press Escape on the canvas
  first.
- The canvas's other More (`workspace.tools.more`, three dots with no chevron) is the narrow
  window's overflow of Note, Link note and the view group; More tools is
  `workspace.tools.more-tools`, and it never folds into the overflow.
