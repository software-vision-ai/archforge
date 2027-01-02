# UML structure diagrams

Archforge models a software system. A model has several aspects: the previous chapter drew one,
the system's database. This chapter draws another, the structure of its code, on UML structure
diagrams. A UML structure diagram shows the things the software keeps track of, what each one knows
and does, the packages that hold them, and how they are connected.

You build one small example from start to end: a shop's customers, the orders they place, an
order's status and its total in money. Each step adds one kind of element. It says what the
element is for, with an everyday example first and its UML name second, where you make it, where
you change it, and what you see afterwards.

Use the project you made in [Getting started](02-getting-started.md). The tables of the
[previous chapter](04-er-model.md) can stay: the UML model sits beside them in the same project.

This chapter has six parts. You need only the first to make a useful model:

- **A walkthrough in twelve steps**, after [the tools you will use](#the-tools-you-will-use): from
  [a first UML structure diagram](#1-make-a-uml-structure-diagram) to [a
  rule](#12-state-a-rule-constraints), then [the result](#the-result) and [which element you
  need](#which-element-do-i-need).
- **[Organise the model in packages](#organise-the-model-in-packages)**, for a model that grows:
  packages on a UML structure diagram, the diagram inside each, and moving elements between them.
- **[Walk through a shop in packages](#walk-through-a-shop-in-packages)**: a second shop, built in
  packages, on one diagram that shows packages and classes from all of them. It then changes which
  diagram a package opens, deletes that diagram, and deletes a package from the model. Then it
  draws a dependency between a class and a package, turns it into a package import, and merges
  one package into another. Last, it shows all that a package holds in the end, its Effective
  contents, and where each part comes from.
- **[Walk through five object diagrams](#walk-through-five-object-diagrams)**: examples of your
  classes, with real values and links. It rebuilds five figures of the UML specification.
- **[Going further](#going-further)**: short sections for more precise models, such as finding an
  item by a key, templates and your own stereotypes. Each stands on its own; read the ones you
  need.
- **[Reference](#reference)**: the rules and the other ways in, to look up.

## The tools you will use

You make and change a UML model in four places. Each step below says which one to use.

- **The classifier tool** sits in the toolbar at the bottom of a UML structure diagram, after
  **Select** (the arrow) and **Pan** (the hand). It places a new card on the canvas. Its small
  chevron opens the kinds menu: **Class**, **Interface**, **Enumeration**, **Data type** and
  **Primitive type**. UML calls all of these *classifiers*. The tool shows the icon of the kind it
  places (for a class, a small card with lines across it), and its tooltip names that kind.
  Archforge keeps the kind you choose until you choose another; when you start Archforge again, it
  is **Class**. On a class diagram the menu ends with **Object**, which places an instance of a
  class (see [Objects on a diagram](#objects-on-a-diagram)).
- **The Relationship tool** sits after the **Package** tool (the folder), and shows the line it
  draws. It draws a line from one card to another. Its chevron opens a menu of kinds of line. On a
  class diagram the menu ends with **Link**, which joins two objects (see
  [Links between objects](#links-between-objects)).
- **Models**, in the left column, lists the model as a tree: its packages, the cards in them, and
  their members, whether or not a diagram shows them. Lines are not listed there; select them on
  a diagram. Its **+** adds an element next to the selected one, with its name ready to type.
- **Properties**, in the right column, shows the selected element: its name, its package, and
  sections such as **Attributes**, **Operations** or **Literals**. Each row there has a pencil
  that opens its editor (see [The workspace](03-workspace.md#properties-and-appearance)).

A selected card shows two small square buttons beside it. The one at its top right is
**Connect**: drag from it onto another card to draw the Relationship tool's current kind of line, or
from an object's card onto another object to draw a link.
The one at its bottom right adds a member, such as an attribute.

After it places a card or draws a line, a tool hands back to **Select**.

The toolbar follows the diagram's type. A class diagram shows all three tools. A package diagram
shows **Package** and **Relationship**, and an object diagram **Object**, **Link** and the classifier
tool.
On a package or object diagram, **More tools** (three dots and a chevron) after them opens every
tool its toolbar leaves out, each kind on its own row: choose one and click the canvas, as with the
tool itself. Any diagram can still hold any element.

<!-- picture: workspace-toolbar-package-more light | A package diagram's toolbar, Package and Relationship, with More tools open on the classifier kinds, Object and Link, which it leaves out -->

Keys are written for macOS, with Windows and Linux in brackets: ⌘↩ (Ctrl Enter) means the
Command key and Return on a Mac, and the Control key and Enter elsewhere.

## 1. Make a UML structure diagram

1. Choose the **+** at the start of the centre's tab strip. The **New diagram** dialog opens on
   its first step, a card for each kind of diagram.
2. Choose the **UML structure diagram** card, then **Continue**. The second step asks for its
   type: keep the **Class diagram** card and choose **Continue**. The last step, **New class
   diagram**, asks for a **Name** and a **Package**.
3. In **Name**, type *Commerce*.
4. Leave **Package** as it is. It shows your project's name: this is the *root package*.
5. Choose **Create**.

An empty diagram opens in a tab named *Commerce*. The path bar at the canvas's top left shows the
package the diagram belongs to: your project's name. In **Models**, the top row has the same name.
That row is the root package: every UML model has exactly one, and it holds everything that you
don't put in a package of your own. Archforge makes it with your first UML structure diagram, so you
never set it up. **Properties** calls it *Model · the project's root*.

What you make in this chapter is part of the *model*: it exists once, whichever diagrams show it.
That is why **Properties** describes a class as *Class · model, in every diagram*: a change there
shows on every diagram that has the class.

## 2. Add the classes Customer and Order

A *class* describes one kind of thing your software keeps track of, such as a customer or an
order. Each real customer of your shop is one *instance* of the class *Customer*.

1. Choose the classifier tool. Its tooltip says **Class**. (If it shows another kind, open its
   chevron and choose **Class**.)
2. Click on the canvas, towards the left. A card appears with its name ready to type.
3. Type *Customer* and press Enter.
4. Choose the classifier tool again and click to the right of *Customer*.
5. Type *Order* and press Enter.

Each class is a card with *CLASS* above its name and two empty compartments under it: the upper
one for attributes, the lower one for operations. **Models** lists *Customer* and *Order* under
the root package. (The other kinds you make later show a UML keyword in « » above their name
instead, such as `«enumeration»`.)

To rename a class, double-click its name on the card, or change **Name** in **Properties**.

## 3. Say what a class knows and does: attributes and operations

An *attribute* is a fact that every instance holds, such as an order's number. An *operation* is
something an instance can do, such as paying.

1. Select *Customer*.
2. Press ⌘↩ (Ctrl Enter). A draft row opens in the attributes compartment, ringed in blue. (A
   selected card also shows a **+** at the right of each compartment, and the **Add attribute**
   button at its bottom right; either does the same.)
3. Type the name *name*.
4. Press Tab to move to the type.
5. Type *String*.
6. Press Enter. The row reads `+ name : String`, and a new draft row opens under it.
7. Press Escape to close the empty draft.
8. Select *Order* and add the attribute *number* of type *Integer* in the same way.

<!-- picture: workspace-guide-classes light | Order selected with a draft row open on its card: the name number, then the type Integer; Customer beside it with its attribute name : String -->

9. With *Order* still selected, press ⇧⌘↩ (Ctrl Shift Enter). A draft row opens in the
   operations compartment.
10. Type *pay*, press Tab, type the return type *Boolean*, and press Enter.
11. Press Escape.

*Order*'s card now reads `+ number : Integer` and `+ pay() : Boolean`. The `+` means the member
is public: other classes can use it.

*String*, *Integer*, *Boolean*, *Real* and *UnlimitedNatural* are built-in types. Archforge keeps
them in a package named *Types*, which it made the first time you used one. You see *Types* in
**Models**, but not the types inside it.

Select a class to edit it in **Properties**. It shows a **Description**, the **Name** and
**Owner** (the package that holds it), **Abstract** (tick it for a class that has no instances of its own, only more
specific classes), **No subclasses (final)** (see
[Forbidding subclasses: final](#forbidding-subclasses-final)) and **No redefinition (leaf)** (see
[Forbidding redefinition: leaf](#forbidding-redefinition-leaf)). Then come **Attributes** and
**Operations**, each with a **+** and a pencil on every row. The pencil opens the member's editor. There you set what the card row cannot hold, such
as the visibility (who may use the member) and an operation's parameters. Apply the change with
the check at the editor's foot, or Enter; cancel it with the cross, or Escape. The red bin
removes the member. On a draft row, the **⋯** at its right opens the same editor.

The editor's **Static** marks a member that belongs to the class itself, not to each instance. Its
row is underlined on every card that shows the class, and in **Properties**; clear **Static** and
the underline goes (see [Static members](#a-member-of-the-class-as-a-whole-static-members)). An operation's **Abstract** slants its row, so a static abstract operation is
both underlined and slanted. **No redefinition (leaf)** writes `{leaf}` after the member's row.

## 4. Connect Customer and Order: an association

A customer places orders. An *association* says that instances of two classes are linked like
this. Its ends say how many instances take part (the *multiplicity*) and which way you can follow
the link (*navigability*).

1. Open the chevron beside the **Relationship** tool. The menu lists the kinds of line, the
   current one highlighted.
2. Choose **Association**.

<!-- picture: workspace-guide-relate-kinds light | The Relationship tool's menu open over Customer and Order: Association highlighted, then the other kinds of line, Interface realization and Association class below a line, N-ary association and Template binding below another, and Package import, Package access and Package merge below a third -->

3. Press on *Customer*, drag onto *Order*, and let go.

A plain line joins the two cards. It is selected, and **Properties** shows it: its **Name**, its
two classes under **From** and **To**, and a section for each end, **End at Customer** and
**End at Order**. A new association has no roles and no multiplicities, and can be followed in
neither direction. Each end also has **Aggregation** and **Modifiers**; leave them as they are.

4. In **Name**, type *places* and press Enter.
5. Under **End at Order**, type *orders* in **Role** and press Enter. A role is the name an end
   has as seen from the other class: a customer's *orders*.
6. Under **End at Order**, open **Multiplicity** and choose `*`. A star means any number,
   including none.
7. Under **End at Order**, tick **Navigable**.
8. Under **End at Customer**, open **Multiplicity** and choose `1`.

<!-- picture: workspace-guide-association light | The association places selected between Customer and Order: an open arrow at Order with the role orders and *, 1 at Customer; Properties shows its name and both ends -->

The line now has an open arrow at *Order*, the end you can navigate to. (While the line is
selected, each end's handle sits on the line just past the end's mark, so the arrow shows whole.)
*places* sits at its middle, *orders* and `*` at *Order*'s end, and `1` at *Customer*'s end. Read it as: one customer
places any number of orders, and from a customer you can find their orders.

The **Multiplicity** menu offers `0..1`, `1`, `*` and `1..*`, and also accepts a number or a range
you type, such as `1..5`. `0..*` means the same as `*`, so the menu offers it once, as `*`; typed,
it is shown as `*` too.

The menu's other kinds of line, for later:

- **Directed association**: an association drawn already navigable towards its second end.
- **Aggregation** and **Composition**: an association between a whole and its parts, drawn with
  a hollow or a filled diamond at the whole. In a composition the parts belong to that one whole.
  To change an association into either, set **Aggregation** to **Shared** or **Composite** on the
  part's end in **Properties**; the diamond then shows at the other end, the whole's.
- **Generalization**: one class is a more specific kind of another, as a card payment is a kind
  of payment. It is drawn as a solid line with a hollow triangle at the general class.
- **Dependency**: one element uses another, drawn as a dashed line with an open arrow. Its ends
  are classes and other classifiers, or packages: drag from a package's card to a class, from a
  class to a package's card, or from one package to another, on any diagram that shows both, a
  package of another branch of the model included. The line is one step that **Undo** takes back,
  and it ends selected. The tool's tooltip says which way it goes. Drawing a
  dependency again from one element to another that a dependency already joins, just those two,
  adds no second one. If the diagram shows that dependency already, its line ends selected and
  **Properties** shows it; nothing changes, its line keeps its route, there is nothing to undo and
  a saved project stays saved. Otherwise its line alone is added to the diagram and ends selected,
  one step that **Undo** takes back without the dependency, and its name and description stay as
  they are. If several dependencies already join them, as a project made with an earlier version
  may have, none is added: a list beside the line's end, **Choose existing dependency**, shows each
  by its name, or **Unnamed dependency** with the end of its id, with its client and supplier and
  what choosing it does. **Select** selects one the diagram shows, changing nothing; **Add to
  diagram** adds the line of one it does not show, one step that **Undo** takes back. If the one
  you choose was deleted or moved meanwhile, nothing else is chosen in its place: the list comes
  back with those that still join the two and says why. **Escape** or a click outside the list
  closes it, nothing added and the selection as it was. Each direction counts on its own: a dependency
  drawn the other way round is added unless one already goes that way. Not repeating a dependency
  is Archforge's rule, not UML's. Let go on empty canvas, a dependency asks what its new supplier
  is: a small menu at the drop, **Create supplier**, names where the supplier goes, **In** the path
  of the package the diagram is of (which may not be the package of the element you started from,
  on a diagram that shows another branch), and offers **Class** and **Package**. The arrow keys
  move through it and **Enter** chooses; **Escape** or a click outside it closes it. Opening or
  closing it changes nothing in the model, adds nothing to undo and keeps the selection. While it
  is open, the canvas's keys, such as **Delete**, wait. Choosing makes the supplier there, a class
  or a package with the next free name (**Class 1**, **Package 1**) in that package, a package
  with its own diagram as its default as the Package tool makes one, and the dependency to it with
  its line and name, all one step that a single **Undo** takes back. The new supplier is selected
  with its name ready to type; **Escape** there leaves its name as it is and keeps what was made.
  If the element you started from leaves the diagram while the menu is open, by a deletion or by
  **Undo**, or the diagram's package is deleted, the menu's choices turn grey and it says **The
  source element is no longer available. Nothing was created.**; close it with **Escape**.
- **Interface realization** and **Association class**: steps 9 and 10.
- **Package import** and **Package access**, the menu's last group: one package imports another,
  drawn as a dashed line with an open arrow at the imported package, labelled `«import»` or
  `«access»`. Drag from the importing package's card to the imported package's card. A package
  import is public: it passes the imported members on to whatever imports the importing package. A
  package access is private: it keeps them to the importing package. The line is one step that
  **Undo** takes back, and the import ends selected, with **Properties** showing it. Both ends are
  packages: a class at either end is refused, and the canvas says so. Let go on empty canvas, it
  makes no package: the canvas asks you to choose an existing package, and nothing changes. Drawn
  again between two packages an import already joins that way, it adds no second one, whichever
  of the two you picked: the existing import is selected, or its line alone is added if this
  diagram does not show it, and it keeps its own visibility. If several imports already join the
  two, as a project edited by hand may have, none is added: the same list, **Choose existing
  import**, shows each by its importing and imported package, with **Package import** for a public
  one and **Package access** for a private one, and what choosing it does, **Select** or **Add to
  diagram**, as for dependencies. Choosing one keeps its visibility; **Escape** or a click outside
  the list closes it, nothing added and the selection as it was.
- **Package merge**, after them in the same group: one package merges another, drawn as a dashed
  line with an open arrow at the merged package, labelled `«merge»`. Drag from the receiving
  package's card to the merged package's card. The line is one step that **Undo** takes back, and
  the merge ends selected, with **Properties** showing its status and findings. A merge rule it
  breaks never stops it: the merge is drawn, and what the rules found is listed in **Properties**
  and under **Problems**, as described for a selected merge further down. Only three things refuse it,
  said at the top of the canvas with nothing changed: a merge that would close a cycle of merges, a
  package merging a package that holds it or one it holds, and a check that reaches its limits.
  Both ends are packages, as for an import: a class at either end is refused, and on empty canvas it
  makes no package. Drawn again between two packages a merge already joins that way, it adds no
  second one: the existing merge is selected, or its line alone is added if this diagram does not
  show it. If several merges already join the two, the list **Choose existing merge** shows each by
  its receiving and merged package, with **Package merge**, and what choosing it does.

## 5. Give an order a status: an enumeration

An order is always *Placed*, *Paid*, *Shipped* or *Cancelled*, and nothing else. A type whose
values come from a fixed list of names is an *enumeration*. The names in the list are its
*literals*.

### Make the enumeration

1. Open the chevron beside the classifier tool. The kinds menu opens, with **Class**, the current
   kind, ticked.

<!-- picture: workspace-guide-classifier-kinds light | The classifier tool's kinds menu open: Class ticked, Enumeration highlighted below Interface, then Data type, Primitive type and, under a line, Object -->

2. Choose **Enumeration**. (You can also move with the arrow keys and press Enter.) The tool now
   shows a short list, and its tooltip says **Enumeration**.
3. Click on the canvas below *Order*.
4. Type *OrderStatus* and press Enter.

The card says `«enumeration»` above its name. It has one compartment, for its literals, which is
empty for now. An enumeration has no attributes or operations: its literals are its members.

### Add the literals inside the enumeration

You add an enumeration's values on its own card, or in its own **Literals** section.

1. Select *OrderStatus*.
2. Press ⌘↩ (Ctrl Enter). A draft row opens at the end of its compartment. (The **+** at the
   right of the compartment, and the **Add literal** button at the card's bottom right, do the
   same.)
3. Type *Placed* and press Enter. The literal is added, and a new draft row opens under it.
4. Type *Paid* and press Enter.
5. Type *Shipped* and press Enter.
6. Type *Cancelled* and press Enter.
7. Press Escape to close the empty draft.

<!-- picture: workspace-guide-literals light | OrderStatus selected below Order, with Placed, Paid and Shipped on its card and a draft row with Cancelled typed at its end; Properties lists its literals, each with a pencil -->

The card shows the four literals in order. **Properties** lists them under **Literals · 4**, and
**Models** shows them under *OrderStatus*.

### Use the enumeration as a type

1. Select *Order*.
2. Press ⌘↩.
3. Type *status*, press Tab, type *OrderStatus*, and press Enter.
4. Press Escape.

*Order*'s card now reads `+ status : OrderStatus`. Every class, interface, enumeration, data type
and primitive type you make is offered wherever you choose a type: an attribute's, a parameter's
or an operation's return type.

### Change the literals

- **Rename**: double-click a literal on the card and type the new name. Two literals of one
  enumeration cannot share a name, whatever the case: typing *paid* beside *Paid* says "There is
  a literal named Paid already." under the row and changes nothing.
- **Edit, move or remove**: in **Properties**, choose a literal's pencil, or double-click its
  row. Its editor holds its **Name**, the bin that removes it, and arrows that move it up or
  down. Apply with the check or Enter; cancel with the cross or Escape.
- **In Models**: with *OrderStatus* or one of its literals selected, **+** offers **Literal**
  first. Click a selected literal's row again, or press F2, to rename it; Delete removes it.

A literal stays the same literal when you rename or move it, so whatever refers to it keeps
working.

## 6. Hold an amount of money: a data type

An order's total is an amount of money, such as 5 euros. Two amounts of 5 euros are the same
value, wherever they appear. An order is different: it stays the same order when its status
changes. A value without an identity of its own is a *data type*. Like a class, it can have
attributes and operations.

1. Open the classifier tool's chevron and choose **Data type**. The tool now shows a pair of
   braces.
2. Click on the canvas to the right of *OrderStatus*, type *Money*, and press Enter.
3. With *Money* selected, press ⌘↩, type *amount*, press Tab, type *Real*, and press Enter.
4. Type *currency*, press Tab, type *String*, and press Enter.
5. Press Escape.
6. Select *Order*, press ⌘↩, and add *total* of type *Money*. Press Escape.

<!-- picture: workspace-guide-data-type light | The data type Money selected, its attributes amount and currency on its card and in Properties; Order's total typed Money, and OrderStatus beside it -->

The card says `«dataType»` above its name and has two compartments, as a class has.
**Properties** shows its **Description**, **Name** and **Owner**, then **Attributes** and
**Operations**. A data type has no **Abstract**.

## 7. Name a plain value: a primitive type

An email address is text, but not just any text. A *primitive type* gives a plain, single value
its own name. It has nothing inside it: no attributes and no operations. The built-in types, such
as *String* and *Integer*, are primitive types too; this one is your own.

1. Open the classifier tool's chevron and choose **Primitive type**. The tool now shows a small
   box with a ring inside.
2. Click on the canvas below *Customer*, type *Email*, and press Enter.
3. Select *Customer*, press ⌘↩, and add *email* of type *Email*. Press Escape.

<!-- picture: workspace-guide-primitive-type light | The primitive type Email selected below Customer, its card its name alone; Customer's email typed Email; Properties shows Email's name, package and description -->

The card says `«primitive»` above its name and has no compartment. Since there is nothing to add,
a selected primitive type shows no **+** and no **Add attribute** button, and ⌘↩ does nothing.
**Properties** shows its **Description**, **Name** and **Owner**, and nothing more.

## 8. Promise an operation: an interface

Orders can be paid, and later other things might be too, such as invoices. An *interface* is a
promise: it names what a class offers, without saying how. The interface *Payable* promises the
operation *pay*.

1. Open the classifier tool's chevron and choose **Interface**. The tool now shows a small circle
   on a stem.
2. Click on the canvas above *Order*, type *Payable*, and press Enter.
3. With *Payable* selected, press ⇧⌘↩ (Ctrl Shift Enter), type *pay*, press Tab, type
   *Boolean*, and press Enter.
4. Press Escape.

The card says `«interface»` above its name. It has the same two compartments as a class, and you
add members to them in the same ways. All of an interface's members are public.

## 9. Keep the promise: interface realization

*Order* already has the operation *pay* that *Payable* names. To say that *Order* keeps
*Payable*'s promise, draw an *interface realization* from the class to the interface.

1. Open the chevron beside the **Relationship** tool and choose **Interface realization**, below
   the line in the menu. The tooltip now says it runs from the implementing class to its
   interface.
2. Press on *Order*, drag onto *Payable*, and let go.

<!-- picture: workspace-guide-realization light | Order's realization of Payable selected, a dashed line from Order up to Payable; Properties shows its implementing class Order and realized interface Payable -->

A dashed line joins them, with a hollow triangle at *Payable*, the end handle just past it while
the line is selected. It is selected, and **Properties** shows its **Implementing class**,
*Order*, and its **Realized interface**, *Payable*. A realization has no name, so the top of
**Properties** shows only its kind. It differs from a generalization (a solid line to a triangle)
and from a dependency (a dashed line to an open arrow).

Only a class, or an association class (step 10), realizes an interface. A class can realize
several interfaces, and several classes can realize one interface. If you let go on empty canvas
instead, a new interface appears there with its name ready to type, already realized.

## 10. Give a link facts of its own: an association class

An order holds products, and for each product it holds a quantity. The quantity belongs neither
to the order nor to the product: it belongs to the link between them. An *association class* is
such a link: an association that is also a class, with attributes of its own.

First add the class *Product*:

1. Open the classifier tool's chevron and choose **Class**.
2. Click on the canvas to the right of *Order*, type *Product*, and press Enter.
3. With *Product* selected, press ⌘↩ and add *name* of type *String*. Press Escape.

Then draw the association class:

4. Open the chevron beside the **Relationship** tool and choose **Association class**, the last
   row.
5. Press on *Order*, drag onto *Product*, and let go. A line joins them, and a card appears above
   the line's middle with its name ready to type.
6. Type *OrderLine* and press Enter.
7. With *OrderLine* selected, press ⌘↩ and add *quantity* of type *Integer*. Press Escape.
8. In **Properties**, under **End at Order**, choose the **Multiplicity** `*`.
9. Under **End at Product**, choose the **Multiplicity** `*`.

<!-- picture: workspace-guide-association-class light | OrderLine selected: its card with quantity : Integer above the line between Order and Product, tied to the line's middle by a dashed line; Properties shows its name, its classes Order and Product, and its ends -->

The card says *ASSOCIATION CLASS* above its name, and a dashed tie joins it to the middle of the
line. The line, the card and the tie are one element: click either the line or the card to select
it. **Properties** shows its **Description** and **Name**, its two classes (**From** and **To**,
which you cannot change here), a section for each end as an association has, and then
**Attributes** and **Operations** as a class has.

Read it as: an order holds any number of products, a product can be in any number of orders, and
for each order and product an *OrderLine* says how many.

You can drag the card anywhere; the tie follows. An association class joins only classes. It is
made only by drawing, so the **+** of **Models** does not offer it.

## 11. Fix a value or set a starting value: property modifiers

An attribute can say more than its name and type. An order's number never changes once it is
given: it is *read only*. A new order starts as *Placed*: that is its status's *default value*.
These extra facts are *property modifiers*.

1. Select *Order*.
2. In **Properties**, under **Attributes**, choose the pencil on *number*. Its editor opens.
3. Tick **Read only**.
4. Choose the check at the editor's foot.
5. Choose the pencil on *status*.
6. Open **Default value** and choose *Placed*. The menu lists *OrderStatus*'s literals.
7. Choose the check.

<!-- picture: workspace-guide-modifiers light | Order selected, its card reading number : Integer {readOnly} and status : OrderStatus = Placed; Properties shows the attribute editor on status, its Default value Placed, the flags, Subsets and Redefines -->

*Order*'s card now reads `+ number : Integer {readOnly}` and `+ status : OrderStatus = Placed`.
**Unique** is ticked in the editor because it is on unless you turn it off; it matters only for
an attribute that holds several values. The editor holds more modifiers: **Static**,
**Derived**, **Ordered**, **Unique**, **Subsets** and **Redefines**.
[Property modifiers](#property-modifiers) in the reference explains each one.

## 12. State a rule: constraints

Some facts are rules rather than values: an order's number is always above zero, and an order
that is paid has a total above zero. Such a rule is a *constraint*. Archforge keeps its text and
the elements it is about, exactly as you write it, and never evaluates it: nothing is checked
against the model. Write it in any language you like, OCL, plain English or another.

1. Select *Order*.
2. In **Properties**, choose **+** beside **Constraints · 0**. The editor opens with *Order* among
   the **Constrained elements**, and **Name** says *Constraint 1*.
3. Replace *Constraint 1* in **Name** with *positiveNumber*.
4. Type `number > 0` in **Expression**.
5. In **Language**, pick **OCL**, or type any other language; left empty, it is plain text.
6. Choose the check at the editor's foot. A short rule shows in braces under *Order*'s card:
   `{number > 0}`.
7. Choose **+** again, and replace the name with *paidInFull*.
8. In **Language**, pick **OCL**.
9. In **Expression**, type `status = OrderStatus::Paid`, press Enter for a new line (Enter does not
   apply here), and type `implies total.amount > 0`.
10. Under **Constrained elements**, choose the **+** after *Order* and pick *OrderStatus*.
11. Under **On this diagram**, check that **Linked note** is chosen: Archforge chooses it for a
    long rule about several elements. Then choose the check.

<!-- picture: workspace-guide-constraints light | Order selected: {number > 0} in braces under its card, and the constraint note paidInFull, its eyebrow CONSTRAINT · NOT EVALUATED, linked by dashed lines to Order and OrderStatus; Properties shows Constraints · 2 with the editor open on paidInFull, its language OCL, its expression on two lines, Order and OrderStatus as chips and Linked note chosen -->

The note says *CONSTRAINT · NOT EVALUATED*, and dashed lines join it to *Order* and
*OrderStatus*. (The picture shows the editor opened again with the pencil on *paidInFull*.) It looks different from a plain note on purpose: a plain note is your remark on the
diagram, a constraint is part of the model.

What Archforge checks, and what it does not:

- It refuses a constraint without an expression: *Type an expression. A constraint without one
  states no rule.*
- A constraint names only elements of this model. When you delete one of them, the constraint
  drops it in the same step, and the message says what it constrains now. A constraint left naming
  nothing is deleted with it.
- It never reads the expression for meaning. It does not tell you when the model, or the data your
  software holds, breaks the rule, even though the rule shows on the diagram. Checking the rule is
  up to you, your code or your tests.

A constraint belongs to the model, so every diagram shares its text; how it is shown is each
diagram's own choice. [Constraints](#constraints) in the reference says more.

## The result

Your model now has three classes, an enumeration, a data type, a primitive type, an interface, an
association, an association class and two constraints, all in the root package:

- *Customer* places any number of *Order*s, and has an *email* of the type *Email*.
- *Order* has a read-only *number*, a *status* that starts as *Placed*, and a *total* in *Money*.
  It realizes *Payable*. Its number is always above zero, and a paid order has a total above
  zero.
- *OrderLine* links an order to its products and holds each product's *quantity*.

<!-- picture: workspace-guide-result light | The finished Commerce diagram: Customer, Order and Product in a row, Payable and OrderLine above, Email, OrderStatus and Money below; every element listed in Models -->

The picture has **Properties** folded away, so the whole diagram fits: click the open column's
icon on the right rail to fold it, and any icon there to open it again. In **Models**, open a
row's arrow to see its attributes, operations or literals.

Since you began editing, the status bar at the bottom has said *Unsaved changes · ⌘S saves*.
Archforge writes each change to the project on its own, a moment after you stop editing, so what
it has written is kept even if Archforge closes unexpectedly. If a write fails, the status bar
says *Changes could not be written to the project* instead. Saving is a separate step that keeps
a version of the project as it is now. Press ⌘S (Ctrl S): the status bar then says *Saved* (see
[Getting started](02-getting-started.md#saving)).

## Which element do I need?

| You want to describe | Use | Example |
|---|---|---|
| A thing your software keeps track of, which stays itself while its facts change | Class | *Order*, *Customer* |
| A promise of operations that several classes can keep | Interface | *Payable* |
| A value chosen from a fixed list of names | Enumeration | *OrderStatus* |
| A value made of parts, with no identity of its own | Data type | *Money* |
| A single plain value with a name of its own | Primitive type | *Email* |

Between two classes:

- Use an **association** when the link itself has no facts: a customer *places* orders.
- Use an **association class** when the link has facts of its own: the *quantity* of a product in
  an order.

If you are unsure between a class and a data type, ask: are two with equal facts the same thing?
Two amounts of 5 euros are the same value, so *Money* is a data type. Two customers with the same
name are still two customers, so *Customer* is a class.

## Organise the model in packages

So far everything sits in the root package. A *package* groups elements, like a folder. A large
model is easier to read when each area of the system has its own package, such as *Sales* and
*Billing*. The pictures in this part show a separate example project, whose root diagram holds
*Customer* and the packages *Sales* and *Billing*. To build a model in packages step by step, follow
[Walk through a shop in packages](#walk-through-a-shop-in-packages) after this part.

### Packages on a diagram, and the diagram inside each

A package can sit on a UML structure diagram beside classes, drawn as a card with a tab, like a
folder. The tab holds the package's name and is as wide as the name needs, up to the card's width; a
longer name ends in "…", and pointing at the tab shows it whole. Every package on a diagram leads to
its default diagram, one UML structure diagram of its own, and the card shows that diagram in small,
in a framed area labelled *Diagram preview*: its classes and packages where they sit there, and the
lines between them. The preview is a picture of that diagram, not a list of the package's members.
Every card of the same package, on any diagram, shows the same default diagram, the one Open and
zooming in open; when the package's default changes, they all follow, and Undo brings the earlier one
back to all of them. When you change that diagram, the cards follow. A package whose default diagram
has nothing on it says *Empty diagram*; one with no UML structure diagram says *No UML structure
diagram yet*, whatever other diagrams it has, such as use case diagrams. A package
whose default is lost says so in place of the picture, and never shows another of its diagrams
instead: *No default diagram* when it has diagrams but none is its default, *No valid default
diagram* when its default is not one of its own UML structure diagrams. Pointing at the preview names
the diagram and the package that holds it, such as *Diagram preview of Sales, owned by Commerce
platform › Sales*, or says what is wrong and how to mend it; a screen reader says the same. A
diagram that shows its own package, or two packages whose diagrams show each other, draw those
packages in the preview as outlines only, one level deep. A card too small for the preview shows
none. Wherever a card shows no preview, the package's name
moves from the tab into the middle of the card, and the tab stays short and empty, as UML draws a
package shown by its name alone. That is so on a card too small for the preview, and on every card
when you zoom out below 50 %, as every card shows its name then.

Under each package's card a line says where the package lives: *Owner:* and the packages from your
project's root down to the one that holds it, such as *Owner: Commerce platform › Operations*. A
diagram can show packages from anywhere in the project, so this line tells them apart. When the
card is too narrow for the whole line, its first packages fold into "…" and the nearest stay, as in
*Owner: … › Operations*; pointing at the line shows it whole. The root package's card has no such
line, and below 50 % zoom none is drawn.

The tab is part of the card: click it to select the package, drag it to move the card, and double
click it to rename the package there. The tab grows as you type.

A package's card lies under the diagram's other cards and notes. A class or a note you place over
a package's card or its tab stays in sight, and clicking it selects it, not the package; click the
card where nothing lies over it to select the package.

A class, a note or another package that lies wholly inside a package's preview would look like part
of that package, though it is not. While one does, the card shows no preview: the package's name
moves to the top left of the card, above what lies there, and the tab stays short and empty. Nothing
about the package changes, neither its size, its place nor what it holds, and the preview comes back
as soon as nothing lies wholly inside it. A card only partly over the preview leaves it as it is.

- **Add one** with the **Package** tool of the toolbar: click where it goes and type its name. The
  package goes into the diagram's package, and its own UML structure diagram, named like it, is made
  with it. Both are one step you can undo.
- **Show one from anywhere.** Drag any package's row from **Models** onto a UML structure diagram,
  whichever package holds it, and its card lands where you let go. The package stays where it is in
  Models; the line under its card names its owner. It gets its own UML structure diagram if it has
  none yet, in the same step you can undo. A diagram shows a package once: dropping it again says it
  is already on this diagram. Removing the card from the diagram leaves the package in Models.
- **Go in.** Select the package and choose **Open** on its card, or press ⌘↓ (Ctrl+↓). Or zoom in on
  it, with a pinch, the scroll wheel with ⌘ (Ctrl), the zoom buttons, or the + key after clicking on
  empty canvas. Once the package covers most of the view, its diagram opens. However you go in, the
  package's diagram opens at 100 %, what it shows centred. It is the package's default diagram: at
  first the first UML structure diagram made for it, until a different one is chosen as its default
  (see [Choose a package's default diagram](#choose-a-packages-default-diagram)). Going in never
  makes a diagram: a package with no UML structure diagram yet, or whose default diagram can't be
  read, stays closed, and a note under the path bar says why; for a default that can't be read, it
  points to the package's **Default diagram** in Properties, or, when the package has no UML
  structure diagram of its own to choose there, to its **New diagram** there. A double click still renames the package, as it does a class.
  The diagram you went in from keeps its tab, and switching back to that tab shows it as you left
  it; after going in by zooming, it shows fitted to the view instead, since you left it zoomed in
  so far that the next zoom would go in again.
- **Come back by zooming out.** A package's diagram stays open while you zoom out, down to the
  least zoom, 10 %, or lower where the diagram needs less to show whole (**Whole diagram**'s
  zoom). Reach it and the diagram you
  went in from opens again, even when that diagram belongs to another branch of your model, as you
  left it, provided it has a card of the package you just left. If it has none (the card was removed, or a step was skipped because its
  diagram is gone, so you land further back), the diagram is fitted to the view instead, as
  **Whole diagram** fits it: all of it shows, unless it is too wide or tall to fit even at 1 %;
  then the card nearest its middle shows at 1 %, never the empty space between its cards. While it has the card, three
  cases open the diagram at 100 % with that card at its centre: you went in
  by zooming; or, however you went in (zooming, ⌘↓ or Open), the view you left would now put the
  card out of sight; or it would now show a package filling most of the canvas (60 % or more), the
  amount at which zooming in tries to go into a package, even one that can't open and only shows a
  note. Both are measured on the window as it is when you come back, so a smaller window counts.
  Zoom out to the least zoom again to go back one more step the way you came. When the return
  already landed at the least zoom, stop zooming for a moment, then zoom out again: that takes you back at once, without
  zooming in first; a zoom-out started straight after the switch does nothing. Coming back adds no
  step of its own. When the diagram you went in from has been deleted since, zooming out passes
  over it, and over any deleted before it, to the nearest one on your way in that is still there;
  a note under the path bar names the diagram you went in from, as it was called when you left it,
  says it was deleted, and names the one you returned to, as it is called now.
  Once no step is left, or when you opened the diagram without going in through a
  package, zooming out opens the parent package's default diagram instead, at 100 % with the
  package you were in at its centre, or, when that diagram has no card of it, fitted to the view
  the same way. If the way back passed over a deleted diagram first, the same note names it and
  the parent package's diagram you returned to. At your project's root there is no parent: the
  diagram stays at its least zoom, and a note under the path bar says so. When the parent package has no
  default diagram to open either, the diagram stays too, and the note says there is nowhere to
  return to: open a diagram from **Models**. So does a zoom out at the root that passed over the
  last way back because its diagram was deleted; with nothing left to pass over, the next one says
  again that there is no package above. Coming back never makes a diagram.
- **Come back by the path bar.** The path bar at the canvas's top left names the packages from
  your project's root down to the one open: the packages that hold it, whichever diagram you went
  in from. Choose one of them, or press ⌘↑ (Ctrl+↑) for the parent: that package's default
  diagram opens, as you last left it, however you left it, or fitted to the view when you left it
  by zooming in on a package. Coming back this way starts afresh:
  zooming out from there goes to its parent package's default diagram, not back the way you came
  in before.

One gesture makes one switch: after a switch, keep zooming and you stay where you landed. Pause,
then zoom again to go on. Renaming a package renames its UML structure diagram too, as long as the
diagram still carries the package's name.

<!-- picture: workspace-packages light | A UML structure diagram of the root package: Customer and two packages, Sales selected with its Open and its own diagram in small, Billing's diagram empty -->

<!-- picture: workspace-package-defaults light | The root's diagram: under Sales and Billing, Fresh says No UML structure diagram yet, Lost No default diagram and Foreign No valid default diagram in place of a picture -->

<!-- picture: workspace-inside-package dark | Inside Sales: its classes, its own package Payments, and the path bar back to the root -->

<!-- picture: workspace-package-top light | The root's diagram zoomed out to 10 %: the note under the path bar says there is no package above -->

<!-- picture: workspace-package-returned dark | Back in Sales after zooming out: the note under the path bar says Sales overview, the diagram gone in from, was deleted and names Sales -->

### Choose a package's default diagram

A package's default diagram is the one its cards show in small and the one going in opens. Select
the package and look in **Properties**, under **Parent package** (the root package's under its
name): **Default diagram** shows it by name, *No UML structure diagram yet* when the package has none,
or, as its cards say, *No default diagram* or *No valid default diagram*. Its menu lists the
package's own UML structure diagrams, each by its name with the package that owns them, such as
*Sales overview · Commerce platform › Sales*; choose one with the pointer, or with the arrow keys and
Enter. The choice is one step you can undo. Every card of the package follows it at once, and
nothing else changes: no diagram opens and no tab closes. Choosing the default it already has
changes nothing. Making another diagram for the package leaves its default as it was. With no UML
structure diagram yet, the field is disabled and says so under it: create one for the package
first. A name too
long for the field ends in "…" and shows whole when you point at it; a screen reader reads the
diagram and the package. While you look at an earlier version, the field is read only, says so when
you point at it, and mends nothing.

<!-- picture: workspace-package-default light | Properties for the package Sales: its Default diagram menu lists Sales and Sales overview, each with Commerce platform › Sales -->

A package whose default is missing or not valid is a problem: each of its cards carries a problem
badge, and its Properties list the problem under **Problems**. Under **Default diagram** it offers
the fixes. **Choose…** opens the menu, when the package has a UML structure diagram of its own to
choose. **New diagram** makes a UML structure diagram for the package, named like it, and makes it
the default, in one step you can undo; it opens no tab. Nothing is mended until you choose one.

Package imports have problems too, however they were made: an import that does not join two
packages of the model, a package that imports itself, and an import or an element of a package that
is neither public nor private. Each badges the import's line, or the element's card, and the
importing package's Properties list it under **Problems**, naming what it concerns by its path from
the root package, such as *Commerce platform::Sales → Commerce platform::Shared*. A member an
import leaves out is a problem of the package that imports: two imported members that cannot be
told apart, an imported member hidden by one the package owns, or a member whose import cannot be
decided because the imports go round in a cycle.

Select a package import, and **Properties** shows its **Importing package** and its **Imported
package**, each by its kind and name with its path under it, as a dependency's ends read, and
**Change kind** under them, which opens the review a dependency's does, described under *Moving a
line's end*. Then **Visibility** says whether it is **Public**, a package import that passes the
imported members on, or **Private**, a package access that keeps them to the importing package.
Choose the other from its menu to change it, in one step you can undo; the heading of **Properties**
and the line's keyword follow. If the change is refused, for example because the import was found
held by a class in a file edited by hand, the reason shows under **Visibility** and nothing changes.
Last come the problems that concern the import, such as a member it brings that the importing
package's own member hides; click one to select the element it is about.

<!-- picture: workspace-package-import light | Sales's import of Shared selected; Properties shows its Importing package Package · Sales and Imported package Package · Shared with their paths, Change kind, Visibility Public, and under Problems · 1 that Shared's CurrencyConverter is hidden by Sales's own -->

Select a package merge, and **Properties** shows its **Receiving package** and its **Merged
package** the same way, each by its kind and name with its path under it, and **Change kind** under
them, as an import has. Then **Validation** says what UML's merge rules found, in words, never by colour alone: **No violations found in the
checked scope.**; **Not fully verified** or **Violations** with how many findings, such as *Not
fully verified: 2 merge rule findings.*, a warning mark before it; violations without a finding when
the merge closes a cycle of merges or one of its packages holds the other; or **Not checked** when
the rules could not be read, with the reason under it, for example a package nested more than 256
levels deep. Every finding is listed, however many; should some of them not be read, **Validation**
adds that the list is partial and how many findings it leaves out. A merge rule never stops an edit:
the findings are listed, and nothing is refused or disabled because of them. Last come the findings,
each naming its rule and what it concerns by path, such as *Package merge rule UML 2.5.1 §12.2.3.3
C6 could not be checked: Commerce platform › Sales › Order › total · Commerce platform › Shared ›
Order › total*; click one to select the element it is about. The same
findings badge the elements on the canvas and show under **Problems** in the receiving package's
Properties, beside those of its imports.

<!-- picture: workspace-package-merge light | Sales's merge of Shared selected; Properties shows its Receiving package Package · Sales and Merged package Package · Shared with their paths, Change kind, Validation: Not fully verified: 2 merge rule findings. with a warning mark, and under Problems · 2 that rules C5 and C6 could not be checked -->

A package and a classifier have a visibility within their owner too. Select one, and
**Properties** shows its **Visibility**, under **Parent package** for a package and under **Name**
and **Owner** for a classifier. **Public**, as every package and classifier is until you change it,
lets a package that imports its owner use it and pass it on; **Private** keeps it to its owner, so
no import brings it. Choose the other from its menu to change it, in one step you can undo. A
built-in type, such as Integer, stays public and shows none. If the change is refused, for example
while the model cannot be changed, the reason shows under **Visibility** and nothing changes.

<!-- picture: workspace-package-default-fix light | The root's diagram with Lost and Foreign badged; Properties for Lost: Default diagram says No default diagram, with Choose… and New diagram under it, and its problem under Problems · 1 -->

### Move an element into a package

Drag a classifier's row in **Models** onto a package's row to move it there, or pick the package as
its **Owner** in **Properties** (see [Nested classifiers](#nested-classifiers)). A classifier of
another package on a diagram is drawn dimmed, its package named above its name. Removing a package
hands what it holds up to the package around it, in the end the root package, which itself stays.
When that package would then hold two elements of one kind and name, from what it has or from
several packages removed together, nothing is removed and the message names the element.
Removed from **Models**, it goes at once unless something goes with the package itself, such as a
dependency on it, a stereotype applied to it or a constraint it keeps; then Archforge asks first.
It counts only the relationships that go with the package itself; the relationships of what it hands
up stay.
Its diagrams go up too, UML structure diagrams and use case diagrams, as more diagrams of the
package around it, whose default diagram stays. The message after the removal counts the diagrams
that moved up and the relationships that went, and its **Undo** brings all of it back; when Archforge
asks first, it counts the diagrams that will move up as well. When packages around it are removed at
the same time, its diagrams go to the first package above all of them that stays, even past a package
that is only moved up. A package with a UML structure diagram is kept when the package that would take
it has no UML structure diagram yet, or no valid default diagram, and the message names that package:
create a UML structure diagram for it, which becomes its default when it has none at all, or choose
one of its UML structure diagrams as its default (its **Default diagram** in Properties). When its
default names a diagram that is gone or another package's and it has no UML structure diagram of its
own, do both: create the UML structure diagram first, then choose it as the default.

### Move a package

A package moves into another package with everything it holds and its own diagram. Its cards
stay where they are on every diagram that shows them, and the line under each names its new owner. Two ways lead there:

- **In Models**, drag its row onto another package's row, or onto a class there.
- **In Properties**, select it and choose its **Parent package**. The menu
  lists every package it may go into, never itself nor one it holds.

A package can't go into itself or into a package it holds. In Models, such a row is ringed in
amber while you hold the package over it, and the drop is refused with the reason. Each move is
one step you can undo, with a notice that offers **Undo**, and the project keeps it once saved.

A move adds no card to its new owner's diagram. To show the package there as well, drag its row
from **Models** onto that diagram; that is a step of its own.

Dragging a card on a diagram only arranges the diagram, wherever you let it go: over another
package's card, or over a package named in the path bar, it keeps its package. Drag several
selected cards at once, and one Undo puts them all back.

<!-- picture: workspace-package-parent light | Properties for the package Sales: its Parent package menu lists the root and Billing -->

### A model that opens with broken merges

No edit can make a package merge itself, directly or through other packages, or merge a package that
holds it or that it holds. A project from an earlier version, or one edited by hand, may still hold
such merges. It opens as it was saved, nothing deleted or repaired, and a banner over the diagram
says so: *Invalid model · Merge cycle found. Authored contents remain available.*, or *Merge of
nested packages found.* when a package merges one it holds or that holds it. Under it the banner
lists the first three merges at fault, such as *Merge cycle: Commerce platform::Sales → Commerce
platform::Shared → Commerce platform::Sales. Remove one merge to resolve this finding.*, and says how
many more there are. Click one, or reach it with Tab and press Enter, to select that merge. Remove
the merges at fault and the banner goes; it shows only for these merges, while a merge rule about
what the packages hold lists its findings under **Problems**. Looking at such a version in
**Versions** shows the same banner.

<!-- picture: workspace-invalid-model light | Shared details open in a project whose packages Sales and Shared merge each other: the banner says Invalid model · Merge cycle found. Authored contents remain available., and lists the two merges of the cycle by their routes -->

## Walk through a shop in packages

A shop's code grows into areas: selling, what every area shares, and getting orders to customers.
This part builds a shop like that in packages, one for each area, and shows its classes and
packages together on one UML structure diagram. Later sections change which diagram a package
opens, delete that diagram, and delete a package from the model. Then they draw a dependency
across branches and turn it into a package import, choose what the import makes available, and
merge one package into another. The last sections show all that a package holds in the end, its
Effective contents, open the sources of what they show, and tell a missing type from one no rule
settles. It is one walkthrough: each section starts
where the one before ends. [Organise the model in
packages](#organise-the-model-in-packages) has the details of each feature it uses.

### Start from a new project

The walkthrough's shop has a project of its own, so the shop of steps 1 to 12 stays as it is.

1. Make a new project as in [Getting started](02-getting-started.md#creating-a-project), named
   *Commerce platform* too.
2. If the folder already holds a project of that name, such as the one from Getting started,
   choose **Change…** and pick another folder.
3. Choose **Create project**.

Archforge doesn't convert older UML models, so a UML model always starts as a new one. An earlier
version stored UML class diagrams of another kind. A project holding them doesn't open: Home names
that kind and suggests creating a new project (see [Closing and
reopening](02-getting-started.md#closing-and-reopening)). Build the model again in a new project,
as here.

### Build the shop's packages

1. Make a UML structure diagram named *Commerce platform*, as in [step
   1](#1-make-a-uml-structure-diagram). Its package is the root package, which has the project's
   name.
2. Choose the **Package** tool (the folder) in the toolbar and click near the top left of the
   canvas. Type *Sales* and press Enter.
3. Choose the **Package** tool again, click to the right of *Sales*, type *Shared* and press
   Enter.
4. Make *Operations* to the right of *Shared* the same way.
5. Make each card larger, so its preview is easier to read: select it and drag the handle at its
   lower right corner down and to the right, until the card is about half as tall again.

Each package comes with a UML structure diagram of its own, named like it. It is the package's
default diagram, the one its card shows in small. Once a class uses a built-in type such as
*String*, **Models** also lists *Types* under the root: that is where Archforge keeps the built-in
types.

Now fill the packages. Select one and choose **Open** on its card, or press ⌘↓ (Ctrl+↓), to go
into it; the classifier tool there makes its classifiers in that package. Make them as in steps 2,
3, 4 and 6:

| Package | What it holds |
| --- | --- |
| *Shared* | The data type *Money* with `amount : Real` and `currency : String`, and the class *CurrencyConverter* with the operation `convert() : Money` |
| *Sales* | The classes *Customer* with `name : String` and *Order* with `number : Integer` and `total : Money`; the association *places* from *Customer* to *Order*, its ends as in step 4; and the package *Payments*, made with the **Package** tool on *Sales*'s diagram |
| *Payments* | The class *Payment* with `amount : Money` |
| *Operations* | The classes *Shipment* with `trackingCode : String` and *Warehouse* with `name : String` |

Fill *Shared* first, so that *Money* is there to type in *Sales* and *Payments*. Then choose
*Commerce platform* in the path bar at the canvas's top left to come back to the root's diagram.

### Show packages and classes from any branch

A UML structure diagram can show packages and classes from anywhere in the model, beside its own.

1. Drag *Payments*'s row from **Models** onto the canvas, under *Sales*. Make its card larger, as
   before.
2. Drag *Order*'s row onto the canvas, to the right of *Payments*.
3. Drag *Customer*'s row onto the canvas, to the right of *Order*.

*Payments*, *Order* and *Customer* stay in *Sales*: showing an element on a diagram never moves it.
The association *places* joins *Order* and *Customer* by itself, since the diagram now shows both
its classes.

Read the diagram:

- **Diagram preview.** Each package's card shows its default diagram in small, labelled *Diagram
  preview*: *Sales*'s shows *Customer*, *Order* and *Payments*. Point at a preview to see which
  diagram it is and where it lives, such as *Diagram preview of Sales, owned by Commerce platform ›
  Sales*.
- **Owner.** Under each package's card, *Owner:* names the packages that hold it, from the root
  down: *Owner: Commerce platform* under *Sales*, *Owner: Commerce platform › Sales* under
  *Payments*.
- **Dimmed cards.** *Order* and *Customer* are dimmed, with *CLASS · SALES* above their names:
  they belong to *Sales*, not to the root package this diagram belongs to.

### Arrange a card or move an element

Dragging a card arranges the diagram. Only an explicit move puts an element into another package.

1. Drag *Customer*'s card up and to the left, onto *Shared*'s card, and let go where it lies wholly
   inside *Shared*'s preview.

*Shared*'s card stops showing its preview: its name moves to the top left of the card, and its tab
stays short and empty. A card wholly inside a preview would look like part of that package, so the
preview makes way while it is there. Nothing in the model changed: *Customer* is still *Sales*'s.
Its card still says *CLASS · SALES*, and **Models** still lists it under *Sales*.

To move *Customer* into *Shared*, say so:

2. Select *Customer*, and in **Properties** open **Owner**. It lists every package by its path from
   the root, then the classes. Its owner now, *Commerce platform › Sales*, is ticked. Last come,
   disabled, those that can't hold *Customer*, each with the reason.

<!-- picture: workspace-guide-structure-owner dark | Customer's card let go inside Shared's card, which shows Shared's name at its top left instead of its preview; Customer, still Sales's, selected, and its Owner menu open in Properties: every package by its path, Commerce platform › Sales ticked and Commerce platform › Shared highlighted, then the classes, and last, disabled, Customer itself and the data type Money, which owns none -->

3. Choose *Commerce platform › Shared*.

The move is one step you can undo. Dragging *Customer*'s row in **Models** onto *Shared*'s row
moves it too.

- **Models** lists *Customer* under *Shared*, and its card here says *CLASS · SHARED*.
- On *Sales*'s diagram, *Customer*'s card stays where it was, now dimmed with *CLASS · SHARED*
  above its name, and *places* still joins it to *Order*.
- *Shared*'s preview doesn't show *Customer*, though *Shared* holds it now. A preview is a picture
  of the package's default diagram, not a list of what the package holds, and *Shared*'s diagram
  doesn't show *Customer*. To show it there, drag its row onto *Shared*'s diagram.

4. Drag *Customer*'s card back to the right of *Order*. *Shared*'s preview comes back.

<!-- picture: workspace-guide-structure-overview light | The root's diagram Commerce platform: Sales, Shared and Operations in a row, each card with its Diagram preview and Owner: Commerce platform under it; under them Payments with Owner: Commerce platform › Sales, then Order and Customer dimmed, joined by their line with orders and * at Order and 1 at Customer, Customer now saying CLASS · SHARED; Models lists Customer under Shared -->

### Choose which diagram a package opens

*Sales*'s card shows its default diagram, *Sales*, with *Customer*, *Order* and *Payments*. On the
overview, the card needs to show only *Order* and *Payments*. Give *Sales* a second UML structure
diagram that shows only them, and make it the default.

1. Choose the **+** at the start of the tab strip, then the **UML structure diagram** card and
   **Continue**, and the **Class diagram** card and **Continue**, as in
   [step 1](#1-make-a-uml-structure-diagram).
2. In **Name**, type *Sales overview*. In **Package**, choose *Sales*. Choose **Create**.
3. The new diagram opens in its own tab. Drag *Order*'s row from **Models** onto it, then
   *Payments*'s row to the right of *Order*.
4. Choose *Commerce platform* in the path bar to come back to the overview.

*Sales*'s card still shows *Sales*. Making another diagram for a package leaves its default as it
was.

5. Select *Sales*'s card. In **Properties**, under **Parent package**, **Default diagram** says
   *Sales*.
6. Open **Default diagram**. It lists the two diagrams of *Sales*, *Sales* and *Sales overview*,
   each with *Commerce platform › Sales*. Choose *Sales overview*.

*Sales*'s card now shows *Sales overview* in small, with *Order* and *Payments*. The choice is one
step you can undo. Nothing else changes. No diagram opens, and no tab closes. [Choose a package's
default diagram](#choose-a-packages-default-diagram) has the details.

The default is also the diagram that opens when you go into the package:

7. With *Sales* still selected, choose **Open** on its card, or press ⌘↓ (Ctrl+↓).

*Sales overview* opens at 100 %, what it shows centred, and the path bar says *Commerce platform ›
Sales*. Zooming in on *Sales*'s card until it fills most of the view goes in too (see [Packages on
a diagram](#packages-on-a-diagram-and-the-diagram-inside-each)).

8. Select *Payments*'s card and choose **Open**.

*Payments*'s diagram opens, with *Payment*, and the path bar ends in *Payments*. Archforge
remembers the way you went in: from *Commerce platform*, through *Sales overview*, to *Payments*.

### Delete a default diagram and come back

A package's default diagram is the one its cards show and the one going in opens. So Archforge
never deletes a default diagram alone. You choose the diagram that takes its place, in the same
step.

1. In the left rail, choose **Diagrams**. Right-click *Sales overview* and choose **Delete
   diagram**.

The dialog says that *Sales overview* is the default diagram of *Sales*, and that *Sales* and its
model elements stay.

2. Open **Replacement** and choose *Sales*.

The dialog now says what will happen: *Sales becomes the default diagram of Sales. Sales overview
will be deleted.*

<!-- picture: workspace-guide-default-replacement light | Inside Payments, Delete diagram on Sales overview has opened its dialog over Diagrams: This is the default diagram of Sales, Replacement Sales chosen, and under it Sales becomes the default diagram of Sales. Sales overview will be deleted. -->

3. Choose **Replace default and delete diagram**, the tick at the foot of the dialog.

*Sales overview* is deleted, and its tab closes. *Sales* is the default of *Sales* again, so
*Sales*'s card shows it. *Order* and *Payments* stay in the model, as deleting a diagram deletes
none of the elements it shows. *Payments*'s diagram stays open, since it was the one shown. The
replacement and the deletion are one step. The message at the bottom of the canvas offers
**Undo**, which brings *Sales overview* back as the default. For a package with no other UML structure
diagram, the dialog asks for the name of a new, empty one instead (see [Diagrams and
Models](03-workspace.md#diagrams-and-models)).

Now go back the way you came:

4. Zoom out on *Payments*'s diagram, with a pinch, the scroll wheel with ⌘ (Ctrl), or the zoom
   buttons, until the zoom reaches 10 %, the least.

Zooming out to 10 % goes back the way you went in. That way leads through *Sales overview*, which
is deleted, so Archforge passes over it to the diagram before it. *Commerce platform* opens again,
and a note under the path bar says so: *Sales overview was deleted. Returned to Commerce platform.*
*Payments*'s tab stays open beside it.

<!-- picture: workspace-guide-default-missing dark | The overview Commerce platform after zooming out of Payments: under the path bar, Sales overview was deleted. Returned to Commerce platform.; Sales's card shows Sales again, and Diagrams lists five UML structure diagrams, Sales overview gone -->

The way back is not part of the model. Archforge keeps it for each open tab while the project is
open. It is never saved, and closing the tab or the project forgets it. With no way back, zooming
out to 10 % goes up instead: it opens the default diagram of the package that holds the package
you are in. The path bar, or ⌘↑ (Ctrl+↑), always opens a package's default diagram, whichever way
you came. [Packages on a
diagram](#packages-on-a-diagram-and-the-diagram-inside-each) has every case.

### Take a card off a diagram or delete a package

Taking a card off a diagram and deleting an element from the model are different, as on every
diagram (see [The
workspace](03-workspace.md#removing-from-a-diagram-versus-deleting-from-the-model)). On a diagram,
Delete takes a card off, and **Delete from the model…**, ⇧Delete (Shift+Delete), asks before it
deletes anything.

1. Select *Payments*'s card on the overview and press Delete.

The card leaves this diagram only. *Payments* is still in **Models**, and *Sales*'s diagram still
shows it.

2. Press ⌘Z (Ctrl Z) to bring the card back.
3. With *Payments*'s card still selected, press ⇧Delete (Shift+Delete). A package's card has no
   right-click menu, so on the canvas this key is how you delete a package from the model.

Archforge asks first, and says what will happen:

- *It disappears from 2 diagrams.* These are the diagrams *Commerce platform* and *Sales*.
- *What it holds moves to Sales.* *Payment* goes up into *Sales*.
- *1 diagram moves to Sales.* *Payments*'s own diagram becomes one more diagram of *Sales*.
  *Sales*'s default stays *Sales*.

Where two packages in these sentences have the same name, each is shown with its path, such as
*Commerce platform › Sales › Archive*.

**Remove from this diagram only** does what Delete did. **Cancel** changes nothing.

4. Choose **Delete**.

The message at the bottom of the canvas counts what happened: *Payments removed; what it held
moved to Sales · 1 diagram moved to Sales*. **Models** lists *Payment* under *Sales*. A
relationship that goes with the package, such as a dependency on it, is counted in the dialog and
in the message too.

When Archforge removes a package that sits in another, what it holds moves up to the package around
it first, and then the package goes. That is Archforge's operation, not a rule of UML.
[Move an element into a package](#move-an-element-into-a-package) says what happens when the
package around it has no default diagram to take the diagrams.

5. Choose **Undo** in the message, or press ⌘Z (Ctrl Z).

*Payments* comes back with *Payment*, its diagram and its cards.

### Draw a dependency between branches

An order's total is an amount of *Money*, which *Shared* holds. So *Order* needs *Shared*: when
*Shared* changes, *Order* may have to change too. UML calls this a *dependency*. *Order* is its
client, the element that depends, and *Shared* is its supplier, the element it depends on. A
dependency can join a class and a package, either way round, wherever each of them lives.

1. On the overview, open the chevron beside the **Relationship** tool and choose **Dependency**.
2. Press on *Order*'s card, drag onto *Shared*'s card, and let go.

A dashed line with an open arrow at *Shared* joins the two cards. The line is selected, and
**Properties** shows the dependency. **Client** says *Class · Order*, with its path *Commerce
platform › Sales › Order* under it. **Supplier** says *Package · Shared*, with *Commerce platform ›
Shared*. *Order* is in *Sales*, *Shared* is in the root package, and the diagram is the root's. The
line is one step you can undo.

3. In **Name**, type *Pricing lookup* and press Enter.

The name shows at the middle of the line. Now draw the same dependency again.

4. Choose the **Relationship** tool, which still draws a dependency. Drag from *Order*'s card onto
   *Shared*'s card once more.

Archforge makes no second dependency. The line of *Pricing lookup* is selected again, and nothing
changes, so there is nothing to undo. Archforge joins two elements by one dependency in each
direction. That is Archforge's rule, not UML's. On a diagram that shows both elements but not the
line, drawing the dependency again adds its line alone. **Undo** takes back that line and keeps the
dependency. A project made with an earlier version may hold several dependencies between the same
two elements. Drawing one again then opens the list **Choose existing dependency**. Each row says
what choosing it does, **Select** or **Add to diagram**. [Step
4](#4-connect-customer-and-order-an-association) has the details.

Delete does not do the same to a dependency's line as to a card. Delete on a card takes only the
card off the diagram. Delete on a selected dependency's line deletes the dependency itself, from the
model and from every diagram that shows it. Archforge does not ask first. The message at the
canvas's foot says *Dependency removed* and offers **Undo**. To keep a dependency but not its line
on one diagram, take a card at one end of the line off that diagram instead. The card's lines leave
the diagram with it, and their relationships stay in the model. [The
workspace](03-workspace.md#removing-from-a-diagram-versus-deleting-from-the-model) explains the
difference.

### Make a dependency's supplier where you let go

*Payments* will need a payment provider, which the shop does not model yet. Let a dependency go on
empty canvas, and Archforge asks what its new supplier is.

1. Choose the **Relationship** tool. Press on *Payments*'s card, drag down onto the empty canvas
   under it, and let go.

A menu opens where you let go: **Create supplier**. It says where the new supplier goes,
**In Commerce platform**. That is the package of this diagram, not *Sales*, which holds *Payments*.
Then it offers **Class** and **Package**. Nothing is made yet, and Escape closes the menu.

<!-- picture: workspace-guide-dependency-supplier light | The overview with Order's dependency Pricing lookup on Shared selected, its dashed line and name between Order's card and Shared's; Properties shows its Name, its Client Class · Order with Commerce platform › Sales › Order and its Supplier Package · Shared with Commerce platform › Shared; under Payments, the menu Create supplier, In Commerce platform, with Class and Package -->

2. Choose **Class**.

*Class 1* appears where you let go, in *Commerce platform*, with a dependency from *Payments* to it.
The class is selected and its name is ready to type. **Package** would make *Package 1* instead,
with a UML structure diagram of its own. Either way, the new element, its card and the dependency
are one step.

3. Press Escape, which keeps the name *Class 1*. Then press ⌘Z (Ctrl Z).

One Undo takes back the class, its card and the dependency together. The shop does not need them.

### Turn a dependency into an import

*Order* is not the only element of *Sales* that uses *Shared*. *Payment*, in *Payments* inside
*Sales*, has an amount of *Money* too, and *places* joins *Order* to *Customer*, which *Shared*
holds. So *Sales* as a whole depends on *Shared*. Move the dependency's end instead of drawing
another dependency.

1. Click the line of *Pricing lookup* to select it. Drag the round handle at the line's end on
   *Order* onto *Sales*'s card.

The line now runs from *Sales* to *Shared*, and **Client** says *Package · Sales*. It is the same
dependency with the same name, moved in one step you can undo. Its line follows on every diagram
that shows both ends. [Moving a line's end](#moving-a-lines-end) says where each kind of end can
go.

A dependency only says that *Sales* uses *Shared*. A *package import* says more: the members of
*Shared* become available in *Sales*. Archforge can change a relationship into another kind, and
shows you what the change does before it makes it.

2. With *Pricing lookup* selected, choose **Change kind** in **Properties**.

The review **Change relationship kind** opens over the window. Nothing has changed yet.

3. Open **New kind** and choose **Package import**.
4. Open **Visibility** and choose **Public**. Archforge never chooses the visibility for you.

Read the review from the top:

- The two ends keep their direction, under the names an import gives them. *Sales* is the
  **Importing package**, and *Shared* is the **Imported package**.
- **Changes** says what the import does: *The members of Shared become available in Sales.*
- **Fields removed** lists what an import has no place for, with each value: the dependency's
  name, *Pricing lookup*, and its own visibility, *Public*. The import's visibility is the one you
  chose.
- **Diagram appearances** is the layout check. It names each diagram that shows the line and says
  what happens to the line there. Here it names one diagram, the overview, *Commerce platform* in
  the package *Commerce platform*. The line is kept with its layout, the diagram holds one line
  before and after, and the label *Pricing lookup* is removed, as an import has no name to show.

Beside the buttons at the review's foot, the review says *No changes have been made.*

<!-- picture: workspace-guide-conversion-review dark | The review of Pricing lookup, now from Sales to Shared, over the window: Change relationship kind, Dependency → Package import, the New kind Package import, the Importing package Sales and the Imported package Shared with their paths, the Visibility Public, under Changes that the members of Shared become available in Sales, under Fields removed Name: Pricing lookup and Visibility: Public, under Diagram appearances · 1 diagram Commerce platform with its line kept with its layout, one line before and after and the label Pricing lookup removed, and beside Cancel and Apply that no changes have been made -->

5. Choose **Apply conversion**, the tick at the review's foot.

The review closes. A package import from *Sales* to *Shared* takes the dependency's place, on the
same line of the overview, now labelled `«import»`, and it is selected. **Properties** shows its
**Importing package**, its **Imported package** and its **Visibility**, *Public*. [Choose a
package's default diagram](#choose-a-packages-default-diagram) describes the rest of a package
import's Properties. The message at the canvas's foot says *Changed Pricing lookup: Dependency →
Package import.* and offers **Undo**.

6. Choose **Undo** in the message, or press ⌘Z (Ctrl Z).

*Pricing lookup* comes back as it was: a dependency from *Sales* to *Shared*, with its name on its
line. One Undo takes back the whole change, and Redo makes it again. Before you apply, **Cancel
conversion**, the cross beside the tick, or Escape closes the review and changes nothing. [Moving a
line's end](#moving-a-lines-end) describes the review in full, including a change to a kind that
the two packages already have a relationship of.

### Make another package's members available: an import

The section before turned *Pricing lookup* into an import of *Shared* by *Sales*, then took the
change back. Make it again.

1. Press ⇧⌘Z (Ctrl Shift Z), or choose **Edit ▸ Redo**. If you have changed the model since, do
   steps 2 to 5 of [Turn a dependency into an import](#turn-a-dependency-into-an-import) again
   instead.
2. Click the line between *Sales* and *Shared* to select it.

The line says `«import»`. **Properties** shows the **Importing package**, *Package · Sales*, and
the **Imported package**, *Package · Shared*, each with its path under it. **Visibility** says
**Public**.

The import makes the members of *Shared* available in *Sales* by their names: *Money*,
*CurrencyConverter* and *Customer*. Each of them stays in *Shared*. A public import also passes
them on, so a package that imports *Sales* gets them through *Sales*.

The import changes no card. *Order*'s total was typed *Money* before *Sales* imported *Shared*, as a
member's type can be any type of the model. The import says which names *Sales* can use without
naming *Shared*. When an imported name clashes with another, such as the name of an element that
*Sales* owns, Archforge lists a problem. [Choose a package's default
diagram](#choose-a-packages-default-diagram) describes these problems with the rest of a package
import's Properties.

An import brings only the public members of the package it imports. *Sales* works with amounts of
*Money* and leaves converting them to *Shared*. Make *CurrencyConverter* private:

3. In **Models**, open *Shared*'s row with its arrow, then click *CurrencyConverter*.
4. In **Properties**, open **Visibility** and choose **Private**.

The import now brings *Money* and *Customer* alone. *CurrencyConverter* stays in *Shared*, and no
import of *Shared* brings it. The change is one step you can undo.

The import has a **Visibility** of its own, which says what *Sales* passes on.

5. Click the import's line again. In **Properties**, open **Visibility**.

The menu offers **Public** and **Private**.

<!-- picture: workspace-guide-import-visibility light | The overview framed on Sales and Shared, Sales's import of Shared selected, its dashed line labelled «import»; Models open on Shared's Money, CurrencyConverter and Customer; Properties shows the Package import with its Importing package Package · Sales and Imported package Package · Shared with their paths, Change kind, and its Visibility menu open on Public and Private, Private highlighted -->

6. Choose **Private**.

The import is now a *package access*. The line says `«access»`, and **Properties** shows **Package
access**. *Money* and *Customer* are still available in *Sales*, but *Sales* passes them on to no
package. The change is one step you can undo. To draw an import of either kind, choose **Package
import** or **Package access** for the **Relationship** tool, as [step
4](#4-connect-customer-and-order-an-association) describes.

### Combine two packages: a merge

*Operations* delivers orders, so it needs each customer's address. It prints the customer's name on
the label too. *Shared*'s *Customer* has the name but no address, and an import would bring it as
it is. Instead, give *Operations* a *Customer* of its own with what delivery adds, and let
*Operations* take in *Shared*'s. UML calls this a *package merge*: the receiving package takes in
what the merged package holds, element by element.

1. Select *Operations*'s card and choose **Open**, or press ⌘↓ (Ctrl+↓).
2. Make the class *Customer* under *Shipment*, as in [step
   2](#2-add-the-classes-customer-and-order).
3. Give it the attribute *address* of type *String*, as in [step
   3](#3-say-what-a-class-knows-and-does-attributes-and-operations).
4. In the draft row that opens under it, type *name* and press Enter without a type. Then press
   Escape.
5. Choose *Commerce platform* in the path bar to come back to the overview.
6. Open the chevron beside the **Relationship** tool and choose **Package merge**.
7. Press on *Operations*'s card, drag onto *Shared*'s card, and let go.

A dashed line with an open arrow at *Shared* joins the two cards, labelled `«merge»`. The merge is
selected, and **Properties** shows *Operations* as its **Receiving package** and *Shared* as its
**Merged package**. The merge is one step you can undo.

*Operations* now takes in what *Shared* holds. Archforge matches the elements of the two packages by
name and kind. The two *Customer* classes match, so *Operations* has one *Customer*, with *address*
and *name*. *Money* matches nothing in *Operations* and comes in as it is. Both packages stay as
they are stored: *Operations*'s own *Customer* still holds *address* and *name* alone, and *Shared*
doesn't change.

**Validation** in **Properties** says what UML's merge rules found: *Not fully verified: 2 merge
rule findings.*, with a warning mark before it. The two names are the reason. *Shared*'s *name* is
a *String*, and *Operations*'s has no type. Matched, they make one *name*, and no merge rule says
which type it takes. So rule C6, which compares the types of matched elements, could not be checked.
Rule C5 could not be checked either, as it holds only when every other rule holds. **Problems · 2**
lists both findings, each with its rule and the elements it concerns by their paths. Click one to
select the element it is about. On the canvas, the merge's line carries a problem badge.

<!-- picture: workspace-guide-merge-findings dark | The overview framed on Shared and Operations: the line labelled «access» comes in to Shared from the left, and Operations's merge of Shared, a dashed line labelled «merge» with an open arrow at Shared and a problem badge, is selected; Operations's preview shows its three classes, and Models lists a Customer under both Shared and Operations; Properties shows the Package merge with its Receiving package Package · Operations and Merged package Package · Shared with their paths, Change kind, Validation with a warning mark saying Not fully verified: 2 merge rule findings., and under Problems · 2 that rules C5 and C6 could not be checked, C6 for the two Customers' names -->

A merge rule never stops a merge. The merge is drawn and kept, and its findings are listed. To
settle these findings, give *Operations*'s *name* the type *String*, as *Shared*'s has.
**Validation** then says *No violations found in the checked scope.*, and both findings go. The
walkthrough leaves *name* without a type. [Choose a package's default
diagram](#choose-a-packages-default-diagram) describes a merge's **Validation** in full.

Some merges Archforge refuses before anything changes.

8. Choose the **Relationship** tool, which still draws a merge. Drag from *Shared*'s card onto
   *Operations*'s card.

Nothing is drawn. The top of the canvas says *This merge would close a cycle of merges: Commerce
platform::Shared → Commerce platform::Operations → Commerce platform::Shared. A package never
merges itself, directly or through others. Nothing was changed.* Archforge refuses a merge between
a package and one it holds in the same way, such as a merge from *Sales* onto *Payments*, which
*Sales* holds.

So no edit makes a cycle of merges, or a merge between a package and one it holds. A project from
an earlier version, or one edited by hand, may still hold one. Such a project opens as it was
saved. A banner over the diagram says what is wrong, such as *Invalid model · Merge cycle found.
Authored contents remain available.*, and lists the merges at fault. It goes once they are removed.
[A model that opens with broken merges](#a-model-that-opens-with-broken-merges) describes it.

### See all that a package holds: Effective contents

*Operations* now holds more than its diagram shows. Its own classes are there, and its merge takes
in what *Shared* holds. To check what a delivery can work with, look at all of it at once, as a
packing list shows all that a box holds, not only what lies on top. UML calls what a merge makes the
*resulting package*. Archforge shows it, with what the package's imports make available, as its
**Effective contents**.

1. Choose **Select**, the arrow in the toolbar. Select *Operations*'s card and choose **Open**, or
   press ⌘↓ (Ctrl+↓).
2. Choose **Effective contents** at the canvas's top right.

The button is highlighted, and the tab reads *Operations · Effective*. A band at the canvas's top
left says *Effective contents · Whole package · Read only*, then *Commerce platform › Operations*,
then *Includes available elements not placed on Operations*. Effective contents show the whole
package: every element it has in the end, whether or not its diagram places it.

Archforge lays out the cards itself, each under a word that says where it comes from:

- **Local**: *Shipment* and *Warehouse*, which *Operations* owns.
- **Local + Merged**: *Customer*, *Operations*'s own matched with *Shared*'s. It is one card, with
  `+ address : String` and `+ name : Type unresolved`.
- **Merged**: *CurrencyConverter* and *Money*, which come from *Shared*. A merge takes in private
  elements too, so *CurrencyConverter* is here, though no import of *Shared* brings it.

A third word, **Imported**, marks what an import brings. On *Sales*'s diagram, Effective contents
show *Money* and *Customer* under **Imported**, brought by its access of *Shared*, and no
*CurrencyConverter*, which is private. [How Archforge reads UML](#how-archforge-reads-uml) gives
the rules it follows to work out what imports bring.

Effective contents change nothing in the model. They are a view Archforge works out from it: the
cards can't be moved or edited there, and the tools that would change the model are off. Try to
drag a card and the canvas says *Effective contents are read only; nothing was changed.* Entering
and leaving makes no step to undo. To leave, choose **Effective contents** again: the authored
diagram comes back as you left it. Each tab enters and leaves on its own.

The band also says how far Archforge could check the result: *Not fully verified · 1 unresolved
check*. That check is the merge's finding from the section before: rule C6 could not be checked for
the two names. Rule C5 holds only when the other rules do, so the band doesn't count it again.
Under the count, the band names what this leaves open: *Type unresolved for Commerce platform ›
Operations › Customer › name: none in Commerce platform › Operations › Customer; Commerce platform ›
Types › String in Commerce platform › Shared › Customer*.

### Open a result's source, and come back

A result is made from the elements it comes from, its *sources*. Look at *Customer*'s.

3. Click *Customer*'s card.

**Properties** shows *Customer*, *Effective result · Read only* under its name, then **Sources ·
2**. Each source has the word for where it comes from, its path, and what it gives the result:

- **Local**, *Commerce platform › Operations › Customer*: `address : String` and `name : Type
  unresolved`, with *This source gives no type* under it.
- **Merged**, *Commerce platform › Shared › Customer*: `name : Type unresolved`, with *This source
  gives Commerce platform › Types › String* under it.

**Unresolved checks · 1** lists rule C6, which could not be checked for the two names.

You can't edit a result, but you can edit its sources. Each has an arrow at its right, **Open
editable source**.

4. Choose the arrow beside *Commerce platform › Shared › Customer*.

Archforge goes to a diagram that shows the source: an open tab first, the one you used last. Here
it is the overview's tab, which comes to the front with *Shared*'s *Customer* selected and its card
in the centre. *Operations*'s tab stays as it was, in Effective contents. Under the path bar the
overview says *Editing the authored source. Operations remains open in Effective contents.*, and
at the canvas's top right an arrow leads back, **Return to Effective contents · Operations**.
**Properties** says *Changes here update the authored model. Return to Operations to inspect the
refreshed effective contents.* With no tab open on such a diagram, Archforge opens the default
diagram of the source's package where it shows the source, or the one diagram that does, or asks
which when several do.

*Shared*'s *Customer* could hold a phone number. Some customers give none, and the shop hasn't
chosen how to store one yet, so leave its type out on purpose. UML allows an attribute with no type.

5. Click *Customer*'s card, so the canvas takes the keys, and press ⌘↩ (Ctrl Enter). In the draft
   row, type *phone* and press Enter without a type. Then press Escape.
6. Choose **Return to Effective contents · Operations**, the arrow at the canvas's top right. Or
   choose *Operations*'s tab.

The edit changed the model, so Archforge works out *Operations*'s Effective contents again. Until
the new result shows, the last one stays drawn, dimmed, under *Refreshing effective contents…* and
*Updating the whole package. You can continue navigating or leave this view.* The band says
*Refreshing · Findings pending*: the last result's findings no longer count. Nothing in the dimmed
cards can be selected, and **Properties** says *Select a result to see its sources.*

<!-- picture: workspace-guide-effective-stale dark | Operations's tab, Operations · Effective, just after Return to Effective contents: the band says Effective contents · Whole package · Read only, Commerce platform › Operations, Includes available elements not placed on Operations and Refreshing · Findings pending; the last result drawn dimmed, Refreshing effective contents… and Updating the whole package. You can continue navigating or leave this view. over the tops of Shipment and Warehouse, Customer under Local + Merged with + address : String and + name : Type unresolved but no phone yet, CurrencyConverter under Merged and Money's card at the foot; Models lists phone under Shared's Customer; Properties says Select a result to see its sources. -->

When the new result shows, *Customer* is selected again, and its card now reads `+ phone` too.
Effective contents refresh the same way after any change to the model, by you, an agent, Undo or
Redo. If the new result has no counterpart of the result you selected, the canvas says *The selected
result changed.*

The other source, *Operations*'s own *Customer*, is on *Operations*'s diagram alone. Its arrow
selects it in **Models** and **Properties**, and the canvas says *Only this diagram shows this
source, so it is shown in Models and Properties.* **Leave Effective contents** under it shows it on
the authored diagram.

### No type, or a type unresolved

*Customer*'s card reads `+ address : String`, `+ name : Type unresolved` and `+ phone`. Neither
*name* nor *phone* has a type here, but they say different things.

- *name* comes from two sources that disagree. *Shared*'s gives it the type *String*, and
  *Operations*'s gives none. No merge rule says which one wins, so the card says *Type
  unresolved*, the band counts an unresolved check, and **Properties** says what each source gives
  under its row.
- *phone* comes from *Shared*'s *Customer* alone, which gives it no type. No source gives one, so
  the result has none either. The row reads `+ phone`, as it does in *Shared*, and nothing is left
  open: the band still says *Not fully verified · 1 unresolved check*. Under the **Merged** source,
  **Properties** lists `phone` among what it gives.

So *Type unresolved* asks you to decide, and a missing type is a choice the model already made. To
settle *name*, give *Operations*'s *name* the type *String*, as [Combine two packages: a
merge](#combine-two-packages-a-merge) says.

<!-- picture: workspace-guide-effective-sources light | Operations's Effective contents again, Models folded away: the merged Customer selected under Local + Merged, reading + address : String, + name : Type unresolved and + phone; Shipment and Warehouse under Local, CurrencyConverter and Money under Merged; the band says Not fully verified · 1 unresolved check and Type unresolved for Commerce platform › Operations › Customer › name: none in Commerce platform › Operations › Customer; Commerce platform › Types › String in Commerce platform › Shared › Customer; Properties shows Customer, Effective result · Read only, and Sources · 2: Local, Commerce platform › Operations › Customer, giving address : String and name : Type unresolved with This source gives no type, and Merged, Commerce platform › Shared › Customer, giving name : Type unresolved with This source gives Commerce platform › Types › String, and phone, each with its arrow; then Unresolved checks · 1, rule C6 for the two names -->

7. Choose **Effective contents** to leave them.

*Operations*'s diagram is as you left it. Its own *Customer* still holds *address* and *name*
alone: *phone* is *Shared*'s, and *Operations* has it only through its merge. This ends the
walkthrough.

### What was verified

Checked on 9 December 2026, against the development version that became 0.15.0:

- Every picture in this walkthrough is drawn by Archforge itself from the *Commerce platform*
  project, in light and in dark, and each one was compared with its steps and with the words it
  quotes. The tests behind the pictures build the project, follow the steps that lead to each
  picture, and check that what the text says is on screen.
- The messages this walkthrough quotes but does not picture, such as the question before a package
  is deleted and the message after it, were compared with Archforge's own wording.
- Every step was followed by hand on macOS, from a new project, in a draft build of 0.15.0 made
  for its release. What Archforge showed agreed with the text, the package deletion steps and
  their messages included.

Some pictures leave a little out: the map in the corner of the canvas covers the end of a row or
two, a card at the foot of the canvas is cut off, and at the zoom used for the overview the words
under each card are small. None of it changes what the steps say.

## Walk through five object diagrams

A class diagram says what may be: a *Person* may be the father of a *Person*. An object diagram shows
what is, in one example: *Don* is the father of *Josh*. Draw one to check a class diagram against a
real case, or to explain it to somebody.

This part rebuilds the five examples that the UML specification draws, UML 2.5.1's Figures 9.28 to
9.32. Each adds one idea. Five words to know first:

- An **object** is one instance of a class. *Don* is an object of the class *Person*. UML's own term is
  *instance specification*.
- A **slot** is an object's place for one attribute of its class. An *Address* with a street name has a
  slot for *streetName*.
- A **value** is what a slot holds: a text, a number or another object.
- A **link** joins two objects, as an association joins their classes.
- A **snapshot** is the objects, values and links of one moment. An object diagram shows a snapshot,
  or a part of one.

### Make a package for each subject

Do [steps 1 to 4](#1-make-a-uml-structure-diagram) first, in the same project or a new one. They show
how to make a diagram, a class, an attribute and an association, which the steps here only name.

1. On the diagram *Commerce* of step 1, choose the **Package** tool, click on empty canvas, type
   *Places* and press Enter.
2. Make the packages *Links* and *Shapes* beside it the same way.

Each package comes with a class diagram of its own, named like it. The classes go there, and the
objects on object diagrams beside it.

### An object that is one value: Figure 9.28

An object can stand for one plain value, such as the name of a street.

1. On *Commerce*, select *Places* and choose **Open** on its card, or press ⌘↓ (Ctrl+↓).
2. Add the class *Address* with the attributes `streetName : String` and `streetNumber : Integer`.
3. Choose the **+** at the start of the tab strip, then the **UML structure diagram** card and
   **Continue**, then the **Object diagram** card and **Continue**. In **Name**, type *Values*.
   **Package** shows the package of what you have selected, here *Places*. If it shows another one,
   choose *Places*. Then choose **Create**.
4. Choose the **Object** tool, the first after **Pan**, and click on the canvas. Type *streetName* and
   press Enter.
5. In **Properties**, choose the **+** of **Classifiers**, then *String*. The card reads
   `streetName : String`: the object's name, a colon and what it is an instance of. The line under it
   says that it is an instance. (The menu offers *String* because *Address* uses it: a built-in type
   is there once an attribute has it.)
6. In **Value**, type *S. Crown Street*, without quotes, and press Enter.
7. The card is now too narrow. Drag the handle at its lower right corner to the right until the whole
   text shows.

<!-- picture: workspace-object-value light | Figure 9.28 on the object diagram Values: the card streetName : String, underlined, then = "S. Crown Street" after it, smaller and muted -->

### An object with slots: Figure 9.29

Most objects have a slot for each fact you know of them.

1. Make a second object diagram in the package *Places*, as in step 3 above, named *Slots with values*.
2. Place an object named *myAddress* on it, and choose *Address* for its **Classifiers**. **Slots** now
   lists the attributes of *Address*, each *not shown*.
3. Under *streetName*, type *S. Crown Street* and press Enter. Under *streetNumber*, type *381* and
   press Enter. The card lists a row for each.
4. Under *streetNumber*, tick **Show type on this diagram**. Its row now reads
   `streetNumber : Integer = 381`.
5. Make the card wider, until its name and both rows show whole.

<!-- picture: workspace-object-slots light | Figure 9.29 on the object diagram Slots with values: the card myAddress : Address, underlined, over the rows streetName = "S. Crown Street" and streetNumber : Integer = 381 -->

An example says only what you want it to say. Leave an attribute at *not shown* and the card leaves
it out, which is no mistake.

### Two objects and a link: Figure 9.30

A link needs an association to follow, so the association comes first. Here both its ends are at one
class.

1. Go back to the tab *Commerce* and open *Links*. Add the class *Person*.
2. Choose the **Relationship** tool with the kind **Association**. Press on *Person*, drag a little way
   and let go on the same card. A line leaves *Person* and comes back to it.
3. **Properties** shows two sections named **End at Person**. Type *father* in the **Role** of the
   first and press Enter, then *son* in the **Role** of the second and press Enter.
4. Make an object diagram named *Father and son* in the package *Links*. Place *Don* on the left and
   *Josh* on the right, and choose *Person* for the **Classifiers** of each.
5. Choose the **Link** tool, after **Object**. Press on *Don*, drag onto *Josh* and let go.

A line joins the two, with *father* at *Don* and *son* at *Josh*. The object you start from takes the
association's first end. The line has no multiplicity: that says how many there may be, and a link is
one.

<!-- picture: workspace-link-figure light | Figure 9.30 on the object diagram Father and son: Don : Person and Josh : Person joined by a line, with father under the line at Don's end and son at Josh's -->

### A slot that holds an object: Figure 9.31

A value can be an object too.

1. Go back to the tab *Commerce* and open *Shapes*. Add the class *Area*, then the class *Window* with
   the attribute `size : Area`.
2. Make an object diagram named *Window and area* in the package *Shapes*. Place an object on the
   left and press Enter without typing a name, then choose *Window* for its **Classifiers**. The
   card reads `: Window`, some window that needs no name.
3. Place *medium* on the right, and choose *Area* for its **Classifiers**.
4. Select `: Window`. Under **Slots**, open the list of *size* and choose *medium : Area*.

The card lists `size = medium`. The slot holds the object itself and not its name: rename *medium*, and
the row says the new name.

<!-- picture: workspace-slot-row-figure light | Figure 9.31 on the object diagram Window and area: : Window with the row size = medium, and medium : Area beside it, no line between them -->

### The same slot drawn as a line: Figure 9.32

A row says little when you want to see what belongs to what. The same value can be a line.

1. With `: Window` selected, tick **Show as path on this diagram** under *size*. The row leaves the
   card, and a line with an open arrow runs to *medium*, with *size* beside the arrow.
2. The card keeps the height it had with the row, so the line bends. Drag the handle at its lower
   right corner up until the card is as high as *medium*'s, and the line runs straight.

<!-- picture: workspace-slot-path-figure light | Figure 9.32 on the object diagram Window and area: : Window without a row, joined to medium : Area by a line with an open arrow and size at medium -->

This line is not a link. It follows an attribute and no association, and it has an arrow at the value.
Untick the box and the row comes back: the model is the same either way.

### How these differ from the printed figures

The words are the specification's. The look is Archforge's own: rounded cards, *OBJECT* above each
name, text at the left, an object's name in bolder type than its class, straight quotes, and a space on
each side of the colon. In Figure 9.28 the specification prints the value under the name. It allows the
form after `=` too, which Archforge writes, in smaller and lighter type.

The rules and the other ways in are in the [Reference](#reference): [objects](#objects-on-a-diagram),
[links](#links-between-objects), [links that are objects too](#link-objects),
[slots drawn as lines](#slots-drawn-as-paths) and [examples that no longer fit their
classes](#when-an-example-no-longer-fits-its-classes). An agent can [build the same five
figures](07-agents.md#rebuild-the-specifications-object-diagrams).

## Going further

Steps 1 to 12 cover what most UML models need. Each section below adds one more idea, for when
your model needs it. Read only the ones you need: each starts from the model as step 12 left it,
unless it says it builds on the section before. Each uses the same pattern: the problem first, then
the steps, then what you see and how to change it later. The [Reference](#reference) has the
rules and the other ways in.

| You want to say | Read |
|---|---|
| A value or an action belongs to the class as a whole, not to each instance | [Static members](#a-member-of-the-class-as-a-whole-static-members) |
| A related item is found by a key, such as a customer's order by its number | [Qualified associations](#find-an-item-by-a-key-qualified-associations) |
| A link only makes sense between three things at once | [N-ary associations](#link-three-things-at-once-n-ary-associations) |
| The more specific kinds of a class cover it, and whether they overlap | [Generalization sets](#divide-a-class-into-kinds-generalization-sets) |
| Nothing may be a more specific kind of a class | [Final](#allow-no-more-specific-kinds-final) |
| A more specific class may not replace a member it inherits | [Leaf](#allow-no-replaced-members-leaf) |
| A type belongs inside the one class that uses it | [Nested classifiers](#keep-a-type-inside-its-class-nested-classifiers) |
| One class works for many types, with blanks to fill in | [Defining a template](#one-class-for-many-types-defining-a-template) |
| A class is such a class with its blanks filled in | [Binding a template](#fill-in-a-template-binding-it) |
| Words and values of your own, such as a database table's name | [Defining a profile](#words-of-your-own-defining-a-profile-and-its-stereotypes) and [applying stereotypes](#label-elements-with-your-words-applying-stereotypes) |
| A rule, such as "an order's number is above zero" | [Step 12](#12-state-a-rule-constraints) |

The pictures in this part come from the latest Archforge release, so they need an internet
connection and show the newest version of each screen.

### A member of the class as a whole: static members

Most facts and actions belong to each instance: every order has its own number. Some belong to the
class as a whole. Handing out the next free order number is one counter for all orders, not one
per order. UML calls such a member *static*, and draws it underlined.

Start from the Commerce diagram of steps 1 to 12.

1. Select *Order*.
2. Press ⇧⌘↩ (Ctrl Shift Enter). A draft row opens in the operations compartment.
3. Type *nextNumber*, press Tab, type *Integer*, and press Enter.
4. Press Escape to close the empty draft.
5. In **Properties**, under **Operations**, choose the pencil on *nextNumber*. Its editor opens.
6. Tick **Static**.
7. Choose the check at the editor's foot.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-static-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-static-light.png" alt="Order selected; its operation nextNumber() : Integer is underlined on its card, and the operation editor in Properties has Static ticked." width="100%">
</picture>

*An underlined row is a static member: it belongs to Order itself, not to each order.*

The row `+ nextNumber() : Integer` is now underlined, on every card that shows *Order* and in
**Properties**. (The picture shows its editor opened again with the pencil.) An attribute works
the same way: tick **Static** in its editor for a value that all instances share, such as the last
number handed out.

To undo it, open the editor again and clear **Static**: the underline goes. An operation that is
both static and **Abstract** is underlined and slanted.

### Find an item by a key: qualified associations

A customer places many orders, and you often look one up by its number: "this customer's order
7". A customer and a number together pick out at most one order. The value that does the picking
is a *qualifier*, and an association with one is a *qualified association*.

Start from the Commerce diagram, with the association *places* of
[step 4](#4-connect-customer-and-order-an-association).

1. Click the line *places* to select it. **Properties** shows a section for each end.
2. Below the fields of **End at Customer**, find **Qualifiers · 0** and choose its **+**. An editor
   opens.
3. In **Name**, type *number*.
4. Open **Type** and choose *Integer*.
5. Leave **Multiplicity** empty: one number picks.
6. Choose the check at the editor's foot.
7. Under **End at Order**, the field that said **Multiplicity** now says **Per qualifier value**.
   Open it and choose `0..1`.

The qualifier goes on the end of the class that does the looking up: a customer looks up its
orders, so it is on **End at Customer**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-qualifier-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-qualifier-light.png" alt="The association places selected: a small box number : Integer against Customer's card, 0..1 at Order's end; Properties shows End at Customer with Qualifiers · 1 and the qualifier editor open on number." width="100%">
</picture>

*The box against Customer holds the qualifier. Read the line as: one customer and one number pick
0..1 orders.*

A small box reading `number : Integer` sits against *Customer*'s card, where the line starts. The
`0..1` at *Order* now counts the orders for one number, not all of a customer's orders. The
qualifier's editor says it in words: choose the pencil on *number* to see *One Customer and one
number pick 0..1 orders.*, as the picture does. (While you typed it, before step 7, it said
*pick \* orders*.) If the box pushes the line's labels together, drag *Customer*'s card a little
to the left; the picture shows it moved.

A qualifier is not an attribute: *Customer*'s card and its **Attributes** do not list it.

- **Change it:** choose the pencil on its row under **Qualifiers**, or double-click the row.
- **Remove it:** in its editor, choose the red bin.
- **Several qualifiers:** add more with **+**; the arrows in the editor change their order.

More in the reference: [Qualified associations](#qualified-associations).

### Link three things at once: n-ary associations

The shop recommends products to customers, and each recommendation comes from a catalog, such as
the summer catalog. Such a link only makes sense with all three: which customer, which product,
which catalog. Lines between pairs of classes cannot say which catalog recommended which product
to whom. An association that joins three or more classes at once is an *n-ary association*. It is
drawn as a diamond with a leg to each class.

Start with a new UML structure diagram, so the legs have room.

1. Make a UML structure diagram named *Recommendations*, as in [step
   1](#1-make-a-uml-structure-diagram).
2. Drag *Customer*'s row from **Models** onto the canvas, towards the top left.
3. Drag *Product*'s row onto the canvas, towards the top right.
4. Choose the classifier tool (its tooltip says **Class**) and click below the two cards.
5. Type *Catalog* and press Enter.
6. Open the chevron beside the **Relationship** tool and choose **N-ary association**, below the
   line after **Association class**. Its tooltip says to click each class in turn.
7. Click *Customer*.
8. Click *Product*. A diamond appears between them, and the bar at the top of the canvas counts
   the ends.
9. Click *Catalog*.
10. Press Enter. The association is drawn and selected.
11. In **Properties**, type *recommends* in **Name** and press Enter.
12. Under **Ends · 3**, choose the pencil on the *catalog* row. The end's editor opens.
13. Open **Multiplicity** and choose `1`.
14. Choose the check at the editor's foot, or press Enter.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-nary-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-nary-light.png" alt="The diagram Recommendations: a diamond named recommends with legs to Customer, Product and Catalog, 1 at Catalog; Properties shows Ends · 3 with the editor open on the catalog end." width="100%">
</picture>

*One association, three legs. Each end's multiplicity counts the instances at that end for one
choice at every other end: for one customer and one product, exactly one catalog.*

Each end is named after its class (*customer*, *product*, *catalog*) and starts at `*`, any
number. A click on the diamond or on any leg selects the whole association. (The picture shows the
*catalog* end's editor opened again with its pencil.)

- **Add an end:** choose **+** beside **Ends**, or right-click the diamond and choose **Add end**,
  then click a class.
- **Move an end:** drag the end of a leg onto another class.
- **Remove an end:** choose the red bin in the end's editor. With three ends left, Archforge asks
  first: **Keep 3 ends** changes nothing, **Make it binary** turns it into an ordinary association
  between the two classes left.
- **Take it off this diagram:** press Delete (⌫). **Delete it from the model:** press ⇧⌫ (Shift
  Delete); Archforge asks *Delete recommends from the model?*, and **Delete** confirms.

If you press Escape, choose another tool or click empty canvas while drawing, nothing is added. An
n-ary association joins classes and interfaces only. More in the reference:
[N-ary associations](#n-ary-associations).

### Divide a class into kinds: generalization sets

A payment is made by card, by bank transfer or from a wallet, and every payment is exactly one of
these. A generalization says one class is a more specific kind of another: a card payment is a
kind of payment. It does not say whether the kinds cover every payment, or whether one payment can
be two kinds at once. A *generalization set* groups the generalizations to one class and says
both.

Start with a new UML structure diagram for payments.

1. Make a UML structure diagram named *Payments*, as in [step 1](#1-make-a-uml-structure-diagram).
2. With the classifier tool on **Class**, click near the top and add the class *Payment*.
3. With *Payment* selected, press ⌘↩ (Ctrl Enter), type *amount*, press Tab, type *Money*, and
   press Enter. Press Escape.
4. Add three classes in a row below *Payment*: for each, choose the classifier tool, click, type
   its name and press Enter. Name them *CardPayment*, *BankTransfer* and *WalletPayment*.
5. Open the chevron beside the **Relationship** tool and choose **Generalization**.
6. Press on *CardPayment*, drag onto *Payment*, and let go. A line with a hollow triangle at
   *Payment* says that a card payment is a kind of payment.
7. Choose the **Relationship** tool again (it still draws generalizations) and drag from
   *BankTransfer* onto *Payment*.
8. Do the same from *WalletPayment* onto *Payment*.
9. Click *CardPayment*'s line to select it.
10. Hold Shift and click the other two lines. All three are selected.
11. Right-click one of them and choose **Create generalization set…** (⌥⌘G, or Ctrl Alt G).
    **Properties** shows the new set, named *GeneralizationSet 1*, its **Name** field active.
12. Select the whole name with ⌘A (Ctrl A), type *method*, and press Enter.
13. Under **Completeness**, choose **Complete**.
14. Under **Disjointness**, choose **Disjoint**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-generalization-set-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-generalization-set-light.png" alt="The diagram Payments: CardPayment, BankTransfer and WalletPayment below Payment, their generalizations crossed by a dashed line labelled method {complete, disjoint}; Properties shows the set with Complete and Disjoint chosen and its three members." width="100%">
</picture>

*The dashed line across the three generalizations is the set. Its label says every payment is
exactly one of these kinds.*

The two choices mean:

- **Complete**: every payment is one of these kinds; there is no plain payment. **Incomplete**:
  there may be payments of other kinds too.
- **Disjoint**: no payment is two kinds at once. **Overlapping**: one payment may be several kinds.

A new set starts **Incomplete** and **Overlapping**, and its label says `{incomplete,
overlapping}` until you choose otherwise. Click the label, or the set's row in **Models**, to select the set again.

- **Add or take out members:** under **Members** in the set's **Properties**, **+** offers the
  other generalizations to *Payment*, and the cross takes one out. Or right-click selected
  generalizations and choose **Add to set ▸ method**.
- **Move the label:** drag it. Where it sits is this diagram's own choice.
- **Delete the set:** Delete with it selected. Its generalizations stay; only the grouping goes.

More in the reference: [Generalization sets](#generalization-sets).

### Allow no more specific kinds: final

Card payments are handled one way, by one payment provider, and nobody should make a special kind
of card payment that might behave differently. Marking *CardPayment* as *final* says that nothing
may be a more specific kind of it.

This section builds on the *Payments* diagram of the section before.

1. Select *CardPayment*.
2. In **Properties**, tick **No subclasses (final)**.

Its card now shows `{final}` after its name, on every diagram. *CardPayment* is still a kind of
*Payment*: final only stops new kinds below it. If you now draw a generalization from another class
to *CardPayment*, nothing is drawn, and the top of the canvas says *CardPayment is final: nothing
may specialise it. Clear "No subclasses" in its Properties first.*

You can only tick the box while nothing specializes the class yet. Otherwise the box stays clear,
and **Properties** names the classes that specialize it, with a button such as **Select the
generalization** to find their lines. Clear the box to allow more specific kinds again.

More in the reference: [Forbidding subclasses: final](#forbidding-subclasses-final).

### Allow no replaced members: leaf

A more specific class may *redefine* a member it inherits: *CardPayment* could replace *Payment*'s
*amount* with an amount of its own. Sometimes the general class must keep control, so that every
payment's amount means the same. A *leaf* member may be inherited, but not replaced. This is a
different promise from final: other classes may still be kinds of *Payment*.

This section builds on the *Payments* diagram too; the picture also shows `{final}` from the
section before.

1. Select *Payment*.
2. In **Properties**, under **Attributes**, choose the pencil on *amount*. Its editor opens.
3. Tick **No redefinition (leaf)**.
4. Choose the check at the editor's foot.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-final-leaf-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-final-leaf-light.png" alt="The diagram Payments: CardPayment with {final} after its name, Payment's row amount : Money {leaf}; Payment selected with the attribute editor open on amount, No redefinition (leaf) ticked." width="100%">
</picture>

*`{final}` after a class's name: no more specific kinds. `{leaf}` after a member: no replacing it.*

*Payment*'s row now reads `+ amount : Money {leaf}` (the picture shows its editor opened again). If a more specific class gets an attribute
whose **Redefines** names *amount*, its editor lists *amount* last with `{leaf}` beside it, and
choosing it is refused: *amount is leaf: nothing may redefine it. Clear "No redefinition" on it
first.*

An operation has the same box in its editor. A class, an interface, an enumeration, a data type
and a primitive type have it too, right after **No subclasses (final)**; the card then shows
`{leaf}` after the name, or `{final, leaf}` with both ticked. You can only tick the box while
nothing redefines the element yet.

More in the reference: [Forbidding redefinition: leaf](#forbidding-redefinition-leaf).

### Keep a type inside its class: nested classifiers

*OrderStatus* only makes sense for orders. Keeping it inside *Order* says so, and keeps it apart
from a status of another class. A classifier owned by a class, rather than by a package, is
*nested* in it.

Start from the Commerce diagram, with *OrderStatus* of [step 5](#5-give-an-order-a-status-an-enumeration).

1. Select *OrderStatus*.
2. In **Properties**, open **Owner**. It shows the root package, your project's name.
3. Choose *Order*.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-nested-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-nested-light.png" alt="OrderStatus selected below Order, joined to it by a line ending in a circled plus at Order; Models lists OrderStatus under Order with nested after its name; Properties shows Owner Order." width="100%">
</picture>

*The line ending in ⊕ at Order says Order owns OrderStatus.*

**Models** now lists *OrderStatus* under *Order*, with a muted *nested* after its name. On the
diagram, a line ending in ⊕ at *Order* shows the ownership. Archforge draws it while both cards
are on the diagram; you cannot select it. On a diagram without *Order*, the card reads
*Order::OrderStatus*, so you can still tell where it belongs. Everything else stays as it was:
*Order*'s *status* is still of the type *OrderStatus*, and its literals are unchanged.

- **Make a new one inside a class:** right-click the class in **Models** (or select its row and
  press ⇧F10), choose **New inside Order ▸**, and pick a kind. Or choose **+** beside **Nested
  classifiers** in the class's **Properties**. Drag the new row onto a diagram to show it.
- **Move it out again:** pick a package as its **Owner**.
- **Who can own one:** a class, an interface or an association class. An enumeration, a data type
  or a primitive type owns none, and a primitive type or an association class always stays in a
  package. The **Owner** menu lists what cannot take it disabled, with the reason.

Placing one card over another on a diagram changes nothing in the model: only **Owner** and
**Models** change ownership. More in the reference: [Nested classifiers](#nested-classifiers).

### One class for many types: defining a template

Your software stores orders and finds them by their number, and it stores customers and finds
them by their email. Both stores work the same way, only the types differ. A *template* is one
class written with blanks for those types: a *Repository* of some item type *T*, found by some key
type *Key*. The blanks are its *template parameters*.

Defining the template, with its blanks, is one task. Using it for orders, with the blanks filled
in, is another: [binding it](#fill-in-a-template-binding-it), in the next section.

Start with a new UML structure diagram.

1. Make a UML structure diagram named *Storage*, as in [step 1](#1-make-a-uml-structure-diagram).
2. With the classifier tool on **Class**, click on the canvas and add the class *Repository*.
3. With *Repository* selected, choose **+** beside **Template parameters · 0** in **Properties**.
   The parameter's editor opens.
4. In **Name**, type *T*. Leave **Kind** on **Class** and **Constrained to** on **Any**.
5. Choose the check at the editor's foot. *T* stands for any class.
6. Choose **+** again and type *Key* in **Name**.
7. Open **Kind** and choose **Data type**.
8. Open **Default** and choose *Integer*. The line under the fields says what this asks of a
   binding: *Arguments for Key must be data types. Bindings that leave it out use Integer.*
9. Choose the check.
10. With *Repository* selected, press ⌘↩ (Ctrl Enter), type *items*, press Tab, type *T*, and
    press Enter. Press Escape.
11. In **Properties**, under **Attributes**, choose the pencil on *items*.
12. Type `*` in **Multiplicity** (a repository holds many items), and choose the check.
13. Press ⇧⌘↩ (Ctrl Shift Enter), type *find*, press Tab, type *T*, and press Enter. Press Escape.
14. In **Properties**, under **Operations**, choose the pencil on *find*.
15. Choose **Add parameter**, click the new row's **Name** field, and type *key*.
16. Open the parameter's type menu. The template's own parameters come first, after **None**,
    each marked *template parameter*. Choose *Key*.
17. Choose the check.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-template-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-template-light.png" alt="Repository selected on the diagram Storage, a dashed box T : Class and Key : DataType = Integer over its top-right corner, items : T [*] and find(key : Key) : T on its card; Properties shows Template parameters with the editor open on Key." width="100%">
</picture>

*The dashed box over the corner is the template's signature: its blanks, their kinds and Key's
default.*

The card shows the template's signature in a dashed box over its top-right corner: `T : Class`
and `Key : DataType = Integer`. (The picture shows *Key*'s editor opened again with its pencil.) **Models** writes *template* after *Repository*, and **Properties**
says *Class · template, 2 parameters*. Read it as: a repository holds any number of items of some
class *T*, and finds one by a key of some data type *Key*, a whole number unless a binding says
otherwise.

*T* and *Key* are types only inside *Repository*: no other class's type menu offers them, and they
are not listed in **Models**.

- **Change a parameter:** choose the pencil on its row under **Template parameters**. Renaming it
  keeps every member that uses it.
- **Remove a parameter:** choose the red bin in its editor. A parameter that a binding fills in
  cannot be removed until that binding changes.
- **Kinds:** a parameter stands for a class, an interface, a data type, an enumeration or a
  primitive type. **Value** and **Operation** are listed but disabled, marked *not yet*.

More in the reference: [Templates](#templates).

### Fill in a template: binding it

*OrderRepository* is a *Repository* of orders, found by a whole number. Rather than writing its
members again, say that it *binds* the template: it is *Repository* with *T* filled in as *Order*
and *Key* as *Integer*. Each filled-in blank is a *substitution*.

This section builds on the *Storage* diagram of the section before.

1. With the classifier tool on **Class**, click below *Repository* and add the class
   *OrderRepository*.
2. Open the chevron beside the **Relationship** tool and choose **Template binding**, the last row.
   Its tooltip says it runs from the bound class to its template.
3. Press on *OrderRepository*, drag onto *Repository*, and let go. Nothing is in the model yet:
   **Properties** shows *New template binding*, and the line stays dashed in the accent colour.
4. Under **Substitutions**, open the selector beside *T* and choose *Order*. It lists only
   classes, since *T* stands for a class.
5. Leave *Key* as it is: it shows *Integer*, tagged *default*.
6. Choose **Apply**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-template-binding-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-template-binding-light.png" alt="OrderRepository below Repository, joined by a dashed line with an open arrow at Repository labelled «bind» with T to Order and Key to Integer; Properties shows the binding and its two substitutions, Key tagged default." width="100%">
</picture>

*«bind» and the substitutions: OrderRepository is Repository with T as Order and Key as Integer.*

A dashed line with an open arrowhead at *Repository* reads `«bind» <T -> Order, Key -> Integer>`
(the arrows may show as →).
**Models** writes *binds Repository* after *OrderRepository*. Its card stays empty: the members
come from the template, and Archforge does not copy them.

If you choose **Apply** before picking *T*, nothing is added: the draft stays open and says *T
needs an argument: pick a class. Key can keep its default.* **Cancel**, or Escape, removes the
draft and leaves the model as it was.

- **Change an argument:** select the line and pick another one under **Substitutions**, or
  **Default (Integer)**, say, to go back to a parameter's default.
- **Remove the binding:** select its line and press Delete (⌫). It goes from the model at once,
  without a question, and the message at the canvas's foot says *Template binding removed* and
  offers **Undo**.
- **What is refused:** a binding between different kinds (a class binds a class template, an
  interface an interface template, a data type a data type template), a second binding of the same
  template, and deleting a class that a binding uses as an argument, such as *Order*.

More in the reference: [Template bindings](#template-bindings).

### Words of your own: defining a profile and its stereotypes

The model says that *Order* is a class. Your team also wants to say that it is stored in a
database table, named *orders*. UML has no word for that, so you add one. A *stereotype* is a word
of your own, such as *Entity*, with values of its own, such as the table's name. Stereotypes are
kept in a *profile*, a package for your own additions, such as *Persistence*.

Defining the words is one task, done once. Putting them on elements is another:
[applying stereotypes](#label-elements-with-your-words-applying-stereotypes), in the next section.

Start from any diagram; this happens in **Models**.

1. In **Models**, right-click the top row, your project's root package. (Or select it and press
   ⇧F10.)
2. Choose **New ▸**, then **Profile**. A profile appears with its name ready to type.
3. Type *Persistence* and press Enter.
4. Right-click *Persistence* and choose **New ▸**, then **Stereotype**.
5. Type *Entity* and press Enter. **Models** says *extends nothing yet* after it.
6. Select *Entity*. In **Properties**, choose **+** beside **Extends · 0**. The menu lists the
   kinds of element the stereotype can be for; UML calls them *metaclasses*.
7. Choose **Class**. **Models** now says *extends Class*.
8. Choose **+** beside **Properties · 0**. An editor opens, as for an attribute.
9. Type *table* in **Name**, choose *String* in **Type**, and choose the check.
10. Select *Persistence* and choose **Open profile diagram** in its **Properties**.
11. Click *Entity* on the diagram to see its **Properties** again.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-profile-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-profile-light.png" alt="The profile diagram of Persistence: a «stereotype» card Entity with table : String under a «metaclass» card Class, joined by a line with a filled triangle at Class; Models lists Persistence with Entity under it, extends Class." width="100%">
</picture>

*A stereotype under the metaclass it extends: Entity can be put on classes, and carries a table.*

The profile's diagram opens. It shows *Entity* as a «stereotype» card under a «metaclass» card
*Class*, joined by a line with a filled triangle at *Class*. Archforge makes this diagram the first
time and adds what it lacks each time you open it. The metaclasses are UML's own: they are not in
**Models**, and you cannot rename or delete them.

- **Extend more kinds:** **+** under **Extends** again. These kinds can be chosen: Class, Interface,
  Enumeration, DataType, Property (an attribute or an association's end), Operation, Association,
  Generalization and Package. Others are listed but disabled: a stereotype can't extend them yet.
- **Types of a stereotype's properties:** a primitive type, an enumeration or a data type,
  including the built-in types.
- **Rename** a profile or a stereotype in **Models**; every element that uses it keeps it.

More in the reference: [Profiles and stereotypes](#profiles-and-stereotypes).

### Label elements with your words: applying stereotypes

With *Persistence* defined, you can now say that *Order* is an *Entity* stored in the table
*orders*. First a package allows the profile's words, then each element gets the ones it needs.

This section builds on the profile of the section before.

1. In **Models**, select the top row, your project's root package.
2. In **Properties**, choose **+** beside **Applied profiles · 0**.
3. Choose *Persistence*. **Models** now says *applies Persistence* after the top row. Everything
   in the package, and in the packages inside it, may now use the profile's stereotypes.
4. Go back to the *Commerce* diagram (its tab, or its row in **Diagrams**) and select *Order*.
5. In **Properties**, choose **+** beside **Stereotypes · 0**. A list headed *APPLY TO ORDER*
   opens.
6. Choose *Entity*. (You can also type to filter the list, and press Enter.)
7. Under *«Entity»*, type *orders* in the **table** field and press Enter.
8. Tick **Show stereotype values on this diagram**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-stereotype-dark.png">
  <img src="https://github.com/software-vision-ai/archforge/releases/latest/download/screenshot-guide-stereotype-light.png" alt="Order selected on the Commerce diagram, its card reading «Entity» above its name and a compartment «Entity» table = orders at its foot; Properties shows Stereotypes · 1 with «Entity» and table set to orders, and Show stereotype values on this diagram ticked." width="100%">
</picture>

*«Entity» takes the place of CLASS above the name. The last compartment lists the values set on
this diagram.*

*Order*'s card now says *«Entity»* above its name, where it said *CLASS*, and a compartment at its
foot reads `table = "orders"`. **Models** shows *«Entity»* after *Order*. Each diagram chooses for
itself whether it shows the values; a property left to its default is not listed.

- **Other elements:** an interface, an enumeration, a data type, a package, an association, a
  generalization and an association's end each have a **Stereotypes** section in **Properties**.
  For an attribute or an operation, choose its row in the class's **Properties**; the section is
  named after it. The list offers first the stereotypes that fit the element; others are listed
  disabled, with why, such as *Persistence not applied*.
- **An n-ary association's ends** have no **Stereotypes** section yet. Only an agent can apply
  stereotypes to them (see [Working with an agent](07-agents.md#what-the-agent-can-do)).
- **Remove a stereotype:** choose the bin on its row. Its values go with it; the stereotype stays
  in its profile.
- **Nothing in use is lost:** while *Order* is an *Entity*, unapplying *Persistence* or deleting
  *Entity* is refused, and Archforge names what uses it.

More in the reference: [Applying stereotypes](#applying-stereotypes).

## Reference

The walkthrough and Going further show the usual way to do each thing. This part collects the
other ways and the rules, to look up when you need them. It ends with [the part of UML Archforge
supports](#the-supported-uml-subset), and [how Archforge reads UML](#how-archforge-reads-uml)
where the published rules contradict each other. What an agent can do with each feature is in
[Working with an agent](07-agents.md#what-the-agent-can-do).

### Property modifiers

A few words first. A *property* is an attribute or an association's end: both have a name, a
type and a multiplicity. A class *specializes* another when a generalization runs from it to the
other. A *composite* end is a part's end whose **Aggregation** is **Composite**; the filled
diamond is drawn at the other end, the whole's. A multiplicity's *upper bound* is its largest
number: 5 in `1..5`, and no limit in `*`. On a card, an attribute's multiplicity stands in
brackets after its type, as in `phones : String [1..*]`.

An attribute's modifiers are in its editor in **Properties**, under **Type** and
**Multiplicity**:

- **Default value** is typed as text and read by the attribute's type:
  - an *Integer* takes a whole number, such as 42;
  - a *Real* takes a number, such as 2.5;
  - a *Boolean* takes true or false;
  - an *UnlimitedNatural* takes a whole number of 0 or more, or `*`;
  - a *String* takes any text. A double quote inside it is written `\"`, here, on the card and
    to agents, and `\"` typed reads as `"`: `Don \"the Don\"` is the text Don "the Don";
  - an enumeration offers its literals to choose from. If the literal is renamed later, the
    default follows it; if the literal is removed, the default goes with it, and Archforge asks
    first and names the attribute;
  - any other type, or no type, takes the text as written.
- **Static**: the attribute belongs to the class as a whole, not to each instance. The card
  underlines its row.
- **Derived**: the value is worked out from other values, such as a total from the lines.
- **Read only**: the value cannot change once set.
- **No redefinition (leaf)**: no property of a more specific class may redefine this one. See
  [Forbidding redefinition: leaf](#forbidding-redefinition-leaf).
- **Ordered** and **Unique** matter only when the attribute holds more than one value, that is,
  when its multiplicity's upper bound is above 1. You can set them either way, but the card shows
  them only then. **Unique** is on unless you turn it off.
- **Subsets** names another property whose values include all of this one's values. It offers
  only the properties this attribute may name: other properties of its class, and of the classes
  its class specializes, whose type this attribute's type is or specializes, which allow at least
  as many values, and which have another name.
- **Redefines** names a property of a class its class specializes that this one replaces. It
  offers only properties of those classes whose multiplicity holds this attribute's, and that are
  composite only if this attribute is too. A property marked **No redefinition (leaf)** is listed
  last with `{leaf}` beside it; choosing it changes nothing and the reason shows under
  **Redefines**.
- When **Subsets** or **Redefines** has nothing to offer, a muted line under it says so.

The check (or Enter) writes every change in the editor as one step you can undo; the cross (or
Escape) leaves the model as it was. A value that does not fit is refused under its field, and the
editor stays open. This includes a new **Type** that the kept default does not fit: the reason
shows under **Type**, so a default is never dropped without you choosing so. Change or clear the
default first, then the type.

The card writes modifiers the UML way:

- `/` before the name of a derived attribute;
- `=` and the default after the multiplicity; a String's default is in double quotes, an inner one
  written `\"`, as in `= "Don \"the Don\""`;
- in braces, what differs from the usual: `{leaf}`, `{readOnly}`, `{ordered}`, `{nonunique}`,
  `{subsets name}` and `{redefines name}`. Unique is the usual, so it is not written;
- a static attribute's or operation's whole row underlined, as `create() : Order` in the picture.

An association's end has the same modifiers, under **Modifiers** in its section of
**Properties**. Closed, the line beside **Modifiers** sums them up. Open it to edit them, then use
its own check and cross. Escape gives up what you are in: the Modifiers whose field you are
typing in, or the other end's role alone. With no field holding the keyboard, as after ticking a
box, it gives up the Modifiers you changed last that still hold a change. The role, multiplicity, navigability and aggregation above it are written
as before, and keep the modifiers. An end's **Subsets** and **Redefines** offer the properties of
the class at the other end of the association, and of the classes that class specializes. Beside
the line, the end reads in the same order: `/` before a derived end's role, then its
multiplicity, `= default` and the braces, as in `/items` with `* = none {ordered}`.

The picture shows a separate, fuller example in a package *Orders*, where *OrderLine* is a plain
class rather than the walkthrough's association class: a derived *total*, an ordered list of
*lines*, and an association end with modifiers.

<!-- picture: workspace-modifiers light | The class Order on its card with id {readOnly}, a derived total defaulting to 0, status defaulting to Placed and ordered lines, and the static operation create() : Order underlined, its end at OrderLine reading /items with * = none {ordered}; Order selected with the attribute editor open on total, showing Default value, the flags, and Subsets and Redefines -->

### Moving a line's end

Select a line, then drag one of its ends onto another card to move that end. The same rules apply
as when you draw the line. When you move an end of an association or an association class, any
**Subsets** or **Redefines** entry that can no longer reach its property from there is dropped in
the same step. The canvas names what was dropped, and you can undo it. A dependency's end moves
onto a classifier or a package, from a class onto a package and back, as one step you can undo,
and its line follows on every diagram that shows both ends. Moving it onto the element at its other
end is refused, as an element cannot depend on itself. A package import's or a package access's
end moves onto another package only: it stays the same import, keeps its visibility, and its line
follows on every diagram that shows both ends, as one step you can undo. Dropped on a class, it is
refused and the canvas says that an import joins two packages; moved onto the package at its other
end, the canvas says that a package cannot import itself; and moved so that it joins the same two
packages, the same way round, as another import, the canvas says that the connection already
exists and names that import as a package import or a package access. Any other line's end moves
onto a classifier only, never onto a package, and the canvas says so. For an interface
realization, drag the class end onto another class, or the interface end onto another interface.
A generalization in a generalization set keeps its ends: take it out of its sets first (see
[Generalization sets](#generalization-sets)). A dependency keeps its name and description when an
end moves. Moving it so that it joins the same two elements, in the same direction, as another
dependency that joins just those two is refused, and the canvas says that the connection already
exists and names that dependency, which may have no line on the open diagram: select it instead.
If the model is no longer as it was when you started dragging the end of a line between two
elements, for example because an agent changed it meanwhile, the drop is refused and changes
nothing: drag the end again. If you drop it on the element it already joins at that end, or on
empty canvas, nothing happens.

Select a dependency, and **Properties** shows its **Client**, the element that depends, and its
**Supplier**, the one it depends on. Each reads as its kind and name, *Package · Sales*, with its
path under it: the packages it sits in and, for a nested classifier, the classifiers that nest it,
*Commerce platform › Sales*. So two elements of one name in two packages read apart. A long path is
cut from its front, so the element's own name shows; point at it to read it whole. When an end
moves to another package, its path follows, and the dependency keeps that end.

<!-- picture: workspace-dependency light | Sales's dependency on CurrencyConverter selected; Properties shows its Name, its Client Package · Sales with the path Commerce platform › Sales, and its Supplier Class · CurrencyConverter with its path Commerce platform › Shared › CurrencyConverter cut from its front to … › Shared › CurrencyConverter -->

To see what turning a dependency into a package import or a package merge would do, press
**Change kind** in its Properties. The review opens over the window: choose the **New kind**, and
for an import its **Visibility**, which is never chosen for you. The two ends are shown under the
names the new kind gives them, *Importing package* and *Imported package*, then **Changes**, what
the new relationship does and what the old one stops doing, and **Fields removed**, each field the
new kind has no place for with its value, such as the dependency's name. An import or a merge joins
two packages only, so a dependency on a class is refused there, in words, and nothing else is
shown. Until the review is complete, the words beside its buttons say what is still to choose; then
they say that no changes have been made, and **Apply conversion** turns on. **Cancel conversion** or
Escape closes it, and nothing in the model, its history or the selection has changed.

<!-- picture: workspace-dependency-convert light | The review of Sales's dependency Pricing lookup on Shared, over the window: Change relationship kind, Dependency → Package import, the New kind Package import, the Importing package Sales and the Imported package Shared, the Visibility Public, under Changes that the members of Shared become available in Sales, under Fields removed its Name Pricing lookup and its Visibility Public, under Diagram appearances that no diagram shows it, and beside Cancel and Apply that no changes have been made -->
<!-- picture: workspace-dependency-convert-refused dark | The same review of Sales's dependency on Shared's CurrencyConverter: the Imported package reads Class · CurrencyConverter, Changes says the relationship stays as it is, and a refusal on its tint says that the imported end is a class, not a package of this model, and that a package import joins two packages -->

The review keeps the keyboard while it is open. Tab and Shift+Tab go round its choices and its
buttons, in the order they read, and a choice, or Refresh conversion review, they come to scrolls
into view while the title and the buttons stay where they are. Enter opens a choice, the arrow keys
move through it, and Enter picks one without applying the review; Escape closes an open choice
first, then the review. Nothing behind it takes a key meanwhile: not the canvas, not Undo or Redo,
and not the menus.

When a relationship of the new kind joins the two packages in the same direction already, the
review offers to reuse it in the dependency's place rather than make another, and its title reads
**Review existing relationship**. When there are several, choose one under **Existing
relationship**; none is chosen for you, and the review shows nothing more until you have. **Existing
values** sets the existing relationship's own values beside the ones the change asked for. For an
import, **Final visibility** starts at its own: kept, nothing about it changes, and the review says
so; the other choice is listed under **Changes** as a change to the existing import, with what it
does for the packages that import the importing one. **Diagram appearances** names every diagram
that shows either line, with its path: which line it keeps, with its layout, how many lines it
holds before and after, and any label or note link that goes. **Comments and references** lists the
comments moved over from the dependency, the references that follow it and the stereotypes it
carries. The button that applies it then reads **Reuse existing and remove original**, and the
review ends by saying what Undo restores.

<!-- picture: workspace-dependency-convert-survivor light | The review of Pricing lookup with Sales's private import of Shared reused in its place: Review existing relationship, the Existing relationship Sales → Shared · Private, Visibility: Private · requested conversion: Public, the Final visibility Private, under Changes that the existing import is reused, Pricing lookup removed and Visibility stays Private, then Diagram appearances · 3 diagrams with Integration view, Sales overview and their lines before and after -->
<!-- picture: workspace-dependency-convert-survivor-public dark | The same review with Public chosen as the Final visibility: under Changes, Visibility changes: Private → Public, and eligible imported members may be exposed onward -->

Apply changes the relationship in one step, exactly as the review showed it. The review then
closes, the new or reused relationship is selected where the dependency was, on the same line of
every diagram, and a message at the foot of the canvas names the change, with **Undo** beside it:
one Undo brings the dependency back as it was, with the existing relationship's own values, and Redo
applies the change again. While the review is open, every change to the model, for example an
agent's edit, is checked against it. A change it does not mention leaves it as it is. As soon as
what applying would do is no longer what the review shows, the review says **Review needs
updating** in place of what it showed, Apply is off, and **Refresh conversion review** reads it
again, keeping your choices where they still apply, so you can check it before applying. Any other
reason it cannot be applied is said in its own words under **Conversion cannot be applied**, and
nothing is changed.

<!-- picture: workspace-dependency-convert-stale light | The review of Pricing lookup after it was renamed while the review was open: Review needs updating, the model has changed since this conversion was reviewed, the Refresh conversion review button under it, and beside Cancel and the faded Apply that no changes have been made -->
<!-- picture: workspace-dependency-convert-applied dark | The review applied: Properties shows Sales's import of Shared selected, and the message at the foot of the canvas says the existing relationship Sales → Shared was reused and Pricing lookup removed, with Undo -->

A package import and a package merge change kind the same way: press **Change kind** under their
two packages, and the same review opens, offering the two other kinds. **Visibility** is asked for
only when the new kind is an import, so a merge that becomes an import gets one, and an import that
becomes a dependency or a merge has none to choose. **Changes** then also says what the relationship
stops doing through itself, as another import or merge between the same packages may still do it:
an import's members are no longer available in the importing package, and a public import no
longer passes them on; a merge's receiving package no longer takes in the merged package's
contents, and no member of either package is deleted. The import's visibility is listed under
**Fields removed**. When the new kind is a merge, **Changes** lists what UML's merge rules find
for it, and **Apply conversion** stays on: a merge rule never stops a conversion, and the findings
show on the merge once it is made.

<!-- picture: workspace-package-import-convert light | The review of Sales's public import of Shared, opened from its Properties: Package import → Dependency, the Client Sales and the Supplier Shared, no Visibility, under Changes that Sales depends on Shared, that the members of Shared are no longer available in Sales through this import and that Sales no longer passes them on through it, and under Fields removed its Visibility Public -->
<!-- picture: workspace-package-merge-convert dark | The review of Sales's merge of Shared, opened from its Properties: Package merge → Package import, the Importing package Sales and the Imported package Shared, the Visibility Public, under Changes that the members of Shared become available in Sales and that Sales no longer takes in the contents of Shared through this merge, no member of either package deleted, and that nothing is removed -->

### What each line can join

When a line is not allowed, nothing is drawn and the reason shows at the top of the canvas. Only
a dependency, a package import, a package access and a package merge join a package: any other
line started at a package, or dropped on one, is refused and the canvas says what that line joins.
A package import, access or merge joins nothing but packages, and is refused at a class in the
same way.

| Line | Can join |
|---|---|
| Association, directed association, aggregation, composition | Classes and interfaces. Never an enumeration, a data type or a primitive type. |
| Generalization | Two elements of the same kind: a class with a class, an interface with an interface, an enumeration with an enumeration, a data type with a data type, a primitive type with a primitive type. A class never specializes an interface. Nothing specializes an association class, nor an element marked **No subclasses (final)**. |
| Dependency | Any two classifiers, including enumerations, data types and primitive types, and packages: a package with a classifier, either way round, or with another package. |
| Interface realization | From a class (or an association class) to an interface, once per pair. |
| Association class | Two classes, never the same class at both ends. |
| N-ary association | Three or more classes and interfaces, a class at several ends when their roles differ. Never an enumeration, a data type or a primitive type. |
| Package import, package access | Two packages of the model, from the importing package to the imported one, never a package to itself. Never a classifier or a profile. |
| Package merge | Two packages of the model, from the receiving package to the merged one, never a package to itself, a package that holds it or one it holds, nor one that would close a cycle of merges. Never a classifier or a profile. |

Between two packages, the three lines say different things:

- A **dependency** says that the client needs the supplier. It makes nothing of either package
  available in the other.
- A **package import** makes the imported package's public members available in the importing
  package by their names, and passes them on to the packages that import the importing package. A
  **package access** makes them available the same way and passes them on to no one. [How
  Archforge reads UML](#how-archforge-reads-uml) says which members come through.
- A **package merge** makes the receiving package take in what the merged package holds, element
  by element, matched by name and kind. Both packages stay as they are stored.

A dependency, an import and a merge are different relationships, so one of each may join the same
two packages. Each of the three joins two elements once in each direction: drawn again the same
way round, it reuses the one there is, as [step 4](#4-connect-customer-and-order-an-association)
describes. That is Archforge's rule, not UML's. **Change kind** turns one of the three into
another (see [Moving a line's end](#moving-a-lines-end)). That a package holds an element is no
line: **Models** shows it, and **Properties** names the element's **Owner** or the package's
**Parent package**.

When you let go on empty canvas, the line makes a new card there, its name ready to type: a new
interface for an interface realization, a new class for an association class, and for a
generalization a new element of the kind it started from. A dependency asks first whether its new
supplier is a class or a package, as its kind of line says above. A package import, access or merge makes no package there:
nothing changes, and the canvas asks you to choose an existing package.

<!-- picture: workspace-dependency-supplier light | A dependency from Order let go on empty canvas; a small menu at the drop says Create supplier, In Commerce, and offers Class and Package -->

### Names, types and packages

- All classifiers of one package share its names: a class, an interface, an enumeration, a data
  type, a primitive type, an association class and a component in the same package need different names.
- Names are told apart by kind, as UML does, and compared without case. Two elements of one kind
  in one owner need different names: two classifiers, two packages, two attributes, two
  operations, two literals, two parameters, two generalization sets, two actors or two use cases. Elements of
  different kinds may share a name: a package may hold a package *Billing* beside a class *Billing*,
  or a class *Member* beside an actor *Member*, and a class
  may have an attribute *total* and an operation *total()*. Relationships, constraints and
  diagrams may be named alike, since their names are labels.
- An association class's attributes and its ends' roles share its own names. A clash is refused
  under the attribute's row, or in **Properties** for a role.
- Every class, interface, enumeration, data type and primitive type you made is offered once
  wherever you choose a type. Associations, association classes included, are not types, and neither
  are actors, use cases and components: the type menu does not list them, and a type typed on a card does not find them. What a type types keeps
  it when you rename it or move it to another package, and loses it when you delete it, until you
  undo.
- If one of your types has the same name as a built-in type (say you made your own *Integer*),
  the type menu lists both with a muted note: *built-in* beside the built-in one, the package
  beside yours. Typed by name on a card, a name that several types share is refused until you pick
  one from the menu.
- In the package *Types*, the built-in names are kept for the built-in types. *Types* keeps its
  name and its place directly under the root package while it holds built-in types, and
  **Delete** on it in **Models** says so instead of removing it. The built-in types do not appear
  in **Models** or in the search.
- A project made before the root package existed gets one when it opens: its top-level packages
  move into it, as one step you can undo.
- **Models**' **+**, with a package or an element in it selected, offers **Class**, **Interface**,
  **Enumeration**, **Data type**, **Primitive type**, **Component**, **Actor**, **Use case**, **Object** and
  **Package**, and **Literal** first at an enumeration. Drag a row from **Models** onto a diagram to show it there, or
  onto another package's row to move it.
- An actor's **Properties** hold its **Name**, its **Description** and its **Owner**, the package it
  is in. **Owner** lists every package by its whole path, so two packages of one name are told apart;
  type to shorten the list, and pick one to move the actor there. Dragging its row in **Models** onto
  a package does the same, and onto a class it moves into that class's package. The actor stays the
  same one, with its description. When the other package has an actor of that name, the move is
  refused, the reason shows, and the actor stays where it was. Below it, **Relationships** lists the use cases
  that the actor takes part in, see
  [Properties of an association](#properties-of-an-association-of-an-actor-and-a-use-case).

### Use cases in the model

A *use case* is a goal that the system lets somebody reach, such as *Lend a book* or *Pay a fine*. Use cases
are in **Models**, in the search and in **Properties**, and on UML use case diagrams, see
[Use cases on a use case diagram](#use-cases-on-a-use-case-diagram).

- **Owner.** One element owns each use case: a package, a class, an interface, an enumeration, a data type,
  a primitive type, an association class, a component, an actor or another use case. A built-in type, a stereotype and
  an association that is no class own none.
- **Make one.** Right-click the owner in **Models** (or select it and press ⇧F10) and choose **New ▸ Use
  case** on a package, or **New inside Desk ▸ Use case** on a class *Desk* or any other owner. Its name is
  ready to type. **+** in **Models** adds one to the package of what is selected. The **Use case** tool of a
  UML use case diagram makes one and shows it there at once.
- **Name.** Two use cases of one owner need different names, whatever the capitals. A use case may be
  named like a class beside it, or like a use case of another owner.
- **Properties** hold its **Name**, its **Description**, its **Owner** with the whole path, its **Subjects** and
  its **Relationships**: the actors that take part in it, the use cases it includes and those that include it. Pick
  another **Owner** to move it, see [Move a use case](#move-a-use-case).
- **Subjects.** The subjects of a use case are the classes and components that offer it: *Kiosk* and *Desk*
  both offer *Scan the book*. A subject is not the owner, and neither changes the other. Click a subject to
  select it. You and an agent add and remove subjects, see
  [Say which systems offer a use case](#say-which-systems-offer-a-use-case).
- **Delete one** from its row in **Models**. The use cases inside it go along, and so do the UML use case
  diagrams of any of them, and the ellipses that show them on other diagrams.

A use case is no type. It takes no part in an object, a template, a constraint or a stereotype yet, and it
carries no skills. It takes part in two relationships: an association with an actor, and an include with another
use case, see [Use cases that include others](#use-cases-that-include-others).

### Say which systems offer a use case

Select the use case. **Subjects** in **Properties** lists the systems that offer it, each with its kind and its
path. One list holds for the whole model: a system added here offers the use case on every diagram.

- **Add one.** Choose **+** beside **Subjects**. **Choose a system** lists every class and component of the model. Type
  part of a name, of a package or of the kind to shorten the list, and click a row, or reach it with the arrow keys
  and press Enter. The systems that cannot be added stand last, each with the reason: it is a subject already, or it
  offers a use case that this one is associated with. Two associated use cases never have a subject in common, see
  [Actors that take part in use cases](#actors-that-take-part-in-use-cases).
- **Remove one.** Choose **×** in its row. The class or the component stays in the model.

Each is one undo step. The **Owner** stays, and so does every diagram.

<!-- picture: workspace-choose-subject light | Choose a system over the workspace: the field Find a system, the class Desk, and under it Lending desk and Kiosk, greyed, each a subject already -->

A system that a diagram draws around the use case stays its subject. Choose **×** there, and **This subject cannot be
removed yet** lists those diagrams. Click one to open it with the use case selected, move its ellipse out of the
boundary or take it off the diagram, and then remove the subject. Of two boundaries one in the other, only the inner
one counts for a use case in it. A use case is in a boundary when the middle of its ellipse is.

<!-- picture: workspace-subject-depicted dark | This subject cannot be removed yet: Reserve a book is drawn inside Lending desk on 2 diagrams, the two diagrams by name and path, what to do first, and Close -->

### Actors that take part in use cases

An *association* between an actor and a use case says that the actor takes part in reaching the goal: *Member*
takes part in *Lend a book*. You draw it as a line on a use case diagram, see
[Connect an actor and a use case](#connect-an-actor-and-a-use-case), and an agent makes one too, see
[Agents](07-agents.md).
An actor may take part in many use cases and a use case may have many actors, but each pair is associated once.
The association has no direction and no aggregation. It may have a name. An agent can give its ends a role and a
multiplicity too, which **Properties** does not show and never changes.

It stays with its two ends through new names, new packages and new owners. You and an agent can move either end, or
both in one step, to another actor or to another use case. Deleting the actor or the use case deletes the association with it; the
question before counts it among the relationships that go along, and undo brings all back.

UML lets an actor be associated with a class or a component too, and two use cases with each other. Archforge
makes none of these, but it keeps those that a project made elsewhere has. A use case diagram draws the one
between two use cases, and no diagram draws the one that ends at a class or a component. Two use cases that are associated so
must have no subject in common. This is a rule of UML, and Archforge refuses every edit that would break it, an
agent's as well. **Properties** of such an association are those of an association between classes, see
[Connect Customer and Order](#4-connect-customer-and-order-an-association), and **Relationships** of its actor or
use case lists it with the others.

### Properties of an association of an actor and a use case

Click the line of the association on a use case diagram. Or select the actor or the use case and click a row under
**Relationships**. Each row names the element at the other end and says **Association**.
Where two have the same name, a second line says which package or owner each is in, or, for two associations with the
same element, the name of the association. New associations appear in the list at once, an agent's as well.

**Properties** then show the association:

- **Name**, which may stay empty.
- **Actor** and **Use case**, always in this order, each with its whole path. The arrow beside one goes to that
  element: it is selected, and the open diagram moves to it if it shows it.
- A sentence that says what the two do, such as *Member participates in Lend a book.*

To change who takes part in what:

1. Open **Actor** or **Use case**, type to shorten the list, and pick another. You can pick both.
2. Read the sentence. It now says what is true after **Apply**. Where the pair is not possible, the reason stands
   in its place.
3. Choose **Apply**. Both ends move in one undo step, and the association keeps its name, its roles and
   multiplicities and its package. Its line goes to the new figure on every diagram that shows it, and is gone from
   a diagram that does not.

**Cancel** and Escape leave the association as it was. So does selecting something else before **Apply**. Before you
show another version or switch to another branch, finish or cancel the change.

Each list shows every actor or every use case of the model. Those that would make a pair that is associated already
come last, marked *associated already*. You can still pick one, when you then pick another element for the other end
too.

A project made elsewhere may give such an association a direction or an aggregation. **Properties** say so in a
sentence, and **Remove direction**, **Remove aggregation** or **Remove composition** takes it away.

While you [view an earlier version](09-versions.md#view-an-earlier-version), the association only shows. The arrows
and the rows under **Relationships** still take you from one element to the next.

<!-- picture: workspace-use-case-association light | Properties of the association borrows: its name, the actor Member and the use case Lend a book with an arrow beside each, the sentence Member participates in Lend a book, Cancel and Apply -->

<!-- picture: workspace-use-case-actors dark | Properties of the use case Lend a book: its owner, no subjects, and under Relationships the actors Librarian at the desk and Member -->

### Use cases that include others

An *include* between two use cases says that the one always does what the other does. *Reserve a book* and
*Renew a loan* both include *Check availability*. It stays one use case, described in one place, however many
include it. You draw it as a dashed arrow on a use case diagram, see
[Draw an include between two use cases](#draw-an-include-between-two-use-cases), and an agent makes one too, see
[Agents](07-agents.md).

One use case includes another once, and the other may include others in turn. No use case includes itself, directly
or through others. Where *Check availability* includes *Find a copy*, an include from *Find a copy* to *Check
availability* is refused. The reason names the use cases on the way back, in their order.

An include stays with its two use cases through new names and new owners, whatever packages they are in. You and an
agent can move either end, or both in one step, to another use case. Deleting one of the two deletes the include with
it; the question before counts it among the relationships that go along, and undo brings all back.

A project made elsewhere may have use cases that include each other in a circle, or one that includes another twice.
Archforge opens it, keeps what it has and takes every other edit. It refuses only an include that would be one more of
either.

### Properties of an include

Click the line of the include on a use case diagram. Or select one of its two use cases and click its row under
**Relationships**, where it stands among the associations with actors. The row names the other use case: **Include**
beside it says that the use case selected includes that one, and **Included by** that it is included by that one. Two of
the same name are told apart as two associations are.

<!-- picture: workspace-include-goal light | Properties of the use case Check availability: under Relationships the use case Find a copy with the word Include, the actor Member with the word Association, and Renew a loan and Reserve a book with the words Included by -->

**Properties** then show the include:

- **Including use case** and **Included use case**, always in this order, each with its whole path. The arrow beside
  one goes to that use case: it is selected, and the open diagram moves to it if it shows it.
- A sentence that says what the one takes from the other, such as *Reserve a book uses the behaviour of Check
  availability.*

An include has no name of its own. To change which use case includes which, open one of the two or both, pick another
use case and choose **Apply**, as for
[an association](#properties-of-an-association-of-an-actor-and-a-use-case). The sentence says what will be true, both
ends move in one undo step, and **Cancel** and Escape leave the include as it was. The include keeps its description,
and its line goes along as an association's does.

Each list shows every use case of the model. Those that cannot be taken come last, each with the reason: *itself* for
the use case at the other end, *included already* or *includes it already* for a pair that there is, and *would create a
cycle*. You can still pick one, when you then pick another use case for the other end too. That is how to turn an
include round: pick each use case for the end of the other. What counts is the pair after **Apply**. Where that pair is
not possible, the reason stands in place of the sentence, with the use cases on the way back, and nothing changes.

<!-- picture: workspace-include-properties light | Properties of an include: the including use case Reserve a book and the included use case Check availability with an arrow beside each, the sentence Reserve a book uses the behaviour of Check availability, Cancel and Apply -->

### Components

A *component* is a system, or a part of one, that offers use cases: *Kiosk* offers *Lend a book*. Components are in
**Models**, in the search and in **Properties**, and on UML use case diagrams as system boundaries, see
[System boundaries on a use case diagram](#system-boundaries-on-a-use-case-diagram).

- **Owner.** A package owns each component, and nothing else does. What it owns in turn are use cases: no class,
  no package and no other component goes into it.
- **Make one.** Right-click a package in **Models** (or select it and press ⇧F10) and choose **New ▸ Component**,
  or use **+** in **Models** with something of the package selected. Its name is ready to type. **New component** of
  the System boundary tool makes one on a use case diagram.
- **Name.** A component shares its package's names with the classes there: no class, interface, enumeration, data
  type, primitive type, association class or other component of the package has its name, whatever the capitals.
  An actor, a use case or a package may.
- **Properties** hold its **Name**, its **Owner** with the whole path, its **Description**, the use cases it owns
  under **Owned use cases** and those it offers under **Use cases offered**. Click a use case there to select it.
- **Move one.** Pick another package under **Owner**, or drag its row in **Models** onto a package, or onto a
  class to move it into that class's package. It is one undo step, and its description, its use cases and its
  diagrams stay with it. When a class or a component of the other package has its name, the move is refused, the
  reason shows, and the component stays where it was.
- **Use cases.** A component *owns* the use cases made in it with **New inside Kiosk ▸ Use case** or moved there,
  see [Move a use case](#move-a-use-case). It *offers* those it is a subject of, whoever owns them, see
  [Say which systems offer a use case](#say-which-systems-offer-a-use-case).
- **Use case diagrams.** **New diagram** takes a component as the **Context** of a UML use case diagram, see
  [New diagram](03-workspace.md#new-diagram). Any use case diagram shows a component as a system boundary. A UML
  structure diagram shows no components.
- **Delete one** from its row in **Models**. The use cases it owns and its use case diagrams go along, and the
  question names them. The associations of actors with those use cases go too, and the question counts them. A use
  case it only offers stays, without that subject.

A component is no type and no class here. It takes no part in an object, a template, a constraint or a stereotype,
has no attributes and no operations, and carries no skills. No relationship can be made with one either. UML allows
an association of a component with an actor or a use case, and one that a project made elsewhere has is kept, see
[Actors that take part in use cases](#actors-that-take-part-in-use-cases).

### Move a use case

A use case moves to another owner in one of two ways, and both ask before anything moves:

- **In Properties**, choose **Owner** and pick the new one. The list is the one of **New use case**, see
  [Use cases on a use case diagram](#use-cases-on-a-use-case-diagram). Here those that cannot own this one come last
  and say why in a word or two, such as *name taken*.
- **In Models**, drag its row onto the row of a package, a class or another owner. The frame around that row is
  amber when the use case cannot go there.

<!-- picture: workspace-use-case-owners light | The Owner list in Properties of a use case: packages, classes, an actor and use cases with their whole paths and kinds, then those that cannot own it, each with its reason -->

**Move** opens, with the owner it has now, the **New owner** you picked, and what the move means: which classes stay
its subjects, and what happens to the use case when the new owner is deleted one day. A class, a component, an actor or
another use case takes it along, and it goes from every diagram that shows it; a package hands it up to the package around it.
When something else in the model keeps that owner from being deleted for now, the dialog adds that. Up to three
subjects are named there. With more of them, or where names and paths are too long, the dialog gives their number, and
**Properties** lists them all. Long names are cut so that what a later deletion does always stands there; rest the
mouse on the words to read the names whole. Pick another **New owner** there to compare. Then choose **Move**. The use case stays selected, its row in **Models**
is under its new owner, and its description, its subjects and the use cases inside it are as they were.
A move is one undo step. **Cancel** or Escape leaves everything as it was, and a click beside the dialog does
nothing.

<!-- picture: workspace-move-use-case light | Move over the workspace: the use case's name in the title, its current owner, New owner with a class and its path, the sentences on its subjects and on deleting that class, Cancel and Move -->

When the use case cannot go to the owner you picked, the dialog is called **Cannot move** and says why: a use case
cannot own itself, nor go into one that is inside it, nor to an owner that has another use case of its name, nor
where a stereotype on something inside it would lose its profile. **Choose owner** opens the list again.

<!-- picture: workspace-cannot-move-use-case dark | Cannot move: the use case's path, Proposed owner with a use case that is inside it, the reason in red, Cancel and Choose owner -->

An agent may go on working while the dialog is open, and the dialog follows: it shows names, paths and reasons as they
are now. When the agent removes the owner you picked, the dialog asks for another one. When it removes the use case, the
dialog closes and the canvas says so.

### Actors on a use case diagram

To make an actor on a UML use case diagram, choose the **Actor** tool in the toolbar, or **Actor** in the
**Model** menu, and click where its figure goes. **New actor** opens. An actor is a role that a person plays
towards the system, such as *Member*, or that another system plays, such as *Notification service*. Both are
made in the same way and drawn as the same stick figure.

<!-- picture: workspace-new-actor light | New actor over a use case diagram: Name with the suggested Actor 1 selected, Package with Commerce platform › Services, Cancel and Create -->

1. Type its **Name** over the one suggested. A name you typed stays; the suggested one changes to a free name
   when you choose another package.
2. Choose its **Package**. It starts as the package the diagram is of or, for a diagram of a class or another
   element, as the nearest package around that. The list shows every package by its whole path, and typing
   shortens it.
3. Choose **Create** or press Enter in **Name**. The actor is in the package you chose, and its figure stands
   where you clicked, selected. Both are one undo step.

**Cancel** or Escape makes nothing. A click beside the form does nothing either. When the package has an actor of
that name, **Create** makes nothing and says so under **Name**: type another name, or cancel and drag the actor
that is there from **Models**. An agent may go on working while the form is open. When it removes the package you
chose, the form keeps the name and asks for another package. When it removes the diagram, the form closes and
the canvas says so.

<!-- picture: workspace-new-actor-name-taken dark | New actor after Create with a name that is taken: under Name, There is an actor named Member already. You can drag it in from Models. -->

Drag an actor from **Models** onto a UML use case diagram to show one that is there already. The actor
may come from any package of the model, and it stays in its own. The same actor may stand on as many use
case diagrams as you like. It stays one actor with one row in **Models**, so a new name shows on all of
them at once. Dropped on a diagram that shows it already, the actor is not added again: the figure that
is there is selected and brought into view, and the canvas says *Already on this diagram*. Any other
kind of diagram refuses an actor, and a use case diagram refuses an element of a kind it does not show; the
canvas says so.

<!-- picture: workspace-actor-figures light | Three actors on a use case diagram: Member, selected, with a note linked to it, Student member, and one whose long name takes three lines -->

Select a figure to see the actor's **Properties**, as from its row in **Models**. Double-click its name, or
press F2, to rename the actor below the figure. A long name takes up to three lines and then ends in …; rest
the pointer on it to read it whole.

Where a figure stands, its size and its colours in **Appearance** belong to that one diagram. A figure
resized by its handles keeps its proportions, with the name below it. **Arrange diagram** lays the figures
out so that none covers another. **Link note** joins a note to a figure as to a class's card. Click the
dashed line to select it, up to the figure or its name; Delete then removes the line alone.

Delete takes a figure off the diagram and leaves the actor in the model and on the other diagrams.
Shift+Delete, or **Delete from the model…** in the figure's menu, deletes the actor from the model; the question
before it says how many diagrams show it. Undo brings it back with all its figures.

### Use cases on a use case diagram

To make a use case on a UML use case diagram, choose the **Use case** tool in the toolbar, or **Use case** in the
**Model** menu, and click where its ellipse goes. **New use case** opens.

<!-- picture: workspace-new-use-case light | New use case over a use case diagram: Name with the suggested Use case 1 selected, Owner with Commerce platform › Services · Package, Subject with No subject, the sentence that the goal will be placed outside the boundaries, Cancel and Create -->

1. Type its **Name** over the one suggested: the goal it names, such as *Lend a book*. A name you typed stays; the
   suggested one changes to a free name when you choose another owner.
2. Choose its **Owner**. It starts as the package the diagram is of or, for a diagram of a class or another
   element, as the nearest package around that. The list shows every package and every class or other element that
   may own a use case, each by its whole path and its kind. Typing shortens it, by the path or by the kind.
3. See its **Subject**, the system that offers it. Where you clicked inside a system boundary, it is that system, and
   the form says *The goal will be placed inside Kiosk*. No other can be chosen for a use case made there. Where you
   clicked outside all boundaries, it is **No subject**, and you may choose any class or component of the model. The
   subject never changes the owner.
4. Choose **Create** or press Enter in **Name**. The use case is under its owner in **Models** with its subject, and its
   ellipse stands where you clicked, selected. Inside a boundary it is moved to lie wholly inside, where it fits and
   no inner boundary is in the way. All of it is one undo step. Add more subjects in **Properties**, see
   [Say which systems offer a use case](#say-which-systems-offer-a-use-case).

<!-- picture: workspace-new-use-case-inside light | New use case over a use case diagram after a click inside Lending desk: Name, Owner, Subject with Commerce platform › Services › Lending desk · Class, and the sentence that the goal will be placed inside Lending desk -->

<!-- picture: workspace-new-use-case-owners dark | The Owner list of New use case: packages, classes, actors, use cases and an enumeration, each with its icon, its whole path and its kind -->

The form works as **New actor** does, see [Actors on a use case diagram](#actors-on-a-use-case-diagram): a name that
another use case of the owner has is refused under **Name**, **Cancel** or Escape makes nothing, and an agent may
go on working while it is open. When the system around the place you clicked goes meanwhile, or its boundary moves away,
the form says so, and **Subject** follows.

Drag a use case from **Models** onto a UML use case diagram to show one that is there already. It stands where you let go, an
ellipse with its name inside. The use case may belong to any package, class or other owner, and it stays with
that owner: a diagram only shows it. The same use case may stand on as many use case diagrams as you like, once
on each. Dropped on a diagram that shows it already, it is not added again: the ellipse that is there is selected
and brought into view, and the canvas says *Already on this diagram*. A UML structure diagram shows no use cases
and says so on the canvas.

<!-- picture: workspace-use-case-figures light | A use case diagram with the actor Member and three use cases: Lend a book, selected, with a note linked to it, Check a book out, and one whose long name takes three lines and ends in … -->

Select an ellipse to see the use case's **Properties**, as from its row in **Models**. Double-click it, or press
F2, to rename the use case in the ellipse. A long name takes as many lines as fit inside the curve and then ends
in …; make the ellipse larger, or rest the pointer on it, to read the name whole.

Where an ellipse stands, its size and its colours in **Appearance** belong to that one diagram. Drag a
handle to make it wider, taller or both. **Arrange diagram** lays ellipses and actors out so that none covers another.
**Link note** joins a note to a use case, and the dashed line ends at the curve. The corners beside the curve are
canvas: a click there selects the diagram, or what else shows there, and not the use case.

Delete takes an ellipse off the diagram and leaves the use case in the model and on the other diagrams.
Shift+Delete, or **Delete from the model…** in the ellipse's menu, deletes the use case with the use cases inside
it; the question before it says how many diagrams show it. Undo brings all of it back. A move to another
owner, by hand or through an agent, leaves its ellipses as they are, see [Move a use case](#move-a-use-case).

### Connect an actor and a use case

A plain line between an actor and a use case says that the actor takes part in reaching the goal, see
[Actors that take part in use cases](#actors-that-take-part-in-use-cases). Both have to be on the diagram.

1. Choose the **Relationship** tool, the line in the toolbar, or **Association** in the **Model** menu. The chevron
   beside the tool lists the relationships that a use case diagram draws, **Association** and **Include**. The tool
   shows the one you took last and keeps it.
2. Press on the actor, drag onto the use case, and let go. From the use case to the actor works as well.

The line is there and selected. It ends at the actor's figure or name and at the curve of the ellipse, and has no arrow,
because an association of an actor has no direction. The association and its line are one undo step.

<!-- picture: workspace-use-case-lines light | A use case diagram with the actors Member and Librarian and three use cases, each actor joined to Lend a book and Renew a loan; the line from Member to Lend a book is selected, with a handle at each end, and Properties name the two and say that an end can be dragged -->

To draw the next line, choose the tool again. While you hold it, a press on a figure always starts a new line, also
where another line ends. The tool is put down by Escape, by another tool and by another diagram.

While you drag, the canvas says what letting go would do. Over a use case that takes the line, the line is solid and
the use case gets a frame. Anywhere else the line is dashed, and the canvas says where it may end and, over another
actor or use case, why it may not end there. A system boundary counts as empty canvas: a line runs over it, and none
starts or ends at it. Escape gives the line up. Let go where it may not end, and nothing is made; the canvas goes on
saying why.

<!-- picture: workspace-use-case-line-dragged dark | A line dragged from the actor Member onto the use case Check a book out, which has a frame; above the canvas, Let go to associate this actor and this use case, and Esc cancels -->

Each pair is associated once. Draw a line between two that are associated already, and the canvas says *These two are
associated already*. When the diagram shows their line, it is selected. When it does not, the line of the association
that is there is drawn.

To move an end, select the line with the **Select** tool and drag the end's handle: the actor's end onto another actor,
the use case's end onto another use case. Where several lines meet, the end of the selected one is taken; with no line
selected, a press there moves the figure. Moving an end is the same as picking another one in
[Properties](#properties-of-an-association-of-an-actor-and-a-use-case). Where the end may not go, the canvas says
why and the line stays as it was.

The lines of a new use case diagram run straight. **Line routing** in **Appearance** makes them right-angled or curved:
all of them while the diagram is selected, or only the line you selected. Only a right-angled line can be bent by hand:
drag a part of it sideways on the canvas. Double-click the line to take its bends out again.

Otherwise the line works as one between two classes does: give it a colour and a width in **Appearance**, a **Name** in
**Properties**, and a note with **Link note**. Delete deletes the association from the
model, and its lines from every diagram; undo brings them back. An actor or a use case that you drag in from
**Models** brings the lines to those it is associated with on the diagram.

### Draw an include between two use cases

A dashed arrow with the word «include» goes from the use case that includes to the one it includes, see
[Use cases that include others](#use-cases-that-include-others). Both have to be on the diagram.

1. Open the chevron beside the **Relationship** tool and choose **Include**, or choose **Include** in the **Model**
   menu. For the next one, the tool alone is enough, as it keeps the kind you took.
2. Press on the use case that includes, *Reserve a book*, drag onto the one it includes, *Check availability*, and let
   go.

The line is there and selected. The include and its line are one undo step. The word is the same in every language. It
stands beside the middle of the line, or beside a part that shows where use cases cover the middle. Where there is room,
it keeps off the use cases, the lines and the names around it.

<!-- picture: workspace-include-lines light | A use case diagram of a library: Reserve a book and Renew a loan each with a dashed arrow marked «include» to Check availability, which includes Find a copy; the actor Member is joined to the first two by plain lines -->

You can do the same from the keyboard. Select the one use case that includes, take the tool with **Include**, and press
Enter, on the canvas or on the tool's button. **Include a use case** opens, with the name of that use case after
**From**. It lists the other use cases of this diagram, each with its owner:

- The arrow keys, Page Up and Page Down choose one. Type part of a name or of an owner to shorten the list. A click
  chooses too.
- Enter or **Include** makes the include, as if you had dragged the line.
- Escape, **Cancel** or a click beside the dialog makes nothing, and the keyboard is back where it was.

Use cases that cannot be included stand last and dimmed, with the reason: *included already* or *would create a cycle*.
When an agent takes the use case you chose off the diagram meanwhile, the dialog says so and waits for another choice.
When the use case after **From** or the diagram itself goes, the dialog closes, nothing is included and the canvas says
why.

<!-- picture: workspace-include-target light | Include a use case over the diagram, From Reserve a book: the field Find a use case, under Choose the included goal the use cases Find a copy, Look up a shelf and Send receipt with their owners, then Check availability, included already, and Renew a loan, would create a cycle, and the keys above Cancel and Include -->

An include begins at a use case and ends at another. Press on anything else, and the canvas says so at once. While you
drag, it says what letting go would do, as it does for an association. Let go anywhere but on a use case, and nothing is
made.

<!-- picture: workspace-include-dragged dark | A dashed arrow dragged from the use case Renew a loan onto Check availability, which has a frame; above the canvas, Let go to include this use case, and Esc cancels -->

One use case includes another once. Draw the arrow a second time, and the canvas says *Reserve a book includes Check
availability already*. When the diagram shows its line, it is selected. When it does not, the line of the include that
is there is drawn.

An arrow back, from *Check availability* to *Reserve a book*, would make *Reserve a book* include itself. So would one
from any use case that *Reserve a book* includes through others. A dialog then names the use cases on the way, in their
order. No relationship was created, and **Close**, Enter or Escape takes you back to the diagram.

<!-- picture: workspace-include-cycle light | The dialog This would create an include cycle over the diagram: Check availability → Reserve a book, the sentence that Reserve a book already includes Check availability, No relationship was created, and Close -->

To move an end, select the line with the **Select** tool and drag the end's handle onto another use case, or pick
another one in [Properties](#properties-of-an-include). The include keeps its description and its look, and its line
loses its bends. Where the move would close a circle, the same dialog
says that the relationship was not changed. Where the one includes the other already, the canvas says so and the line
stays.

Otherwise the line works as the one of an association above does. A use case that you drag in from **Models** brings its
includes of the use cases on the diagram, and theirs of it. Two lines between the same two figures, such as an
include and an association that a project made elsewhere has, run side by side.

### System boundaries on a use case diagram

A *system boundary* is a rectangle that shows a system on a use case diagram, with the use cases it offers drawn
inside it. In Archforge the system is a class or a component of the model. The **System boundary** tool in the toolbar
places one. The chevron beside it opens its three choices, which the **Model** menu lists too:

- **Existing system** shows a class or a component that the model has already.
- **New class** makes a class and shows it.
- **New component** makes a component and shows it.

Pick one and click where the boundary goes. The rectangle stands around that point, selected, with «class» or
«component» at its upper left and the name of the system under it. The tool keeps your choice, and its icon says which
one it is: a click on the tool takes the same choice again.

<!-- picture: workspace-system-kinds light | The System boundary tool's menu over a use case diagram: Existing system, chosen, New class and New component, each with its icon -->

**Existing system** opens **Choose a system** when you click the canvas. The list shows every class and component that
may stand on this diagram, each by its whole path and its kind. Where a path is too long for its row, long names are cut
in the middle, and what tells two rows apart stays in sight. Beside the dialog stands the whole path of the row that is
highlighted, and the pointer on any other row shows that one whole. Type part of a name, of a package or of the kind to
shorten the list. Click a row, or reach it with the arrow keys, Page Up and Page Down and press Enter, and its boundary
is placed, as one undo step. When the diagram shows that system already, nothing is added: the boundary
that is there is selected and brought into view. Escape, or a click beside the dialog, closes it and changes nothing.

<!-- picture: workspace-choose-system dark | Choose a system over a use case diagram: the field Find a system, and under it the classes Desk and Kiosk and the component Member services, each with its icon, its path and its kind -->

**New class** and **New component** ask for a **Name** and a **Package**, as **New actor** does, see
[Actors on a use case diagram](#actors-on-a-use-case-diagram). **Create** makes the class or the component with its
boundary as one undo step. A class made here is a class like any other: give it attributes in **Properties**, or show
its card on a UML structure diagram. In one package no two classes, components or other classifiers have the same
name. When the one you type is taken there, **Create** makes nothing and says by what. When the one that has it can
stand on this diagram, choose **Existing system** to place it.

<!-- picture: workspace-new-component-name-taken light | New component after Create with a name that is taken: under Name, There is a class named Kiosk already. Choose Existing system to place it. -->

You can also drag the row of a class or a component from **Models** onto the diagram.

<!-- picture: workspace-system-boundaries light | A use case diagram with the component Member services as a system boundary around two use cases, the actor Member beside it with a line to each of the two, and the class Desk as a second boundary with a light fill -->

Any class of the model can stand there, one inside another class too, and any component. An association class, an
interface, a stereotype and every other kind are refused, and the canvas says so. The same system may stand on as
many use case diagrams as you like, once on each. Dropped on a diagram that shows it already, the boundary that is
there is selected and brought into view, and the canvas says *Already on this diagram*.

A boundary lies behind the actors, the use cases, the notes and the lines of its diagram, whichever was placed
first. Of two boundaries, the larger one lies behind the smaller one, so a boundary inside another stays in sight and
can be clicked. Two of the same size lie in the order they were placed. Click a boundary's empty inside to select it,
and a use case or a line inside it to select that one. Drag it by its empty inside or by its name: it moves alone, and
what stands in it stays where it is, except a figure that an agent nested in it with `parent`, which goes along. The
**Actor**, **Use case**, **System boundary**, **Relationship** and **Note** tools work inside a boundary as beside it, and so does a row
dragged from **Models**.

A boundary only shows the system. It has no attributes and no operations, and no line starts or ends at it: the line
between an actor and a use case and the arrow of an include run over it, and the relationships of a class are not drawn
here. Moving a use case into it changes neither the use case's **Owner** nor its **Subjects**: move the use case to
another owner in **Properties**, and add the system to its subjects there, see
[Say which systems offer a use case](#say-which-systems-offer-a-use-case). A use case made inside a boundary with the
**Use case** tool has the system as its subject.

Select a boundary to see the **Properties** of the class or the component. Double-click the boundary, or press F2,
to rename the system in place, also where its name is out of view: the diagram then moves until the name shows. The
new name shows on every diagram, in **Models** and among the subjects of use cases. A name too long for the rectangle
ends in …; make the boundary wider, or rest the pointer on the name, to read it whole.

Where a boundary stands, its size and its colours in **Appearance** belong to that one diagram. It keeps its size
when the class gets more attributes or a longer name, and the card of the same class on a UML structure diagram stays
as it is, whatever you do to the boundary. A boundary has no fill at first, so the canvas shows through. Once it has
one, an actor in it, and a boundary in it that has none, is drawn dark on a light fill and light on a dark one. Drag a
handle to make it wider, taller or both. **Link note** joins a note to it. **Arrange diagram** lays it out beside the
other figures and does not keep use cases inside it yet.

Delete takes a boundary off the diagram and leaves the class or the component in the model, and what stood inside it
on the diagram, except a figure that an agent nested in it with `parent`, which goes too. Shift+Delete, or **Delete
from the model…** in the boundary's menu, deletes the class or the component with the use cases it owns; the question
before it says what goes along. Undo brings all of it back.

### Forbidding subclasses: final

Tick **No subclasses (final)** in the **Properties** of a class, an interface, an enumeration, a
data type or a primitive type of your own when nothing may be a more specific kind of it. Its card
then shows `{final}` after its name, on every diagram. It is a separate setting from **Abstract**,
and from a later **No redefinition (leaf)**: it only stops other elements from specializing this
one, and the element itself may still specialize another.

While it is ticked, a generalization drawn to the element is refused, and so is dragging the
general end of an existing generalization onto it: the line is not drawn and the top of the
canvas says *PricingService is final: nothing may specialise it. Clear "No subclasses" in its
Properties first.*

You can only tick it while nothing specializes the element yet. Otherwise the box stays clear,
nothing changes, and **Properties** names the elements that specialize it, with a button that
selects their generalizations. Delete those generalizations from the model, then tick the box
again. Clearing the box later allows new generalizations again and changes nothing else. Each
change is one step you can undo, and the project keeps it once saved.

<!-- picture: workspace-final light | PricingService with {final} after its name on its card; Payment selected, No subclasses refused in its Properties: it names its subclass CardPayment and offers to select the generalization -->

### Forbidding redefinition: leaf

A more specific class may *redefine* what it inherits: an attribute of its own that replaces one
of the general class's, named under **Redefines**. Tick **No redefinition (leaf)** when nothing may
redefine an element. It is in the **Properties** of a class, an interface, an enumeration, a data
type or a primitive type of your own, right after **No subclasses (final)**, and in the editor of
an attribute and of an operation. It is a separate setting from final: a leaf class may still be
specialized; only what it holds may not be redefined.

The element then shows `{leaf}`: after a class's name (`{final, leaf}` when both are ticked), and
after an attribute's or an operation's row, as in `+ total() : Money {leaf}`, on every diagram.
An association's end shows it beside its line too.

While it is ticked, **Redefines** lists the property last with `{leaf}` beside it, and choosing it
is refused under the field: *amount is leaf: nothing may redefine it. Clear "No redefinition" on
it first.*

You can only tick it while nothing redefines the element yet. Otherwise the box stays clear,
nothing changes, and the reason under it names what redefines it, such as *CardPayment::amount
redefines it. Remove that redefinition first.* Set that attribute's **Redefines** to **None**, then
tick the box again. Clearing the box later allows redefinitions again and changes nothing else.
A class's box is written at once; a member's is written with the rest of its editor when you apply
it. Each change is one step you can undo, and the project keeps it once saved.

<!-- picture: workspace-leaf light | Order's total() : Money {leaf} and PricingService {final, leaf} on their cards; Payment selected with the attribute editor open on amount, No redefinition (leaf) refused: CardPayment::amount redefines it -->

### Generalization sets

A *generalization set* groups generalizations to one class and says two things about them: whether
every instance of that class is one of the more specific kinds (**Complete**, or **Incomplete**)
and whether an instance may be of several of them at once (**Disjoint**, or **Overlapping**). In a
payment model, *method* groups the generalizations from *CardPayment*, *BankTransfer* and
*WalletPayment* to *Payment* and is `{complete, disjoint}`: every payment is made exactly one of
those ways.

There is no tool for it. Select the generalizations, clicking their lines with Shift held, then
right-click one of them:

- **Create generalization set…** (⌥⌘G, or Ctrl Alt G on Windows and Linux) groups them in a new set
  named *GeneralizationSet 1*, as one step you can undo. The set is selected and its name is ready
  to type in **Properties**.
- **Add to set ▸ method** adds them to a set the class has already. **Add to set** says *none for
  Payment yet* when it has none.

The same actions are buttons in **Properties** when several generalizations are selected
(**Create set from selection**), so the keyboard reaches them too. When the generalizations
specialize different classes, or something else is selected with them, the actions stay listed but
disabled, and the reason shows under the menu and on hover, such as *CardPayment specialises
Payment and Voucher specialises Product. A set groups generalizations of one class.*

On the diagram a set is a dashed line across its members' lines, with its name and
`{complete, disjoint}` beside it, on every diagram that shows them. Click the label, or the set's
row in **Models**, to select it. Drag the label to move it: where it sits is that diagram's own,
and it moves with the general class's card.

A set's **Properties** hold its **Name**, its **General class**, **Completeness** and
**Disjointness** (each two choices; the arrow keys switch them) and its **Members**: **+** offers
only generalizations to the general class, the pencil opens a member, and the cross takes it out
of the set. A generalization's own **Properties** list the sets it is in under **Generalization
sets**; one generalization may be in several sets, and **+** there adds it to another or starts a
new one.

- **Reconnecting** a generalization that is in a set is refused: the line's end snaps back and the
  canvas and its **Properties** say *CardPayment → Payment is in method and channel, which group
  the specialisations of Payment. Remove it from those sets before reconnecting it to Product.*
- **Deleting a generalization** takes it out of its sets in the same step you can undo. A set left
  with no member is deleted with it, and the toast names it.
- **Deleting the set** (Delete with it selected, or in **Models**) keeps its generalizations; only
  the grouping goes.

<!-- picture: workspace-generalization-sets light | Payment above CardPayment, BankTransfer and WalletPayment; the set method selected, its dashed line across their three generalizations and its label method {complete, disjoint} beside it; Properties shows its name, general class Payment, Complete and Disjoint chosen, and its three members -->

### Qualified associations

A *qualifier* picks out the instances at the far end of an association by a value. An order has
many lines, but an order and a line number pick out at most one line: the association *contains*
from *Order* to *OrderLine* is qualified at the *Order* end by `lineNo : Integer`, and its
*OrderLine* end's multiplicity is `0..1`.

Select the association and find the end the qualifier belongs to in **Properties**: the end at
the class that does the picking, here **End at Order**. Under its fields, **Qualifiers** lists that
end's qualifiers. Press **+** to add one: the editor takes its **Name**, its **Type**, chosen from
the same list of types an attribute uses, and its **Multiplicity** (empty means one). A line under
the fields says what it picks, such as *One order and one lineNo pick 0..1 line.* **Apply** (or
Enter) adds it as one step you can undo; **Cancel** or Escape leaves the model as it was. The pencil
on a row, or a double click, opens a qualifier again; in its editor the bin removes it and the
arrows move it up and down the list.

- **Where it is drawn.** The qualifier box sits against the qualified end's class, between the
  class and the line, its rows in the order of the list, on every diagram that shows the line. The
  end's role and multiplicity are written beside the box.
- **The other end's multiplicity** counts the instances one qualifier value picks. Its field is
  labelled **Per qualifier value** while the other end is qualified, and a line under it says so.
- **Qualifiers are not attributes or roles.** A class's card and its **Attributes** never list
  them, and the end's role stays its own.
- **What is refused.** A name another qualifier of the same end has, whatever the case: *This end
  already has a qualifier named lineNo. Pick another name.* The reason shows in the editor, the
  editor stays open, and nothing reaches the model or the undo history. A qualifier needs a name,
  and its multiplicity must read as one does elsewhere.
- **Renaming or reconnecting** the association keeps its qualifiers: they belong to their end and
  move with it. Deleting the association deletes them with it.

<!-- picture: workspace-qualifiers light | Order above OrderLine joined by the composition contains; the qualifier box lineNo : Integer against Order's card, order and 1 beside it, line and 0..1 at OrderLine; Properties shows End at Order with Qualifiers · 1 and the editor open on lineNo, and End at OrderLine with Per qualifier value 0..1 -->

<!-- picture: workspace-qualifier-refused light | The same, a second qualifier lineNo : String applied on the Order end and refused: the name ringed and the reason in a tinted box under the fields -->

### N-ary associations

Most associations join two classes. An *n-ary* association joins three or more at once, when a
link only makes sense with all of them: a customer is recommended a product from a catalog, so the
association *recommends* joins *Customer*, *Product* and *Catalog*. It is drawn as a diamond with
a leg to each class, and it is one association, however many legs it has.

**Draw one.** Open the **Relationship** tool's chevron and pick **N-ary association**, below
**Association class**. Then click each class in turn: every click on a class adds one end, the
diamond appears with the second end, and the bar at the top of the canvas counts the ends. Press
**Enter** to finish once there are three ends or more, or double-click the last class: the first
click of the double-click adds its end, and the second finishes the association instead of adding
that class again. The association, its diamond and every leg are added as one step you can undo.
**Backspace** takes the last end off; before the first end, it removes the selection as usual.
**Esc**, choosing another tool, or a click on empty canvas cancels and leaves nothing in the model.
To give a class two ends, click it twice while fewer than three ends are drawn, or once more later:
each end then has a role of its own.

Each new end is named after its class, such as *customer*, and starts at `*`; a second end at the
same class is *customer2*. Change them afterwards in **Properties**.

**Select and edit it.** A click on the diamond or on any leg selects the association. Its
**Properties** show its **Name** and its package, then **Ends**, one row per end, such as
`customer : Customer [*]`. The pencil on a row, or a double click, opens the end's editor:
**Role**, **Type** (the class at the end), **Multiplicity**, **Navigable**, **Ordered** and
**Unique**. **Apply** (or Enter) writes them as one step; **Cancel** or Escape leaves the model as
it was. Two ends may have the same type, but never the same role: a role another end has is
refused in the editor, and nothing is written. An n-ary association's ends are never aggregations,
so the editor offers no **Aggregation**.

- **Add an end.** Press **+** beside **Ends**, or choose **Add end** on the diamond's menu (right
  click), then click a class. The new leg is drawn only on the diagrams that show both the
  diamond and that class; on the others it appears once you place the class there.
- **Move an end.** Drag the end of a leg onto another class, or pick another **Type** in the end's
  editor. On each diagram that shows the diamond, the leg moves to the new class's card; where that
  class is not shown, the leg goes until you place it. The ends may drop **Subsets** or
  **Redefines** entries that the move makes invalid; the canvas names them, and **Undo** brings
  them back with the end.
- **Remove an end.** The bin in the end's editor removes it with its legs. With four ends or more
  it goes at once, and a message offers **Undo**. A constraint that applies to that end alone goes
  with it, and the ends left drop any **Subsets** or **Redefines** entry that the removal makes
  invalid. **Undo** brings all of it back. When only three ends are left, removing one would leave
  two, and an n-ary association needs three or more. **Properties** asks first: **Keep 3 ends**
  (where the focus starts; Esc does the same) changes nothing, and **Make it binary** turns it into
  an ordinary association between the two classes left, keeping its name and both ends, as one
  step you can undo. Wherever a diagram showed the diamond and both classes, a line takes its place.
- **Remove from this diagram** (Delete, or the diamond's menu) takes the diamond and its legs off
  this diagram only. **Delete from the model…** (Shift+Delete) asks first, then deletes the
  association and its ends from every diagram.

Taking a class's card off a diagram takes its legs with it; placing the card again brings them
back.

<!-- picture: workspace-nary-drawing light | N-ary association chosen and drawing: Customer and Product clicked, the diamond between them with their legs and a dashed leg to the pointer over Catalog; the bar at the top reads N-ary association · 2 ends; Properties shows New n-ary association with Ends so far · 2 -->

<!-- picture: workspace-nary light | The n-ary association recommends selected, its diamond joined by legs to Customer, Product and Catalog; Properties shows Ends · 3 with the editor open on the catalog end: Role, Type, Multiplicity, Navigable, Ordered and Unique -->

<!-- picture: workspace-nary-binary light | Properties of recommends after its catalog end's bin: Two ends would remain, with Keep 3 ends focused and Make it binary -->

### Constraints

A constraint is owned by a class, an interface, an enumeration, a data type, your own primitive
type, an association class or a package: its *context*, the element whose **Properties** list it
under **Constraints**. It names the elements it is about, its *constrained elements*: any package,
classifier, attribute, operation, literal or relationship of the model, in the order you give.

- **Stored, never evaluated.** The expression and the language are kept exactly as typed, spaces
  and line breaks included. Nothing reads them for meaning.
- **What is refused.** An empty expression ("Type an expression. A constraint without one states no
  rule."), and an element that is not in this model. Nothing else.
- **On a diagram.** Each diagram chooses for each constraint between braces, `{expression}` by the
  first of its elements the diagram shows, for short text, and a linked constraint note, for long
  text or several elements. Choose it under **On this diagram** in the editor; a new constraint
  starts in braces when its expression is one short line about one element. The braces move with
  their card. The note's dashed links follow the constrained elements on their own. Delete takes
  braces or a note off the diagram and keeps the constraint; double-click either to open its
  editor.
- **Deleting a constrained element** drops it from the constraint in the same undo step, and the
  toast says what the constraint constrains now, such as *Payment deleted · paidInFull now
  constrains Order only*. A constraint left with no element is deleted with it, and the toast
  names it. Deleting the context deletes its constraints.
- The editor's bin deletes the constraint; its arrows move it up and down the list.

### Nested classifiers

A class, an interface or an association class can *own* classifiers of its own: a *Priority*
enumeration that only makes sense for an *Order*, say. Such a classifier is *nested* in its owner
rather than held by a package.

- **Make one.** Right-click a class in **Models** (or select it and press ⇧F10) and choose **New
  inside Order ▸**, then **Class**, **Interface**, **Enumeration** or **Data type**. The new
  classifier appears under *Order* with its name ready to type. **Package** is listed but disabled:
  a package never goes inside a class. The class's **Properties** offer the same four kinds under
  **Nested classifiers**, whose **+** names the new one in **Models** too. An enumeration, a data
  type or a primitive type owns no classifiers, so these four are disabled in its **New inside**, with
  the reason. **Use case** is in the menu of all of them, see [Use cases in the model](#use-cases-in-the-model).
- **In Models** a nested classifier is listed under its owner, before the owner's attributes and
  operations, with a muted *nested* after its name. **Show in diagram**, **Rename** and **Delete
  from model** are in the same menu.
- **Owner.** Every classifier's **Properties** have **Owner** where **Package** used to be. Pick a
  package or a classifier to move it there, as one step you can undo. It keeps its identity, its
  members, its relationships and every type that uses it. The menu lists each package and
  classifier with its kind; those that cannot take it stay listed, disabled, with the reason at
  the right: *itself*, *owns none* (an enumeration, a data type or a primitive type), or *class
  Priority already holds that name* where the owner already has a classifier of that name, said by
  its kind. A classifier inside it is never
  offered, since owning it would make a cycle. A primitive type and an association class stay in a
  package.
- **Names.** A nested classifier's name differs, whatever the case, from the other classifiers its
  owner nests. Its owner's attributes and operations may share it, so *Order* can nest *Priority*
  and have the attribute *priority : Priority*.
- **On a diagram**, drag the nested classifier's row from **Models** onto the canvas. Where its
  owner is on the diagram too, a line ending in ⊕ at the owner shows the ownership; it is worked out
  from the model, comes and goes with either card, and cannot be selected. Where the owner is not on
  the diagram, the card reads *Order::Priority*, so its context is never lost. A card that merely
  sits over another card means nothing: only **Models** and **Owner** change ownership. The
  classifier tool on the canvas still places classifiers in the diagram's package.
- **Deleting the owner** from the model deletes what it nests, with their relationships and cards,
  as one step you can undo. The dialog names them first, such as *1 nested classifier goes with it:
  Order::Priority.* Removing the owner's card from a diagram only removes the card.

<!-- picture: workspace-nested-classifiers light | Priority nested in Order: Models lists it under Order with nested after its name; on the diagram Priority's card sits over Order's, joined by a line ending in ⊕ at Order; Properties shows Owner Order and what changing it keeps -->

### Templates

A *template* is a class, an interface or a data type written in terms of *parameters* it leaves
open: a *Repository* of some item type `T` found by some key type `Key`. A classifier becomes a
template when it gets its first parameter and stops being one when its last goes.

- **Add a parameter.** Select the class and press **+** in **Template parameters** in
  **Properties**. The editor takes its **Name**, its **Kind**, what it **Constrained to** and its
  **Default**, and a line under the fields says what that asks of an argument, such as *Arguments
  for Key must be data types. Bindings that leave it out use Integer.* **Apply** (or Enter in the
  name) adds it as one step you can undo; **Cancel** or Escape leaves the model as it was. The
  pencil on a row, or a double click, opens a parameter again; in its editor the bin removes it and
  the arrows move it up and down the list.
- **Kinds.** A parameter stands for a **Class**, an **Interface**, a **Data type**, an
  **Enumeration** or a **Primitive type**. **Value** and **Operation** parameters are listed in the
  menu but disabled, saying *not yet*: they are not supported in this version, and no other kind is
  used in their place.
- **Constrained to** narrows the arguments to one classifier of the kind and those that specialize
  it; **Any** leaves them open. **Default** is the argument a binding that leaves the parameter out
  uses: a classifier of the kind that fits the constraint, so a *Data type* parameter takes
  *Integer* or your own *Money*, never the class *Order*. The menus offer only what fits.
- **Using a parameter.** Inside the template, the type menus of its attributes, operations and
  parameters offer its template parameters first, each marked *template parameter*: `- items : T
  [*]`, `+ find(key : Key) : T`. No other classifier can use them, and they never appear in
  **Models**, the search or a diagram on their own.
- **On a diagram** the card shows the signature in a dashed box over its top-right corner, one
  parameter a line, such as `T : Class` and `Key : DataType = Integer`; a constraint follows `>`.
  Every diagram that shows the template shows the same box. **Models** writes *template* after its
  name, and **Properties** says *Class · template, 2 parameters*.
- **Identity.** Renaming a parameter, moving it or changing its default keeps it the same
  parameter: every member typed by it follows, and so does every binding (see **Bindings** below).
  Changing its kind keeps
  the parameter too, and the members typed by it follow.
- **What is refused.** A name another parameter of the template has, whatever the case: *Repository
  already has a template parameter named T. Pick another name.* A default that does not fit is
  refused under **Default**. The reason shows in the editor, the editor stays open, and nothing
  reaches the model or the undo history. Deleting a generalization or a class so that a
  parameter's default no longer specializes its constraint is refused too, naming the default;
  where another path of generalizations keeps it fitting, the deletion goes ahead.
- **Parameters a binding uses.** A parameter a binding (see **Template bindings** below) gives an
  argument cannot be removed: the bin says, for example, *OrderRepository binds Key -> Integer.
  Change or remove that binding first, then remove Key.*, under the rows, and **Show the binding**
  selects the binding itself, its line on the canvas and its **Properties**. A template's last
  parameter cannot be removed while any binding names the template, since the template would stop
  being one under it. Its kind or constraint cannot change so that an argument no longer fits
  either. A binding that leaves a parameter out uses its default, so a parameter without a default
  cannot be added to a template that is bound, and a default cannot be cleared while a binding
  relies on it. Deleting a template deletes the bindings to it.

<!-- picture: workspace-template light | Repository with its signature box T : Class and Key : DataType = Integer over its card's top-right corner, items : T [*], find(key : Key) : T and save(item : T) on the card; Properties shows Template parameters · 2 with the editor open on Key: Kind Data type, Constrained to Any, Default Integer -->

<!-- picture: workspace-template-kinds light | The same, the Kind menu open: Class, Interface, Data type ticked, Enumeration and Primitive type, then Value and Operation disabled, saying not yet -->

<!-- picture: workspace-template-in-use light | OrderRepository binds Repository: Key's removal is refused under the rows, naming the binding, with Show the binding under it -->

### Template bindings

A *template binding* says that a class is a template with its parameters filled in:
*OrderRepository* binds *Repository* with `T -> Order` and `Key -> Integer`. It is a relationship of
its own, kept in the model with each *substitution*, a parameter and its argument; it is neither a
dependency nor a realization.

- **Draw one.** Pick **Template binding** in the **Relationship** tool's menu, under **N-ary
  association**, and drag from the class that binds to the template. A class binds a class template, an
  interface an interface template, a data type a data type template. Releasing the line on the
  template writes nothing yet: **Properties** opens *New template binding*, *not in the model
  until you apply*, with the **Bound element**, the **Template**, and **Substitutions**, one row
  per parameter. Each selector lists only the arguments that fit the parameter: its kind, and its
  constraint or what specializes it. A parameter with a default shows it, tagged *default*. While
  the draft is open the line stays dashed in the accent colour.
- **Apply** adds the binding, its substitutions and its line as one step you can undo, and selects
  it. A parameter without a default needs an argument: **Apply** then says, for example, *T needs
  an argument: pick a class. Key can keep its default.*, its selector ringed, and keeps the draft.
  **Cancel** or Escape removes the draft and leaves the model and its history as they were;
  selecting something else does the same.
- **On a diagram** the line is dashed with an open arrowhead at the template, and reads `«bind» <T
  -> Order, Key -> Integer>`, each parameter with its argument, a parameter left on its default
  with the default. Every diagram that shows the binding shows the same line and text. **Models**
  writes *binds Repository* after the class that binds.
- **Change one.** Select the binding: **Properties** shows its **Binding**, the bound element and the
  template, and its **Substitutions**. Picking another argument, or **Default** to go back to the
  parameter's default, is one step you can undo. Another bound element keeps the arguments.
  Another template opens the draft over the binding, its own arguments to pick before **Apply**.
  On the canvas the binding's start drags onto another class; its end drags onto another template
  only when that template needs no argument, else the canvas says to pick it in **Properties**.
- **What is refused.** A class that is no class, interface or data type of the model, a template
  of another kind, the template itself, a second binding of the same template, and a template that
  binds the class already, directly or through other bindings: the canvas says why and draws
  nothing. Renaming a parameter or an argument changes the line's text and nothing else: the
  binding follows them. Deleting a class that a binding uses as an argument is refused, naming the
  binding: change or remove that binding first. The same goes for a class that is a parameter's
  default while a binding relies on it: give the parameter another default, or the binding an
  argument, first. Deleting the class that binds deletes its
  bindings, and deleting a template deletes the bindings to it.

<!-- picture: workspace-template-binding light | OrderRepository binds Repository: the dashed line labelled «bind» <T -> Order, Key -> Integer> selected, Properties showing the Binding with Bound element and Template, and Substitutions · 2 -->

<!-- picture: workspace-template-binding-new light | A binding being drawn from OrderRepository to Repository: New template binding in Properties, Key on its default Integer, and Apply refused: T needs an argument: pick a class. Key can keep its default. -->

### Profiles and stereotypes

A *profile* extends UML for your own project: it holds *stereotypes*, such as *Entity*, each saying
which kinds of element it is for and which values it carries. Profiles, stereotypes and what they
extend are UML model elements of their own, saved with the model, not labels or tags.

- **Make a profile.** Right-click a package in **Models**, the root package included (or select it
  and press ⇧F10), and choose **New ▸ Profile**. **New** also offers **Package** and the
  classifier kinds. The profile sits in the package beside its packages, with a muted *profile*
  after its name, and its name is ready to type. A profile never goes inside a class.
- **Make a stereotype.** Right-click the profile and choose **New ▸ Stereotype**, or use **+** under
  **Stereotypes** in the profile's **Properties**. In **Models** each stereotype is listed under its
  profile, with what it extends after its name, such as *extends Class*.
- **What a stereotype extends.** In the stereotype's **Properties**, **+** under **Extends** lists
  the metaclasses a stereotype can extend: Class, Interface, Enumeration, DataType, Property,
  Operation, Association, Generalization and Package. Other UML metaclasses, such as Actor or
  UseCase, are listed but disabled, *can't be extended yet*. The pencil on an extension changes it
  to another metaclass or removes it. **Profile** moves the stereotype to another profile.
- **Its properties.** Under **Properties**, **+** opens the same editor as a class's attributes.
  A stereotype's property is typed by a primitive type, an enumeration or a data type; the type
  menu offers those, and the built-in types. Names starting *base_* are kept for the stereotype's
  extensions.
- **The profile's diagram.** **Open profile diagram** in the profile's **Properties** opens its
  diagram, made the first time, showing each stereotype as a «stereotype» card under the
  «metaclass» cards of what it extends, joined by a line with a filled triangle at the metaclass.
  Each time, it adds what the diagram lacks below what it shows, as one step you can undo; cards
  you placed stay where they are.
  Drag a stereotype's row from **Models** onto it to show it there with its metaclasses. The
  metaclasses themselves are UML's own: they never appear in **Models**, the search or the type
  menus, and nothing renames, moves or deletes them.
- **Apply a profile to a package.** In a package's **Properties**, **+** under **Applied profiles**
  lists every profile of the model; a profile applied already is ticked. Applying is one step you
  can undo and adds no stereotype by itself: the elements inside the package, and inside its
  packages, can then use the profile's stereotypes. The package's row in **Models** says *applies
  Persistence* after its name. The pencil on an applied profile offers **Unapply**.
- **Nothing in use is dropped.** Once elements use stereotypes, unapplying a profile they need, deleting a stereotype or its profile,
  dropping a metaclass the elements need, moving a stereotype to another profile, deleting a
  stereotype's property whose values are set, and moving or deleting the package or element they
  sit in out of the profile's reach are refused, the uses counted: *Persistence is in use in
  Commerce: «Entity» on Order and Customer, «Id» on 2 elements, «Reference» on places. Remove
  those first.* **Show the 5 uses** selects them. An element with no name, such as a
  generalization or an association left unnamed, is named by its kind: *«Reference» on places and
  an association*. Renaming a profile or a stereotype keeps every use. Deleting a package refuses
  the same way when its elements would lose the profile that reaches them, and when it would take
  along a profile that is in use outside what goes with it.
  Stereotypes on the package itself, on a dependency deleted with it, on the other elements
  deleted in the same step, and on the relationships of a class deleted, which go with the class,
  go with it and do not count. A package left beside the root package by a project made before the
  root existed takes everything it holds along, the relationships of its classes wherever they are
  kept included, so the stereotypes on all of that go with it too. Deleting a stereotype, its
  profile or a property whose values are set together with every element that uses it is not
  refused: those stereotypes and values go with the elements.
- **Deleting a used element** itself, such as *Order*, asks first, from **Models** too, and the
  dialog names the stereotype applications that go with it and with what it takes along: *3
  stereotype applications go with it: «Entity» on Order, «Id» on id,
  «Reference» on places.* **Delete** removes them in the same step: an application means nothing
  without its element.
- **Deleting** an unused stereotype takes its extensions along; deleting an unused profile takes
  its stereotypes and its applications along, each as one step you can undo.

<!-- picture: workspace-profiles light | The profile Persistence beside Commerce in Models, its stereotypes Entity, Id and Reference listed under it with what each extends; its diagram shows the three «stereotype» cards under the «metaclass» cards Class, Property and Association, joined by lines with filled triangles; Properties shows Entity's name, profile, Extends Class and its properties, the editor open on cached -->

<!-- picture: workspace-profile-refused light | Commerce selected, applying Persistence; unapplying it refused under Applied profiles, naming the uses, with Show the 5 uses -->

#### Applying stereotypes

Once a package applies a profile, its elements, and those of its packages, can carry the profile's
stereotypes. A stereotype and its values are model data, saved with the model.

- **Apply a stereotype.** Select the element: a class, an interface, an enumeration, a data type,
  a primitive type or an association class; an attribute or an operation (select its row in its
  class's **Properties**, and the section is *Stereotypes of id*); an association, a
  generalization or a package; the end of an association between two classes, in that end's part
  of the association's **Properties**. An n-ary association's ends have no **Stereotypes** section
  yet: only an agent can apply stereotypes to them (see
  [Working with an agent](07-agents.md#what-the-agent-can-do)). **+** under **Stereotypes** in its **Properties** lists every
  stereotype of the model. Those that extend the element's kind and whose profile is applied to its
  package, or a package around it, come first; one applied already is ticked. After a line, the
  others are listed but disabled, with why: *properties only* for a stereotype that extends
  Property, *Logging not applied* for one whose profile no package around the element applies.
  Type to filter the list, **↑** and **↓** move, **Enter** applies, **Esc** closes. Applying is one
  step you can undo. **Stereotypes** shows only once the model has a stereotype.
- **Set its values.** Under the stereotype's row each of its properties has a control fitting its
  type: a Boolean or an enumeration a select, any other a field. A property you have not set shows
  its default, muted with a *default* tag; a value you set has no tag, even when it says the same
  as the default. Type a value and press **Enter**, or pick one from the select; its first row,
  *Default (false)*, clears it so the default shows again, as an empty field does. A property that
  holds several values takes them separated by commas. A value its type does not read stays in
  the field with the reason under it, and nothing is written: *many is no value of rows. A whole
  number, such as 42 or -7.* So are too many or too few values for the property's multiplicity,
  and the same value twice where each is held once. Escape gives up what you typed. Until then it
  counts as an unsaved change, as an object's value does.
- **Remove a stereotype** with the bin on its row. Its values go with it; the stereotype's
  definition stays in its profile.
- **Removing an attribute or an operation** in its editor asks first when stereotypes are applied
  to it, naming them, as deleting any element that carries stereotypes does.
- **On the diagram** a stereotype takes the place of the kind's word on the card: *«Entity»* for
  *CLASS*. A kind written as a keyword keeps it first: *«interface, Entity»*. An attribute's or an
  operation's row starts with its stereotypes, *«Id» + id : Integer*, in **Properties** too, and a
  line's stereotypes sit above its name: *«Reference»*. An n-ary association's sit above its
  diamond's name, and an end's at the middle of its leg. **Models** shows them, muted, after the
  element's name.
- **Show stereotype values on this diagram**, under the section while a UML structure diagram is
  open, lists the values set on each card in a compartment per stereotype, *«Entity»* then *table =
  "orders"*; a property left to its default is not listed. Each diagram keeps its own choice. Turned
  on, cards that would hide a value grow, in the same step.
- **Nothing is lost unseen.** While a value is set, the stereotype's property is not deleted, given
  another type, or given a multiplicity the value breaks, and a literal a value names is not
  deleted: each is refused, saying which value to change first. An element with no name is named
  by its kind: *The literal lazy is the value of fetch in «Reference» on an association.* A
  stereotype applied to no element, as a project file edited by hand may hold, cannot be reached
  in Archforge, so the refusal says it is *on no element* and to change that value in the file.

<!-- picture: workspace-stereotypes light | Order selected on Commerce's diagram: its card reads «Entity» over its name, «Id» + id : Integer, and an «Entity» compartment with table = "orders"; «Reference» above places; Properties shows Stereotypes · 1 with «Entity» Persistence, table set to orders and cached false with the default tag, and Show stereotype values on this diagram ticked -->

<!-- picture: workspace-stereotype-picker light | The Stereotypes picker open on Order: APPLY TO ORDER, Entity ticked, Auditable to apply, then Id (properties only), Reference (associations only) and Tracked (Logging not applied) disabled -->

### Objects on a diagram

An *object* is one instance of your classes at one moment, such as *don*, who is a *Person*. You
make objects on a diagram, as here, or in **Models** (see
[Diagrams and Models](03-workspace.md#diagrams-and-models)). Any UML structure diagram of a package
can show them; a profile's diagram shows none.

To make an object on a diagram:

1. Pick the **Object** tool. Where it is depends on the diagram's type:
   - On an object diagram, it is the first tool after **Pan**.
   - On a class diagram, open the chevron beside the classifier tool and choose **Object**, under
     the kinds. The button shows the object's icon until you place the object or press Escape.
   - On a package diagram, open **More tools** and choose **Object**.
2. Click the canvas. A card appears there, its name empty and ready to type.
3. Type *don* and press Enter. To make an object without a name, leave the name empty.
4. In **Properties**, choose the **+** of **Classifiers**, then *Person*. The card reads
   `don : Person`.

The new object is in the diagram's package. The click is one undo step, which takes back the object
and its card together.

To show an object that you already have, drag its row from **Models** onto the diagram. Each diagram
that you drag it onto shows it on a card of its own, and the model still holds one object. On a
diagram that shows it already, Archforge says *Already on this diagram* and adds no second card.

An object's card says *OBJECT* and, under it, the object's header, underlined as UML draws an
instance: `don : Person`, `: Person` for an object without a name, `jim : Person, Employee` for one
of two classes, and `:` for one with neither. An object of no class yet shows its name alone. The
name is set bolder than the classes after the colon, and the name of an abstract class is slanted.
An object of another package is dimmed and says that package, such as *OBJECT · PAYROLL*, as every
card does.

<!-- picture: workspace-object-cards light | Snapshots's object diagram: cards headed don : Person, : Person, jim : Person, Employee, acme : Party with Party slanted, : Party, : and rex, each underlined; theCusto… : Person, Employee with its name cut to fit; boss : Person of the package Payroll, dimmed -->

The card of an object that you drag from **Models** has room for its whole header, also when you zoom
out to 40 %. The **Object** tool makes its card before the object has a name, with room for a short
header such as `don : Person`. On a card too narrow for its header the object's name is cut first,
as in *theCusto… : Person, Employee*, so that the classes stay whole; drag a corner to make the card
wider. Below 50 % zoom the card shows its header alone, in the middle.

Under the header the card lists the values the object has, one row each, in the order they were
first set: `name = "Don"`, or `scores = 3, 5` for several values of one attribute. A comma inside one of
several values that has no quotes is written `\,`, a backslash that ends a quoted one `\\`, and the
text *null* without quotes `\null`. An expression that starts with a double quote has a `\`
before it, so it does not read as a String. A `^` before the
name marks an attribute that the object's class inherits, as in `^name = "Don"`. Where an object of
several classes has values for two attributes of one name, the card writes the classes too, as in
`Person::age = 30`. A line break in a value is written `↵`. An object without
values has its header alone. The card grows to show each value that is set and keeps its width, and
one undo takes the growth back with the value. A value too long for the card is cut at its end. A
name too long for both is shortened in its middle, so the start of the value always shows, as in
`emergenc…Address = "Cro…`. Two names that would then read the same
start where they differ, as in `…BillingCont…age = 42`, or have a number of their own, as in
`3…::age = 42`. A card you made shorter counts the rows it cannot show, such as
`+ 2 more slots`.

The value of an attribute typed by a class, an interface or an association class is another object:
`owner = jim`, or `owner = : Person` for an object without a name. It is the object itself, not its
name, so rename jim and every value that names him says the new name. Delete jim and those values
go with him, in one undo step.

A diagram can show the type of a value too, one value at a time: `age : Integer = 42`. The choice
belongs to that diagram, not to the object, so another diagram shows the same value without its
type. It stays when you take the object's card off the diagram and place it there again. A
comparison of two versions lists it as the diagram's change: *Family: type of don.age shown*.

<!-- picture: workspace-object-slots-cut light | Family's object diagram: don : Employee with its values ^name = "don", ^streetName : String with its long value cut at the card's edge, salary : Integer = 52000, scores = 3, 5, 3 and nickname = null; jim's card, wider, with the same value whole; sue's, made shorter, with + 4 more slots; ann : Employee, without values, its header alone -->

Double-click the card's header to rename the object. The field holds its name alone, without the
colon and the classes; leave it empty for an object without a name. Delete takes the card off the
diagram and keeps the object; ⇧⌫ asks, then deletes the object from the model, with its slots and
the links at it.

You give an object its values in **Properties**, under **Slots**. It lists every attribute that the
object's classes have or inherit, each with its type, and counts those the object has something for.
Fill in what matters and leave the rest at *not shown*: the card lists only what you filled in.

- Pick a *Boolean* or a value of an enumeration from a list. Type any other value and press Enter or
  leave the field. Escape gives up what you typed.
- When the attribute's type is a class, an interface or an association class, pick the object from a
  list; see below.
- **null** beside the attribute's name says that the value is null. The word *null* typed into a
  *String* is text. Press **null** again, or type a value, to end it.
- An attribute that may have several values has a field or a list for each, so a value may hold a
  comma. **Add value** adds one, and the cross beside a value removes it.
- The bin beside the attribute's name clears it, as emptying its field does. The attribute then
  leaves the card.
- **Show type on this diagram** is there while a diagram that shows the object is open.
- **Show as path on this diagram** is there when the value is an object that the open diagram shows
  too, or when a merge left its line at another object. See
  [Slots drawn as paths](#slots-drawn-as-paths).
- A value that the field cannot take stays in it, with the reason under it, and the object keeps the
  value it had. Until you correct it or give it up with Escape, it counts as an unsaved change:
  closing the project or quitting asks first.
- Quotes are part of a text. Do not type quotes around it: the card adds them.

The list of objects holds those the attribute takes, each by its header, such as `jim : Person`, and
those of a more specific class with them. Type to filter it by any part of that text, walk it with
the arrow keys and press Enter, or click a row; Escape closes it. The object the attribute has is
ticked, and *not shown* clears the attribute. Objects that read alike say their package too, and which
one of it they are when one package holds several: `: Person` *Family, 2 of 3*. While no object fits,
the list says so, such as *No object is an instance of Vet yet.*; make one in **Models** first.

<!-- picture: workspace-object-picker light | rex : Dog selected on Family's object diagram, the list of its owner open in Properties: Type to filter, not shown, jim : Person ticked, ann : Employee, sue : Employee, : Person and tom : Person -->

An attribute that may have several objects has a box for each, and **Add value** opens the list for
one more. If the attribute holds each object once, the list leaves out those it has already. If an
agent changes the value while its list is open, the list closes, nothing is written, and the panel
says so.

Some values come from a file and cannot be typed, such as the expression `bites / visits` or a
text of more than 1000 characters. They are
shown with a lock. So are more than 256 values of one attribute, the first of them with how many more
there are. **Replace…** opens a field or a list, and the value stays until you give another one. Where
such a value is one of several, **Replace all values…** replaces them all. An attribute that the
object's classes no longer have comes last with a warning, and can only be cleared.

A slot's row in **Models** shows the same list with its attribute marked.

<!-- picture: workspace-slot-editor light | rex : Dog selected on Kennel's object diagram. Properties lists under Slots · 6 a line for each attribute: name with its type shown on the diagram, age not shown, status Boarding, nickname null, tags with two values, risk with a locked expression and Replace…, ^alive not shown, and chip with the warning that it can only be cleared, for which rex's card has a badge -->

An object can also stand for one value of its class, as UML draws `streetName : String = "S. Crown
Street"`. Type the value in **Value**, under the object's **Classifiers** in **Properties**, and
press Enter or leave the field. The card writes it after the header, smaller and not underlined.
Archforge reads it as the object's first classifier that can read it: a whole number for an
*Integer*, *true* or *false* for a *Boolean*, any text for a *String*, without quotes, and a
literal's name for an enumeration. For any other classifier, and for an object of none, the text
is kept as an expression. A value that none of its classifiers reads stays in the field with the
reason under it, and the object keeps the value it had. Empty the field to clear the value. A new
classifier keeps the value if it reads it; while none of them does, the change is refused. On a
card too narrow for both, the name is cut before the value. A card that you place after the value
is set has room for both.

<!-- picture: workspace-object-value light | Figure 9.28 of UML 2.5.1 on Places's object diagram: the card streetName : String, underlined, then = "S. Crown Street" after it, smaller and muted -->

An agent sets values and chooses the types a diagram shows too: ask in **Chat**, or see
[What the agent can do](07-agents.md#what-the-agent-can-do). The card lists no links: a diagram draws
them as lines, as the next section says.

### Links between objects

A *link* is one instance of an association: *don* is the *father* of *jim* as a *Person* may be the
father of a *Person*. So a link needs an association first. Draw one between the classes of the
objects, give its ends the roles that you want to read, and then link the objects.

To draw a link between two objects that the diagram shows:

1. Pick the **Link** tool. On an object diagram it is after **Object**. On a class diagram open the
   chevron beside the **Relationship** tool and choose **Link** at the end of the menu. On a package
   diagram it is in **More tools**.
2. Drag from one object to the other. Start at the object that has the association's first end: a
   drag from don to jim makes don the *father*.

Without picking the tool, select an object and drag its **Connect** handle onto another object.

Archforge looks for the associations that can join the two objects: each object must be an instance of
the class at its end, or of a more specific class, or realize the interface there.

- **One fits**: the link is drawn at once. If the objects fit only the other way round, Archforge turns
  them round for you.
- **Several fit**: a menu opens at the object that you dragged to. Each row names an association, by
  its name or by the roles of its ends, and says which object goes where, such as *father = Don, son
  = Josh*. Pick one. Escape, or a click elsewhere, adds nothing.
- **None fits**: a message names both objects. Draw an association between their classes first.

<!-- picture: workspace-link-choosing light | The Link tool dragged from Don : Person to Josh : Person: a menu under Josh's card lists father/son with father = Don, son = Josh, then mentoring with mentor = Don, pupil = Josh, then friendship with Person = Don, Person = Josh -->

**A link of three objects or more** goes along an n-ary association (see
[N-ary associations](#n-ary-associations)). Pick the **Link** tool and click the objects one after
another. The bar at the top of the canvas counts the ends, and a dashed line follows the pointer. Press
**Enter**, or double-click the last object, to finish. **Backspace** takes the last object back.
**Escape** or another tool cancels. Click an object twice to give it two ends. Two objects clicked this
way make an ordinary link, and one object clicked twice a link to itself.

<!-- picture: workspace-link-drawing light | A link of three being clicked: y2025 : Year and bears : Team joined by a line, a dashed line from its middle to ana : Player under the pointer, and the bar at the top: Link · 2 ends — click an object for the next end -->

A link looks like its association without the numbers. It has the same arrows and diamonds at its
ends, and the role of each end beside it. It shows no multiplicity, no modifiers in braces and no
qualifier box: those say what may be, and a link says what is.

<!-- picture: workspace-link-figure light | An object diagram at 200 %: Don : Person and Josh : Person joined by a line, with father under the line at Don's end and son at Josh's -->

A link of three objects or more is a diamond with a line to each object.

<!-- picture: workspace-link-nary light | A diamond joined by lines to y2025 : Year, bears : Team and ana : Player, with season, team and goalie beside the objects -->

A link's name is underlined, such as `: frames`, the association's name after a colon. The diagram
writes it only when exactly one end of the link has a role, an arrow or a diamond to show. With one at
both ends, or at neither, the link has no name on the diagram. You never place the name yourself: it
comes and goes as you give an end a role or take it away. The name of a link of three objects or more
is over its diamond, and only the ends that the diagram shows count.

<!-- picture: workspace-link-adorned light | : Window joined to medium : Area by a line with an open arrow and outline at the Area's end, and : frames underlined over its middle -->

**Select and change it.** Click the line, the diamond or one of its lines to select the link. Drag a
handle at the end of the line onto another object to move that end there, on every diagram. The line
goes from a diagram that does not show the new object. An object that does not fit the end is
refused with the reason. Drag a role to move it, as on an association.

The link's **Properties** name it by its ends and say which association it follows and which package
holds it. Click the row under **Association** to select the association. **Ends** has a field for each
end, under the end's role, or the name of its class when it has no role. Two ends that read alike are
counted, such as *Person, 1 of 2*. An end that a file left without an object says *no object*, and you
can give it one.

To move an end onto another object in Properties, click its field and pick the object from the list. The
list holds only the objects that fit the end, and you can type to filter it, as for a value under
[Objects on a diagram](#objects-on-a-diagram). The line follows on every diagram, and one Undo puts the
end back.

<!-- picture: workspace-link-end light | The link of Don and Josh selected, the list of its end son open in Properties: Type to filter, Don : Person, Josh : Person ticked, and Amy : Employee -->

<!-- picture: workspace-link-nary-properties light | A link of three selected, its diamond outlined on the diagram: Properties say Link of Record, its Association Record, and under Ends · 3 the season y2025 : Year, the team bears : Team and the goalie ana : Player -->

**Remove it.** Delete on the line of a link between two objects deletes the link from the model at once,
as it does an association without stereotypes, and offers **Undo**. On the diamond of a larger link, Delete takes the
diamond off this diagram only. ⇧⌫, or **Delete from the model…** on its menu (right click), asks and
then deletes the link everywhere. Deleting a link never deletes its objects.

Taking an object's card off a diagram takes the lines of its links too, and the links stay in
**Models**. Drag the object back from **Models** to get its card with the lines again.

A link says no value for a qualifier.

### Link objects

A link of an association class is a *link object*: one link that is an object too, with the facts of
its class. *don* works for *acme* as a *Job* with a *salary*. Draw it with the **Link** tool as any
link: the association class is among the associations that fit, and its link comes with a card above
the line's middle, tied to the line by a dashed line as the association class's card is to its own.
Where a card already stands there, as above two objects one over the other, the card goes beside them.
The card says **Link object** over `: Job`, and lists the values that you give it. It is sized to
show its rows whole: it is placed as wide and as tall as they ask, such as `salary = 52000`, and
follows them as they change, whatever changes them: a value set or cleared, its line coming or
going, a name or a role renamed, a type shown. It grows wider or narrower, taller or shorter, and one
undo takes the change and the size back. A card you made larger yourself keeps the room you gave it
beyond its rows, as they grow and shrink. An object's card keeps the width it was placed at, as
[Objects on a diagram](#objects-on-a-diagram) says.

<!-- picture: workspace-link-object light | The association class Job between Person and Company with its card above, and under it don : Person and acme : Company joined by a line, its card Link object : Job with salary = 52000 above the line, tied to its middle by a dashed line -->

Select the link object to give it values: its **Properties** are an object's, with a row for each
attribute of its class and for each end, named by its role, or else by its class, numbered where two
ends have the same class, as *Person, 1 of 2*. Each end holds one object, which you pick from a list.
Set an end to another object and the line moves there on every diagram. Clear an end and the line
stays where it is, with its bends and the notes linked to it, and gets a badge, as it no longer joins
what its end names; set the end again and it is as if you set it directly from the object whose
card the line is drawn at: the line moves onto the new object's card, or goes where the diagram has
no card of it, and the card lists the end. While the line
joins its objects, the card lists the class's attributes alone; without the line, it lists the ends
too. An end that a file gives two objects stays on the card with both, so that you see what to clear
before you set it.

Models lists a link object once, as an object, `: Job`. Drag it from **Models** onto a diagram to get its
card, with its line between the objects that the diagram shows. Taking its card off a diagram takes its
line too, as for an association class. Deleting it takes both, and so does deleting an object at one
of its ends; either way, a link that has the link object at an end goes with it. Without its card, its line names it, `: Job` underlined at the middle, as a link's name
rule says. Take the association class from its classifiers, once both its ends are cleared, and it is
an object alone: its lines go in the same step, and its card stays as an object's.

### Slots drawn as paths

A value that is an object, such as the *size* of a *Window* that is the *Area* *medium*, can be
drawn as a line instead of a row on the card. The line goes from the object that has the value to
the object that the value names. It is solid and has an open arrow at the object named, with the
attribute's name beside the arrow and nothing in the middle. This is UML 2.5.1's Figure 9.32.

To draw it, select the object, and under **Slots** tick **Show as path on this diagram** on the
attribute's line. The card stops listing the attribute, and the line is drawn to every object that
the attribute names and the diagram shows. An object that the diagram does not show stays on the
card. Untick it to list the value on the card again. When the diagram draws some of an attribute's
values as lines and not the others, the box shows a dash; click it to draw the others too, and the
lines there stay as they are.

<!-- picture: workspace-slot-path-mixed light | : Window selected: panes holds medium, drawn as a line, and small, listed on the card as panes = small; its Show as path on this diagram box shows a dash -->

The line is part of this diagram only. It changes nothing in the model, other diagrams keep their
own choice, and one Undo takes it back. A comparison of two versions lists it as the diagram's
change, such as *size = medium* added, each line by its own value. Where the object has two
attributes of one name, the card, the line and the line's Properties all call each by the same
name, such as `Framed::size`, whichever of the two are drawn as lines.

If you change the value, the line follows it to the new object and keeps its labels and its style,
or goes when the diagram does not show that object. A value you leave as it is keeps its line, or
stays on the card if you took its line off, even when you remove a value before it. Of two values
that are the same, the one you remove takes its own line, and the other keeps its line. A value you
add after the last one is drawn as a line where the value before it is. Clearing the attribute, or
deleting the object named, takes the line too.

<!-- picture: workspace-slot-path light | : Window joined to medium : Area by two lines: the link : frames, its name underlined over it, and under it the path of size, with an open arrow and size at medium -->

A link between the same two objects then says its name, such as `: frames`, even when none of its
ends has a role or an arrow. So you can tell the link from the path. A link object says it on its
card, or on its line where the diagram does not show its card. Between two cards close together, a
long name is cut so it stays clear of them, as a card's title is cut to its card.

**Select the line** to see its **Properties**. They say what it is, such as *Slot size of : Window*,
under *Slot as a path · to medium : Area · this diagram*, and list the object that has the value and
the object it names. On a diagram that does not draw the value as a line, they say *Slot · model*
instead. Click either row to select that object. Untick **Show as path on this diagram** to list
that value on the card again; the attribute's other values keep their lines.

<!-- picture: workspace-slot-path-properties light | The path of size selected: Properties say Slot size of : Window, Slot as a path · to medium : Area · this diagram, with the rows Object : Window and Value medium : Area, and Show as path on this diagram ticked -->

Delete, or ⇧⌫, on the selected lines takes them all off this diagram in one step, and the values
stay. The card lists the values again and grows to show them, as it does whenever such a line goes
and its value stays. What else you selected stays selected, and the next Delete is for it; with
nothing else selected, nothing is. When a card is selected too, the first Delete takes the card off,
and the next one the lines. Delete never removes a value from the model.

A merge can leave a line ending at another object than its value names, or two lines for one value.
A line that ends at the wrong object is not drawn, and the card lists the value again, as high as it
needs. Tick **Show as path on this diagram**, on the attribute's line or in the value's Properties,
or set the value. One line is left then: it runs to the object the value names, with the notes that
were linked to the others, or goes where the diagram does not show that object.

### When an example no longer fits its classes

You can change a class at any time. Give *age* another type or a smaller multiplicity, and the change
goes through, also when objects already set *age*. Nothing is cleared. Archforge marks what no longer
fits, so you decide what to mend.

The card of the object, or the line of the link, gets a badge. Point at the badge to read what is
wrong. The **Properties** of the diagram, and of its package, list the same under **Problems**: click
one to select the object or the link. Archforge reports only what is certainly wrong:

- a value that is not of its attribute's type, such as `42` for an attribute that is now a Boolean;
- more values than the attribute's multiplicity allows;
- one value twice, where the attribute's values are unique;
- a value of an attribute that none of the object's classes has, or two slots for one attribute;
- an object at a link's end that is not an instance of the class there;
- more links at an object than the multiplicity at the other end allows. Two links to the same object
  count as one, unless you turned **Unique** off at that end;
- an object's own value that is of none of its classes, such as `7` for a `: Dog`. Archforge refuses
  one when you type it, so only a file can hold it.

An attribute or an end that you gave no multiplicity takes one, as UML has it. So give an end `*` when
an object may have several links there.

An example says only what you know of it, so what it leaves out is never reported: an attribute
without a value, and fewer values or links than a multiplicity asks for. An object of a more specific
class, or of a class that realizes the interface, fits too. A value that Archforge cannot check, such
as text for a data type or an expression, gets no badge.

To mend it, change the value, remove a link, or change the class again. Undo works as everywhere.

### Cards

A card grows to show every member you add or edit, on every diagram, keeping its width, whether
you add it here or Chat or another tool does, and one undo takes the growth back with the member.
A card is never made shorter for you: one you made shorter by hand stays so until a member of its
class is next added or edited (moving a member leaves it as it is), and says how many rows it
cannot show, such as `+ 2 more literals`. An enumeration holds at most 256 literals; past that, a
new one is refused and the reason says so. A link object's card is the one card that follows its
rows both ways, as [Link objects](#link-objects) says.

### Removing and deleting

As everywhere in Archforge (see [The workspace](03-workspace.md#removing-from-a-diagram-versus-deleting-from-the-model)),
**Remove from this diagram**, or Delete, takes a card off the diagram and keeps it in the model;
**Delete from the model…** (⇧⌫) asks first, then deletes it everywhere.

A line is different. A relationship that only a line shows, such as a dependency, an import, a
merge, an association, a generalization or a link between two objects, has no card to keep: Delete on
its line deletes the relationship from the model, and its lines go from every diagram. Archforge does
not ask first, unless something such as a stereotype on the relationship or on one of its ends goes
with it: then it names what goes, and **Delete** confirms. Where it did not ask, a message names what
was removed, such as *Dependency removed*, and offers **Undo**, which brings it back with its lines.
Where it did, that message comes only when you deleted several elements together, when a
generalization set went too, or when a constraint lost an element; ⌘Z (Ctrl Z) undoes the deletion
either way. To take such a line off one diagram and keep the relationship, take a card at one of its
ends off that diagram instead.

Removing from a diagram never deletes anything from the model:

- Removing a package's card keeps the package, everything it holds, its diagrams and its cards on
  other diagrams. The lines at the card leave this diagram with it; the relationships they show
  stay in the model.
- Removing a class's card takes the lines at it off this diagram too; the relationships stay, with
  their lines on other diagrams.
- An association class's row in **Models** can be dragged onto a diagram to place its card; where
  the diagram shows both its classes, its line comes too. A diagram may also show the line
  without the card: the line then carries the name at its middle, and Delete on it takes it only
  from the diagram.

Deleting from the model:

- Deleting a relationship, such as a dependency, an import or a merge, deletes it and its lines on
  every diagram. The two elements it joined stay, with everything they hold.
- Deleting a class or an interface takes its interface realizations with it, and the classifiers
  it nests with theirs.
- Deleting a class, an interface, an enumeration, a data type, a primitive type, an association class, a
  component, an actor or a use case takes the use cases inside it along, at any depth. The question names them. A
  use case that only has the class or the component as a subject stays, without that subject.
- Deleting a generalization takes it out of its generalization sets, and a set left with no member
  goes with it.
- Deleting an association class takes its ends, attributes and operations with it. Removing a
  class at either end takes the association class along.
- Deleting a package first moves what it holds into the package around it, then deletes the
  package. Its classifiers with their members, its components, its actors, its use cases, the packages inside it, the relationships it holds
  between elements that stay, and its UML structure diagrams move up; the diagrams join those of
  the package around it, whose default diagram stays. The package goes with its default diagram's
  binding, its own constraints, the stereotypes applied to it and the relationships at it, as the
  next item says. This is how Archforge deletes a package, not a rule of UML. The message after
  the deletion names where everything went, such as *Shared removed; what it held moved to
  Commerce platform*, and counts the diagrams that moved and the relationships removed; its
  **Undo** brings all of it back.
- Deleting a package deletes the dependencies that start at it or depend on it, and those of
  every package it deletes with it, in the same step; their lines go from every diagram. A
  dependency a package inside another only holds, between elements that stay, moves up with the
  rest of what it holds. The package's imports and merges, and the imports and merges of it, go
  with it in the same way; a package that moves up keeps its imports and merges.
- Deleting several packages at once, one inside another, moves what they hold to the first package
  above them that stays.
- A package stays, and nothing changes, when what it holds cannot move up: when the package
  around it already has a name that one of its elements has (see [Names, types and
  packages](#names-types-and-packages)), or, for a package with UML structure diagrams, when the
  package that would take them has no UML structure diagram yet or no valid default diagram (see
  [Move an element into a package](#move-an-element-into-a-package) for the fix). The root package
  is never deleted: it holds the whole model. The package *Types* stays while it holds the
  built-in types.

### Skills on class elements

Classes, interfaces, enumerations, data types, your own primitive types and association classes
carry skills (see [Skills](06-skills.md)). Literals and the built-in types carry none. A package's
skill can aim at every element of one kind in it, such as every data type; a skill for every data
type does not reach primitive types, and a skill for every class or every association does not
reach association classes.

### The supported UML subset

Archforge's UML elements are those of UML 2.5.1, the version of the specification it is built on.
It draws two kinds of UML diagram: the UML structure diagram, which shows classes and packages
together (a profile's diagram is one too), and the UML use case diagram, which shows
actors, use cases, the associations and includes between them, classes, components and notes. UML's other diagrams,
such
as sequence or state machine diagrams, are not drawn. Of what a UML model holds, Archforge supports
the following.

| Area | What Archforge supports |
|---|---|
| Packages | Packages inside packages, under one root package; the package *Types*, which holds the built-in types Integer, String, Boolean, Real and UnlimitedNatural; package imports, public (`«import»`) and private (`«access»`); package merges. |
| Classifiers | Classes, interfaces, enumerations with their literals, data types, primitive types and association classes. A class, an interface, an enumeration or a data type may be nested in a class, an interface or an association class. Final and leaf. |
| Members | Attributes, and operations with their parameters and return type; static members; multiplicities; the property modifiers. |
| Relationships | Associations, directed associations, aggregations and compositions, with qualifiers; n-ary associations; association classes; generalizations and generalization sets; interface realizations; dependencies; template bindings. |
| Templates | Template parameters of the kinds class, interface, data type, enumeration and primitive type, each with an optional constraint and default. |
| Profiles | Profiles and their stereotypes, which extend Class, Interface, Enumeration, DataType, Property, Operation, Association, Generalization or Package and hold typed properties; stereotypes applied, with their values. |
| Actors | Actors in a package, named and described, moved to another package, listed in **Models**, found by the search, and made and shown on any number of UML use case diagrams as a stick figure. An actor is associated with the use cases it takes part in, by a line on a use case diagram or by an agent, and **Properties** list these associations and change their ends. |
| Components | Components in a package, named and described, moved to another package, with the use cases they own and offer, as the context of UML use case diagrams and as system boundaries on them; listed in **Models** and found by the search. No UML structure diagram shows one, and no relationship can be made with one. |
| Use cases | Use cases in a package, a classifier, a component, an actor or another use case, named and described, with their subjects; listed in **Models**, found by the search, and made and shown on any number of UML use case diagrams as an ellipse. They move to another owner in **Properties** and in **Models**, and get and lose subjects in **Properties**. Classes and components stand on those diagrams as system boundaries. One includes another (`«include»`), never in a circle, by a dashed arrow on a use case diagram or by an agent. Extension points and `«extend»` cannot be made yet. |
| Objects | Objects of none or more classifiers, each a card on a UML structure diagram with the values it holds, set in Properties, the type of each shown or not per diagram. Links between them along an association, binary or n-ary, drawn as lines and diamonds and listed in **Models**; a link of an association class is an object too, with a card of its own. |
| Constraints | Constraints owned by a classifier or a package, shown as braces or as a linked note. |
| Visibility | Public, private, protected and package for attributes and operations; public and private for packages and classifiers. |

A package or a classifier is public or private, never protected or package, as UML requires of
what a package holds. Any other visibility is refused, and one that a project edited by hand holds
is reported as a violation of that rule.

Some of UML is outside what Archforge does:

- A template parameter of the kinds value or operation is refused.
- A stereotype extends only the metaclasses listed above; any other is refused.
- A constraint's text is kept exactly as written and never evaluated.
- A dependency joins one client to one supplier. No command makes a usage, another specialized
  dependency or a dependency of several clients or suppliers, and **Change kind** does not take
  one that a project holds.
- No command or tool makes an element import, which imports one element rather than a package. A
  project edited by hand may hold one: Archforge reads it as [How Archforge reads
  UML](#how-archforge-reads-uml) says.
- Archforge does not read or write XMI files or UML diagram interchange.

This section and the next say what Archforge does. They make no claim that Archforge conforms to
UML 2.5.1 as a whole, or to XMI or diagram interchange.

### How Archforge reads UML

Archforge works out what a package holds, once its imports are taken in, by the rules of UML
2.5.1. In three places those rules, as published, give a wrong answer or contradict each other.
Archforge reads them as the table says. Each reading has an id to refer to it by, and each is
Archforge's own reading, not an amendment that the Object Management Group (OMG), which publishes
UML, has adopted. The examples are the Commerce platform's packages.

| Id | Where UML 2.5.1 says it | What Archforge does | Example |
|---|---|---|---|
| UML-I1 | Namespace::excludeCollisions, §7.8.10.6 ([OMG issue UMLR-847](https://issues.omg.org/issues/UMLR-847)) | An element that several imports bring is one member of the importing package, with every route that brings it. It is never compared with itself, so no element is left out because of itself. Only two different elements are compared, by every name their imports give them. Two imported elements of one name that cannot be told apart are both left out. | Sales imports Shared, and Shared's Money comes in. Reached by a second route as well, through another package that imports Shared publicly, it is still one Money. If Sales imported two packages that each hold a class Order, both Orders would be left out. |
| UML-I2 | Package::makesVisible, §12.4.5.7 ([OMG issue UML25-672](https://issues.omg.org/issues/UML25-672)) | A package passes on only what reaches it by a public route. Its own elements pass on when they are public; a private one never does. An imported element passes on only when at least one import that brings it is public. A private import passes nothing on, and a public import of another package does not change that. An element left out is passed on by no import. | A private Secret in Shared never comes through an import; a public Money does. Operations' access of Sales gives Operations Order, and a package that imports Operations does not get Order from it. |
| UML-I3 | §7.4.3.3, §7.8.10.6 and §12.4.5.7 together | When a package holds element imports of an element, they decide that element's names and visibility there, in place of the package imports that also bring it. Each element import gives its alias, or the element's own name when it has none, and all those names are names of the one element. The element is public there when at least one of those element imports is public. | Sales imports Shared publicly and Money by a private element import: Money is private in Sales. With a public alias *Cash* and a private alias *Amount*, Money is one public member of Sales under both names. |

Two elements cannot be told apart when they share a name and one is of the other's kind or a more
specific kind of it: a class *Order* and an association class *Order* clash, while a class and an
interface of one name do not. An element a package owns always stays, and hides an imported one
it cannot be told apart from.

Packages that import one another in a cycle are worked out together. When the cycle settles on
one answer for a member, whatever order Archforge reads the packages in, that answer is used. When
it does not, the member is neither taken in nor left out, and the package's **Effective contents**
show **Effective contents unresolved**, naming the elements the import cycles leave without one
stable answer. That is a limit of how Archforge works it out, not an error in the model: UML does
not forbid import cycles.

Next: [Skills](06-skills.md).
