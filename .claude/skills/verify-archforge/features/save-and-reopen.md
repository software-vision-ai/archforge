# Undo, redo, save, close and reopen

Every change can be undone and redone, Save turns the model into a version in the project's history,
and a closed project opens again from Home with its model and every diagram's layout as they were.
Manual: `docs/manual/03-workspace.md`, `docs/manual/09-versions.md`.

## Sub-features

- SR-1: undo the last change, and redo it.
- SR-2: save; the project has no unsaved changes afterwards.
- SR-3: close the project; Home's recent list shows it.
- SR-4: reopen it from the recent list; model and layout are unchanged.
- SR-5: a recent project that cannot be opened says why on a card at the window's foot, without
  scrolling, in the list and in the gallery.
- SR-6: undo the first use of a kind of element; nothing is left unsaved, also after reopening.
- SR-7: a command that would make a second of what may exist once is refused, so the project saves
  and opens again.
- SR-8: elements nested deeper than a project opens are refused, so the project saves and opens again.
- SR-9: a project opens again with what Dolt leaves in the project's own `.dolt`, such as its folder
  `tmp`, and is refused with anything else in there.

## How to get to it (user POV)

- Edit > Undo / Redo, or Cmd+Z / Shift+Cmd+Z.
- The Save button or Cmd+S; the footer says "Unsaved changes" until then.
- The project tab's **×** in the header; Home → Recent projects.
- Agents: the `undo`, `redo` and `save_project` MCP tools.

## Driving it with verify-archforge

Preconditions: a run with a project open and at least one change made, such as the
structure-diagrams batch; the diagram's id at hand as `D`.

- Undo (SR-1): `$V app engine.undo '{}'`, then `$V app document.inspect` shows `"undo": null`
  and `"redo": "<the step's label>"`; a read of what the step made now fails (for the diagram:
  "There is no diagram yet.").
- Redo (SR-1): `$V app engine.redo '{}'`; `document.inspect` shows the label back under `undo`.
- Record the state to compare: `$V exec diagram.get "{\"diagram\":\"$D\"}" > "$R/evidence/before-reopen.json"`.
- Save (SR-2): `$V app app.save '{}'` gives `{"ticket": N}`; repeat
  `$V app app.saved '{"ticket":N}'` until it shows `"saving": false` and `"saved": true`;
  `document.inspect` then shows `"unsaved": false`.
- Close (SR-3): `$V where workspace.header.project.0.close <w>` → `app_click`;
  `document.inspect` shows `"open": false`.
- Reopen (SR-4): `app_scroll` Home down, `$V where home.recent.0 <w>` → `app_click`; poll
  `document.inspect` until `"open": true`.
- Compare (SR-4): read the diagram again into `after-reopen.json` and compare the two files'
  `result` objects: equal is PASS. `$V shot after-reopen` for the picture.
- Refused opening (SR-5): with the project closed, rename its `project/.dolt` folder in the run's
  HOME, `app_scroll` Home down and click its row. `$V app ui.inspect '{}'` lists `home.notice`
  inside the window, and `$V shot` shows the reason on the card. `home.notice.close` takes the card
  away, and so does Escape. Repeat after `home.recent.grid`, then rename the folder back.
- First use and undo (SR-6): in the saved project, add a kind of element that it does not have yet,
  such as an enumeration (`$V exec uml.enumeration.add '{"package":"<id>","name":"Size"}'`), wait a
  second for it to be written, then `$V app engine.undo '{}'`: `document.inspect` shows
  `"unsaved": false`. Close and reopen as above: it still shows `"unsaved": false`, so the undone
  edit left nothing in the project's database either.
- No second of one name (SR-7), each refused with the reason after it. `S` is a package, `C` a class
  in it, `D` a diagram of `S` that shows `C` as the node `N`, linked to the note `T`; the packages `A`
  and `B` in `S` hold the classes `Étage` and `étage`; and `uml.profile.add '{"name":"types"}'` ran:
  - `$V exec uml.operation.add '{"class":"<C>","name":"pay","parameters":[{"name":"É"},{"name":"é"}]}'`:
    "two parameters are named é".
  - `$V exec uml.attribute.add '{"class":"<C>","name":"total","type":"Integer"}'`: "the root package
    holds a profile named types".
  - `$V exec diagram.connect '{"diagram":"<D>","source":"<T>","target":"<N>"}'`: "the note is linked to
    it already".
  - `$V exec element.remove '{"ids":["<A>","<B>"]}'`: "would take a class named Étage and a class
    named étage at once".

  Read `$V exec diagram.get '{"diagram":"<D>"}'` and `$V exec uml.package.list '{}'` into `evidence/`,
  save, close and reopen as above, and read both again: each `result` is as it was.
- Nested too deep (SR-8): add packages one inside the other with `$V exec uml.package.add`, each with
  the id of the one before as `parent`. The 256th is refused: "an element would lie more than 256
  levels deep". So is moving a package that holds another into the 254th with
  `$V exec uml.package.move`. Save, close and reopen as above: the 255 packages are there.
- What Dolt leaves (SR-9): with the project closed, look into its own `.dolt`, the one beside the
  folder `project` and not the one inside it. Dolt leaves the folder `tmp` there when the project is
  on another disk than the system's temporary folder. Where it is missing, make it, with
  `mkdir -p "<project folder>/.dolt/tmp"`. Reopen, compare and close as above, twice: equal is PASS.
  Then put a file in, with `touch "<project folder>/.dolt/tmp/notes.txt"`, and click the project's
  row: it stays closed, and the card says "its .dolt is not as Dolt leaves it (.dolt/tmp/notes.txt)".
  Remove the file: the project opens again.

## Gotchas

- Save with a description (`{"description": "..."}`) fails in a run: the description is checked
  against API keys in the keychain, which the run's HOME has none of. Save with `{}`.
- After reopening, the undo history is empty and the revision starts again, so compare `result`
  only, never the whole answer.
- Home's recent list is below the fold in an 800-point-high window: scroll before `where`.
- `app.save` returns before the save is done; only `app.saved` tells the outcome.
