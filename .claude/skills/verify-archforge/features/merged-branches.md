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
- MB-5: a merge that is not finished is not opened, and is after the command its message gives.
- MB-6: a command on a card or in a dialog can be selected and copied.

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
  commands `dolt branch kept-…` and `dolt --branch=one reset --hard …`; `$V scroll` over the card
  shows the version of the bad merge and its end, "Do not merge them with each other again." Switch to
  `one`: `switch-ask` says the same, and the project stays on `main`.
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
- Copying (MB-6): `$V drag` from the start of a command to its end, then `$V key ctrl+c` (Cmd+C on
  macOS). On Linux `wl-paste` reads it with the run's own `XDG_RUNTIME_DIR=$TMPD/rt` and
  `WAYLAND_DISPLAY=wayland-1` (`TMPD` is in `run.env`), never with the person's.

## Gotchas

- Merge only while the project is closed: Archforge writes over a merge made while it is open.
- Undo is empty after a switch or a reopening, so take the clashing change back before either.
- A branch whose name has capitals or spaces has another name in Dolt. Use small letters here.
