# A project changed outside Archforge

While a project is open, something else can change its database: a merge over the project's own server,
a version by hand, a changed row. Archforge writes nothing over that. It says so, the work stays on
screen, **New branch…** keeps it, and a merge of the two branches has both. Manual:
`docs/manual/09-versions.md`, "When the project is changed while it is open".

## Sub-features

- CO-1: after a merge from outside the next edit and save write nothing, and the status bar and the
  agent's save say why.
- CO-2: closing the project then offers **Close without writing** and **Keep open**, not Save.
- CO-3: **New branch…** says that the branch left stays as it was changed, and goes to a branch with the
  work on screen. A merge of the two has both. If that branch is not reached, unsaved work stays as well
  protected as before, and with nothing unsaved every branch and closing are open as before. A new branch
  that fails, or that Archforge stopped making, goes only while it is still its start with nothing in it.
  Otherwise it stays in **Branches**, and the refusal says so and why.
- CO-4: the same for a row changed by hand. Once that is taken back, saving goes on by itself.
- CO-5: **Close without writing** and opening again shows what is stored, the change among it, and not
  the last edit.
- CO-6: a merge that is begun and not finished counts as well. The branch opens again once it is given up.
- CO-7: while saving is stopped, a switch with unsaved work is refused with the same words, without the
  question that says the work stays there. Only a branch that holds exactly this work is gone to, as the
  one of CO-3. **Start a branch here…** makes the branch and stays here with those words, unless its
  version is exactly this work. A new question in Chat stays in its field, one sent again in its bubble,
  with "Not sent, because the project was changed outside Archforge." Quitting asks as closing does, also
  after an undo back to the last save.

## How to get to it (user POV)

- Leave the project open, and change its database with `dolt sql` in its folder `project`. `dolt merge`
  itself refuses to run while the project is open.
- Edit or save in Archforge, or ask something in Chat: nothing looks before that. A save with nothing to
  save does not look either, unless the status bar says already that the project was changed.

## Driving it with verify-archforge

Preconditions: a run with a new project, no other. The package `P` in it holds the class Order, saved.
`D` runs Dolt with settings of its own, as in [merged-branches.md](merged-branches.md). Make the branch
`other` (`workspace.header.version`, `workspace.header.version.new-branch`, `branch-ask.name`,
`branch-ask.create`), add the class Theirs there, save, and switch back to `main`.

- A merge from outside (CO-1): with the project open, `D --branch=main merge other` says "can not
  currently be used when there is a local server running". `D sql -q "CALL DOLT_MERGE('other')"` goes
  through. Add the class Mine with `$V exec uml.class.add '{"package":"<P>","name":"Mine"}'`, wait a
  second: `document.inspect` shows `"unsaved": true` and a `save_error` that starts "Archforge stopped
  saving, because the project was changed outside it." `$V app app.save '{}'` still answers with a `ticket`
  and `"saving": true`. `app.saved` with that ticket fails: "the save failed:" and the same words.
  `$V shot` shows both lines in the status bar. `D sql -q "SELECT name FROM uml_class"` still has Theirs,
  and not Mine.
- Closing (CO-2): click `workspace.header.project.0.close`. `ui.inspect` lists `close-ask.keep` and
  `close-ask.close-anyway` and no `close-ask.save`, and `$V shot` shows both lines whole, under a heading
  that has two rows for a long name. Click `close-ask.keep`.
- Leaving the branch (CO-7): choose `other` in `workspace.header.version`. `$V shot` shows "Couldn't switch
  to other" with the same words, and `document.inspect` still shows `"branch": "main"` and Mine in
  `uml.class.list`. Close the dialog.
- New branch (CO-3): open **New branch…** as above. `$V shot` shows "main stays as it was changed outside
  Archforge." Create `mine`: `document.inspect` shows `"branch": "mine"`, `"save_error": null`, and
  `uml.class.list` has Order and Mine. Save. Switch to `main`: it has Order and Theirs. Close,
  `D --branch=main merge -m "Merged mine" mine`, open from Home: `main` has the three classes.
- A row by hand (CO-4): `D sql -q "UPDATE uml_class SET is_abstract = 1 WHERE name = 'Order'"`, add the
  class More, wait a second: the same `save_error`. Set the row back to 0 and save: `"saved": true`,
  `"save_error": null`, and `uml_class` has More.
- A new branch not reached (CO-3): with nothing unsaved, change that row again, and
  `D sql -q "CALL DOLT_BRANCH('taken')"`. Create a **New branch…** `taken`: "That name is already in use.",
  and the same `save_error`. Without that error the window knew the name already and did not ask, so take
  another one. After `branch-ask.cancel`, choosing `other` goes there and asks nothing. Set the row back, and
  switch back to `main`.
- A new branch that Archforge stopped making (CO-3): close the project. `D sql -q "CALL DOLT_BRANCH('half')"`,
  and write the file `.creating-branch` in the project's folder with the four lines
  `archforge branch creation 1`, `branch half`, `source main` and `start <hash>`, the hash from
  `D sql -q "SELECT HASHOF('main')"`. Open from Home: `half` is not in **Branches**, and the file is gone.
  Close, make both again, and `D --branch=half sql -q "CREATE TABLE theirs (id INT PRIMARY KEY)"`. Open: the
  file is gone, and `half` is in **Branches** with that table. Delete it there.
- Going on with the changed project (CO-5): change that row again, add the class Lost, wait a second,
  and close with `close-ask.close-anyway`, then `close-ask.confirm`. Open from Home: Lost is not there,
  Order is abstract, and `"unsaved": true`, as the change by hand is in no version. Save.
- Not finished (CO-6): switch to `mine`, add a class, save, and switch to `main`.
  `D sql -q "CALL DOLT_MERGE('--no-ff', '--no-commit', 'mine')"`, then add the class Kept: the same
  `save_error`. Make the branch `kept` and save. Switch to `main`: the dialog says "a merge in it is not
  finished", and the project stays on `kept`. Close, run the command of the message with `D`, merge
  `kept` into `main`, and open: `main` has Kept.

## Gotchas

- Dolt refuses a merge that changes the model beside unsaved work. Save before each merge from outside.
- `D sql` works on `main` here, so be on `main` in the window when it changes something.
- By hand change only a cell that no other table says something of, as `is_abstract`. A name is in
  Archforge's own tables too, and those would no longer fit it.
- The moment between a look and its write cannot be met by hand, nor what somebody does on a new branch
  while it is made. The tests in `apps/archforge/tests/saved_model/outside.rs` act there.
