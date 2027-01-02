# UML use case diagrams

A person makes a UML use case diagram of a package, a class, an interface or another element that UC-9
lists, or of the project's root in an empty project, from New diagram, and opens it again from its own
group in the Diagrams explorer. The diagram shows actors, each as a stick figure with its name, use cases, each
as an ellipse with its name inside, the lines that join them, notes, and classes and components as system
boundaries, each a rectangle with its keyword and its name behind all the rest; the same actor, use case or system
stands on any number of them.
Use cases are in the model, with rows in Models and Properties of their own, and so are components, the systems
that own use cases and offer them.

## Sub-features

- UC-1: New diagram offers a third card, "UML use case diagram", with an actor joined to a goal
  inside a boundary; it leads straight to "Step 2 of 2", the name and the Context. In a window too
  small for three cards side by side they stand one above the other and scroll. Every card holds its
  whole sentence with room under it, in every language, and the card chosen stays in view when the
  window gets smaller.
- UC-2: the name suggested is the context's, and follows the context chosen until a name is typed.
- UC-3: Create, by the button or Enter in the name, makes the diagram and opens it. A new package,
  or the project's root in an empty project, is made with it in one undo step. A refused Create makes
  nothing, says why and gives the keyboard to the name, or, where the context was removed, to Context
  (UC-17). The words stay while the same name and context are asked for, also as an agent changes
  something else. They go with another name or context, and come back with the refused one only while
  nothing in the model has changed. Escape and Cancel make nothing, and Back keeps the name and the
  context.
- UC-4: use case diagrams stand in the group "UML use case diagrams" of the Diagrams explorer, with
  its own `+`, and open from their rows.
- UC-5: the canvas has Select, Pan, Actor (UC-24), Use case (UC-28), System boundary (UC-37), Relationship (UC-32),
  Note, Link note and the view tools. Notes are added, moved, linked to an actor's figure, a use case's ellipse or a system boundary, undone
  and redone. Anything but an actor, a use case, a class or a component dragged in from Models is refused in a sentence
  on the canvas, which names it as Models does, and `diagram.place` refuses it too.
- UC-6: a use case diagram is never a package's default diagram, and keeps its name when its package
  or class is renamed.
- UC-7: agents add and list use case diagrams through `diagram.add` and `diagram.list` with the kind
  `uml.use-case`.
- UC-8: a package with use case diagrams alone "has no UML structure diagram yet": its card,
  Properties and the refusal to delete a package inside it say so.
- UC-9: Context lists what a use case diagram may be of, in the order of Models with "New package"
  last: packages, use cases, classes, association classes, interfaces and components, those inside another
  right after it, and the UML models, activities, interactions and state machines a project made
  elsewhere holds. In each package its packages come first, then the use cases inside its actors, then its own
  use cases, then its classes and components, whichever was made first.
  Each row has the element's icon, its path from the project's root and the word for its kind; a path
  too long for the row loses its front and is whole on hover and to a screen reader. Enumerations, data
  types, primitive types, associations, objects, profiles, stereotypes, template parameters, actors and
  the UML library are not listed, and `diagram.add` refuses each, saying what a diagram may be of. An
  association class without a name reads by its ends, "Desk → Loan", as the question before a deletion
  calls it; its row in Models shows only the icon. Where two whole
  paths of one kind read the same, the holders that are of different kinds say theirs: "Rooms (Class)"
  beside "Rooms (Package)". Association classes without a name between classes of the same names say
  which classes, "Services::Desk → Shop::Loan", and two between the same classes are numbered in the
  order of Models, "Desk → Loan (1)" and "Desk → Loan (2)". So is one that would then read like another
  row: beside a class whose name is "Rooms (Class)", with a class Chair in it, the class Chair in the class
  Rooms reads "Rooms (Class) › Chair (1)".
- UC-10: typing in the open list narrows it, each word looked for in the path and the kind as the row
  shows them, so `library shop` and a pasted "Library › Shop" find that row; the project's name alone
  finds the project's row alone. Text composed by an input method, as for Japanese and Chinese,
  filters while it is composed. Backspace widens the list, and "No matches" says when nothing is left.
  Up, Down, Tab and Shift+Tab go through the rows, Enter picks the one reached, also once the wheel
  took it out of sight, Escape closes the list alone, and Space types. The wheel scrolls it.
- UC-11: the closed field reads "Desk · Class", with the path after it only where another element of
  that name and kind is listed.
- UC-12: the dialog starts with the element selected in Models or on the canvas, or the nearest one
  holding it that a diagram may be of: an attribute's class, an object's package. A card or a line that an
  agent selected by its own id counts as the element it shows.
- UC-13: the question before elements are deleted, one or several, names each use case diagram that
  goes with them and with what they take along, such as a nested class, once; one without a name is
  "Unnamed diagram". It is the same whichever way they are deleted: in Models by the key or the row's
  menu; on the canvas by a card's menu, by Shift+Delete with one card or several selected, or by the
  menu of a generalization's line with cards selected beside it. A screen reader reads each of its
  lines. One undo brings all back. A package inside another hands its diagrams up, and the question
  names none.
- UC-14: what the question says is what the removal does, whatever is selected together, as it is read
  from the removal itself: a generalization set that goes with its last line is named, in the question or,
  where nothing else is a reason to ask, in the message after; what a package holds is said to move only
  where it moves, and packages of one name that hand something up or take it are shown with their paths,
  in the question and in the message after; what is refused for one of them goes when what keeps it goes
  too, and what stays refused is said at once, not after a question. When the model changes while the
  question stands, so that the removal does something else by now, Delete says that and removes nothing
  yet; any other change is no matter. Asking changes nothing: a list an agent reads page by page goes on
  after it.
- UC-15: a key or a menu of a diagram acts on what is selected on that diagram. What an agent selected
  that only another diagram shows stays, and so does a generalization set whose label the diagram no longer
  draws: the label stands by the lines the diagram draws, and one with none there has no label. Delete in
  the menu of a generalization's line takes the line also when a note, a note's link or a slot's path is
  selected with it, and leaves these. Generalizations selected with a note form no set: the key, the menu
  and Properties refuse it with the same reason. A note's link makes no difference to them.
- UC-16: a question longer than the window scrolls, by the wheel and by Page Up and Page Down, with its
  title and its buttons in sight. Every question starts at its first line, wherever the last one was left,
  and so does one that is asked again because the removal does something else by now, though it may read
  the same: something more in a package moves up with the rest of it.
- UC-17: when the context chosen is removed while New diagram is open, by an agent or by an undo, the
  dialog keeps the name, its Context reads "Choose a context" and it says "Desk was removed. Choose another
  context.", with the path and the kind where another element listed has that name or is numbered so
  ("Chair (1)", UC-9). Create and Enter make
  nothing, no package either, and give the keyboard to Context; choosing another takes the message away. An undo
  that brings the element back lists it again and chooses nothing. One moved or renamed stays chosen, and
  the name suggested goes along with a new name, the first one of an association class without a name
  too. What is selected in the name suggested stays selected, so typing over it replaces the new name; while
  a character is composed there the name waits, and goes along once that is called off. The project's own package, taken back by an undo, stays
  chosen as the one still to be made. The other two kinds take a new schema or package.
- UC-18: Properties of a use case diagram say its kind, its name and its context, the element it is of, by
  its path and kind as New diagram lists it. The context is read only and follows every rename, move and
  undo. Show in Models goes to the element's row, however Models is folded, filtered or scrolled, and the
  keys are the tree's then, as after a click on the row. It is left out for a kind of element that Models
  does not list, and for an element behind more than Models draws at once, such as a class after 2,000
  others in one package.
- UC-19: actors in Models (AR-1071). A package's actors are rows after its packages and before its
  classes, with a person's icon. New ▸ Actor on a package and **+** make `Actor 1` or the next free
  number with its name open; F2 renames, Delete deletes. One an agent adds shows at once, a folded
  package opening for it. A name blank or taken by another actor of the package, whatever its case, is
  refused under the field, which stays open. The filter and the search find an actor, the search with
  "Actor" and its whole path, its list as wide as the longest one needs; only a path that the window has
  no room for is cut, at its front, and is whole on hover. No list of types, classifiers or owners offers
  one.
- UC-20: an actor in Properties and moved (AR-1072). Its panel shows its name, `Actor · ` with its
  package's whole path, then Description, Name and Owner. Owner lists every package by its whole path, narrows as it is typed
  into, and moves the actor to the one picked. Its row in Models dragged onto a package does the same, and onto a
  class it goes into that class's package; a profile's row and another actor's take no drop. The actor
  keeps its id and its description, and each change is one undo step. A name blank or taken, and a move to
  a package that has an actor of the name, are refused with the reason at the foot of Properties, or under
  the tree for a drag. An agent does the same with `uml.actor.move` and `element.describe`, and the open
  panel follows. An open Owner list goes with its actor. In an earlier version, and while a branch is
  switched to, all of it is only read.
- UC-21: an actor on use case diagrams (AR-1073). Its row in Models dragged onto a use case diagram, or an
  agent's `diagram.place`, shows it there as a stick figure with its name under it, whole on up to three
  lines and then cut, and whole on hover. A name in any script breaks after a space or a hyphen, and a word too
  long for a line between two letters. A new figure has room for its name, and all new figures are of
  one size. The same actor goes on as many diagrams as wanted, once on each: dropped a second time, its
  figure is selected and brought into view, and the canvas says "Already on this diagram"; an agent's second
  placing is refused. Each figure has its own place, size and look; name, description, package and problems are the
  actor's, so a rename shows on every diagram at once. A note's link ends at the figure or, from below, at
  its name, and a click anywhere on it takes the link, also in the empty margin of the figure's node, which
  begins right beside each line of the name. Links go by the lines the name is reckoned to take, so
  under a name in Arabic, which can need fewer, a line from below ends one or two lines lower. What else shows through that margin, another figure, the letters of its name or a note, is
  taken there too, whichever was placed later, and elsewhere in it the figure. Zooming and dragging never break a
  name anew. A double click on the figure's name, F2 on the one
  figure selected, and Properties all rename, and a name taken or blank is refused under the field, which
  stays open until Escape or until its diagram stops being shown (UC-22). Delete takes the figure off its
  diagram and leaves the actor in Models; Shift+Delete and "Delete from the model…" in the figure's menu ask
  first when the actor stands on a diagram, and take it off all. Each of these is one undo step. After a click on
  a row of Models, and while a menu is open there, the keys act there and never change the diagram behind it, though
  the canvas was clicked before. What is selected without a row in Models, such as a note or a note's link, has
  them on the diagram (UC-23). Collapse all, Expand all and a row's arrow take no keys: after a click on a figure,
  Delete still takes it off the diagram. A structure diagram and an ER diagram refuse an actor aloud.
- UC-22: what is typed on a diagram ends when the diagram stops being shown (AR-1083), a name, a note's text and a
  class's member alike. That is when another diagram, a skill's tab, a tab with Effective contents or a version's
  details takes the diagram's place, when its tab is closed, the last one too, and on the way to Home or another
  project. Text that fits is taken as one undo step, so Save holds it and closing the project asks about it. Refused
  text is dropped, and the reason stands at the top left of what shows then, after Home or another project once the
  project shows again. When a step skipped a version that can't be shown, the reason stands above the toolbar of the
  version it went to, over the words that say so, and goes back to current work without them. A double click on what
  shows next leaves the reason there. It goes when another tab opens or
  when the next name, note or member is opened for typing, a name in Models too, or as Name in Properties is typed. A
  skill's tab starts lower while the reason needs more than one line. The field does not open again with its diagram.
  An n-ary association or a link still being drawn ends too. A member's type menu closes with its field. When an agent
  removes the diagram or takes the figure off it, the text is taken as well, and with the element it goes unsaid. While
  another version loads, the text waits and is taken into current work; after a switch to another branch or a Restore
  it is not written, and the notice quotes it, also when its field, on the diagram or in Models, is still open as
  the switch or the Restore ends, which closes it. While a field is open, another version cannot be picked, "Finish or
  cancel your edit first.", and a name, a note's text, a member or an editor of Properties that is out of sight is
  shown again: the diagram moves to it, or Models or Properties opens. While a mouse button is down, it waits until the
  button is up, so a card dragged then stays under the mouse. The message goes as soon as nothing is being edited,
  dragged or drawn and no dialog is open, however it ended, over a skill and a version's details too, and does not come
  back with the next edit. A field behind the minimap, the toolbar or the message is brought clear of them, as far as
  there is room. Ctrl+Z in an open name field undoes only what was typed since it was opened for this element.
