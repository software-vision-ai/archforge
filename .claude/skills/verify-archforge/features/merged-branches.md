# Branches merged on the command line

A person can bring two branches of a closed project together with `dolt merge`. Archforge works out
again each merge whose two branches come from several common versions, before it opens the branch. A
merge that may have lost something is not opened: the message says why and gives the commands that take
it back. Manual: `docs/manual/09-versions.md`, "Bring branches together on the command line".

## Sub-features

- MB-1: a branch with a bad merge is not opened or switched to. The project opens on `main` and says
  why, and the whole message can be read.
- MB-2: with the bad merge on `main` the project does not open, and Home says why.
- MB-3: after the commands of the message the branch opens as it was before the merge, and so does the
  kept branch. For another branch with the same merge the message names the kept branch that is there.
- MB-4: work goes on: a new branch merges with the one gone on with, and both have their work.
- MB-5: a merge that is not finished is not opened, and is after the command its message gives. On a
  branch that comes from a bad merge too, Compare names that command and no reset.
- MB-6: a command on a card or in a dialog can be selected and copied, a triple click takes the command
  alone, and the wheel over a card scrolls its words alone.
- MB-7: beside unsaved work Dolt refuses a merge that changes the model. It takes one that leaves the
  model alone while the branch has no version of its own since the two parted, and refuses it after one.
  The project then opens with the work.
- MB-8: a branch whose work refers to something a merge removed is not opened and says so. After the
  manual's way back it opens, and everything it had, unsaved work and questions too, is on the kept
  branch.
- MB-9: a question whose answer was not finished when Archforge was killed can stop a merge, also with
  nothing to save. Opening and closing the project lets it through, and the conversation is still there.

## How to get to it (user POV)

- Close the project, merge in a terminal in its folder `project`, and open the project from Home.
- The version chip or Ctrl+Shift+B (Cmd+Shift+B on macOS) switches branches.

## Driving it with verify-archforge

Preconditions: a run with a new project, no other. The package `P` in it holds the classes `O` (Order)
and `C` (Customer), saved. Dolt's command line runs with settings of its own, never the person's:

```sh
DB="$R/home/Documents/Archforge/<Name>.archforge/project"
D() { (cd "$DB" && DOLT_ROOT_PATH=<a scratch folder> DOLT_DISABLE_EVENT_FLUSH=true dolt "$@"); }
D config --global --add metrics.disabled true
D config --global --add user.name Me ; D config --global --add user.email me@example.invalid
```

- Two branches that clash: on the new branch `one` (`workspace.header.version`, then
  `workspace.header.version.new-branch`, `branch-ask.name`, `branch-ask.create`) remove Order with
  `$V exec element.remove '{"ids":["<O>"]}'`, save, `$V app engine.undo '{}'`, save. Switch to `main`,
  make the branch `other`, make Order abstract with `$V exec uml.class.set
  '{"class":"<O>","abstract":true}'`, save, undo, save. Close the project. `D log one --oneline -n 2` and
  `D log other --oneline -n 2` give the two versions of each, the clashing one second.
- They cross: `D --branch=one merge -m x <the clashing version of other>` and
  `D --branch=other merge -m x <the clashing version of one>`. Open the project on `one`, set `abstract`
  to false again, add the class Invoice, save and close.
- The bad merge: `D --branch=one merge -m "Merged other" other`. Dolt reports no conflict.
- Refused branch (MB-1): open the project from Home. `document.inspect` shows `"branch": "main"`, and
  `$V app ui.inspect '{}'` lists `workspace.notice`. `$V shot` shows "both had changed Order" and the
  commands `dolt branch kept-…` and `dolt --branch=one reset --hard …`, to run "one at a time"; `$V
  scroll` over the card shows the version of the bad merge and its end, "Do not merge them with each
  other again." With a version on top, by `D --branch=one commit --allow-empty -m x`, it also says "1
  version since then goes with it", and names that version after "What goes with it:". Switch to `one`:
  `switch-ask` says the same, and the project stays on `main`.
- Refused project (MB-2): close it, `D --branch=main merge one`, which only moves forward, and click
  the project on Home: `"open": false`, and `home.notice` says it with `--branch=main`.
- The way back (MB-3): run the message's commands with `D` as they stand. The project opens, and
  `$V exec uml.class.list '{"package":"<P>"}'` lists Order, Customer and Invoice. Switch to `one`: its
  message has no `dolt branch` command and says on which branch the version already is. Close, run its
  command, open: `one` has the three classes, and the kept branch has Customer alone.
