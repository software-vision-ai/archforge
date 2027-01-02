# The workspace

An open project fills the window with its workspace.

<!-- picture: workspace-diagram light | The workspace: Models on the left, a diagram in the centre, Properties on the right -->

- **The bar at the top** holds Home, the open projects' tabs, the search field, Help and your
  avatar (which opens Settings, where you enter your name; it is saved with each version, so
  anyone given a copy of the project can read it).
- **The left rail** switches the left column between **Diagrams**, at the top, **Models** and **Versions**,
  which lists what has changed since the last version and the project's history, newest first.
  **Save version…** there saves what changed as a new version:
  [Versions](09-versions.md#save-a-version) goes through it step by step.
  **Branches**, above it, lists the project's branches, each a separate line of work that keeps its
  own versions, unsaved work and conversations; it stays folded while the project has only `main`.
  [Work on branches](09-versions.md#work-on-branches) goes through making, switching, renaming and
  deleting them.
  Clicking a version in the history opens its details in the centre, and **View this version**
  there shows it read-only: [Look back at a version](09-versions.md#look-back-at-a-version) goes
  through History, viewing an earlier version and coming back to your current work.
  **Compare…** opens the Compare page, which sets two versions of the branch, or one and your
  current work or another branch's latest version, side by side:
  [See what changed](09-versions.md#see-what-changed) goes through it.
  **Restore this version…**, beside Compare… in the details, makes that version's content your
  current work again, as a new version on top of the history:
  [Restore a version](09-versions.md#restore-a-version) says what it keeps.
  Clicking a model element or a diagram under Working changes opens it in the centre beside your
  last version: see [An element side by side](09-versions.md#an-element-side-by-side) and
  [A diagram side by side](09-versions.md#a-diagram-side-by-side).
- **The centre** shows the open diagrams and skills, each in a tab. Switching to a tab shows its
  diagram as you last left it, with its own pan and zoom; a diagram opened in a new tab is fitted
  into the canvas. The **+** at the start of the tab strip makes a new diagram (see *New diagram*
  below).
- **The right rail** opens the right panel on **Chat**, **Appearance**, **Properties** or
  **Skills**. Clicking the rail icon of the open column folds it away; clicking any icon opens it
  again.
- **The status bar** at the bottom says whether the project is saved, and where the project is.

On Windows and Linux the strip at the very top, on Home as well, also holds the **File**, **Edit**,
**View**, **Model**, **Versions** and **Help** menus; on macOS those commands are in the system's menu bar. A click on a menu's name
opens it or moves to it. **File** has the same groups on every system: **New project…**, **Open
project…** and **Close project** (⌘W, `Ctrl+W`), then **Save**, then **Generate…**; in the strip **Settings…** and
**Exit** follow at its end, where macOS has them in its application menu. A few words follow the
system: the last row of **File** is **Exit** there and **Quit Archforge** in the application menu on
macOS, whose **Edit** menu writes **Select All**. That application menu also holds the system's own
**Services**, **Hide Archforge** (⌘H), **Hide Others** (⌥⌘H) and **Show All**. On macOS a **Window** menu follows **Versions**, with
**Minimise** (⌘M) and **Zoom** for the window itself, and below them the rows macOS adds to every
application's Window menu, such as **Bring All to Front**; on Windows and Linux the window's own frame
minimises and maximises it. Last on macOS comes **Help**, which holds the system's search field: type
part of a command's name to find its row in the menus. A row that cannot act now is greyed out and says why when you point at
it, and a row with a shortcut shows it, such as `Ctrl+Shift+G`. Esc closes the menu, and so does a
click elsewhere; while one is open, keys go to neither the window behind it nor the shortcuts.
A click elsewhere only closes the menu: it does not also press, select or drag what is under it, so
click again to act there. A click on the open menu's name closes it too, and like Esc puts the
keyboard back where it was. The menu also closes when the window stops being the active one, again
as Esc closes it.
F10 opens the first menu from the keyboard and closes it again. The Left and Right arrows go between
the menus and the Up and Down arrows go through the rows, both wrapping around at the ends. A menu
opens on its first row that can act. The arrows also reach a row that is greyed out: it shows why
beside the menu, and Enter and Space do nothing on it. Enter or Space runs a row that can act, and
Esc puts the keyboard focus back where it was. A screen reader is given the strip's menus as a menu
bar and the open one as a menu, follows the arrows from row to row, and is told why a greyed-out row
cannot act. Each menu name and each row has a letter of its own within its menu, the names each their
own across the bar: it is underlined while you hold Alt alone, and while the arrows go through an open
menu, and goes when the menu closes. The letter is recorded for screen readers too, but on Windows
and Linux it is not passed on to them yet, so a screen reader does not announce it. Where a name has no such letter, as in Japanese and Chinese, the letter
shows in brackets after it, such as ファイル(F). Alt with a menu's letter opens that menu, and while a
menu is open a row's letter, with Alt or without, runs the row if it can act; a letter no menu or row
has, or a greyed-out row's, does nothing. A letter typed without Alt in a text field, with no menu
open, stays text, as does AltGr with a letter. A name, a
note's text or a class's member you are typing in place stays open for the **Edit** menu's rows to
act on; it is finished before another menu's row runs, and by a click elsewhere, as it would be with
no menu. It ends as well when its diagram stops being shown, see
[Selecting and the canvas](#selecting-and-the-canvas).

**View** holds **Find…** (⌘K, `Ctrl+K`), which opens the search in the bar; **Zoom in**, **Zoom
out** and **Whole diagram**, as the minimap's +, − and Whole diagram do; **Minimap**, while the canvas is large enough to show it; then **Diagrams**, **Models** and **Versions**, the explorers, and **Chat**,
**Appearance**, **Properties** and **Skills**, the panels. Each of these eight rows has a tick while its minimap, explorer or panel shows:
choose a row without a tick to show it, and one with a tick to hide it again, as a click on its rail icon does. Find… waits while you type in a
text field, where ⌘K stays the field's own, and while the window is too narrow to show the search; the canvas's rows need a diagram showing, and every row but Find… needs a project open.

**Model** holds what the diagram tools make. Choosing a row picks that tool on the canvas's toolbar,
as a click on the tool does: click the canvas to place the element, or drag between two elements to
draw the relationship. **Actor** asks for a name and a package first, and **Use case** for a name, an
owner and a subject, see [Actors on a use case diagram](05-uml-class-model.md#actors-on-a-use-case-diagram) and
[Use cases on a use case diagram](05-uml-class-model.md#use-cases-on-a-use-case-diagram). **Existing system** asks
which class or component to show, and **New class** and **New component** ask for a name and a package, see
[System boundaries on a use case diagram](05-uml-class-model.md#system-boundaries-on-a-use-case-diagram).
**Note** is always listed; the rest follow the open diagram: **Link note** and **Entity** and **Relationship** on an ER diagram; on a
UML structure diagram **Link note**, the kinds of the classifier tool, **Package**, **Object**,
**Link**, and every kind of the Relationship tool; on a UML use case diagram **Actor**, **Use case**,
**Existing system**, **New class**, **New component**, **Association**, see
[Connect an actor and a use case](05-uml-class-model.md#connect-an-actor-and-a-use-case),
**Include**, see [Draw an include between two use cases](05-uml-class-model.md#draw-an-include-between-two-use-cases),
and **Link note**.
While no diagram shows, or the diagram can't be changed, the rows are greyed out.

**Versions** holds **Save version…** (⇧⌘S, `Ctrl+Shift+S`), **History…** (⇧⌘H), which opens the list
of versions, **Compare…**, **New branch…**, **Switch branch…** (⇧⌘B), **Older version** (⌥⌘←, `Ctrl+Alt+←`), **Newer version** (⌥⌘→, `Ctrl+Alt+→`) and
**Back to current work**. Compare… sets the version whose details show, or else the newest, against
your current work; New branch… opens the dialog the Branches header's **+** opens; Newer version needs a version showing. Save version… needs changes to save. While you look at an earlier version,
History… gives way to Back to current work, which takes the same keys; Switch branch… needs a second
branch. While the project is busy, saving or switching branch, every row waits.

## New diagram

The **+** of the tab strip, or of **Diagrams**, opens **New diagram**: three steps for a UML
structure diagram, two for an ER diagram or a UML use case diagram. The step line under the title
counts them.

1. **What the diagram shows.** A card for each kind of diagram Archforge makes: **ER diagram**
   (tables, their columns and keys, and their relationships), **UML structure diagram**
   (classes, packages and the relationships between them) and **UML use case diagram** (actors,
   goals and system boundaries; for now it shows actors, use cases, the associations and includes
   between them, classes, components and notes). Choose a card, with a click or the arrow keys, and **Continue** (or press Enter, or
   double-click the card). Where the window is
   too small for the cards side by side, they stand one above the other and scroll. Other kinds get
   their card once Archforge supports them.

   <!-- picture: workspace-new-diagram-kind light | New diagram's first step: cards for an ER diagram, a UML structure diagram and a UML use case diagram, UML structure diagram chosen -->

2. **Its type** (a UML structure diagram only). A card for each type, with a sketch of what it
   draws: **Class diagram** (classes, interfaces and the relationships between them), **Package
   diagram** (packages and their imports, merges and dependencies) and **Object diagram** (objects
   of your classes and the links between them, at one moment). Class diagram is chosen to begin
   with. Choose a card as in the first step, and **Continue**. ER diagrams and UML use case diagrams
   have no types, so their dialog goes from the kind straight to the name.

   <!-- picture: workspace-new-diagram-type light | New diagram's type step for a UML structure diagram: Class diagram, Package diagram and Object diagram cards, each with its sketch, Class diagram chosen -->

3. **Its name and what it is of.** The diagram's name, and the schema or package it shows: the
   one selected, else the first there is, else a new one named like the diagram (for a UML
   structure or use case diagram in a project without packages, the project's root package). Its
   title names the type, such as **New class diagram**, or the kind where that has no types, such as
   **New ER diagram**. A UML use case diagram calls what it is of its **Context**: a package, a
   use case, a class, an association class, an interface or a component. Enumerations, data types and primitive types have
   none. Its list shows each with its path and its kind, and it starts with what is selected in
   **Models**, or with the nearest one that holds that. The diagram takes the name of its context
   until you type one. If an agent removes the context you chose, the dialog keeps the name, says what
   was removed and asks for another; until you choose one, **Create** makes nothing. If an agent moves
   or renames it, it stays chosen. **Create** makes the diagram and opens it in its tab.

   <!-- picture: workspace-new-diagram-details light | New diagram's last step for a class diagram: its name and the Package it is of -->

**Back** returns a step with what you typed and chose kept; choosing another kind there gives it
that kind's schema or package, and its first type; a name you typed stays. Where a name cannot be
used, the dialog says why, and the words go as soon as you change the name or what the diagram is
of. Enter, Space and Escape do the same however long you hold them down. In the open list of
schemas, packages or contexts, Tab and the up and down arrows go through the rows, Enter picks one and
Escape closes the list. A list of contexts is typed into as well: it then shows only the rows that
match.
**Cancel**, or Escape, closes the dialog and makes nothing: nothing is made until **Create**. A
group's **+** in **Diagrams** has chosen the kind already, so it opens on the type for a UML
structure diagram and on the name for the other two.

## Diagrams and Models

**Diagrams** lists the project's diagrams, grouped by kind: **ER diagrams**, **UML structure
diagrams** and **UML use case diagrams**, each with how many it holds. Class, package and object
diagrams share the one UML structure diagrams group; each says its type, muted, at the right of its row. Choose a diagram to
open it in its tab; a group's arrow
folds it, and its **+** makes a new diagram of that kind. A UML structure diagram of a nested
package sits in UML structure diagrams like any other: hold the pointer over it to see where its
package is, and the foot of the explorer says the same for the open diagram (for example *Commerce
platform / Sales / Orders*). The filter field narrows the list to the diagrams whose name holds what
you type, or to a whole group when you type its name; while you filter, every group is open and none
folds. A diagram without a name reads *Unnamed diagram*, and these words find it. Grouping only
arranges the list: each diagram stays where it is in the model. Other kinds of diagram get their own
group once Archforge supports them.

<!-- picture: workspace-diagrams light | The Diagrams explorer: the groups of ER diagrams, UML structure diagrams and UML use case diagrams, each UML structure diagram with its type, a nested package's class diagram open -->

To delete a diagram, right-click its row in **Diagrams** and choose **Delete diagram**, or press
Delete or Backspace while its row has the keyboard (the menu key or ⇧F10 opens the same menu). The
diagram goes at once, its tab with it, and a message at the bottom of the canvas offers **Undo**,
which brings it back with everything it showed. The elements it showed stay in the model and in
**Models**. A package's default diagram is not deleted at once: **Delete diagram**, or Delete on its
row, opens a dialog that names the diagram and its package, says that the package and its model
elements stay, and lists the package's other diagrams of the same kind that can take its place,
then **Create empty replacement…**. That last choice, which the dialog offers at once when the
package has no other diagram of the kind, asks for the new diagram's name; it is kept while you
try the other choices, and nothing is made until you confirm. Once you choose a diagram or type a
name, the dialog says what will happen, and **Replace default and delete diagram** makes the
chosen diagram, or the new empty one, the package's default and deletes the diagram in one step,
which the message at the bottom of the canvas offers to **Undo**; Undo also removes a diagram the
step made. When the deleted diagram was the one shown, its replacement shows in its place: in its
own tab if it was open, else in a new tab where the deleted one was, which starts with no way back,
so zooming out goes up to the default diagram of the package above; the canvas gets the keyboard.
Deleting a diagram that was not shown leaves the tabs and the selection as they were. Either way,
⌘Z (Ctrl Z) undoes the deletion at once, and Undo brings the old default back without opening it.
If the change is refused, the reason shows in the dialog, which
stays open with your choice. If an agent changes the model while the dialog is open, the dialog
follows it and says what changed: a chosen replacement that is gone is cleared, a package that
changed is named with its own diagrams, and the name you typed stays; the keyboard goes back to
the replacement list, and nothing is deleted until you confirm again. A diagram that is no longer
any package's default can then be deleted on its own with **Delete diagram**. If the diagram itself
was deleted meanwhile, the dialog closes and a line under **Diagrams** says it was already
deleted. **Cancel deletion**, Escape or a click outside the dialog closes it
with nothing changed. The keyboard stays in the dialog: Tab and Shift+Tab go round its controls
alone, and keys reach nothing behind it. Enter or Space opens the replacement list, the arrow keys
move in it and Enter picks, without confirming; Escape closes the list first, then the dialog. A diagram named as the default of a
package it does not belong to is not deleted either: its **Delete diagram** is off and says why,
and Delete leaves the same reason under the list. While you look at a saved version, no diagram
can be deleted.

<!-- picture: workspace-diagram-delete-default light | The default-deletion dialog over the Diagrams explorer, its replacement not chosen yet -->

**Models** lists the model's elements: an ER model's schemas with their tables and columns, a UML
model's packages with their classes, attributes and operations. It starts folded; open a row with
its arrow, or open every row with the button beside **+**. The filter field narrows the tree to
what matches. **+** adds what fits the selection, with its name ready to type: press Enter to keep
it, Escape to cancel. If a name is refused, the reason shows under it and the field keeps what you
typed, still ready for typing: correct it and press Enter, or press Escape to keep the old name.
With the keyboard, move to **+** with Tab and press Enter or Space: the arrow keys walk its menu,
Enter adds what is marked and Escape closes the menu.

A package's actors are rows of the package too, after the packages it holds and before its
classifiers, each with the icon of a person. An *actor* is a role that somebody or something outside
the system plays towards it, such as *Member* or *Librarian*. **New ▸ Actor** on a package, or **+**
with something of the package selected, adds *Actor 1*, or the next free number, its name ready to
type; Escape keeps that name. F2 renames it and Delete deletes it, each one undo step. Two actors of
one package need different names, whatever the capitals; an actor may be named like a class beside it
or like an actor of another package. An actor is no class: nothing is typed by it, and the one
relationship it joins is an association with a use case, see
[Actors that take part in use cases](05-uml-class-model.md#actors-that-take-part-in-use-cases). Drag an
actor's row onto a package to move it there, or onto a class to move it into that class's package. Drag it onto a UML use case diagram to show the actor there, or make a new one there, see
[Actors on a use case diagram](05-uml-class-model.md#actors-on-a-use-case-diagram). See also
[Names, types and packages](05-uml-class-model.md#names-types-and-packages).

<!-- picture: workspace-actors light | Models with the package Services open: the package Loans, then the actors Member and Student member, then the class Desk; Member selected, its Properties on the right -->

A *use case* is a goal that the system lets somebody reach, such as *Lend a book*. It has a row under the
package or the element that owns it, with the icon of an ellipse: in a package after the actors, in a
class before its nested classifiers and its members. **New ▸ Use case** on a package adds *Use case 1*, or
the next free number, its name ready to type. **New inside Desk ▸ Use case** does the same on a class
*Desk*, and on any interface, enumeration, data type, primitive type, association class, component, actor or
use case.
**+** adds one to the package of what is selected. Two use cases of one owner need different names, whatever
the capitals. F2 renames a use case and Delete deletes it, with the use cases inside it. Drag its row onto a
UML use case diagram to show the use case there, or make a new one there, see
[Use cases on a use case diagram](05-uml-class-model.md#use-cases-on-a-use-case-diagram). Drag it onto a package,
a class or another owner to move it there; Archforge asks first, see
[Move a use case](05-uml-class-model.md#move-a-use-case). See also
[Use cases in the model](05-uml-class-model.md#use-cases-in-the-model).

A *component* is a system or a part of one that offers use cases, such as *Kiosk*. It is a row of its package
among the classes, with an icon of its own, and opens onto the use cases it owns. **New ▸ Component** on a
package, or **+** with something of the package selected, adds *Component 1*, or the next free number, its name
ready to type. A component shares the names of the package's classes, so it needs another name than each of them
and than the other components there. F2 renames it, and Delete deletes it with the use cases it owns. Drag its
row onto a package to move it there, or onto a class to move it into that class's package. Drag it onto a UML use
case diagram, or use the **System boundary** tool there, to show the component as a system boundary, as you can
with a class, see
[System boundaries on a use case diagram](05-uml-class-model.md#system-boundaries-on-a-use-case-diagram). See also
[Components](05-uml-class-model.md#components).

<!-- picture: workspace-component-properties light | Models with the package Services open, in it the component Kiosk with the use case it owns; Kiosk selected, its Properties on the right: Description, Name, Owner, Owned use cases and Use cases offered -->

<!-- picture: workspace-use-cases light | Models with use cases under the package Services, the actor Member, the class Kiosk and the use case Check a book out; Scan the book selected, with its owner and its two subjects in Properties -->

A package's objects are rows of the package, after its classifiers and generalization sets. Each
row reads as the object's header: `don : Person` for an object named don of the class Person,
`: Person` for one without a name, `jim : Person, Employee` for one of two classes, and `:` for one
of no class yet. An object with slots opens onto them, one row each, such as `name = "Don"`. The
filter matches the whole row, so typing a class's name finds its objects too. **New ▸ Object** on
a package, or **+** with something of the package selected, adds an object with no name and no
class, its name ready to type; leave it empty to keep the object anonymous. Its **Properties**
rename it, move it to another **Package**, and list its **Classifiers** in order: **+** adds one of
the model's classifiers and each row's × takes its classifier away, each one undo step. Drag an
object's row onto a UML structure diagram to show it there (see
[Objects on a diagram](05-uml-class-model.md#objects-on-a-diagram)), or onto a package's row to move
it there. Deleting an object deletes its slots with it, and the dialog counts them. Values of other
objects that name it go too, and the dialog lists them by object and attribute: *1 value goes with
it: rex.owner.* Deleting a package that takes its objects along lists the values that name them in
the same way.

Properties also give an object its values, under **Slots**: see
[Objects on a diagram](05-uml-class-model.md#objects-on-a-diagram). Select a slot's row to find its
attribute there.

<!-- picture: workspace-objects light | Models with the package Snapshots open: its classes, then the objects don : Person, open onto its slots, : Person, jim : Person, Employee and :, don's Properties on the right -->

A package's links follow its objects, each named by its ends. `don —father/son— jim` is a link
whose association gives don's end the role father and jim's the role son. With a role at one end
only it reads `don —/son— jim`, and with no role it takes the association's name, `don —parenthood—
jim`. A link from an object to itself names it twice, and a link of three objects or more reads
`walk(don, jim, rex)`. An end left without an object, as a file may leave it, reads `?`. The filter
matches the whole row, so typing a role or an object's name finds its links. A link has no name of
its own to edit. Its **Properties** name it by its ends and say which package holds it and which
association it follows. There you can move an end onto another object too, as
[Links between objects](05-uml-class-model.md#links-between-objects) says. Deleting a link deletes
nothing else.

<!-- picture: workspace-links light | Models with the package Snapshots open: its objects, then the links don —father/son— jim, don —father/son— don and walk(don, jim, rex), and Crowd's link p00 —father/son— p01 below; the first link's Properties on the right -->

A classifier's **Properties** end with its **Instances**, the objects it classifies itself. Person's
include jim : Person, Employee but not an object of Employee alone. Each row reads as the object's
header, followed by its package when that is not the classifier's own. Click a row to
select the object and show it in Models. A long list scrolls with the rest of the panel.

<!-- picture: workspace-instances light | Person's Properties scrolled to their end: Instances · 3, the rows don : Person, : Person and jim : Person, Employee -->

When **Diagrams** or **Models** holds more than fits, it scrolls under the filter field. With the
keyboard, Tab and Shift+Tab move through its rows (and a group's **+**, a row's arrow) and the list
follows, so every row can be reached; while a row has the keyboard, Page Up and Page Down move it
by a page, and Home and End to the first row and the last. After you click a row of **Models**, ↑
and ↓ move the selection a row, Page Up and Page Down a page, and Home and End to the first and the
last; the list follows the selection. With nothing selected, End selects the last row and the other
three keys the first, as ↑ and ↓ do. Delete acts on the selected row, and F2 and Enter rename it. After
you type in the filter field and press Enter or Escape, all these keys act on the selected row too,
without a click on it. When you then fold the selected row away, the keys stay with **Models**: Delete,
F2 and Enter do nothing until the row shows again, and the others go to the first or the last row. When
what is selected has no row in **Models**, or the filter hides its row, the diagram has the keys, see
[Selecting and the canvas](#selecting-and-the-canvas). When **Models** is folded away, the window is too
narrow for it or another explorer shows, it lets these keys go to what shows; click a row of **Models**
again to take them back.

An element exists once in the model and can appear on many diagrams. Drag an element from Models
onto a diagram to show it there.

## Properties and Appearance

**Properties** shows the selected element's model data: its name, its kind, a description where it
takes one, and sections such as a table's **Columns · 4** or a class's **Attributes · 2**. These are the same on
every diagram. Each row has an edit button (a pencil) at its right end; it opens the row's editor,
which changes nothing until you apply it with the check at its foot (or Enter). The cross (or
Escape) cancels, and the red bin removes the row.

When Properties holds more than fits, it scrolls under the name and the description. An editor
that opens, or that refuses a change, is brought into view with its message and its buttons. With
the keyboard, Tab and Shift+Tab move through its controls and the panel follows, so every control
can be reached; while a button, a check box or a row of Properties has the keyboard, Page Up and
Page Down scroll it by a page and Home and End go to its top and its end. In a text field these
keys stay with the field, and while a menu is open they do not scroll it.

Type a new name in the **Name** field, or a description in the **Description** field, and press
Enter, or leave the field, to keep it; press Escape to give up what you typed and get back what
was there, with nothing changed. Empty the **Description** field to remove the description. A
name can't be empty: an emptied name is refused before anything changes, and the old name stays
(a relationship or a diagram may be left unnamed). Each change is one undo step. When a change is
refused, the reason shows at the foot of Properties until you select something else. A description
or an end's role you leave by selecting something else is kept then; if that is refused, the reason
names the element you typed it on, and a description stays in that element's field. In a UML model an
object, a link, a profile, a package import and a package merge take no description yet, so
Properties shows no field for them. The description is kept as a comment the element owns: it goes with the
element when you remove it, and an agent reading the element reads it too.

With a UML structure diagram selected, or open with nothing selected, Properties shows its
**Type**: Class diagram, Package diagram or Object diagram. Choose another there to change it, in
one undo step. The type changes what the diagram is called and how Archforge lists it; the
diagram keeps every element it shows, and the model is not changed. While you look at an earlier
version the field is read only.

**Appearance** styles the selection on the open diagram only: fill, border and text colours, the
border width, and for lines their colour, width and routing (straight, right-angled or curved). An
actor's figure takes the border colour and width for its lines, the fill for its head and the text
colour for its name. A use case takes them as a box does: the border for its curve, the fill inside it
and the text colour for its name. A system boundary has no fill until you give it one.

## Selecting and the canvas

- Click a box or a line to select it; Shift-click adds to the selection; drag on empty canvas to
  select everything in a rectangle. **Edit ▸ Select all** (⌘A, or Ctrl A) selects every box and
  line the diagram draws, also while you look at a saved version.
  In current work, Delete then takes the boxes off the diagram and deletes nothing from the model.
  A saved version is read only, so there Delete does nothing. Select all needs a click on the canvas, or
  something selected on the diagram, and it is off while **Models** has the keys.
- What is selected decides whether the diagram or **Models** gets the arrow keys, Enter, Delete, F2 and
  Select all. What the search or an agent selects on the open diagram needs no click on the canvas
  first. After you click in **Models** or its filter field, or type there, the row selected there gets
  them, also when the diagram shows the same element. A click on the header, the menu bar or a dialog
  changes nothing about that. While several things are selected, or a note, a line or anything else
  without a row in **Models**, the diagram gets them. An element that the open diagram does not show
  keeps the arrow keys, Delete and F2 in **Models** until you click the canvas, and so does any element
  with a row there while **Effective contents** show. While a skill is open, any element with a row
  there keeps them. While a menu of **Properties** or **Chat**, **More tools** or **More** (…) is open,
  none of these keys reaches the diagram or **Models**. Any other menu of the toolbar keeps them from
  the rows of **Models**. While **More**, the colour picker or the menu with the agent and model in
  **Chat** is open, **Edit ▸ Select all** still selects everything on the diagram. Escape closes the
  menu, and so does choosing a result in the search or creating a diagram. A line you just drew that
  asks what it shall join keeps its question, and the keys, while the search or an agent selects something
  else: answer it or press Escape first.
- Drag selected boxes to move them; the arrow keys nudge them, further with Shift. An arrow pressed
  with ⌘, Ctrl or Alt is a shortcut's and nudges nothing.
- Double-click a box's name to rename it in place, or select the box and press F2. When the name is out of
  view, or behind the minimap or the toolbar, the diagram moves just as far as it takes to show it. Scroll or
  zoom while the name is open, and the diagram stays where you put it until you type on. A name that is
  refused stays open, with the reason under it; Escape brings the old name back.
- A name, a note's text or a class's member that you are still typing on a diagram ends when the diagram
  stops being shown. That happens when another diagram, a skill, a tab with **Effective contents** or a
  version's details takes its place, when you close its tab, and when you go to Home or another project.
  Text that fits is taken, as one undo step. Refused text is dropped, and the reason shows at the top left
  of what you see then, or above the toolbar when Archforge skipped a version that can't be shown.
  After Home or another project, it shows when you come back. It goes when you open another tab or start to type the
  next name, note or member on a diagram, a name in **Models** or **Name** in **Properties**.
- The same goes when an agent removes the diagram, or takes the box off it. When the element itself is
  removed, the text goes with it.
- While Archforge loads another version, such text waits, and the diagram keeps the old name until the loading
  is over. Then the text goes into your current work. When you switched to another branch or restored a version,
  it isn't written, and Archforge shows you what you had typed. A field that is still open then, on the diagram or in
  **Models**, closes.
- The tools float at the bottom of the diagram: **Select**, **Pan**, the diagram's own tools,
  **Note** and **Link note**, view toggles, and **Arrange diagram**, which lays the whole diagram
  out tidily in one step: a class or package diagram in layers along its lines, and an object
  diagram in a grid, each object near the objects it links to. A figure that would hide a line
  between two others stands a little aside where there is room. Picking a tool, here or in the
  **Model** menu, gives the diagram the keyboard, so Esc puts the tool down and goes back to
  **Select** at once, before you click the diagram. When the diagram is too narrow for all of
  them, the tools end after the diagram's own in **More** (…), which shows the rest just above it.
- The **minimap** at the bottom right shows the whole diagram; drag its rectangle to move the
  view, and use its footer to zoom. **Whole diagram** fits everything in the window, zooming out
  below 10 % when the diagram needs it, down to 1 %. A diagram too large even at 1 % shows what
  is nearest its middle, and the canvas says so. While a diagram needs less than 10 % to show whole, zooming
  out goes down to that zoom, no further, from wherever you zoom out.

## Search

The search field in the bar (⌘K, Ctrl K) finds the project's diagrams and elements by name or by
where they live. A diagram says beside its name what it is, such as *Class diagram* or *ER diagram*.
It finds an object by its header and a link by its ends, as their rows in Models read:
*don : Person*, or *: Person* for an object without a name, and *don —father/son— jim*. An actor says
beside its name what it is and its path, *Actor · Commerce platform › Services*, so two actors of
one name are told apart. A component does the same, *Component · Commerce platform › Services*, and so does a
use case, with every element that owns it, *Use case · Commerce platform › Services › Kiosk*. The list grows as wide as its longest path needs. Only a path that the window
has no room for loses its front, *Actor · … › East branch*: rest the pointer on the row to read it whole.
Every word you type must match, whatever its capitals and accents: *strasse* finds *Straße* and
*prufen* finds *prüfen*. The search on Home, the filter fields in **Diagrams**, **Models** and
**Versions**, the version chip's list and the list of stereotypes to apply ignore capitals and
accents too. Choose a diagram to open it; choose an element to select it, show its row in Models
and bring it to the centre of a diagram that shows it: its card on the diagram you have open, else
its line there, else its card on another diagram, else its line there, that diagram opening. A link
comes by the card of the first of its ends' objects that a diagram shows, and so does a link object
that no diagram draws. What you typed in the filter field of Models stays, though it may hide the
row there. For an element that no diagram shows, Models opens on its row, which then has the keys, and
a filter that hides the row is cleared.
A line that a damaged file or a merge left without a card at one of its ends is not drawn, so the
search passes over it.

<!-- picture: workspace-search light | Search finds diagrams and elements by name -->

## Undo

Every change is one step you can undo with ⌘Z (Ctrl Z) and redo with ⇧⌘Z (Ctrl Shift Z or Ctrl Y), however it was
made: on the canvas, in Properties, or by an agent. A drag, an Apply and an Arrange diagram are each
one step. **Edit ▸ Undo** and **Edit ▸ Redo** do the same, and while you are typing in a field they
act on that field's text instead of the model. In an open name field, Undo takes back only what was
typed since the field was opened for this element. **Cut**, **Copy** and **Paste** work on the text of
the field you are typing in, as their keys do; Copy also copies text you have selected in a skill's
preview, with its keys or with **Edit ▸ Copy**: the words stay selected while you open the menu,
with the pointer or with F10, and a click anywhere else ends the selection. Undo is not the same
as going back to a saved version:
[Versions](09-versions.md#autosave-a-saved-version-and-undo) says how they differ.

## Removing from a diagram versus deleting from the model

These are different, and Archforge keeps them apart:

- **Delete** (or Backspace) with a box selected **removes it from this diagram only**. The element
  stays in the model, in Models, and on any other diagram that shows it.
- **⇧Delete**, or **Delete from the model…** in a box's right-click menu, **deletes the element from
  the model**, from every diagram. With several boxes selected, ⇧Delete deletes them together.
  Archforge asks first and names what goes with them, such as a table's keys, or a class's
  relationships, use cases and use case diagrams. If something else goes by the time you answer, for example
  because an agent works on the model, **Delete** says what goes now and asks once more.
- Deleting a row in **Models** deletes the element from the model; Archforge asks first when the
  element is on a diagram or takes other elements with it.

After some removals a message at the bottom of the canvas says what happened, with **Undo** to take it
back: for example when a relationship whose line you selected on the canvas went without a question,
when you deleted several elements together, when what a package held moved to the package around it, or
when a constraint lost an element. There is usually no message when you delete a single element after a
question, which has already named what goes with it, and none when you delete a plain table column or
attribute in **Models**. ⌘Z (Ctrl Z) undoes a removal either way.

<!-- picture: workspace-toast light | After a removal, Undo is one click away -->

Next: [A first ER model](04-er-model.md).