- UC-23: what is selected decides whether the diagram or Models gets the arrows, Enter, Delete, Backspace, F2 and
  Select all (AR-1083). After a click in Models or in its filter, or typing there, its selected row gets them, also
  when the diagram shows the element. They stay there when the row is folded away: Delete, Backspace, F2 and Enter do
  nothing then, and an arrow selects the first row. Several figures, a note, a note's link, a line without a row
  there, and an element whose row the filter hides leave them to the diagram. With nothing selected, Enter still
  finishes a drawing after a click beside the rows, and Select all needs a click on the canvas first. What the search
  or an agent selects on the diagram needs no such click, also after a skill's tab. An element that the open diagram
  does not show has the arrows, Delete and F2 in Models once the search finds it, also after a click in Properties,
  and once an agent selects it unless the canvas was clicked last: then they do nothing. While a skill shows, the
  element selected has them in Models. While Effective contents show, it has them there too unless the canvas was
  clicked last, which then says that they are read only. What Delete took off its diagram stays in the model when
  Delete is pressed again, until Models is clicked. While a menu or the colour picker of the right panels is open,
  Chat's included, or More tools or More of the toolbar, no key reaches the diagram or the rows. While another menu of
  the toolbar is open, such as the relationships, none reaches the rows. With More, the colour picker or Chat's agent
  and model open, Select all in the Edit menu and its shortcut still select everything on the diagram; with More tools
  open they are off. A menu that no longer shows holds no keys: with the colour picker left open and Properties opened
  by keyboard, Escape still gives up the card of a new attribute, and Select all in the Edit menu still selects.
  Escape closes the menu with the agent and model of Chat, as it closes More tools. With both open, the first Escape
  closes only More tools. A menu stays open behind the search, the version list and a dialog, and closes once a result
  is chosen in the search or a diagram is created, so what is selected then has the keys. A dependency that asks for
  its new supplier, or a link that asks for its association, keeps its question and the keys through a choice in the
  search or by an agent: Delete, F2 and the arrows then do nothing until it is answered or put away with Escape. F10
  and Escape after it leave an open menu open, and Backspace then still deletes in the code of the colour picker. Tab
  that only passes the filter of Models leaves the keys where they were. Enter held down on another control, such as
  the filter, the search, Name in Properties or a row of a menu, opens no name in Models. A click on a dialog, on the
  dimmed window around it, on the list of the search or of the versions, on the menu of a row of Models, or on the
  title strip and the header with its search, version and Settings leaves the keys where they were.

- UC-24: a new actor made on the diagram (AR-972). The Actor tool of the toolbar and Actor in the Model menu are
  one tool; Escape before the click puts it down. A click opens New actor, with a free name such as `Actor 1`
  selected and the package the diagram is of, or the nearest one around the class or other element it is of. Until
  Create nothing is made. Create makes the actor in the package chosen and its figure in the middle of the click,
  in one undo step, selects the actor and goes back to Select. A person and an external system are made alike,
  and the form asks for no kind. The list of packages has every package by its whole path, narrows as it is typed
  into, scrolls, and works by the arrows and Enter; Escape in it closes only the list. The name suggested stays
  free as the package changes or an agent takes it, and a name typed is never replaced. A name blank, or taken by
  an actor of the package, before the click or meanwhile, is refused under Name, which gets the keyboard, a taken
  one with the hint that the actor there can be dragged in from Models. Escape and Cancel make nothing and give
  the canvas the keyboard, and a click beside the form does nothing. What an agent does leaves the form open: when
  it opens another diagram, Create still puts the figure on the one clicked; when it removes the package chosen,
  the form names it and asks for another; only when it removes the diagram does the form close, and the canvas says
  so. While the project is busy, Create is off and the form says why. The form stays, with what was typed and the list
  of packages as it was, when another branch or a restored version takes the model's place: it goes on in that model,
  asks for another package when the one chosen is not there, and closes with the same words when its diagram is not.
  Another project and Home show without it, and its own project has it again. An older version is shown without it,
  and current work has it again.
- UC-25: use cases in Models (AR-973). A use case has one row, under the package, classifier, component, actor or use case that
  owns it, at any depth, with the ellipse as its icon: after a package's actors, and before a class's nested
  classifiers and members. New on a package and New inside on every other element that may own one offer Use case,
  also where nothing nests: an enumeration, a data type and a primitive type list the four nested kinds greyed with
  the reason. **+** makes one in the package of what is selected. The name is ready to type, `Use case 1` or the next
  free number; one that another use case of the owner has, in any case, is refused under the field, and one that a
  class or a use case elsewhere has is taken. The search
  finds one by its name, with `Use case · ` and the path of every owner. The question before an owner goes names the
  use cases that go along; a package hands its own up. A dragged row goes onto a use case diagram (UC-27) or onto
  the row of an owner (UC-29). In a low window the rows of the
  menus of Models get lower, down to 24, and before they would get lower still New inside leaves its heading out and the
  menu stands nearer to the window's edges, so that all of them show.
- UC-26: a use case in Properties, and what an agent does with it (AR-973). The panel shows the name, the
  description, the owner with its kind and path, which another is picked for there (UC-29), and the subjects, each a
  row that selects it, added and removed there (UC-38). An agent moves it to another owner and sets its subjects too, and the panel,
  the row and a use case diagram of it follow. A change of it is one row, the use case's, under Working changes and in a comparison.
- UC-27: a use case on use case diagrams (AR-973). Its row in Models dragged onto a use case diagram, or an agent's
  `diagram.place`, shows it there as an ellipse of 240 by 92 with its name in the middle, whatever owns it, once on
  each diagram: dropped a second time, its ellipse is selected and brought into view, and the canvas says "Already on
  this diagram". A UML structure diagram refuses it in a sentence. Neither its owner nor its subjects change. The name
  goes on as many lines as fit inside the curve and then ends in "…", whole on hover, in any script, and no size of the
  ellipse and no zoom loses it or breaks it anew. The place, the size, the fill, the border's colour and width and the
  text's colour belong to that one ellipse; the name is the use case's, so a rename shows on every diagram at once.
  What lies beside the curve is the canvas's for a click, a drag, the menu, a frame, a hover and a drop alike, and what
  else shows there, a note or another figure, is taken there. A note's link ends at the curve. A double click, F2 and
  Properties all rename. A name taken or blank is refused in the ellipse, with the reason on a card of its own under the
  field, or above it near the canvas's lower edge, the toolbar and the minimap. Delete takes the ellipse off its diagram;
  Shift+Delete and "Delete from the model…" ask first and take it off all, with the use cases inside it. A move to
  another owner leaves every ellipse and every link of a note as it is. Each of these is one undo step. Arrange lays
  ellipses and actors out. An earlier version shows its ellipses to look at only, and a comparison draws an ellipse as
  it was and as it is.
- UC-28: a new use case made on the diagram (AR-973). The Use case tool of the toolbar, an ellipse beside the actor,
  and Use case in the Model menu are one tool. A click opens New use case, the form of UC-24 with Owner in place of
  Package: whatever UC-24 says of the tool, the name, the refusals, the keys, the list, an agent beside it and a model
  that takes another's place holds here too. Owner lists the packages and every classifier that may own a use case, a
  class, an interface, an enumeration, a data type, a primitive type, an association class, a component, an actor and a
  use case, each with its icon, its whole path and its kind; two of one path and kind say what their holders are, "Rooms
  (Class)" beside "Rooms (Package)". Typing looks in the path and in the kind. It starts as the nearest package, never
  as a class, also on a diagram of a class. Create puts the use case under its owner in Models and its ellipse of 240
  by 92 in the middle of the click, in one undo step, and selects it. Under Owner stands Subject (UC-38).
- UC-29: a use case moved by hand (AR-973). Owner in Properties opens the list of UC-28. Here it starts at the owner
  the use case has, and those that cannot own this one stand last, each with its reason in a word or two, and can be
  picked all the same. A row dropped in Models on a package, a classifier, a component, an actor or another use case
  proposes that owner, its frame amber where it is refused; a drop on its own owner does nothing. Either way the dialog Move opens
  and nothing has moved. It names the use case, the owner it has and the new one, and says which subjects stay and
  what deleting the new owner would do to the use case: a classifier or a component takes it along, from as many diagrams as show it
  and with the use cases inside it, a package hands it up, or cannot be deleted while a use case above has its name,
  and the root is never deleted; anything else that would have the deletion refused adds "For now, something else
  keeps … from being deleted." The sentences on the deletion are drawn to their last word in every language and
  window: when the words do not fit, the subjects give way to their number, then a package above of the same name to
  "the package around it", then the names are cut; the hover has all. Another owner is picked there, and the words
  follow. Move is one undo step: the row stays selected and in sight under its new owner, and the keyboard is back
  where it was. For the use case itself, one inside it, a name taken, a stereotype inside it that would lose its
  profile and an owner removed the dialog is "Cannot move", with the reason and Choose owner, which opens the list.
  Escape and Cancel leave the model, the undo list, the selection and Models as they were; a click beside it does
  nothing. An agent's change shows at once; when it removes the use case the dialog closes with a notice, and another
  branch or project closes it.
- UC-30: components in Models and in Properties (AR-974). A component has a row among the classifiers of its package,
  in the order made, with an icon of its own, and opens onto the use cases it owns. New on a package and **+** offer
  Component: `Component 1` or the next free number, its name open. It shares the names of the package's classifiers,
  whatever the case, in both directions: a class cannot take a component's name either. Properties show `Component · `
  with its package's path, Name, Owner, Description, the use cases it owns and those it offers, each a row that
  selects it. Owner lists the packages alone, as an actor's does, and a row dragged onto a package, or onto a class
  for that class's package, moves it in one undo step; what it owns and offers, its description and its diagrams stay.
  A taken name refuses the move with the reason. Use cases are made in it and moved into it and out of it (UC-29), it
  is a subject of others and the context of use case diagrams. It nests nothing else. Lists of types, of an object's
  classifiers, of constrained elements and of ends have none. Its row dropped on a use case diagram shows it there
  (UC-35), and on any other canvas it is refused.
  Deleting it takes its own use cases, with their ellipses, and its diagrams, which the question names, and what it
  only offers stays; deleting a package hands its components up. The search finds one as `Component · ` and its path.
  No relationship is made with one: an actor or a use case at the other end is refused as what UML allows and Archforge
  does not make, anything else as a component. An association with an actor or a use case that a file has stays while
  the component is renamed, described and moved, and goes with it, counted in the question (UC-31).
- UC-31: an actor associated with a use case (AR-977). An agent makes the association with `uml.association.add` from
  either of the two, once for each pair, and moves either end or both with `uml.relationship.reconnect`. Its line is
  UC-32 and its Properties are UC-33; Models has no row for it yet. The question before an actor, a use case or an
  owner of one is deleted counts it among the relationships that go along, and one undo brings all back. Two
  associated use cases, which only a file made elsewhere has, never get a subject in common.
- UC-32: the line of such an association on a use case diagram (AR-977). The Relationship tool stands after Use case
  and shows a plain line; its chevron and the Model menu offer Association alone, and what is chosen on a structure
  diagram stays apart. A drag from an actor to a use case, or back, makes the association and its line in one undo step
  and selects the line: solid, straight on a new diagram, without a mark at either end, from a stroke of the stick
  figure or its name to the curve, at most 4 px from either at 100%. With the tool taken a press on a figure starts a new
  line also where another line ends, and another diagram puts the tool down. The handle
  beside a selected figure draws one too. While dragging, a solid line and a frame say that letting go works, a dashed
  one that it does not, and the words above the canvas say what letting go does or where the line may end. A pair
  associated already gets no second association: its line is selected, or drawn where the diagram shows none. Let go
  on anything else, nothing is made and the canvas says why. An end moves onto another actor or another use case by its
  handle, the selected line's where several meet; elsewhere the line stays. It is selected, bent once it is
  right-angled, drawn during that drag where letting go leaves it, given a look, named, linked to a note, taken off
  the diagram and deleted as a line between two classes. A figure dragged in from Models brings its lines, `diagram.place` does not.
  `diagram.connect` refuses an association that ends at a class or a component and says why, and
  `diagram.connect-all` leaves it out; one of two use cases, which only a file made elsewhere has, is drawn.