- Going on (MB-4): on `one` remove Order and save. Make the branch `next`, add a class, save. On `one`
  rename Customer, save, close. `D --branch=one merge -m "Merged next" next`, open: `uml.class.list`
  shows the new class and the new name.
- Not finished (MB-5): close, `D branch open-merge one~1`,
  `D --branch=open-merge merge --no-commit -m x next`, open, and switch to `open-merge`: refused with
  "a merge in it is not finished", with `dolt --branch=open-merge merge --abort`. Close, run it, open:
  it switches.
- Not finished on top of a bad merge (MB-5): close and make both at once. The version of the bad merge
  is the one the message of MB-1 names. `D branch open-bad <the bad merge>`, `D branch aside open-bad~1`,
  `D --branch=aside commit --allow-empty -m x`, `D --branch=open-bad merge --no-commit -m x aside`. Open
  the project on `main`, go to Versions (`workspace.explorers.source-control`), click a version under
  History, then `workspace.version-details.compare`. Click `workspace.version-compare.after` and choose
  `open-bad` under "Another branch". The page lists nothing. `$V move` takes X and Y, not a name: with the
  middle of the rect `ui.inspect` gives for `workspace.version-compare.failed` it shows the reason, for
  `$V shot`: "a merge in it is not finished", with
  `dolt --branch=open-bad merge --abort` and no `reset`. Close, run that command, open and compare the
  same two: the reason now says "both had changed Order" and has `dolt --branch=open-bad reset --hard …`.
  Rename `open-bad` under Branches while the page shows this: without another click After says "Latest
  on" and the new name, and the reason comes back with the new name in its command.
- Copying (MB-6): `$V drag` from the start of a command to its end, then `$V key ctrl+c` (Cmd+C on
  macOS). In the switch dialog of MB-5 a triple click copies the command and not the words after it. On
  Linux `wl-paste` reads it with the run's own `XDG_RUNTIME_DIR=$TMPD/rt` and
  `WAYLAND_DISPLAY=wayland-1` (`TMPD` is in `run.env`), never with the person's.
- Beside unsaved work (MB-7): make the branch `theirs` from `main`, remove Customer there and save. On
  `main` add an attribute of the type Customer to Order, switch to `theirs` with `switch-ask.switch`,
  which leaves the attribute unsaved, and close. `D --branch=main merge -m x theirs` says "local changes
  would be stomped by merge". Make a version without a change on a new branch, `D branch nothing main`
  and `D --branch=nothing commit --allow-empty -m x`: `D --branch=main merge --no-ff -m x nothing` goes
  through. Open and switch to `main`: the attribute has its type, and `"unsaved": true`. Switch back to
  `theirs` before closing, as closing on `main` would ask to save it or not.
- The same after a version of its own (MB-7): close, `D branch own main`, `D branch later main`,
  `D --branch=later commit --allow-empty -m x`. Open, switch to `own`, leaving the work on `main` as it
  is, add an attribute to Order and save, and add another. Switch to `theirs`, which leaves that one
  unsaved, and close: closing on `own` would ask to save it or not. `D --branch=own merge --no-ff -m x
  later` says "local changes would be stomped by merge", though `later` leaves the model alone, and
  `D --branch=own log --oneline -n 1` still gives the version saved in the app. Open and switch to `own`:
  it has both attributes, and `"unsaved": true`. Save and close: the same merge goes through.
- Something gone (MB-8), only by hand: make another version on `nothing` and merge it into `main` as
  above. Then do what the manual forbids, `D --branch=main commit -A -m x`, before the project is opened
  again: `D --branch=main merge -m x theirs` goes through now. Open and switch to `main`: `switch-ask`
  says "a property refers to something that is gone" and "The manual says how." Follow the manual's
  steps in "When something is gone that the work refers to" with `D`. Then `main` opens with the
  attribute, and once it is saved in the app the same merge ends in a constraint violation.
- A question left (MB-9), only with a signed-in agent: on `main` ask in Chat and kill Archforge while the
  answer is written. A merge of a branch made before the conversation says "local changes would be
  stomped by merge" with a table `chat`. Open and close the project: the same merge goes through, and
  Chat has the conversation.

## Gotchas

- Merge only while the project is closed: `dolt merge` refuses to run beside an open one. A merge that
  gets in another way is [changed-outside.md](changed-outside.md).
- Undo is empty after a switch or a reopening, so take the clashing change back before either.
- A branch whose name has capitals or spaces has another name in Dolt. Use small letters here.
