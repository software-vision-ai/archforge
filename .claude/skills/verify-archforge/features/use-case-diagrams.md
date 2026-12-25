# UML use case diagrams

A person makes a UML use case diagram of a package, or of the project's root in an empty project,
from New diagram, and opens it again from its own group in the Diagrams explorer. The diagram holds
notes; it shows no element of the model yet.

## Sub-features

- UC-1: New diagram offers a third card, "UML use case diagram", with an actor joined to a goal
  inside a boundary; it leads straight to "Step 2 of 2", the name and the Context. In a window too
  small for three cards side by side they stand one above the other and scroll. Every card holds its
  whole sentence with room under it, in every language, and the card chosen stays in view when the
  window gets smaller.
- UC-2: the name suggested is the context's, and follows the context chosen until a name is typed.
- UC-3: Create, by the button or Enter in the name, makes the diagram and opens it. A new package,
  or the project's root in an empty project, is made with it in one undo step; a refused Create
  makes nothing and leaves the cursor in the name. Escape and Cancel make nothing, and Back keeps
  the name and the context.
- UC-4: use case diagrams stand in the group "UML use case diagrams" of the Diagrams explorer, with
  its own `+`, and open from their rows.
- UC-5: the canvas has Select, Pan, Note and the view tools: no UML tool, no Link note, no handle to
  link a note by, and no line routing in Appearance, as it shows nothing a note could link to. Notes
  are added, moved, undone and redone. Anything dragged in from Models is refused in a sentence on
  the canvas, which names it as Models does, and `diagram.place` refuses it too.
- UC-6: a use case diagram is never a package's default diagram, and keeps its name when its package
  is renamed.
- UC-7: agents add and list use case diagrams through `diagram.add` and `diagram.list` with the kind
  `uml.use-case`.
- UC-8: a package with use case diagrams alone "has no UML structure diagram yet": its card,
  Properties and the refusal to delete a package inside it say so.

## How to get to it (user POV)

- The tab strip's **+** → New diagram → UML use case diagram → Continue.
- Diagrams explorer (left rail, first icon) → **+** beside "UML use case diagrams".
- Agents: `diagram_add`, `diagram_list` and `diagram_note` over MCP.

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
  `document.inspect` gives the revision it had before.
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
- The canvas (UC-5): `ui.inspect` lists `workspace.tools.select`, `.pan`, `.note`, `.grid` and
  `.arrange`, and no `.link`, `.classifier`, `.package`, `.relationship` or `.object`; with Appearance
  open it lists no `workspace.appearance.routing.*`. Click `workspace.tools.note`, then the
  empty canvas, and type a text: `diagram.get` has one node. Drag the note, undo and redo: its `x`
  and `y` follow. Drag a class, a package, an object and an object without a name from Models onto the
  canvas: each says "A diagram of this kind does not show <name>." on the canvas, the last one by
  what its row says, such as `: Order`, and `document.inspect` gives the same
  revision. `$V exec diagram.place '{"diagram":"<id>","element":"<class id>","x":0,"y":0}'` is
  refused with nothing changed.
- Default and name (UC-6), on a package without a structure diagram: after a use case diagram is
  made, `$V exec uml.package.default.get '{"package":"<id>"}'` gives no default; the first structure
  diagram made then is `"state": "bound"`. `uml.package.rename` renames a structure diagram that has
  the package's name and leaves the use case diagram's.
- Agents (UC-7): `$V exec diagram.add '{"kind":"uml.use-case","element":"<package id>","name":"Goals"}'`,
  then `$V exec diagram.list '{}'` has it with `"kind": "uml.use-case"`.
- Without the window: `cargo xtask shot --screen workspace-new-diagram-use-case`, `-details` after
  it, and `--screen workspace-use-case-diagram`, each in light and `dark`; the first with
  `--size 583x750` for the cards one above the other.

## Gotchas

- The Context field keeps the dialog's older control id, `workspace.new-diagram.schema`.
- Context is listed by `uml.package.list`'s packages, the root first, with "New package" last. In an
  empty project its one row is the root still to be made, named after the project.
- A redo brings the diagram back into the model and its group, not into a tab: open it from its row.
- Escape while a new note's text is being typed drops the text and keeps the note.
- In an empty project the root takes the project's name, whatever name the diagram is given.