- UC-33: Properties of such an association (AR-977). Relationships · n in Properties of an actor and of a use case
  lists them, each row with the icon and the name of the other end and the word Association, and a row selects the
  association, as a click on its line does. Its Properties show Name, Actor and Use case with their whole paths, and the sentence "Member participates in Lend a book." The
  arrow beside a select goes to that element and brings it into view on the open diagram. Each list holds every actor
  or every use case, those of a pair that exists last and marked "associated already". Once another is picked the
  sentence starts with "After Apply", or the reason of a refusal stands there, and Cancel and Apply act. Apply moves one
  end or both in one undo step, and the line with them; a diagram that does not show the new end loses the line.
  Below the buttons stands that an end of the line can be dragged too. Escape, Cancel and another selection give the pick up; another version or branch is
  refused with "Finish or cancel your edit first." When an agent removes an element picked, a notice says so, until
  the next pick, Apply or Cancel. It says "Choose again" where nothing is picked any more. The pick of the other end
  stays and can be applied. Cancel and Apply are in sight after every pick, in a low window too. A direction or an aggregation that a file gives shows as a sentence with a button that removes it. Roles
  and multiplicities do not show and are kept. Associations that only a file has, such as an actor with a class, stand
  in the same lists and show the Properties of an association between classes.
- UC-34: a use case that includes another (AR-978). An agent makes the include with `uml.include.add`, once for each
  pair and never in a circle, and moves either end or both with `uml.relationship.reconnect`. Its line is UC-36; Models has
  no row for it. The include just made is selected, and its Properties work as those of UC-33 do, from the same code: the
  title Include with the owner of the including use case, the selects Including use case and Included use case, each with
  its path and the button that goes there, "Reserve a book uses the behaviour of Check availability.", Cancel and Apply, and
  no name. Relationships · n of either use case lists it beside the associations, with a dashed arrow, the name of the
  other one and Include, or Included by at the one that is included, and a row selects the include. Each list has every
  use case; those that cannot be taken stand last with "itself", "included already", "includes it already" or "would
  create a cycle", and the pair that Apply makes counts, so that two picks turn an include round. Skills say that relationships carry none. The question before a use case
  or an owner of one is deleted counts it among the relationships that go along, and one undo brings all back. Working
  changes and a comparison name it "Reserve → Check" with the kind Include. A reason from a refused one names the use
  cases in the person's language.
- UC-35: a class or a component as a system boundary on use case diagrams (AR-974). Its row in Models dragged onto a
  use case diagram, or an agent's `diagram.place`, shows it there as a rectangle of 480 by 400 with square corners,
  «class» or «component» at its upper left and its name under that, and nothing else of it; a class inside a class too,
  whatever package holds it. An association class, an interface, a stereotype and every other kind are refused there,
  and a component on a structure diagram, a person in a sentence and an agent with the reason. Once on each diagram:
  dropped a second time it is selected and brought into view. It has no fill, so that the canvas shows through, until
  Appearance gives it one; an actor in it, and a boundary in it without a fill, is then drawn dark on a light fill and
  light on a dark one. It lies behind the actors, the use cases, the notes and the lines, whichever was placed first:
  they stay in sight and are clicked, dragged and renamed in it, and a click on its empty inside, or on its name, takes
  the boundary. Of two boundaries the larger lies behind the smaller, whichever was placed first, also while one is
  resized, in an earlier version and on each side of a comparison; two of one size lie in the order placed. It is
  dragged alone: what stands in it stays, except a figure that an agent nested in it with `parent`, which goes along, and
  off the diagram with it. The Actor, Use case, System boundary, Relationship and Note tools and a row from Models do in
  it what they do beside it. A line between an actor and a use case runs over it, in front of its fill and straight through it also
  where lines go around figures, and is clicked there; none starts or ends at it, it has no handle that draws one, and
  a line dragged over its empty inside finds what it does over the empty canvas. Its name is on one line and ends in
  "…" inside the rectangle, whole on hover and for a screen reader. A double click and F2 rename the class or
  component, with the reason of a refusal on a card of its own. As for every figure, the diagram moves by the shortest
  way until the name's field is in sight and clear of the minimap and the toolbar, and not at all where it is; of a field
  wider than the canvas its start and the caret are. It does so again as the name is typed, as the window gets smaller
  and as an agent moves the figure, but leaves a view that is scrolled or zoomed. The field never shows outside the
  canvas. Its place, size and look are this diagram's alone: what
  the class gains never changes its size, the card of the same class on a structure diagram stays as it is, and the
  other way round. No owner and no subject changes, and no relationship of the class is drawn or offered. Delete takes
  it off the diagram alone; Shift+Delete and "Delete from the model…" ask first. Each of these is one undo step. An
  earlier version shows it to look at only, a comparison draws it on both sides, and the minimap draws its outline.
  Arrange lays it out beside the other figures, and does not keep use cases in it yet.
- UC-36: the line of an include on a use case diagram (AR-978). The Relationship tool's chevron and the Model menu offer
  Association and Include, in this order, and the tool shows and keeps the kind taken, apart from a structure diagram's. A
  drag from the including use case to the included one makes the include and its line in one undo step and selects the
  line: dashed, an open arrow at the included use case, «include» beside its middle and never on the line. Where use cases
  stand over the middle, the word stands beside a part of the line that shows. As long as there is room it keeps off the
  use cases, off the names and end texts of other lines, whichever was drawn first, and off a boundary's border, keyword
  and name. A press on anything but a use case says at once where an include begins. The words while dragging say what
  letting go does. A pair that includes already gets no second include: its line is selected, or drawn where the diagram
  shows none. Let go anywhere but on a use case, nothing is made and the canvas says where it ends. Where a circle would
  close, a dialog "This would create an include cycle" shows the two use cases with an arrow, names the way
  back and says "No relationship was created."; Close, Enter and Escape close it and the keys are the canvas's again. An
  end moves onto another use case by its handle, and where that would close a circle the same dialog says "The
  relationship was not changed." A use case dragged in from Models brings its includes, `diagram.place` does not and
  says so, `diagram.connect-all` adds them. Lines between the same two figures run side by side, and each is taken where
  it lies; curved ones keep their marks at the ends, as between two classes and two entities. Arrange moves a use case
  aside that would hide an include between two others, where there is room. An include runs over a system boundary,
  between two use cases in it and out of it, and the boundary is empty canvas to it: one let go there makes nothing. A
  structure diagram refuses an include.
- UC-39: the use case to include chosen by keyboard (AR-978). With Include in hand and one use case of the diagram
  selected, Enter on the canvas or on the Relationship tool's button opens "Include a use case", with "From" and the name
  of the use case selected. Under "Choose the included goal" it lists the other use cases of the diagram by name, each
  with its owner; those included already and those that would create a cycle stand last with the reason and cannot be
  confirmed. The arrows, Page Up, Page Down and a click choose, typing narrows by name and owner, Enter and Include make
  what a drag makes in one undo step. Escape, Cancel and a click beside it make nothing, leave the tool in hand and give
  the keyboard back to the canvas or the button. Without another use case on the diagram a sentence says what to do.
  The choice is a use case, whatever an agent changes above it. When it goes, the dialog says so and waits; when the
  including one or the diagram goes, the dialog closes and the canvas says that nothing was included. With any other
  tool, or with no or several use cases selected, Enter does what it did. The Enter that keeps a name
  typed after F2, or that ends a filter, does only that, and the next one opens the dialog. While the tool's menu is open,
  or in the middle of a drag, Enter opens nothing.
- UC-37: a system boundary placed by the System boundary tool (AR-974), after Use case in the toolbar. Its chevron opens
  Existing system, New class and New component; the three are in the Model menu too. The tool keeps the choice, also on
  another diagram and after undo, shows its icon and says it in its name, "System boundary: New class". Escape before the
  click puts it down. A click with Existing system opens Choose a system: every class and component the diagram may show
  (UC-35), each with its icon, its whole path and its kind, in the order of Models. In a path too long for its row the
  owners and the name are cut in their middle, and no two rows read the same: what tells one from another stays, as far
  as the row has room. The whole path stands beside the dialog for the row that is reached, and on hover and for a screen
  reader for every row. Typing looks in the path and in the kind, whatever the case; nothing found and nothing there each
  say so and what to do. The arrows, Page Up and Page Down go through the list and Enter picks; what is reached is an
  element, whatever an agent adds or removes above it, and once it is removed itself nothing is reached. Picking places the
  boundary round the click, selected, in one undo step, or selects the one that is there and brings it into view. New
  class and New component open the form of UC-24 for a class or a component: whatever UC-24 says of the tool, the name,
  the refusals, the keys, the list, an agent beside it and a model that takes another's place holds here too. A name that
  any classifier of the package has is refused, with the hint to choose Existing system where this diagram may show what
  has it. Create makes the element and its boundary in one undo step. Escape, a click beside Choose a system, Cancel,
  another tool and another diagram make nothing; a click beside the form does nothing at all. The second click of a
  double click does nothing in a dialog that its first click opened, and nothing behind one that it closed. While the project is busy
  nothing is picked and the dialog says why. After a switch to another branch or a Restore the dialog stays with the text
  and lists what is there. When the diagram is gone, by an agent or with the switch, it closes and the canvas says so.
- UC-38: the systems that offer a use case, by hand (AR-975). **+** at Subjects in Properties opens Choose a system, the
  dialog of UC-37 on every class and component of the model; those that are a subject already or offer an associated use
  case stand last with the reason and cannot be picked. × in the row of a subject removes it. Each is one undo step, and
  the owner and every ellipse stay. While a diagram draws the use case inside that subject's boundary, × opens This
  subject cannot be removed yet: how many diagrams, each a row by its name and path, and what to do. A row opens its
  diagram with the use case selected and in sight; Close and Escape change nothing and put the keyboard back; the list
  follows the model, and the dialog goes with a sentence once it is empty. A use case is inside the boundary that the
  middle of its ellipse is in, its border included, the inner one of two, whatever node it is nested in. An agent is
  refused in the same way, by the names and ids of the diagrams. New use case has Subject under Owner: after a click in a
  boundary its system, the others and No subject last with the reason and not to be picked, and "The goal will be placed
  inside Kiosk."; after one outside all of them No subject, any system to pick, and "The goal will be placed outside the
  boundaries." Create makes the use case, its subject and its ellipse in one undo step, the ellipse moved to lie wholly
  inside, where it fits and no inner boundary is in the way. When the system or its boundary goes meanwhile, or the
  boundary moves, the form says so and Subject is what is around the place now. In an earlier version and while the
  project is busy Subjects are there to look at. Nothing else on the canvas sets a subject.

## How to get to it (user POV)

- The tab strip's **+** → New diagram → UML use case diagram → Continue.
- Diagrams explorer (left rail, first icon) → **+** beside "UML use case diagrams".
- An actor on it: drag its row from Models onto the canvas, or choose the Actor tool, or Model → Actor, and click
  the canvas for a new one.
- A use case: right click a package in Models → New ▸ Use case, or a classifier, a component, an actor or a use case → New inside
  … ▸ Use case. On a diagram: drag its row from Models onto the canvas, or choose the Use case tool, or Model → Use
  case, and click the canvas for a new one. The systems that offer it: **+** and × at Subjects in its Properties, and
  Subject in New use case. A line between an actor and a use case: the Relationship tool, or Model →
  Association, and drag from one to the other. An include: the chevron beside that tool → Include, or Model → Include, and
  drag from the use case that includes to the included one. To another owner: Owner in Properties, or drag its row onto that owner's
  row in Models.
- A component: right click a package in Models → New ▸ Component, or **+** in Models with something of the package
  selected.
- A system boundary: drag the row of a class or a component from Models onto the canvas, or choose the System boundary
  tool, what it shall do from the chevron beside it, or Existing system, New class or New component in Model, and click
  the canvas.
- Agents: `diagram_add`, `diagram_list`, `diagram_note` and `diagram_place` over MCP, and the `uml_use_case` and
  `uml_component` tools.

## Driving it with verify-archforge

Preconditions: a run with a project open (README, baseline). UC-3 starts from a project with no
package.

- The card and the root (UC-1, UC-3): `$V where workspace.tabs.add <w>` → `app_click`; `where
  workspace.new-diagram.type.uml.use-case` → click; `$V shot use-case-card` shows the third card
  chosen, its name whole, and "Step 1 of 2". `where workspace.new-diagram.continue` → click: "New
  UML use case diagram", "Step 2 of 2", Name and Context, both with the project's name. Click
  `workspace.new-diagram.create`: `document.inspect` gives `"undo": "Add diagram"` and the diagram in
  `diagram` and `tabs`; `$V exec uml.package.list '{}'` lists the root package.
  - `$V app engine.undo '{}'` once: `diagram.list` and `uml.package.list` are empty.
    `$V app engine.redo '{}'` once: both are back.
- The suggested name (UC-2), with packages `Sales` and `Billing` added through `uml.package.add`:
  open the details as above; click `workspace.new-diagram.schema`, then `.schema.1` and, opened
  again, `.schema.2`: Name reads `Sales`, then `Billing`. Press Shift+Tab and type ` 2`: Name reads
  `Billing 2`. Click `workspace.new-diagram.name`,
  `app_type` `Goals` (mode replace) and pick `.schema.1`: Name still reads `Goals`. Click
  `workspace.new-diagram.back`, then Continue: both are as they were.
- A new package (UC-3): pick the last row of Context, "New package", type `Support` and click
  Create: `uml.package.list` has `Support` and one undo takes it back with its diagram. The same
  with `Sales` typed is refused in the dialog (`workspace.new-diagram.notice`), and
  `document.inspect` gives the revision it had before. Pick the package Sales, remove it with
  `$V exec element.remove '{"ids": ["<sales>"]}'` and pick "New package" again: the refusal is not
  back, and Create makes the package.
- A refused Enter (UC-3), the same for the other two kinds: empty Name, press Enter ("Name the
  diagram"), then `app_type` `Goals` without a click: Name reads `Goals`, and Enter creates. Name has
  the keyboard whichever way the details open: click the `+` of the use case or ER diagrams with the
  mouse and type at once, and after a fresh launch press Enter on it as the first thing that opens the
  dialog. The `+` of the structure diagrams asks for the type first: go on with Continue, then type. Enter
  held down on a card stops at the details with nothing made. Tab, then Enter, from the name opens
  the Context list (`workspace.new-diagram.schema.0` is drawn) and makes nothing; Tab and Enter there
  pick a row, however often Tab is pressed, and never reach Create. A refusal goes with the next
  letter typed into the name, however it is typed, and with another Context
  (`workspace.new-diagram.notice` is drawn no longer). Enter, Space and Escape held down do what one
  press does: Enter on a row of the list picks it and leaves the list closed, Escape in the list
  closes only the list, Space on a group's `+` types nothing into the name.
- The group (UC-4): click `workspace.explorers.diagrams`; `ui.inspect` lists
  `workspace.diagrams.group.uml.use-case`, its `.add` and a row for each diagram. Close the
  diagram's tab (`workspace.tabs.<id>.close`) and click its row (`workspace.diagrams.row.<id>`): it
  is open again. Save, close and reopen (save-and-reopen.md): the row opens it again.
- The canvas (UC-5): `ui.inspect` lists `workspace.tools.select`, `.pan`, `.actor`, `.use-case`, `.relationship`,
  `.relationship-kinds`, `.note`, `.link`, `.grid` and `.arrange`, and no `.classifier`, `.package` or `.object`. Click `workspace.tools.note`, then the
  empty canvas, and type a text: `diagram.get` has one node. Drag the note, undo and redo: its `x`
  and `y` follow. Drag an interface, a package, an object and an object without a name from Models onto the
  canvas: each says "A diagram of this kind does not show <name>." on the canvas, the last one by
  what its row says, such as `: Order`, and `document.inspect` gives the same
  revision. `$V exec diagram.place '{"diagram":"<id>","element":"<interface id>","x":0,"y":0}'` is
  refused with nothing changed.
- Default and name (UC-6), on a package without a structure diagram: after a use case diagram is
  made, `$V exec uml.package.default.get '{"package":"<id>"}'` gives no default; the first structure
  diagram made then is `"state": "bound"`. `uml.package.rename` renames a structure diagram that has
  the package's name and leaves the use case diagram's.
- Agents (UC-7): `$V exec diagram.add '{"kind":"uml.use-case","element":"<package id>","name":"Goals"}'`,
  then `$V exec diagram.list '{}'` has it with `"kind": "uml.use-case"`.
- The Context list (UC-9 to UC-12), with packages `Services` and `Shop` under the root, a class `Desk`
  in each, a class `Drawer` nested in the first one (`uml.nested.add`), a class `Loan` in `Services`, an
  association class without a name from the first `Desk` to `Loan` (`uml.association-class.add`), an
  interface and an enumeration:
  - Click the first `Desk` in Models (`workspace.explorer.row.<id>`), then `workspace.tabs.add`, the
    use case card, Continue: Context reads "Desk · Class · <project> › Services", Name `Desk`. Select
    an attribute of it, or `Drawer`, and open the dialog again: Context has the class, or `Drawer`.
  - Click `workspace.new-diagram.schema`: `$V shot context-list` shows icon, path and kind on each row,
    no enumeration, and New package last. Scroll it with the wheel over the rows.
  - Type `desk`: four rows, the first `Desk`, `Drawer`, whose path has it, "Desk → Loan" and the other
    `Desk`. Press Down three times, then Enter: Context has the other `Desk`, and Name follows. Create, then
    `$V exec diagram.list '{}'`: the diagram's `element` is that `Desk`.
  - Open the list again and type the project's name and `shop`: the package `Shop` and its `Desk` are
    left. Take `shop` back with Backspace: the project's row alone is left.
  - Open the list again and press Escape: the list closes and the dialog stays. Escape again closes the
    dialog, and `document.inspect` gives the revision it had before.
- The context removed (UC-17), with `Loan` selected in Models and the details open:
  `$V exec element.remove '{"ids":["<Loan>"]}'`. Name reads `Loan`, `workspace.new-diagram.notice` says "Loan
  was removed. Choose another context.", and `workspace.new-diagram.schema` "Context: Choose a context". Click
  Create, then press Enter in Name: `diagram.list` and `uml.package.list` stay as they were. Remove one of the
  two `Desk` the same way: the message has its path. Pick another context: the message goes and Create makes
  its diagram. `$V app engine.undo '{}'` while the dialog asks: it asks still, and lists the element again. With
  `uml.class.rename` instead, Context and Name follow. The same with all of Name selected first: typed over,
  it reads what was typed alone.
- The question before a deletion (UC-13), with use case diagrams of the first `Desk` and of `Drawer`:
  select `Desk` in Models and press Delete, and again with its card on a class diagram through the
  card's menu (`workspace.canvas.menu.delete`): both say "2 use case diagrams go with it: …" with both
  names. Confirm: `diagram.list` has neither; `$V app engine.undo '{}'` once: both are back, and so is
  the class. Select its card and another with Shift held (`view.select` takes both ids too) and press
  Shift+Delete: "Delete 2 elements from the model?" says "2 use case diagrams go with them: …". Draw a
  generalization between two other classes, select it with `Desk` and right-click its line, then
  Delete from the model: the same question. Empty the name of a diagram in Properties: the question
  calls it "Unnamed diagram".
- What the question says (UC-14): put the only generalization of a class in a set
  (`uml.generalization-set.add` with the name `method`), select its line and press Delete: it goes at once
  and the message says "method had no other member and went too". Undo, apply a stereotype to the
  generalization (`uml.stereotype.apply`) and press Delete again: the question names the application and
  "1 generalization set goes with it: method.", and the message after it names the set too.
- Two diagrams (UC-15): draw another generalization on a second class diagram alone, open the first one,
  select both generalizations with `$V exec view.select '{"ids":[<first>,<second>]}'` and press Delete: the
  first goes, `$V app document.inspect` still has the second. Add a note with a link to a card
  (`diagram.note`, `diagram.link-note`), select the other generalization on its diagram and the link with
  Shift, right-click the line and take Delete: the line goes, the link stays. Undo, select the line and
  the note, and press Ctrl+Alt+G: no set is made, and the canvas says why. The line's menu shows
  the set actions disabled, with the same reason. Properties shows Create disabled, with that reason too,
  and leaves "Add to" out.
- A long question (UC-16): in a small window (on Linux `launch --size 900x420`), with two dozen use case
  diagrams with long names of one class, select the class in Models and press Delete: Page Down and the
  wheel bring the last line up, and `workspace.explorer.delete.confirm` stays where it is. Cancel there
  and press Delete again: the question starts at its first line. Scroll down, give the class one more
  diagram with `$V exec diagram.add` and take Delete: the question is there again, from its first line.
- A list read across a question (UC-14): `$V exec uml.object.findings '{"page_size":1}'` on a model with two
  findings or more gives a `next_cursor`. Ask before a deletion and cancel: the cursor still gives the next
  page.
- Kinds Archforge does not make yet, and a use case (UC-9): a project "Library" with the UML model Branches, the
  component Kiosk, a use case, an activity, an interaction and a state machine is written into an empty
  folder of the run by `ARCHFORGE_PREPARED=<folder> cargo test --locked -p archforge --test saved_model
  writes_the_prepared_project -- --ignored`. Open it from Home: Context lists each with its word.
  Create a diagram of Kiosk and of each other one, save, close and reopen: `diagram.list` gives the
  same. On Linux, where the run has no file dialog, make a project "Library" by clicks and close it, put
  the written `Library.archforge` in its place under the run's `home/Documents/Archforge`, and open it
  from Home's recent projects.
- What a diagram is of (UC-18): with a use case diagram of `Drawer` selected, Properties says "UML use
  case diagram" under its name, and Context the path to `Drawer` and "Class"; point at a path that is cut
  to read it whole. Rename `Desk` with `$V exec uml.class.rename`: the path follows, Name stays. Fold
  every row of Models, open Diagrams and press `workspace.properties.context.show`: Models opens with
  `Drawer` selected and in sight. The same by the keyboard, Enter held down for a second: no name opens,
  and Up and Down move the selection. Undo, then select the diagram again in Diagrams: its context has the
  old path. A diagram of Kiosk in the prepared project says "Component", and one of Shift, a state machine, has no
  Show in Models, as Models has no row for it.
- A name left open in Models (UC-18): press F2 on `Desk`, change nothing, open Diagrams and rename `Desk` to
  `Counter` with `$V exec uml.class.rename`. Show in Models from a diagram of it, and any other way back to
  Models, leaves it `Counter`, with no new undo step.
- Actors in Models (UC-19), with the package `Services` holding the class `Desk` and open in Models: `$V
  exec uml.actor.add '{"package":"<Services>","name":"Member"}'` and touch nothing: the row `Member`
  shows above `Desk`. Select it, press F2, type `Reader` and Enter: `$V exec uml.actor.list
  '{"package":"<Services>"}'` gives `Reader` under the same id. Right click `Services`,
  `workspace.explorer.contextMenu.newInside` → `.newInside.actor`: `Actor 1` with its name open; type
  `reader` and Enter: "There is an actor named Reader already." under the field, Escape keeps `Actor 1`.
  Press F2 on `Actor 1` and remove it with `$V exec element.remove`: the field closes. Delete on `Reader`
  takes it at once. Undo and redo each, then undo the deletion of `Reader` once more. Save, close and
  reopen: `uml.actor.list` gives `Reader` under the same id. Add an actor `Reader` to another package and
  type `reader` in `workspace.header.search`: two rows, each with `Actor · ` and its path; Enter selects
  one and shows its row. The same with Diagrams or Source Control open, or Models folded away: Models
  opens on the row, and a filter there that hides it goes. The filter stays for an element that a diagram
  shows. Enter or Space held down for a second on **+** opens its menu and adds nothing; Enter held on the
  row marked adds one, its name still open. One row at most is marked in the menus of Models, and Enter does
  that one: click **+** and press Enter, and nothing is added; point at Actor, then at the grey Folder, and
  no row is marked. Right click `Services`, rest the pointer on New ▸ and hold Enter for a second: its list
  shows with its first row marked, and nothing is made. With **+** open by a click, Shift+F10 closes it and
  opens the menu of the row selected. Give `Desk` an attribute: Shift+F10 on its row marks nothing, as
  **Delete from model** alone can be picked there, and Enter deletes nothing; Down marks it. In a window
  1440 x 400 with the interface at 120% and 130%, **+** on `Services` shows every row down to Folder beside
  its button, and a second click on **+** closes it with nothing added. With two
  `Interlibrary loan coordinator` in packages `Counter` under `Customer relationship North` and `Customer
  relationship South`, each row shows its whole path in a window of 1280, and the list grows to the left
  for it; a click near its left edge picks the row there. In a window of 800, the path of an actor in
  `Regional customer service centre for Hamburg` › `Interlibrary loans and returns` › `Reading room for
  the youngest` › `Counter` starts with `…`, ends in `Counter`, and is whole where the pointer rests. By
  the keyboard alone, with `Services` selected: Tab to `workspace.explorer.add`, Enter, Down to
  Actor, Enter: `Actor 1` with its name open. Select an object added to `Services`:
  `workspace.properties.description` is not drawn, and it is for `Reader` and `Desk`. The offscreen screen
  `workspace-actors` shows the rows and their icon. Last, in a new project with two actors and no class,
  `$V exec uml.generalization.add` with one as `specific` and the other as `general` says that the first
  is an actor.
- An actor's Properties (UC-20), in a window of 1280 x 800: packages `Services` with the class `Desk` and
  the actor `Member`, `Shop` with an actor `Clerk`, and `Counter` in each of `Work package 1.1 Customer
  service and collections for Europe` and `Work package 1.1.1 Customer service and collections for Europe`.
  Click `Member` in Models: `Actor · <project> › Services` under its name. Type a description and Enter,
  and a name and Enter: `uml.actor.list` gives both. Click `workspace.properties.actor.owner`: both
  Counters stand there with their whole paths, and typing `counter` leaves these two; pick the second, and `uml.actor.list` gives its path, while
  the closed field ends in `Counter` and reads whole on hover and in its accessible name. Rename `Member`
  to `clerk` and pick `Shop`: "There is an actor named Clerk already." at the foot, and the actor stays.
  Drag its row onto `Desk`, then onto `Shop` after renaming it back: it moves each time, one undo step.
  Drop it on `Clerk` and on a profile: nothing. By the keyboard: Tab from Description to Name and Owner,
  Enter, Down to a package, Enter. With the list open and a row reached, `$V exec element.remove` the
  actor and select another: the list is gone, and Enter opens it anew with nothing picked. `$V exec
  uml.actor.move` and `element.describe` on the actor whose Properties are open: the panel shows both at
  once. `uml.actor.move` with a class as `package` is refused, "is a class, not a package", and with a
  profile, "is a profile, not a package".
  Save, close and reopen: name, description and package are there. Save a version and change all three:
  Working changes has one row for the actor, marked C, and one for its description. Open the version: all
  read as they were, and none can be changed. With the keyboard, each of the three fields has an outline.
  While a branch switch runs, with the actor on both branches and another description on each: a switch
  is over too soon to type into, so stop the run's own Dolt server first (`kill -STOP`, the `dolt` whose
  parent is the `PID` in `run.env`), choose the branch, click Description and type. The panel is off.
  After `kill -CONT` the other branch has its own description and nothing to undo. The same with
  ctrl+alt+Left pressed while typing, and the server left stopped for over 30 s: the text typed before
  is kept, and Description has the keyboard again. The offscreen screen
  `workspace-actor-properties` shows the open list.
- Figures (UC-21), with the package `Services` holding the actor `Member` and the class `Desk`, and two use
  case diagrams of it, `Lending` and `Returns`: open `Lending` and drag the row of `Member`
  (`workspace.explorer.row.<Member>`) onto the canvas. `$V exec diagram.get '{"diagram":"<Lending>"}'` has
  one node with the actor's id as its `element` and `Member` as its `title`, and `$V shot figure` shows the
  figure with its name under it. Do the same on `Returns`. Drag the figure on `Returns`: `x` and `y` change
  there alone. Drag the row onto `Returns` again: "Already on this diagram", and it has one node still. Rename by a double click on
  `workspace.canvas.node.<node>.name`, then by F2 on the figure selected, then by Properties: each shows in
  Models and on both diagrams, and `$V app engine.undo '{}'` takes back one at a time. Type the name of
  another actor of `Services`: the reason stands under the field, and Escape leaves the name as it was. Type
  it again and click the other diagram's tab: no field stands there, the reason shows at the top left, and
  the name is as it was. Click the canvas, then the row of `Member` with the right button, and press F2 and
  Delete: the menu stays, no name opens on the canvas and the figure stays. With a note on the diagram, click the
  row of `Member`, press the search's chord, type the note's text and press Enter, then Delete: the note goes and
  the figure stays; undo.
  Press Delete on the figure: it is gone from this diagram, and `uml.actor.list` still has `Member`. Undo,
  press Shift+Delete and confirm: both diagrams are without it, and one undo brings both figures back where
  they stood. Drag the note's handle (`workspace.canvas.adorn.link`) onto the figure: a dashed line ends at
  the figure. Click the line right beside the figure, within the node (`workspace.canvas.node.<node>`), and
  press Delete: the link goes, the figure and the note stay; undo. Move the note under the figure: the line
  ends at the name. Rename the actor `Regional Administrator HR`, on two lines, and move the note down and to the
  right: the line ends right at the name, not at the edge of the node, and a note under the room beside the name is
  selected by a click there. Rename it `أمين المكتبة العامة` with `uml.actor.rename`, as `$V type` closes a field when a
  text begins with a letter of another script, such as Arabic or Cyrillic, and drag a corner in until each word has a line: they have 4, 7 and 6 letters from
  the top, and none runs out of the node. The app loads no font for Arabic or Hebrew, so each letter is a box; the
  tests in `apps/archforge/tests/uml_window/actor_figures.rs` check the letters themselves. Rename it
  `図書館の会員サービス担当者`, make its node 120 wide with `diagram.resize`, and zoom step by step: the lines stay as
  they are. Rename it back to `Member` and make its node 172 wide and 107 high again. With the note on a level with
  the figure, drag the line beside it: nothing moves. Place a second
  actor 100 units to the right of the first: a click on the first one's right hand selects the first. Name the
  first `Notification Coordinator` and the second `HR`, and put the second 125 units to the right of the first, so
  that its node lies over the last letters: a click on them selects the first. Rename the first back to `Member`.
  Double click its name and drag the lower right corner of its node down by 120 while the field is open: the field goes
  along under the feet and stands there when the button is let go; Escape, and undo.
  Drag `Member` onto a structure diagram and the row of `Services` onto `Lending`: "A diagram of this kind does
  not show <name>.", with the revision as before. An agent adds and places one in one step: `$V app
  engine.batch` with `uml.actor.add` and then `diagram.place` with `"element": "$0.id"`; one undo takes both.
  Save, close and reopen: both diagrams show `Member` where it stood.
- Typing that ends (UC-22), with the figures of UC-21, a second actor `Librarian` in `Services`, a note on
  `Lending`, a skill `Rules` open in its tab, and two class diagrams of `Services` open in theirs: `Classes` with
  the cards of `Desk` and of a second class, and `Result`, where `workspace.canvas.effective.toggle` was clicked.
  Save, so that there is a version to pick.
  - Text that fits: on `Lending` click the figure of `Member`, press F2, type `Reader` and click
    `workspace.tabs.<Rules>`: `ui.inspect` lists no `workspace.canvas.rename`, `uml.actor.list` gives `Reader`,
    and one `$V app engine.undo '{}'` gives `Member` back. Double click the note, type another text over its own
    and click the tab of `Rules`: `diagram.get` gives the new text. Press ctrl+s there, close the project and open
    it again: the note still has it. Type into the note once more, click the tab of `Rules` and then
    `workspace.header.project.0.close`: Archforge asks about the unsaved change. Cancel.
  - Refused text: on `Lending` press F2 on the figure of `Member`, type `Librarian` and press Enter: the reason
    stands under the field. Click the tab of `Rules`: no field, the reason at the top left
    (`workspace.canvas.notice`), and `uml.actor.list` still gives `Member`. Pick the saved version in
    `workspace.header.version`: it shows. Go back to current work and open `Lending`: no field is open.
  - The other ways: type the refused name again and leave by the tab of `Result`, by
    `workspace.tabs.<Lending>.close`, by the same with no other tab open, by a version under History
    (`workspace.explorers.source-control`, `workspace.versions.row.<hash>`) and by `workspace.header.home`. The
    field is gone each time and the reason shows, after Home once the project's tab is clicked. Double click the note
    then, type a text that fits, go Home and come back: the note has it, and no reason shows. With `--double` on
    the tab of `Rules`, of `Result` or of another diagram, on a diagram's row under `workspace.explorers.diagrams`
    or on a row of Working changes, the reason still shows. On the tab of `Result` no label of a result shows
    through it.
  - A member: on `Classes` click the card of `Desk`, press ctrl+Return, type `rating` and click the tab of
    `Rules`: `$V exec uml.class.get '{"class":"<Desk>"}'` lists `rating`. Again with `fee`, Tab and `Currency`, a
    type that does not exist: no `fee`, and the reason shows.
  - A drawing: on `Classes` choose **N-ary association** in the Relationship tool's menu, click both cards, then a
    version under History. **View this version** shows it, and back on `Classes` nothing is being drawn.
  - A field out of sight: on `Lending` type the refused name once more, press Enter and scroll the canvas until
    the figure is gone. Pick the saved version: "Finish or cancel your edit first.", the version does not show,
    and the field is in sight again. Escape ends it, and the message goes with it. The same with a name that fits
    in place of Escape. The same with the refused name on the row in Models and a click on
    `workspace.explorers.diagrams`: Models opens with its field. The same with
    `workspace.properties.attributes.add` on `Desk` and a click on `workspace.panels.skills`: Properties opens
    with the editor.
  - The message goes as its field goes out of sight: on `Lending` leave the refused name open, pick the saved
    version, and scroll the canvas until the figure is gone. `workspace.canvas.notice` goes, and the version does
    not show. Pick the version again: the message and the field are back. The same with
    `workspace.properties.attributes.add` on `Desk` and a click on `workspace.panels.properties`, which folds it.
    Escape ends each.
  - A field covered: on `Lending` double click the note, empty it and scroll the canvas until its field lies inside
    `workspace.minimap`. Pick the saved version and close the list with Escape: the message shows
    (`workspace.canvas.notice`), and in `ui.inspect` the rect of `workspace.canvas.note` meets neither that nor
    `workspace.minimap` nor the buttons `workspace.tools.*`. Pick the version again: the note stays where it is.
    Escape ends it.
  - Undo in the field: rename `Member` to `Reader` on the canvas and press Enter, select the figure of
    `Librarian`, press F2 and ctrl+z: the field still says `Librarian`. Type `X` and press ctrl+z: `Librarian`
    again, and never `Reader` or `Member`. Escape, and undo the rename.
- Who has the keys (UC-23), on `Lending` with the figure of `Member` and a note linked to it. `diagram.get` gives
  the places and `document.inspect` the selection.
  - No click on the canvas: open the project anew, open `Lending` from its row, and select the note with
    `$V exec view.select '{"ids":["<note>"]}'`. Down adds 1 to its `y`, Shift+Right adds 10 to its `x`, and Delete
    takes it off; undo. The same after a click on the tab of a skill and back, and with the note found by ctrl+k,
    its text and Enter. Select `Member` with `view.select` and press F2: `workspace.canvas.rename` opens. Escape.
  - After a click in Models: click the row of `Desk`, then select the note with `view.select`. The arrows move the
    note, no row of Models gets selected, and ctrl+a selects all that the diagram shows. Select the note's link
    the same way: the arrows change nothing, and Delete removes the link; undo. On Linux, **Select all** in
    `strip.menu.edit` can be chosen while the note is selected, and is greyed out after a click on the row of
    `Member`.
  - A row of Models: click the figure, then the row of `Member`. Enter opens `workspace.explorer.rename` and no
    `workspace.canvas.rename`. Escape, then Down: another row is selected, and the figure stays where it is.
  - A dialog: click the row of `Member` and press Delete. Click `workspace.explorer.delete.cancel`, then press F2:
    `workspace.explorer.rename` opens. Escape. Press Delete and click the dimmed canvas: the question stays. Escape,
    then Delete: the question comes again and the figure is still there. The same with Settings (ctrl+comma) and
    `settings.close`. Click the figure, press Shift+Delete, click `workspace.explorer.delete.cancel` and press Delete:
    the figure goes off the diagram; undo.
  - The header: click the row of `Member`, click `workspace.header.version` and press Escape, then F2:
    `workspace.explorer.rename` opens. Escape. Click the row of `Member`, click `workspace.tools.grid`, then F2:
    `workspace.canvas.rename` opens. Escape, and click the grid button again.
  - The filter: click the figure, click `workspace.explorer.filter`, type `Member`, press Enter, then Delete: the
    question comes (`workspace.explorer.delete.cancel`). Cancel: the figure is still there. F2 opens the name in
    Models; Escape. The same with Escape in place of Enter after the filter's text. Then type `Desk` as the filter
    with `Member` still selected, press Escape and Delete: the figure goes off the diagram and `uml.actor.list`
    still has `Member`; undo. Click the figure, click the note with Shift, type `Member` as the filter and press
    Enter, then Delete: both go off the diagram; undo.
  - A row folded away: click the canvas, then the row of `Member`, then `workspace.explorer.fold-all` until the row
    is gone. Delete, F2 and Enter: the figure stays, no name opens and no question comes. Down selects the first row.
    Click the figure, fold its row away again and press Delete: the figure goes off the diagram; undo.
  - A menu of Properties: on `Classes` click the card of `Desk`, then `workspace.properties.class.visibility`. Down,
    Delete and F2 change nothing on the diagram, and the menu stays open. Escape, then Down: the card moves.
  - A menu behind the search: click a card, open **More tools**, press ctrl+k, type the name of another card and
    press Enter. The menu is gone, and Down moves that card. The same with the agent and model menu of Chat.
  - A question: on a package diagram draw a dependency from a package to an empty spot, press ctrl+k, type the name
    of a package that no diagram shows and press Enter. Delete, F2 and Down change nothing, and "Create supplier"
    stays. Escape, then F2: the name opens in Models.
  - A drawing: on a class diagram with three classes choose **N-ary association**, click the three cards, click
    below the last row of Models and press Enter: `document.inspect` gives "Add n-ary association" as `undo`.
  - An element that no diagram shows: find it with ctrl+k and press Enter. F2 opens its name in Models, and after
    Escape, Down selects another row. The same after a click on an empty part of Properties, and with `Member`
    selected while the tab of `Rules` shows.
  - Effective contents: click the tab of `Rules` and then of `Result`, on which `Desk` stands as well, and select
    `Desk` with `view.select`. F2 opens its name in Models, Down selects another row, and Delete asks or deletes as
    from its row. Click an empty part of the canvas, select `Desk` again and press Delete: "Effective contents are
    read only; nothing was changed."
- The Actor tool (UC-24), with a use case diagram `Goals` of the package `Services`, which has the actor `Member` and
  the package `Rooms`, a package `Shop` with a package `Rooms` too, a class `Desk` in `Services`, and no tool chosen:
  - Click `workspace.tools.actor`, then an empty spot of the canvas: `workspace.new-actor.name` has the keyboard and
    `Actor 1` selected, and `workspace.new-actor.package` reads `<project> › Services`. `$V app document.inspect`
    gives the revision it had. `$V type "Librarian"` and `$V key Return`: `uml.actor.list` gives `Librarian` in
    `Services`, `diagram.get` one node more with its middle at the spot, `document.inspect` "Add actor" as `undo` and
    the actor as selection, and `workspace.tools.select` is the tool. One `$V app engine.undo '{}'` takes both back.
    The same with `Notification service`, on a canvas zoomed and scrolled: the same figure, at the click.
  - Click the tool and press Escape: no form opens on a click. Choose **Actor** in `strip.menu.model` and click: the
    form opens. Press Escape, open it again and click `workspace.new-actor.cancel`: nothing is made either time, and
    Shift and the arrows then move what is selected on the canvas.
  - Refusals: empty the name and press Enter, then type `member` and click `workspace.new-actor.create`:
    `workspace.new-actor.name.refused` says each, the second with "You can drag it in from Models.", and what is
    typed next goes into the name. Type `Clerk`, `$V exec uml.actor.add` a `Clerk` in `Services`, press Enter: the
    same refusal, and one `Clerk`.
  - The list: click `workspace.new-actor.package`, type `rooms`: two rows, `… › Services › Rooms` and `… › Shop ›
    Rooms`. Down and Enter pick the second, the form stays open and nothing is made; Tab goes on to Create, and Enter
    there makes the actor in the `Rooms` of `Shop`. Open the list again and press Escape: only the list closes. In a
    window of 1000 x 600 with 40 packages, scroll the list with the wheel: nothing under it moves, and Down and
    Enter pick the next row after the one the keys were on.
  - The suggestion: with `Actor 1` in `Services`, the form says `Actor 2`; pick `Shop`: `Actor 1`; `uml.actor.add` an
    `Actor 1` in `Shop`: `Actor 2`. Type `Guest` and pick another package: `Guest` stays. On a use case diagram of
    `Desk`, the package is `Services`.
  - An agent meanwhile: `$V exec element.remove` the package chosen: `workspace.new-actor.package.refused` names it,
    the field reads "Choose a package", the name stays, and Create gives the keyboard to Package. `$V exec
    view.open-diagram` another diagram: the form stays, and Create puts the figure on `Goals`. `$V exec
    diagram.remove` `Goals`: the form is gone, `workspace.canvas.notice` says "The diagram was removed, so no actor
    was made.", and `uml.actor.list` is as before.
  - Busy: pick the tool, stop the run's own Dolt server (`kill -STOP`, the `dolt` whose parent is the `PID` in
    `run.env`), open an older version (`workspace.header.version.row.<n>`) and click the canvas: the form is there,
    `workspace.new-actor.held` says "The project is busy" and Create is off. After `kill -CONT` the version shows
    without the form. "Back to current work" brings it back as it was, and Create works.
  - Another branch: pick the tool, stop Dolt the same way, pick another branch in **Versions ▸ Switch branch…**, click
    the canvas and type `Member`. After `kill -CONT` the form is there with `Member`, Create makes the actor on that
    branch, and the first branch has none. With `Goals` not on that branch, the form is gone and the canvas says so.
  - Another project: with a second project open in a tab, do the same, and before you click the canvas, click that tab.
    The app remembers the click. After `kill -CONT` the second project shows without the form. Click the first tab: the
    form is there with `Member` and the keyboard, Create works, and the second project has no actor.
  - Click the dimmed canvas, then type a name: it replaces the one suggested. Click there again: the form stays with
    the name. Open a name in place with F2, type a name that is taken and click the tool: the field stays with its
    reason, as with the Class tool.
- Without the window: `cargo xtask shot --screen workspace-new-diagram-use-case`, `-details` after
  it, `--screen workspace-new-diagram-context` for the open list, `-context-removed` for the context
  removed, `--screen workspace-delete-context`
  for the question, `--screen workspace-use-case-diagram`, `--screen workspace-actor-figures`,
  `workspace-use-case-figures` and `workspace-system-boundaries` for the figures, `--screen workspace-use-case-lines`
  and `workspace-use-case-line-dragged` for the lines, `--screen workspace-include-lines`, `workspace-include-dragged`,
  `workspace-include-cycle`, `workspace-include-target`, `workspace-include-properties` and `workspace-include-goal` for
  an include,
  `--screen workspace-new-actor`, `workspace-new-actor-name-taken`,
  `workspace-new-use-case`, `workspace-new-use-case-owners`, `workspace-new-use-case-inside`,
  `workspace-new-use-case-subjects`, `workspace-new-class` and
  `workspace-new-component-name-taken` for the form, `workspace-choose-subject` and `workspace-subject-depicted` for the
  dialogs of Subjects, and `workspace-system-kinds` and `workspace-choose-system` for the
  menu of the System boundary tool and its dialog, each in
  light and `dark`; the first with `--size 583x750` for the cards one above the other.

- The line (UC-32), with a use case diagram `Goals` that shows the actors `Member` and `Clerk`, the use cases `Lend a
  book` and `Renew a loan`, and a note:
  - Click `workspace.tools.relationship-kinds`: the rows `workspace.relate.association` and `.include`. Click the first,
    press on `Member`, hold over `Renew a loan`: a solid line, a frame and "Let go to associate this actor and this use case" in
    `workspace.canvas.gestureHint`. Let go: `document.inspect` gives "Add association" as `undo` and the association as
    selection, and `diagram.get` one edge. One undo takes both back, one redo brings both. The same from `Lend a book`
    to `Clerk`, with Association of `strip.menu.model`, zoomed and scrolled.
  - Draw between the same two again: "These two are associated already", the line is selected and `undo` is as before.
    `$V exec diagram.disconnect` its edge and draw once more: `undo` is "Draw association", and `uml.relationship.list`
    has the association once.
  - Let go on the other actor, on the note, on an empty spot and on the figure it began at: nothing is made each time,
    and `workspace.canvas.notice` says where the line may end.
  - Take the tool again after that refusal and hold over a use case: the hint stands alone, and `workspace.canvas.notice`
    is gone. Take it once more, press on the hand where the first line ends and let go on another use case: a second
    association, and the first as it was.
  - Take the tool and click another diagram's tab: `workspace.tools.select` is the tool that is on.
  - Give the diagram right-angled lines in **Appearance**, drag the middle of one 12, 20 and 30 px aside, also with the
    actor straight above and below: no line runs through a figure or leaves a hook at the ellipse.
  - Select the line and drag `workspace.canvas.line-end.source` onto `Clerk`: `uml.relationship.list` gives the same id
    with the other actor. Drag it onto a use case: the canvas says why not, and the line is where it was.
  - `$V exec uml.association.add` a class with a class, then `diagram.connect` its id on `Goals`: refused, "draws an
    association only when each of its ends is an actor or a use case".

- The line of an include (UC-36). The fast way: `uml.use-case.add` `Reserve a book`, `Find a copy`, `Look up a shelf` and
  `Check availability` in one package and `uml.actor.add` `Member`, then `diagram.add` a use case diagram `Goals` and
  `diagram.place` the five 300 apart and a note (`diagram.note`).
  - Click `workspace.tools.relationship-kinds` and `workspace.relate.include`. Press on `Reserve a book`, hold over `Find
    a copy`: a dashed line with an open arrow, a frame and "Let go to include this use case" in
    `workspace.canvas.gestureHint`. Let go: `document.inspect` gives "Add include" as `undo` and the include as selection,
    `uml.relationship.list` its ends and `diagram.get` one edge. One undo takes both back, one redo brings both. The
    same with Include of `strip.menu.model`, zoomed and scrolled, in both themes.
  - Take the tool again, as after every line, and draw the same: "Reserve a book includes Find a copy already", the line
    is selected and `undo` is as before.
    `$V exec diagram.disconnect` its edge and draw once more: `undo` is "Draw include", and the include is there once.
  - Let go on `Reserve a book`, `Member`, the note and an empty spot: nothing is made, and `workspace.canvas.notice` says
    "Drop the line on the use case to include". Press on `Member`, the note and an empty spot: it says "Draw an include
    from a use case to the use case it includes", and no line begins.
  - The circle: `$V exec uml.include.add` from `Find a copy` to `Look up a shelf` and on to `Check availability`, then drag
    from `Check availability` to `Reserve a book`. `workspace.include-cycle.said` names the two between, `.pair` has
    the arrow "Check availability → Reserve a book", and `.left` is "No relationship was created." Close it by
    `.close`, by Enter and by Escape: `revision` of `document.inspect` is as before, and Ctrl+Z at once undoes the last
    step. In German, and with `launch --size 1000x600` and names of 128 letters, `.close` stays in sight.
  - Select a line and drag `workspace.canvas.line-end.target` onto another use case: `uml.relationship.list` has the
    same id with the new end. Onto one that would close the circle: `.left` is "The relationship was not changed.", and
    the line is where it was. Onto one the use case includes already: the canvas says so.
  - Take the tool on a structure diagram: it shows the kind taken there, and back on `Goals` it is Include again.
    `diagram.connect-all` of a structure diagram adds no include.
  - While a drag holds over a use case, `element.remove` that one: the line follows the pointer, and letting go makes
    nothing. Take the tool again and have an agent add the same include while you drag: letting go draws its line.
  - Stand three use cases in a column 20 apart with an include from the first to the third: «include» is beside the part
    of the line that shows between two of them. Name an association (`diagram.label`) so that its name lies where the word
    would stand, once with the association placed first and once with the include: the word gives way both times.
  - Three use cases with the includes first to second, second to third and first to third, then Arrange: three arrows are
    in sight, none under the second use case.
  - Place a component as a boundary around two of them: an include inside it and one that leaves it are drawn over it and
    taken there, with the word off the border and the boundary's texts at any size of it. Let an include go on its
    border, its name and its empty inside: "Drop the line on the use case to include", and nothing is made. Nest two use
    cases in it with `parent` and drag the boundary: their include goes along. Drag a use case they include from Models
    into it: its includes come with it.
  - Two lines between the same two classes, and two between the same two entities, all curved: each keeps its mark.

- The use case to include by keyboard (UC-39), with the diagram `Goals` of UC-36 and nothing in hand:
  - By keys alone: Tab to the row of `Reserve a book` in Models and Space, Tab to `workspace.tools.relationship`, Enter
    takes the tool, Enter again opens the dialog, and `workspace.choose-target.search` has the keyboard.
    The rows `.choose-target.row.<n>` give each name with its owner. Press Down, type `shelf`, press Enter: one row of
    `uml.relationship.list` more, its line selected, "Add include" as `undo`, and Ctrl+Z at once takes it back.
  - Open it again by Enter on the canvas. Ctrl+Z, Delete, V, N, Ctrl+A and Ctrl+D change neither the model nor the tool.
    Escape: the dialog is gone, the tool is still in hand and nothing was made. The same with `.cancel`, and from the
    tool's button, which has the keyboard again.
  - With Include in hand and `Reserve a book` selected, press F2, type `Reserve an e-book` and press Enter once: the name
    is kept and no dialog opens. The next Enter opens it, "From Reserve an e-book". Escape, Ctrl+Z, then the same
    with the name left as it is. Open `workspace.tools.relationship-kinds` and press Enter: the menu stays and no dialog
    opens. F2, a name and Escape: the old name stays and the tool is put away.
  - `$V exec uml.include.add` from `Reserve a book` to `Check availability` and from `Look up a shelf` to `Reserve a
    book`: both stand last, "included already" and "would create a cycle". Reach each: `.confirm` is off with that reason,
    and Enter does nothing.
  - While it is open and `Find a copy` is reached, `diagram.unplace` the figure of a use case above it, and the choice
    stays. Then `element.remove` `Find a copy`: `.gone` says "The chosen use case is no longer on this diagram." and
    Enter does nothing. `element.remove` `Reserve a book`: the dialog closes and `workspace.canvas.notice` says that
    nothing was included. Open it again from another one and `diagram.remove` the diagram: it says so too.
  - On a diagram with one use case alone: `.row.none` says what to do, and `.confirm` is off.
  - In German and with `launch --size 640x400`, the keys, Cancel and Include are in sight.

- Use cases in Models (UC-25): a package `Services` with the class `Desk`, the enumeration `Kinds` and the actor
  `Member`. Right click `Services` (`workspace.explorer.row.<Services>`), `workspace.explorer.contextMenu.newInside` →
  `.newInside.use-case`: `Use case 1` with its name open; type `Lend a book` and Enter. The same on `Desk`, `Kinds`,
  `Member` and on `Lend a book` itself, each under its owner. On `Kinds` the menu has Use case, then Class, Interface,
  Enumeration and Data type greyed, and resting on one says why. On `Services` type `lend A BOOK` for a second one: the
  field stays with the reason under it, and `Desk` in its place is taken. `$V exec uml.use-case.list '{}'` gives all
  with their paths. Search one: `Use case · ` and its path; Enter opens every owner and selects its row. Shift+F10 on a row, by the keys alone, makes one too. Delete
  `Desk`: the question names its use cases; Cancel, then delete it and undo, and they are back under the same ids. In
  a window 1440 x 400 with the interface at 130%, **+** and New inside show every row.
- A use case in Properties (UC-26): click the row of one inside `Desk`. `Use case · … › Services › Desk`, Name,
  Description, Owner and `Subjects · 0`, with the sentence that no system offers it yet. Type a description and Enter,
  and a new name and Enter; `uml.use-case.list` has both. `$V exec uml.use-case.subject.add` with `Desk`: the row of
  `Desk` stands there at once, and a click on it selects `Desk`. `uml.use-case.move` to `Services` and to
  `Member`: the row, the owner and the path follow, the description and the subject stay, and each is one undo
  step. Make a use case diagram of it with `diagram.add`: its Context has the new path after each move. Save, close and
  reopen: all of it is there. Save a version, change one, and Working changes has one row for it. The offscreen
  screens `workspace-use-cases` and `workspace-use-case-new-inside` show the rows, Properties and the menu.
- A use case on diagrams (UC-27): packages `Services` and `Shop`, the class `Kiosk` in `Services`, a use case in each of
  the three, the actor `Member`, and the use case diagrams `Goals` and `More goals` with a note on `Goals`.
  - Drag each row (`workspace.explorer.row.<id>`) onto `Goals` and one onto `More goals`: an ellipse
    (`workspace.canvas.node.<node>`, its name the same id with `.name`) where the pointer was. `$V exec diagram.get` gives the node with
    the use case as `element`, `uml.use-case.list` the same owners as before. Undo takes one off, redo puts it back.
    Drag one again: "Already on this diagram", and its ellipse is selected. On a UML structure diagram:
    `workspace.canvas.notice` says "A diagram of this kind does not show Lend a book."
  - Rename: double click the ellipse, type `check A BOOK out` where its owner has that name, and Enter: the reason is
    on a card under the field, whole and readable on any fill, in both themes and at 50, 100 and 200 %. Just above the
    toolbar, the minimap or the canvas's lower edge the card is above the field. Escape, then F2, a new name and Enter:
    both diagrams, Models and Properties have it.
  - Look: in Appearance set the fill, the border's colour, width and the text's colour: the ellipse and its name on
    `Goals` alone.
  - Size: drag a handle to make it small, wide and tall. The name breaks anew inside the curve; a long one ends in "…"
    and the pointer on it shows it whole. Save, close and reopen: the same place, size and look.
  - Beside the curve: click a corner of the ellipse's rectangle: the diagram is selected. Drag there: a frame, and the
    ellipse stays. Put a note under that corner and click it there: the note. Drag a row to that corner: it lands there.
  - A note's link: Link note, the note, the ellipse: the dashed line ends at the curve, also after a move and a resize.
  - `$V exec uml.use-case.move` to `Shop`: `diagram.get` of both diagrams gives the same nodes and links as before.
  - Delete takes it off `Goals` alone. Shift+Delete names the use cases inside it and how many diagrams show it; undo
    brings all back. Arrange with several ellipses and actors: none covers another.
- The Use case tool (UC-28), with a use case diagram `Goals` of the package `Services`, which has the use case `Lend a
  book`, the class `Kiosk`, the enumeration `Kinds` and the actor `Member`, a use case diagram `Kiosk goals` of `Kiosk`,
  and in `Shop` a package and a class both named `Desk`, each with a class `Drawer`:
  - Click `workspace.tools.use-case`, then an empty spot: `workspace.new-use-case.name` has the keyboard and `Use case
    1` selected, and `workspace.new-use-case.owner` reads `<project> › Services · Package`. Type `Return a book` and
    press Enter: `uml.use-case.list` gives it in `Services`, `diagram.get` one node more of 240 by 92 with its middle at
    the spot, `document.inspect` "Add use case" as `undo` and the use case as selection. One `$V app engine.undo '{}'`
    takes both back.
  - The owner is a class: click `workspace.new-use-case.owner`, type `kiosk class`, one row `… › Services › Kiosk`,
    which Enter picks. Type a name and click `workspace.new-use-case.create`: the row is under `Kiosk` in Models, the
    ellipse is on `Goals`, and one undo takes both.
  - The list: it has `Kinds`, `Member` and `Lend a book` too, and no built-in type. Type `drawer`: `… › Desk (Package) ›
    Drawer` and `… › Desk (Class) › Drawer`. Type `use case`: the use cases alone.
  - On `Kiosk goals` the owner starts as `Services`, and not as `Kiosk`.
  - `$V exec element.remove` the class chosen: `workspace.new-use-case.owner.refused` names it with "Choose another
    owner.", the field reads "Choose an owner", and the name stays. `$V exec diagram.remove` `Goals`: "The diagram was
    removed, so no use case was made."
  - The refusals, Escape, Cancel, the Model menu, the busy project, another branch and another project as in the steps
    of the Actor tool, with these ids.
- A use case moved by hand (UC-29): packages `Services` and `Shop`, `Rooms` inside `Services`, a class `Desk` in both
  `Services` and `Shop`, the actor `Member`, the use case `Reserve a book` in `Services` with `Check the shelf` inside it,
  on two use case diagrams and with both classes as subjects, and another `reserve A BOOK` in `Shop`.
  - Properties: click `workspace.properties.use-case.owner`. `Shop`, `Reserve a book` and `Check the shelf` stand last,
    with "name taken", "itself" and "inside it". Type `desk`, then Down and Enter: a screenshot shows
    "Move Reserve a book", the owner it has (`workspace.move-use-case.current`), the class as the new one (`.owner`),
    and in `.note` both subjects with their paths and "will also delete this use case from 2 diagrams".
    `uml.use-case.list` gives the old owner still.
  - Pick `Rooms` in `.owner`: the note says that deleting `Rooms` moves it up to `Services`. Pick the root: it can
    never be deleted. Put a class `Desk` in `Rooms` too: for `Rooms` the note adds that something else keeps it from
    being deleted for now, and `element.remove` of `Rooms` is refused. Take that class away again. Then `.move`:
    `uml.use-case.list` has the new owner, the row is selected and in sight, `diagram.get` of both diagrams is as
    before, and one `$V app engine.undo '{}'` brings it back. Delete that owner and undo: what happened is what the
    note said.
  - Long names: three classes `Kiosk` in nested packages as its subjects, and a class with a name of 128 letters as the
    owner. At 640x400 the note gives "Its 3 subjects" and the whole sentences on the deletion; `ui.inspect` and the
    hover have every path.
  - Models: hold the row over `Shop`: an amber frame; let go: `.refused` says that `Shop` has a use case of that name, and
    `.choose` opens the list. Over `Rooms` the frame is the usual one. On `Services`, its owner: nothing.
  - Escape, `.cancel` and a click beside it: `document.inspect` gives the same revision, and the selection and the rows
    are the same.
  - An agent meanwhile: `uml.use-case.rename`, `uml.package.rename` on the new owner, `uml.use-case.subject.remove` and
    `uml.use-case.move` each show at once. `element.remove` the new owner: `.refused` says it was removed. Remove the use
    case: the dialog is gone and `workspace.canvas.notice` says "The use case was removed, so nothing was moved."
  - A switch to another branch: send `kill -STOP` to the run's own `dolt sql-server`, pick the branch in the header, and
    drop the row on another owner. The dialog says "The project is busy", and `.move` does nothing. `kill -CONT`: the
    dialog is gone with the switch, and `uml.use-case.list` has the old owner.
  - The offscreen screens `workspace-use-case-owners`, `workspace-move-use-case` and `workspace-cannot-move-use-case`
    show the list and both looks of the dialog.
- Properties of an association of an actor and a use case (UC-33): the project `kept` of the prepared files, or actors
  `Member` and `Guest`, use cases `Lend a book` and `Renew a loan` and two associations of `Member` by
  `uml.association.add`, one named `borrows`; a use case diagram that shows them, open.
  - `view.select` `Member`: "Relationships · n", a row `workspace.properties.associations.<id>` for each. Two with the
    same use case say their names on a second line, and two use cases of one name say their paths there. Click the row
    of `borrows`.
  - `workspace.properties.association.actor` and `.use-case` show the paths, `.said` "Member participates in Lend a
    book.", `.cancel` and `.apply` are off. Pan the canvas away and click `.use-case.go`: the ellipse is selected, in the
    middle of the canvas and its row in Models is open.
  - Back at `borrows`, click `.actor`, type `guest` and press Enter: `.said` starts with "After Apply", and
    `uml.relationship.list` is as before. Click `.apply`: the association keeps its id, name and roles,
    `document.inspect` gives "Reconnect relationship" as `undo`, and one undo brings `Member` back. Do it again with
    both selects, then with Tab, Space and Enter alone.
  - Pick an actor that is associated with the use case: it stands last in the list, "associated already", and
    `.refused` gives the reason in red. `.apply` leaves the model as it is.
  - With an actor picked, `uml.actor.rename` it: the sentence follows. `element.remove` it: "This changed while you
    were choosing, so nothing was written. Choose again." Pick a use case: the notice is gone. Pick an actor too and
    remove that one: "The actor you picked was removed in the meantime.", and the sentence still says what Apply does
    with the use case. `.cancel`: the notice is gone.
  - With an end picked, choose an earlier version in the header: "Finish or cancel your edit first."
  - `launch --size 1000x600`: pick an actor and then a use case. `.cancel` and `.apply` are in sight after each.
  - In an earlier version the selects are text, each named by its label and its path, as in "Actor: Services ›
    Member". `.cancel` and `.apply` are not there, and the arrows and the rows of Relationships still lead on.
  - Only in `kept`: `settles` has "It has a direction, to Member." with `.direction.remove`, `has a share in` the
    sentence on its aggregation with `.aggregation.remove`, each one undo step. `stands at` shows From, To and both ends
    with every control, and `helps with` its three ends by name.
  - The offscreen screens `workspace-use-case-association` and `workspace-use-case-actors` show both panels.
- Properties of an include (UC-34): `uml.use-case.add` `Reserve a book`, `Check availability`, `Find a copy` and `Renew a
  loan`, `uml.include.add` from the first to the second, which selects it, and from the second to the third.
  - `workspace.properties.include.including` and `.included` show the paths, `.said` "Reserve a book uses the behaviour
    of Check availability.", and `.cancel` and `.apply` are off. There is no `workspace.properties.name`.
  - `view.select` `Check availability`: a row `workspace.properties.includes.<id>` for `Find a copy` with the word Include
    and one for `Reserve a book` with Included by. A click on a row, and Enter on it, selects that include.
  - Open `.included`, type `renew` and press Enter: `.said` starts with "After Apply", and `uml.relationship.list` is as
    before. `.apply`: the include keeps its id, `document.inspect` gives "Reconnect relationship" as `undo`, and one undo
    brings `Check availability` back.
  - Open `.including`: `Find a copy` stands last, "would create a cycle". Pick it: `.refused` names the two use cases, and
    `.apply` leaves the model as it is. Pick `Check availability` there, "itself", and `Reserve a book` for `.included`:
    the sentence says the include the other way round, and `.apply` makes it in one undo step.
  - With both picked, `element.remove` one of them: the notice names which of the two was removed, and the other can
    still be applied. `.cancel`: the notice is gone.
  - The rest as for an association above: the arrows, an earlier version, `launch --size 1000x600`, and Tab, Space and
    Enter alone.
- Components (UC-30): packages `Services` and `Shop`, the class `Desk` in both, the actor `Member` and the use case
  `Lend a book` in `Services`.
  - Right click `Services` (`workspace.explorer.row.<Services>`), `workspace.explorer.contextMenu.newInside` →
    `.newInside.component`: `Component 1` with its name open. Type `desk` and Enter: the field stays with the reason
    under it. `Kiosk` in its place is taken, and the row stands after `Desk`. A new class of the name `KIOSK` is refused
    in the same way.
  - On `Kiosk`, New inside ▸ Use case, `Scan the book`: its row is under `Kiosk`. The menu has Use case alone.
  - Select `Kiosk`: `Component · … › Services`, Name, `workspace.properties.component.owner`, Description, and
    `Scan the book` under Owned use cases. `$V exec uml.use-case.subject.add` with `Lend a book` and `Kiosk`: the row
    is under Use cases offered at once, and a click on it selects it.
  - Move: pick `Shop` in Owner, then drag the row back onto `Services`; a second `Kiosk`, a class, in `Shop` has the
    move refused with its name. `uml.component.list` gives the same id, description and use cases each time.
  - Drag the row onto a structure diagram: "A diagram of this kind does not show Kiosk." On a use case diagram it
    stands as a system boundary (UC-35).
  - `$V exec diagram.add '{"kind":"uml.use-case","element":"<Kiosk>","name":"Kiosk goals"}'`, then Delete on the row:
    the question names `Scan the book` and the diagram; take it, and `Lend a book` is there without the subject. Undo
    brings all back under the same ids. Save, close and reopen: `uml.component.list` is the same.
  - The offscreen screen `workspace-component-properties` shows the rows and Properties, in light and `dark`.
- System boundaries (UC-35): the package `Services` with the class `Desk` (two attributes, an operation and a nested class
  `Drawer`), the component `Member services`, an interface `Payable`, the actor `Member` and three use cases, a structure
  diagram `Classes` with the card of `Desk`, and the use case diagrams `Lending` and `Returns`.
  - Put two use cases and `Member` on `Lending`, then drag `Desk` (`workspace.explorer.row.<Desk>`) onto it: a rectangle
    of 480 by 400 (`workspace.canvas.node.<node>`, its name the same id with `.name`) with «class» and `Desk` at its upper
    left, behind all three, and the canvas shows through. `Member services` beside it says «component». Drag `Desk`
    again from a place where its boundary is out of sight: "Already on this diagram", and it is in sight and selected.
  - Two boundaries one in the other, the inner one placed first, then the other way round, the outer one with a light
    fill, then a dark one: the inner one is in sight with its name in both appearances, and a click, a right click, a drag
    and Delete inside it take it and not the one around it. Resize the inner one until it is the larger: it goes behind
    while the button is down, and undo brings it back.
  - Drag `Payable` and `Services` there: each is refused with its name.
  - Press each use case and drag it, double click one and rename it: the use case answers, not the boundary. Click the
    empty inside: Properties shows the class. With `workspace.tools.actor`, `.use-case` and `.note` click inside: each is
    put down there. Drag the third use case's row inside. Link the note with a use case inside: the dashed line is in
    sight over the boundary.
  - With `workspace.tools.relationship` drag from `Member` to a use case inside, once with `Member` beside the boundary
    and once in it: the line is drawn over the boundary, also over a fill, and a click on it inside selects it. While the
    pointer is over the empty inside the hint says "Drop the line on a use case" and the boundary has no frame; let go
    there, nothing is made. A press on the empty inside with the tool says where a line begins, as on the empty canvas,
    and selects nothing. Give the diagram right-angled lines: the line still runs through the boundary. Drag the line's
    end onto the boundary: it stays where it was. A selected boundary has no `workspace.canvas.adorn.connect`.
  - Resize by each handle, to the smallest and to a wide one. `$V exec diagram.get` of `Returns` and `Classes` is as before.
    Add attributes, operations, a stereotype and a nested class to `Desk`, and rename it: the boundary has the same place
    and size with the new name, and the card on `Classes` grows.
  - Double click the boundary and F2: the name opens where it stands. An empty name and `member services` are refused
    under the field. A new one shows in Models, in Properties, on every diagram and under a use case's Subjects.
  - Scroll until only the empty inside of a boundary is in sight, its name above the canvas, left of it, and under the
    minimap, and double click there; then the same with F2, also with the boundary off the canvas:
    `workspace.canvas.rename` is in sight and clear, and the diagram moved no further than that took. With the name in
    sight it does not move. Make the boundary wider and higher than the canvas and do it from its middle: the start of
    the name and the caret show. Type past the edge, press Home and End: the caret stays in sight. Scroll away with the
    name open: nothing of it is drawn over Models or Properties; type a letter: it is back. The same once with an actor,
    a use case, a class's card and an ER table.
  - In Appearance set fill, border, width and text: this boundary alone changes, and an actor in it is read on a light
    and on a dark fill.
  - Delete takes it off `Lending` alone with everything in it left. Shift+Delete says how many diagrams show it; undo
    brings all back. Move `Desk` to another package: its boundaries stand. Save, close and reopen: the same pictures.
  - Right click it, press Tab and the arrows over it: no row, compartment, nested class or relationship is offered.
  - Lay a small boundary with a light fill over the first letters of a larger one that has none: the rest of that name
    keeps its ink, in both appearances, also with a dark fill.
  - The offscreen screen `workspace-system-boundaries` shows two boundaries, one with a fill and one under two lines.
- The System boundary tool (UC-37), with the packages `Services` and `Shop`, a class `Kiosk` in each, a component
  `Kiosk desk` in `Shop`, a use case diagram `Lending` of `Services` and a structure diagram `Classes`:
  - Click `workspace.tools.system-boundary-kinds`: the three rows `workspace.system-boundary.existing`, `.new-class` and
    `.new-component`, the first one ticked. Down and Enter take New class: the tool has its icon, and the pointer on
    it shows "System boundary: New class". Open `Classes`, whose tools are as before, and come back: the choice is kept.
    Choose each from `strip.menu.model` too.
  - Existing system and a click on the canvas: `workspace.choose-system.search` has the keyboard, and the rows
    `workspace.choose-system.row.<n>` give both `Kiosk`, each with its path, and `Kiosk desk` with Component. Type
    `SHOP kio`: two rows; `zzz`: "No class or component matches." Empty it, Down and Enter: that system stands at the click,
    selected, and `document.inspect` gives one step as `undo`. Undo and redo: the same node again.
  - Scroll the canvas until the boundary is out of sight, open the dialog and pick it again: no second node, it is in sight
    and selected, and the revision is as before.
  - With the dialog open, `$V exec uml.class.add` one above the row reached: Enter still takes the one that was reached.
    `$V exec element.remove` the one reached: no row is reached any more, and Enter does nothing until an arrow key has
    reached one. `$V exec diagram.remove` `Lending`: the dialog is gone and `workspace.canvas.notice` says "The diagram was removed, so no system was
    placed."
  - New class and a click: `workspace.new-class.name` has `Class 1` selected. Type `kiosk`: refused under the field with
    "Choose Existing system to place it."; with an interface of that name, without that hint. Type `Till` and press Enter:
    the class and its boundary, "Add class" as `undo`. One undo takes both, one redo brings both under the same ids. Add an
    attribute, and drag its row onto `Classes`: a card with the attribute. The same with New component.
  - Escape, `workspace.new-class.cancel`, a click beside the dialog, another tool and another diagram's tab: no element,
    no node, and `undo` as before.
  - Double click the canvas with Existing system where a row is going to lie, and once more beside the dialog's place: it
    opens and waits, and nothing is placed. Double click a row, and Create in the form, with the pointer over a boundary
    of the diagram: one boundary more, and no name is open behind the dialog. A double click on the boundary's name
    opens it, and one in the field Name marks a word.
  - Two packages with long names that differ only in the middle, in one a class and in the other a component of the same
    name, and two classes such as `Self-service kiosk 1 for returning books` and `… 2 for …`: no two rows read the same,
    and the whole path of the row that Down reaches stands beside the dialog.
- The systems that offer a use case (UC-38), with the packages `Services` and `Shop`, the use case `Lend a book` and the
  class `Desk` in `Services`, a component `Kiosk` in each package, and the use case diagrams `Lending` and `Returns`:
  - Select `Lend a book`, click `workspace.properties.use-case.subject.add`: `workspace.choose-subject.search` has the
    keyboard. Type `SHOP kio`, Down and Enter: its row `workspace.properties.use-case.subject.<id>` stands under Subjects
    with Component and its path, `document.inspect` gives "Add subject" as `undo`, `uml.use-case.list` the same owner.
    Open it again: that one is last with "a subject already", and a click on it does nothing. Escape: the same revision.
    Undo, redo, save, close and reopen: the subject is there.
  - Click `….subject.<id>.remove`: gone in one step, "Remove subject". Undo brings it back.
  - Put `Desk` and the use case inside it on `Lending` and on `Returns`, and add `Desk` as a subject. `….remove` on it:
    `workspace.subject-depicted.said` counts 2 diagrams and both stand in the list. Enter on the second: that diagram is
    open, with the ellipse selected. Drag it out, and do it again: one diagram. Delete the ellipse there, and `….remove`
    takes the subject.
  - Put a boundary of `Kiosk` inside that of `Desk` and the ellipse in it: the dialog opens for `Kiosk` alone. Drag the
    ellipse until its middle is out of it, and it opens for `Desk`.
  - With the dialog open, `$V exec diagram.move` the ellipse out: the row goes, and after the last one
    `workspace.canvas.notice` says "No diagram draws the use case inside that system any more. Nothing was changed."
    `$V exec uml.use-case.subject.remove` while it is inside is refused with the names and ids of the diagrams.
  - `workspace.tools.use-case` and a click inside `Desk`, near its edge and clear of `Kiosk`:
    `workspace.new-use-case.subject` reads `Desk · Class` with its path, `.subject.said` "The goal will be placed inside
    Desk." The list has `Kiosk` and No subject last, each with the reason, and a click on them does nothing. Type a name and
    Enter: the ellipse lies wholly inside, `Desk` is under Subjects, the owner is the package, and one undo takes all three.
  - The same click with `$V exec diagram.unplace` of the boundary while the form is open: "Desk is no longer the system
    around this place. The goal will be placed outside the boundaries.", and Subject is No subject.
  - A click outside: No subject; pick `Kiosk` and Create: it is the subject, and the ellipse is in the middle of the click.
  - Show an earlier version: Subjects has every row, and neither **+** nor × does anything.

## Gotchas

- The Context field keeps the dialog's older control id, `workspace.new-diagram.schema`.
- A row's id is its place among the rows shown, `workspace.new-diagram.schema.<n>`, so it is another
  element's once a filter is typed. In an empty project the one row is the root still to be made, named
  after the project.
- While the list is open, what is typed goes into its filter and not into Name, and Space is a letter.
- A redo brings the diagram back into the model and its group, not into a tab: open it from its row.
- Escape while a new note's text is being typed drops the text and keeps the note.
- In an empty project the root takes the project's name, whatever name the diagram is given.
