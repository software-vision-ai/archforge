# Versions

You are about to rework part of a model and want a way back to it as it is now. Or you have reached
a point worth naming, such as what the team agreed on. A *version* is that point: the whole project
as it stood at one moment, with a line that says what it is, kept in the project's history.

This chapter explains what a version is, how to save one, how to
[look back at one](#look-back-at-a-version) and come back to your work, how to
[see what changed](#see-what-changed) between two of them, how to
[restore one](#restore-a-version), how to try something out on a [branch](#work-on-branches) of its
own, and how to [bring two branches together](#bring-branches-together-on-the-command-line).

## Current work and versions

Your **current work** is the project as it stands now: what you see and change in the window. A
**version** is a copy of the project that you saved. Going on with your current work does not change
a version you saved earlier.

| A version holds | A version does not hold |
|---|---|
| The model: its elements, their members and relationships | Your Chat conversations, which the project keeps on their own |
| The diagrams, with their layout and style | The steps you can undo |
| The skills | Open tabs, the selection, pan and zoom |
| | Your settings, such as theme and language |

One small example runs through this chapter. In the *Commerce platform* project from
[Getting started](02-getting-started.md) you add a class *Customer* and save, then give *Customer*
an attribute *email*:

| What you do | Your current work | Your versions | The status bar says |
|---|---|---|---|
| Add the class *Customer* | *Customer* | None yet | *Unsaved changes* |
| Save a version called *Added Customer* | *Customer* | *Added Customer* | *Saved* |
| Add the attribute *email* | *Customer* with *email* | *Added Customer*, which has no *email* | *Unsaved changes* |
| Press ⌘Z (Ctrl Z) | *Customer* | *Added Customer* | *Saved* |
| Press ⇧⌘Z (Ctrl Shift Z or Ctrl Y) | *Customer* with *email* | *Added Customer* | *Unsaved changes* |
| Save a version called *Added email* | *Customer* with *email* | *Added email*, *Added Customer* | *Saved* |

## Autosave, a saved version and undo

Three things look after your work, and each does a different job.

| | Autosave | A saved version | Undo and redo |
|---|---|---|---|
| What it is for | Not losing what you just did | A point you can name and come back to | Taking a step back, or forward again |
| When it happens | By itself, a moment after each change | When you save | When you press the keys, or choose **Edit ▸ Undo** or **Edit ▸ Redo** |
| Adds a row to **History** | No | Yes | No |
| After you close the project | Still there, unless you choose **Don't save** | Still there | The steps are gone |

**Autosave** is why *Customer* is kept without your saving it. Archforge writes each change to the
project a moment after you make it. If Archforge or your computer stops, the changes it had written
are there when you open the project again, and the status bar says *Unsaved changes*. A change made
just before the stop, and not yet written, is lost. If a write fails, the status bar says *Changes
could not be written to the project*, and Archforge tries again with your next change or save. If
you close the project then and choose **Save**, Archforge says why it could not write your changes
and asks whether to keep the project open or close it without writing them. It also stops writing when
[something else changed the project](#when-the-project-is-changed-while-it-is-open).

What autosave writes is not a version. When you close a project with unsaved changes, Archforge asks
what to do with them, and **Don't save** throws away what you changed since your last version. A
project with no version yet goes back to how it was created. Your conversations stay.

**Undo and redo** move your current work one step at a time. Saving doesn't end them. In the example,
you could press ⌘Z after saving *Added email* and take *email* back. The version *Added email* stays
as it was, still with *email*, and the status bar goes back to *Unsaved changes*, because your
current work now differs from your last version. Undo never removes a version and never adds one.

Undo remembers up to 500 steps, and only while the project stays open. A
[restore](#restore-a-version) and a [change of branch](#switch-branch) start it afresh.

## Save a version

Do this when you want to look over your changes and say what they are.

1. In the left rail, choose **Versions**. A number on its icon says how many things have changed.
   **Working changes** lists them in groups: model elements, then diagrams, then skills, which sit
   under **Skills** of their own. Click a change, or press Enter on it, to see how it differs from
   your last version; ↑ and ↓ move between them, across the groups, Page Up and Page Down by a page,
   and Home and End to the first and the last.
2. Choose **Save version…**, at the right of the **Working changes** heading. The **Save version**
   dialog opens and says how many model elements, diagrams and skills changed since your last
   version, such as *3 model elements, 1 diagram and 1 skill changed since 8 Nov 14:02.*
3. In **Description**, type what this version is, such as *Added email*. A description is one line
   of at most 200 characters, and it stays in the history, where anyone given a copy of the project
   can read it. Don't put anything secret in it.
4. Choose **Save version**, or press Enter. The button stays off until you have typed something
   other than spaces.

Archforge saves exactly the changes the dialog summed up. Then the dialog closes, and:

- your version is at the top of **History**, with its description, the date and time and, if you
  have entered your name in Settings, your name;
- **Working changes** says *No changes since the last version.*, and the number on the icon goes;
- the status bar says *Saved*.

Your current work stays open, and you carry on from where you were.

**To cancel**, choose **Cancel** or press Escape. No version is made, your changes stay in your
current work, and what you typed in **Description** is not kept. Once your save is running it can't
be cancelled: **Cancel** is off and Escape does nothing until it has finished.

**If the model changes while the dialog is open**, for example because Chat is working on it, the
dialog says *The model changed while this was open. The summary is up to date again.* The summary
then counts the new changes, so read it again before you save.

## Save at once

Press ⌘S (Ctrl S), or choose **File ▸ Save**, to make a version of your changes straight away, with no
review and no description. **Save** in the question Archforge asks when you close a project does the same.
**History** lists such a version by its date and time, with *No description*.

Use it for a quick safety point, and **Save version…** for a point you will want to find again. A
version an agent saved says *Saved by an agent*.

## Your first version

A new project has no versions. **Working changes** and **History** both say so, and **Save version…**
stays off until you have added something. The status bar says *Saved* all the same, because you have
changed nothing yet. Once you have added something, **Working changes** lists it all as added, since
there is nothing earlier to compare it with, and the dialog says what changed without a *since*.

In the example, adding *Customer* turns **Save version…** on, and *Added Customer* is your first
version.

⌘S waits for a first change too: on a new project you haven't touched, it makes no version, and
**History** still says there are none.

## When there is nothing to save

With no changes since your last version, **Working changes** says *No changes since the last
version.* and **Save version…** is off. ⌘S and **File ▸ Save** make no second version, and the status bar stays on *Saved*. Text you are still typing in a skill or a
description counts as a change: ⌘S keeps it and saves it.

Now and then the status bar says *Unsaved changes* while **Working changes** lists nothing, for
example after a newer Archforge has brought an older project up to date. There is nothing to review,
so **Save version…** stays off, and ⌘S saves it.

Point at **Save version…** while it is off to see why:

| It says | Why | What to do |
|---|---|---|
| *No changes since the last version.* | There is nothing to review | Nothing, or make a change first |
| *What you're typing isn't kept yet* | Text you are typing in a skill or a description isn't part of your work yet | In a skill, pause for a moment; in a description, press Enter or click elsewhere |
| *Loading* | Archforge is still working out what changed | Wait a moment |
| *Saving…* | A save is running | Wait for it to finish |
| *The changes couldn't be compared.* | Archforge couldn't work out what changed | ⌘S still saves, without a review |
| *Back to current work to save a version* | You are [viewing an earlier version](#view-an-earlier-version) | Choose **Back to current work** |

## When a save fails

A failed save leaves your current work as it was, so you can go on working. The dialog stays open
with the reason and what you typed, and **Save version** becomes **Retry**. The status bar says
*Not saved*, with the same reason. A save made with ⌘S has no dialog, so the status bar is where you
read it, and you press ⌘S again to retry.

| The message | What happened | What to do |
|---|---|---|
| *No version was made:* and a reason | The save failed, and **History** is as it was | Choose **Retry** |
| *A version was made, even though saving reported an error:* and a reason | Your version is in **History** | Choose **Cancel**. ⌘S then sets the status bar right without a second version |
| *Archforge can't tell whether a version was made:* and a reason, or *The save stopped without an answer…* | The save may or may not have finished | Choose **Retry**: it makes no second version. If **Retry** stays off, choose **Cancel** and look in **History** |
| *Archforge could not tell whether a version was made. Look at History before trying again.* | The answer was lost | Choose **Cancel**, since **History** can't be used behind the dialog, and look there. If your version isn't there, save again |
| *The project changed after you reviewed it, so nothing was saved.* | The model moved on after the review | Read the summary again, then save |
| *This description holds one of your saved API keys, so nothing was saved.* | The history would have kept your key | Change the description, then choose **Retry** |
| *This description could not be checked against your saved API keys, so nothing was saved.* | Archforge couldn't read your keys to compare them | Choose **Retry**. If it keeps failing, choose **Cancel** and press ⌘S, which saves with no description |

## Look back at a version

You can read what each version changed, show the project in the window as it was then, and come
back to your current work. Looking changes neither your current work nor your versions.

### History and a version's details

**History**, under **Working changes** in **Versions**, lists the project's versions, newest first.
A row gives the description and, below it, the date and time and, if you had entered your name, your
name. A version saved with ⌘S gives its date and *No description*. In a long history, **Show more**
at the end lists older versions, and **With a description** above the list leaves out the versions
that have none; **All** shows them again.

On a branch other than `main`, History lists the branch's own versions and, below them, those it
shares with `main`, the versions from before the two parted. A divider, *Shared with main up to
here*, sits above the first shared version once the list has reached it. It says only what the two
have in common, not which branch this one was made from. On `main` there is no divider.

Click a version, or press Enter on it, to open its details in the centre; ↑ and ↓ move between
versions, Page Up and Page Down by a page, and Home and End to the newest and the oldest listed.
In each list of the panel, a row that Tab reaches at the list's edge scrolls whole into view. The
details show:

- its description, when it was saved and, where that is recorded, by whom;
- **View this version**, which [shows it in the window](#view-an-earlier-version);
- under **Changed items**, what changed since the version before it, model elements first, then
  diagrams, then skills. While no button and not the Explorer has the keyboard (Esc lets it go),
  and no menu or dialog is open, the arrow keys scroll the list by an item, Page Up and Page Down
  by a page, and Home and End to either end. The first version says *First version: there is
  nothing earlier to compare it with.*;
- under **Previous version**, the version before it, which opens its details the same way.

Versions are compared one at a time, so when you click through History quickly, the changes of the
version you stop on appear once the comparison under way has ended. The top of the centre reads the
project's name and **History**: click the project's name to close the details.

In the example, History lists *Added email* above *Added Customer*. The details of *Added email*
show what it changed, with *Added Customer* as its previous version. *Added Customer* is the first
version.

<!-- picture: workspace-version-details light | The details of Added email: its date and author, View this version, Compare…, Restore this version… and Start a branch here…, three changed items, and Added Customer as the previous version -->

### View an earlier version

There are three ways to show a version in place of your current work:

- In its details, choose **View this version**.
- Click the version chip, in the bar at the top, left of search. It says *Current work*, with a dot
  while you have unsaved changes. Its list starts with **Current work**, after the branch you are
  on once the project has a second branch ([Switch branch](#switch-branch)), then the versions,
  newest first, by date and description; the latest reads *Same as current work* when nothing is unsaved.
  Click a version to view it, or type to narrow the list, move with ↑ and ↓ and press Enter; Escape
  closes the list. Scrolling to its end lists older versions. From your current work,
  ⇧⌘H (Ctrl Shift H) opens the list too; while a version shows, it takes you
  [back to current work](#back-to-current-work) instead.
- Press ⌥⌘← (Ctrl Alt ←). From your current work this goes to the latest version when you have unsaved
  changes, and otherwise to the one before it, the newest version that differs from what you see.

<!-- picture: workspace-version-list light | The version chip's list: Current work with unsaved changes, then the two versions by date and description, and New branch… at its foot -->

The version opens on the diagram you were looking at, if it has that diagram, and otherwise on its
first diagram. Over the centre a banner says *Viewing the version of*, its date, and *· Read only*,
and the status bar says the same. The chip is tinted and shows the date between ‹ and ›, with
**Back to current work** beside it. In a narrow window the chip is one icon, and pointing at it says
which version shows.

To step from one version to the next, press ⌥⌘← (Ctrl Alt ←) for an older one and ⌥⌘→
(Ctrl Alt →) for a newer one, or click ‹ and › on the chip. A step stays on the diagram you are looking at when the next
version has it. At the oldest version ‹ is greyed out and says *No older version*; at the latest, ›
says *No newer version*, since your current work is not a step away: use
[Back to current work](#back-to-current-work). Click the date on the chip to open its list.

In the example, with nothing unsaved, ⌥⌘← shows *Added Customer*: the class *Customer* without
*email*. ⌥⌘→ then shows *Added email*, the same as your current work, and a second ⌥⌘→ goes no
further.

<!-- picture: workspace-version-viewing dark | Viewing Added Customer: the banner over the centre, the tinted chip with its date, and Customer without email -->

### While a version shows

A version you view is read only. You look at it as it was saved, and Archforge turns off everything
that would change it. A control that is off says why when you point at it, usually *Read only while
viewing a version*.

| You can | Off until you go back |
|---|---|
| Open its diagrams and skills, select, pan and zoom | Every tool but Select and Pan, the **Model** menu, deleting, renaming, dragging and typing into the model |
| Read Properties, Appearance and Skills, marked *Read only* | Undo and redo |
| Use History, a version's details and the steps to other versions | Saving: ⌘S does nothing, **File ▸ Save** is off, and **Save version…** says *Back to current work to save a version* |
| Read your Chat conversations | Asking Chat: its message field says *Back to current work to chat*. Undoing a turn's changes from Chat is off too |

An agent you connected through the command-line tool can still read what shows. Anything it asks
that would change the model or save is refused, with a message telling it to go back to current work
first.

### Back to current work

Choose **Back to current work** in the banner or on the chip, choose **Current work** at the top of
the chip's list, or press ⇧⌘H (Ctrl Shift H). Escape doesn't take you back, so a stray key can't lose
your place.

Your current work comes back as you left it: your unsaved changes, the open tabs, the selection, pan
and zoom, and the steps you can undo. Archforge also takes you back to your current work first when
you show another project's tab or Home, close the project or quit; closing and quitting then ask
about unsaved changes as usual.

**Your unsaved work is kept.** Looking at versions doesn't change it: it waits, set aside, until you
come back. Before a version shows, Archforge makes sure nothing is left half done:

| When | What happens |
|---|---|
| A name or note is open for typing, or you are drawing or dragging something | The version doesn't show, and Archforge says *Finish or cancel your edit first.* If the open field is out of sight or covered, Archforge moves the diagram to show it, or opens **Models** or **Properties**, whichever holds it; while you drag something, only once you let go. Finish or cancel the edit: the message goes, and you can try again. The message also goes when you put the field out of sight, for example when you scroll the diagram or fold **Properties**. The edit stays open, and the next step it stops shows the field and the message again |
| You were typing a description in Properties | It is written to the model first. If the model refuses it, the version doesn't show and the reason is said |
| Chat is changing the model | Archforge asks *Chat is still changing the model. Stop it and go on?* **Stop and go on** ends its reply, keeping what it has written so far, and shows the version; **Keep working** leaves everything as it was |
| A restore or another change of the whole project is under way | The version doesn't show, and Archforge says *Wait for the change under way to finish.* |

Stepping from one version to another leaves no current work on screen, so Chat is not asked about.

### When a version can't be shown

| What you see | What happened | What to do |
|---|---|---|
| In History, **This version can't be shown**, with the reason behind **Why?** | Archforge can't read or build this version | Nothing. The steps pass it and say so, such as *8 Nov 14:02 can't be shown. Skipped to 7 Nov 09:30.* |
| In History, **Made with a newer Archforge.** | A later Archforge saved this version | Nothing. The steps pass it the same way |
| In History, **This version couldn't be read.**, with **Retry** | Reading it failed, and may work another time | Choose **Retry** to ask for it again. The message goes when you ask for any version, go back to current work, restore, or change branch or project |
| After a step, the reason in the centre | The step failed, and the version you were on stays | Step again, which reads again |
| *The versions couldn't be read.* or *The next versions couldn't be read.*, with **Retry**, in History or the chip's list | The list itself couldn't be read | Choose **Retry** |

If a version can't be shown when you leave your current work for it, your current work stays as it
was and the status bar gives the reason.

**Compare…** in a version's details opens the [Compare page](#choose-what-to-compare).
**Restore this version…** and **Start a branch here…** there, and the restore and branch buttons
beside **Back to current work** in the banner, are described under
[Restore a version](#restore-a-version) and [Make a branch](#make-a-branch).

## See what changed

Before you save, or when you look back, you will want to know what changed. Archforge shows it in
three places, and all three name each change the same way:

<!-- picture: workspace-versions light | Versions: two changes under Working changes, a model element and a box on a diagram, and two versions in History; the chip says Current work with a dot -->

| Where | Before | After |
|---|---|---|
| **Working changes**, in **Versions** | Your last version | Your current work |
| **Changed items**, in a version's details | The version before it | That version |
| The **Compare** page | Your choice | Your choice |

*Before* is where you start from and *After* is where you arrive. Each change is named by what
happened on the way from one to the other: **Added**, **Changed** or **Removed**.

### The changes list

Each row is one thing that differs: its name, where it is in the model, such as the package and
class that hold it, and a letter for what happened, **A** for Added, **C** for Changed and **R** for
Removed. An object reads as it does in Models, such as *don : Person*. Something without a name says
*Unnamed*. Under **Working changes** and on the Compare page the rows come in groups, **Model
elements**, then **Diagrams**, then **Skills**, each with how many it holds. In a version's details
they come in the same order under **Changed items**, with one count for them all, such as *3 changed
items*. A diagram that changed, or a box or line on one, is listed under **Diagrams**.

A relationship changed to another kind is one row, marked **C**, that says both kinds, such as
*Dependency Sales → Shared became Package import «import»*, rather than one relationship removed and
another added. The same holds when it was replaced by an existing relationship of the new kind
that took over its line or its comments. Its line, kept where it was, is one changed line under
**Diagrams**.

A link that was added, removed or connected to another object is one row too, and reads as it does in
Models, such as *don —father/son— jim*. Open a changed link from **Working changes** to see which of
its ends changed.

An actor moved to another package is one row, the actor's, marked **C**, with its new place. The same holds
for a component moved to another package, for a use case moved to another owner, a package or a classifier, and for one whose subjects changed. A class or a
package that moved is not listed itself: the package it left and the one it went to are, each marked **C**.

An association without a name reads by both its ends, such as *Member → Lend a book* for an actor and a use
case. When one end moved to another element, the row is the end's, marked **C**, and its place names both ends as
they are now.

An include reads by its two use cases too, the one that includes first, such as *Reserve a book → Check
availability*. When either end moved, the row is the include's, marked **C**, with both use cases as they are now.

An object diagram that shows the type of other values than before is one row under **Diagrams**,
marked **C**, that names the value, such as *Family: type of don.age shown*. Several values read as
their number, such as *Family: types of 3 values shown*. The model itself did not change.

Under **Working changes** the list keeps up as you work, and once it holds more than 12 changes, the
field **Filter changes…** above it narrows it to the rows whose name holds what you type. Click a
row there, or press Enter on it, to open it in the centre beside your last version, as the next
sections show. The rows in a version's details and on the Compare page are for reading only.

In the example, after saving *Added Customer* you add *email*. **Working changes** lists *email*
under **Model elements**, with *Customer* at the end of where it is, and **A**. *Customer* itself
isn't listed, because a member that comes is counted once, on its own row. As *email* is the
project's first use of the type *String*, the type *String* and the package *Types* that holds it
come with it, and are listed as added too.

### Choose what to compare

The **Compare** page sets any two versions of the branch you are on, or one version and your
current work or another branch's latest version, side by side. To open it:

- in a version's details, choose **Compare…**;
- or choose **Versions ▸ Compare…**, which takes the version whose details are open, or else the
  newest version.

The page starts with that version as **Before** and your current work as **After**. The top of the
centre reads the project's name and **Compare**: click the project's name to close the page.

Along the top are the two selects, **Before** and **After**, with a button between them and
*Before → After* at the end. Click a select to see what it can hold: under **This branch**,
**Current work** first, saying *Unsaved changes* or *No unsaved changes*, then the versions, newest
first, by date and description. Scrolling to the end of the list reads older versions; if they
can't be read, it says *The next versions couldn't be read.*, with **Retry**. Under **Another
branch** come the project's other branches that have a version, each with *Latest version* beside
it; when **Branches** lists only the first 200, so does this list, and it says so. ↑ and ↓ move
through the list, passing over its headings, Enter or Space chooses, and Escape or Tab closes it.

- **Current work** is always your own work, even while you are
  [viewing an earlier version](#view-an-earlier-version).
- Two versions are compared as each was saved: what you do afterwards doesn't change them.
- Another branch stands for its latest version, and the select says *Latest on* and its name, so
  you can see how two branches differ while they can't be merged. To compare its earlier versions,
  switch to it first.

**Which way round.** Put the older state on the left, as Before, to read the changes the way they
happened. The button between the selects, **Swap Before and After** when you point at it, turns the
pair round. Swapping changes only how the differences are named, never your work or your versions.

In the example, with *Added Customer* as Before and your current work as After, the page lists
*email* as Added. Swap the two and *email* is Removed, since going from your current work back to
*Added Customer* takes it away.

**What the page says.** Under the selects, the page counts the differences, such as *1 difference*,
says how they divide, such as *1 model element*, and lists them in their groups. With current work
on one side, it keeps up as you work. While no button and not the Explorer has the keyboard (Escape
lets it go), and no menu or dialog is open, the arrow keys scroll the list by a difference, Page Up
and Page Down by a page, and Home and End to either end.

| The page says | What it means | What to do |
|---|---|---|
| *These two versions are the same.*, *This version is the same as your current work.* or *Both sides are your current work.* | There is nothing to list | *Choose another pair above.* |
| Bars, with **Stop** under them | The comparison is under way. When it runs again after a change, **Stop** is above the earlier list | Wait, or choose **Stop** |
| *The comparison was stopped.*, with **Retry** | You chose **Stop**, and nothing is compared again until you choose **Retry** | Choose **Retry**, or another pair |
| *The changes couldn't be compared.*, with **Retry** | The comparison failed. Point at the message to read why | Choose **Retry** |
| *This version can't be shown*, and the reason | A version can't be read here, such as one made with a newer Archforge, or the branch chosen was deleted or renamed since the list was read | Choose another pair |
| *Too large to compare* | A version, or the comparison, is larger than Archforge can compare. Nothing is listed | Choose another pair |

### An element side by side

Click a model element under **Working changes**. The top of the centre reads the project's name and
**Working changes**, and on the right *Compared with the version of* and its date, or, before your
first version, *There is no version to compare with yet.* Click the project's name to close it.

Under the element's name, with **Added**, **Changed** or **Removed** beside it and where it is
below, a summary counts what differs, such as *1 value changed* or *2 members changed*, and says
the first three values in words. *Each difference is marked on the cards below.* An element that
came or went says *This element was added* or *This element was removed* instead.

Two cards follow, **Before** headed *Last version* or *Version of* and its date, and **After**
headed *Current work*. Each gives the element's kind, name and values, then its attributes or
columns, operations, literals, other members, relationships and owner under headings. A long list
scrolls with the cards.

- Something that differs has a tint, with − on the Before card and + on the After card.
- A side the element isn't on says *Nothing here yet* on Before or *Removed* on After.
- A relationship is listed on the cards of both elements it joins, by its role at the far end or
  its own name, else its kind, and what it joins to, such as `lines → OrderLine [1..*]` or
  `Generalization → Shape`. *Not available on this side* means nothing is set there.
- An include reads from either use case: `Include → Check availability` on the card of the one that
  includes, and `Included by → Reserve a book` on the card of the one that is included.
- A relationship that goes by the two elements it joins, such as an include or a generalization, is
  marked on both cards when it joins others than before, and the summary says *What it shows changed
  from Reserve a book → Check availability to Reserve a book → Find a copy.*
- A UML package import goes by its visibility: a public one is a *Package import* and a private
  one a *Package access*, on its own card, named by its packages such as *Sales → Shared*, and on
  the cards of both packages, such as `Package access → Shared`. A package merge is a *Package
  merge*, named and listed the same way, such as `Package merge → Shared`.
- An element with no name goes by what it joins or says, such as *Customer → Order*. Renaming
  *Customer* isn't marked as a change to it.

Under the cards, **Related change** names the other model elements connected to this one that also
differ: what it or its members refer to, what refers to them, and its owner. Point at one to read,
for example, *Order was changed in this comparison.*, and choose **Go to** and its name to open it
the same way. Tab and Shift+Tab move through the links and the cards follow. While a link has the
keyboard, or no button and not the Explorer has it (Esc lets it go), and no menu or dialog is open,
Page Up and Page Down scroll the cards by a page, and Home and End go to their top and their end;
with nothing holding the keyboard, the arrow keys scroll them by a row as well.

In the example, save *Added email*, then rename *email* to *contact*. The summary says
*1 value changed* and *The name changed from email to contact.*, the Before card shows *email*
marked −, and the After card *contact* marked +.

<!-- picture: workspace-change-element light | contact open from Working changes: 1 value changed, the name changed from email to contact, and the Before and After cards with email marked − and contact marked + -->

### A diagram side by side

Click a diagram, or a box or line of one, under **Working changes**. Two cards, **Model** and
**Layout**, say what changed ([what each means](#a-model-change-or-a-layout-change)). Under them,
**Before** and **After** draw the diagram as it was on each side, at one zoom, so a box that stayed
is in the same place on both.

- A box that differs has an outline, and a line that differs is drawn over in colour. Each says
  *Added*, *Changed* or *Removed*.
- When the element a marked box or line draws also differs, that word opens the element's change,
  as **Go to** does under an element's cards.
- A side the diagram isn't on says *Nothing here yet* or *Removed*.

The two sides move together. Drag or scroll either to pan both, pinch or scroll with ⌘ (Ctrl) held
to zoom both, or click a side, or Tab to it, and use the arrow keys, **+** and **−**, and **0** to
fit both again. Pointing at a side reminds you of these keys. Clicking the diagram in the list again
fits it too.

### A model change or a layout change

A diagram shows part of the model: the boxes and lines draw elements and their relationships. So a
diagram can change in two ways, and the two cards keep them apart.

- **Model** is about the elements its boxes and lines draw: a class renamed, an attribute added, a
  relationship removed. It counts them, such as *1 element changed*, and names them. The model is
  shared, so such a change reaches every diagram that draws the element.
- **Layout** is about this diagram alone: a box placed, moved, taken off or changed, such as resized,
  and a line drawn, bent, relabelled or taken off. It counts them, such as *1 box moved*, and names
  them. Taking a box off a diagram is a layout change: the element stays in the model.

When only one changed, the other card says so: *The model didn't change* and *Only the layout
changed.*, or *The layout didn't change* and *Only the model changed.* *The diagram's own details
changed* means something such as its name, or the order its boxes are drawn in. An empty diagram
that came or went says *This diagram was added* or *This diagram was removed*.

In the example, drag the box *Customer* to a new place on its UML structure diagram. **Working
changes** lists it under **Diagrams**. The **Layout** card says *1 box moved* and *Customer*, the
**Model** card *The model didn't change* and *Only the layout changed.*, and only the Before and
After places of *Customer* differ.

<!-- picture: workspace-change-diagram light | The box Customer moved: the Model card says the model didn't change, the Layout card 1 box moved, and Before and After draw Customer, marked Changed, in its two places -->

## Restore a version

Viewing an earlier version only looks. To go on working from it, restore it: its content becomes
your current work again, as a new version on top of the history.

1. Open the version: click it in **History**, or [view it](#view-an-earlier-version).
2. Choose **Restore this version…** in its details, or the restore button beside **Back to current
   work** in the banner while it shows.
3. The question **Restore this version?** names the version and says what will happen. Choose
   **Restore**. **Cancel** or Escape leaves everything as it was. Enter does nothing here.

<!-- picture: workspace-restore-ask light | Restore this version? for Added Customer: the new version it makes, the unsaved changes saved first as Before restoring, and Cancel and Restore -->

Archforge first takes you back to current work, if you were viewing, and makes sure nothing is left
half done, as for [viewing a version](#back-to-current-work); while Chat is changing the model, it
asks *Chat is still changing the model. Stop it and go on?* first. Then:

- If you have unsaved changes, they are saved first as a version of their own, called *Before
  restoring* and the date and time, such as *Before restoring 8 Nov 15:42*. The question says so
  beforehand: *You can reach them again from History.*
- The model, its diagrams and its skills are made as they were in that version, and saved as a new
  version called *Restored the version of* and its date.

### What a restore keeps

*Nothing is rewound or removed, and later versions stay in History.* A restore only ever adds.

| A restore changes | A restore keeps |
|---|---|
| Your current work: the model, the diagrams and the skills, as the version had them | Every version, the later ones too, and you can restore any of them in turn |
| | Your Chat conversations, which stay as they are |
| | Your other branches, since a restore works on the branch you are on |

*Undo starts fresh after a Restore.* You can't undo a restore step by step: to go back, restore the
version from before it, such as *Before restoring* or the version that was on top.

**Restore this version…** isn't offered for the latest version while nothing is unsaved, since that
is what you have now, nor for a version that can't be read.

In the example, restore *Added Customer*. History then lists *Restored the version of* and its date
above *Added email* and *Added Customer*, and your current work is *Customer* without *email*. To
have *email* back, restore *Added email*.

### When a restore doesn't finish

The question comes back headed *The restore did not finish*, with the reason, **Retry** where trying
again could help, and **Close**. If another question is open at that moment, it waits until that
one is answered.

| The message | What happened | What to do |
|---|---|---|
| *This version is the same as your current work.* | There was nothing to restore, and no version was made. Unsaved work may have been kept as a version first, and then the message says so | Nothing |
| *The restore could not go ahead because the project changed or was busy, so nothing was restored.* | Something else changed the project first | Choose **Retry** |
| *Your unsaved work could not be kept, so nothing was restored.* | Your unsaved work couldn't be written or saved first | Choose **Retry**, or save your work yourself first |
| *Archforge could not tell whether your unsaved work was kept as a version, so nothing was restored.* | The answer was lost | Choose **Close** and look in **History** before trying again |
| *The version could not be restored:* and a reason | Nothing was restored. The message adds whether your unsaved work was kept as a version and whether it is written with your next change | Choose **Retry**, or **Close**. When the reason is that *the project was changed outside Archforge*, choose **Close**, and [keep your work or go on with the changed project](#when-the-project-is-changed-while-it-is-open) |
| *Archforge could not tell whether an earlier restore finished. Close the project and open it again before restoring.* | An earlier restore's outcome is unknown | Choose **Close**, then close the project and open it again |
| *Archforge stopped saving, because the project was changed outside it.* | Something else changed the project, so nothing was restored over it | Choose **Close**, and [keep your work or go on with the changed project](#when-the-project-is-changed-while-it-is-open) |

When Archforge can't tell whether the restore itself finished, the status bar says *Archforge could
not tell whether the last change finished. Nothing more was written. Close the project and reopen
it.* Do that, then look in **History**.

While a restore that didn't finish waits to tell you why, **Restore this version…** in your other
open projects is off and says *A restore in* the project's name *did not finish.*: go to that
project first.

## Work on branches

A *branch* is a separate line of work in the same project. *A branch keeps its own versions,
unsaved work and conversations.* Use one to try out an idea without touching the work you share,
and switch back whenever you like. Every project starts with one branch, `main`.

*Branches can't be merged yet* in Archforge: work on one branch doesn't reach another by itself. To
see how two branches differ, [compare](#choose-what-to-compare) with the other branch's latest
version. If you know your way around a command line, Dolt can
[merge them](#bring-branches-together-on-the-command-line).

### The Branches section

**Branches**, at the top of **Versions**, lists the project's branches by name, each with when its
latest version was saved. It stays folded while the project has only `main`. The branch you are on
says *Current*, and a dot marks a branch with unsaved changes to the model; conversations don't
count. ↑ and ↓ move between branches, Page Up and Page Down by a page, and Home and End to the
first and the last. A branch's **More** menu holds **Switch**, **Rename…** and
**Delete…**. A project with more than 200 branches lists the first 200, and says so. If the list
can't be read, it says *The branches couldn't be read.*, with **Retry**.

Once there is a second branch, the version chip in the bar at the top names the branch you are on
before *Current work*, and the status bar says *On* and its name before whether your work is saved.
In a narrower window the chip shortens the name first, then leaves out *Current work*, then shows
only its icon, with the whole label when you point at it.

[History](#history-and-a-versions-details) on a branch lists its own versions, then those it shares
with `main`.

<!-- picture: workspace-branches light | On the branch Contact details: Branches lists main and Contact details, Current, with its unsaved dot; History shows the divider Shared with main up to here; the chip names the branch -->

### Make a branch

**New branch…** makes a branch from your current work. Open it with the **+** in the **Branches**
header, there even while the section is folded, with **Versions ▸ New branch…**, or with **New
branch…** at the foot of the version chip's list (↓ past the last row reaches it). The new branch
starts with everything you have now, unsaved changes included, and the branch you are on keeps them
too. Only what Archforge could not write there, as
[something else changed the project](#when-the-project-is-changed-while-it-is-open), is on the new
branch alone.

**Start a branch here…** makes a branch from an earlier version instead. It is in a version's
details, and it is the branch button beside **Back to current work** in the banner while a version
shows. Your unsaved changes stay on the branch you are on. If you were viewing the version, viewing
ends on the new branch. It isn't offered for a version that can't be read.

In either dialog:

1. In **Name**, type the branch's name: at most 60 characters, on one line, not starting or ending
   with a space. A name another branch has, even with different capitals, is refused with *That
   name is already in use.*
2. Choose **Create**, or press Enter. It stays off until the name can be used.

Archforge makes the branch and switches to it. The dialog stays up while it works. **Cancel** or
Escape closes it without making anything.

A new branch starts with no conversations: Chat says *No conversations on this branch yet.*
*Conversations stay on the branch where they started*, and each branch lists only its own
([Conversations](07-agents.md#conversations)). Undo starts fresh on the new branch.

In the example, with *Added email* saved, make a branch called *Contact details* and rename *email*
to *contact* there. Switch back to `main`, and *Customer* still has *email*.

### Switch branch

Click another branch in **Branches**, press Enter on it, or choose **Switch** from its **More**
menu. From the version chip, choose the branch at the top of its list, or press ⇧⌘B (Ctrl Shift B),
or choose **Versions ▸ Switch branch…**, to list the branches there; type to narrow them, and click
one or press Enter on it.

With nothing unsaved, Archforge switches at once. With unsaved changes, it asks **Switch to** and
the branch's name, and says *{branch} has unsaved changes. They stay on {branch} and are there when
you come back. You won't be able to undo earlier steps.*, with the name of the branch you are on:

- **Save version and switch** saves them as a version first, as ⌘S does, then switches;
- **Switch** leaves them unsaved on this branch, waiting for you to come back;
- **Cancel**, or Escape, stays where you are. Enter does nothing here.

If you are viewing a version, Archforge takes you back to current work first. It makes sure nothing
is left half done, and asks about Chat, as for [viewing a version](#back-to-current-work).

While Archforge reads the other branch, **Properties**, **Appearance** and **Skills** can only be read.

After a switch:

- you see the other branch's current work, with its own unsaved changes, versions and conversations;
- undo starts fresh, so you can't undo steps made on the branch you left;
- closing the project or quitting asks only about the branch you are on. Other branches keep their
  unsaved work for the next time you switch to them.

The project opens again on the branch you left it on. If that branch is gone, or can't be opened,
it opens on `main`, and the status bar says *The branch* and its name *is no longer in this project*,
or why it *could not be opened*.
When that is more than fits there, a card above the status bar shows all of it: scroll it to read on,
and close it with its **×**.

### Rename or delete a branch

**Rename…** in a branch's **More** menu opens **Rename branch**, with the name filled in. The name is
checked as for a new branch, and **Rename** stays off while it is unchanged. *The conversations and
versions on this branch are not affected.* You can rename the branch you are on, and you stay on it.
`main` keeps its name.

**Delete…** opens **Delete** and the branch's name. Under *Goes with the branch:* it counts the
versions only on this branch and its conversations, and says whether it holds unsaved changes.
**Delete branch** waits for that count, or for word that it couldn't be read. The branch leaves the
project's list, and its contents may remain in the project folder's storage. *There is no Undo for
deleting a branch.* `main` and the branch you are on can't be deleted.

### When a branch change doesn't work

| The message | What happened | What to do |
|---|---|---|
| *Couldn't make the branch:* and a reason, under the name | No branch was made, and you stay where you were | Change the name, or try again |
| *The project changed before the branch was made, so none was made.* | Something else changed the project first | Choose **Create** again |
| *Archforge could not tell whether the branch was made. Look at Branches before trying again.* | The answer was lost | Choose **Cancel**, then look in **Branches** before trying again |
| *The last new branch is not cleaned up yet. Opening the project again does that.* | A branch that wasn't finished is still in the project's storage, and removing it failed again just now | Choose **Create** again. If the message stays, choose **Cancel**, then close the project and open it again |
| **Couldn't switch to** and the branch's name, with the reason and *You are still on* your branch | The switch didn't happen. The message says whether your work is unchanged, or saved | Choose **Close**, then try again |
| **Switching is refused**, with *Your work could not be kept, so the switch was not made.* | Your work couldn't be written to the project, so it stayed on screen | Choose **Close**, and switch again once the status bar no longer says your changes could not be written |
| **Couldn't switch to** and the branch's name, with *Archforge stopped saving, because the project was changed outside it.* | Something else changed the project, and your work isn't written over that, so it stayed on screen | Choose **Close**, and [keep your work or go on with the changed project](#when-the-project-is-changed-while-it-is-open) |
| *Couldn't rename the branch:* and a reason | The name stays | Try again |
| *Another program is using this branch. Close that program, then try again.* | A program other than Archforge is connected to the project's database on that branch, so the branch keeps its name, or isn't deleted | Close that program, or move it off the branch, then try again |
| *Archforge could not tell whether the branch was renamed to* a name | The answer was lost | Rename it to that name again to find out |
| **Couldn't delete** and the branch's name, with *The branch stays:* and a reason | Nothing was deleted | Try again |
| *Archforge could not tell whether the branch was deleted. Delete it again to find out.* | The answer was lost | Delete it again |

A new branch that was made but couldn't be switched to stays in **Branches**: switch to it later.

## Bring branches together on the command line

An Archforge project is a Dolt database, so Dolt's own `dolt merge` can bring one branch into
another. When it goes through, the branch has the work of both, and the other branch stays as it is.

**Save and close the project in Archforge before you merge.** Dolt asks for it: `dolt merge` stops
with an error while the project is open. If the project is changed in another way while it is open,
Archforge [writes nothing over that](#when-the-project-is-changed-while-it-is-open).

1. In Archforge, save a version on both branches. Then close the project.
2. In a terminal, go to the project's database folder. It is the folder `project` in the project's
   `.archforge` folder:

   ```sh
   cd './Commerce platform.archforge/project'
   ```

   The quotation marks keep spaces, and signs such as `$`, as they are, and `./` lets the name begin
   with a `-`. If the name has an apostrophe, type `'\''` in its place. In the Windows Command Prompt,
   use double quotation marks: `cd "Commerce platform.archforge\project"`. It can still replace a part
   between two `%`, as in `%NAME%`. For such a name, open the folder `project` in the File Explorer and
   type `cmd` in the address bar.
3. List the branches with `dolt branch`. A name with capitals, spaces or other signs, such as
   *Contact details*, shows there in another form, which starts with `af-text-`. If you can't tell
   which is which, rename the branch in Archforge first, to small letters, digits, `-` and `_`.
4. Merge one branch into the one that is to have both. This brings `contact-details` into `main`:

   ```sh
   dolt --branch=main merge -m "Merged contact-details" contact-details
   ```

   `--branch=` names the branch to change. Don't go to it with `dolt checkout`, which can move
   [unsaved work](#what-happens-to-unsaved-work) to another branch. If Dolt asks who you are, give it
   your name and email address with the two commands it shows, then merge again.
5. Open the project again, and switch to the branch if it opens on another. Archforge looks at the
   merges in a branch before it opens it.

What two branches added to the same list, such as two classes in one package, is there from both.
Some lists mean something only as a whole: the parameters of an operation, the values of an ER enum
type, or the columns of a key. The two branches may not change such a list in different ways. If both
add the same value to an ER enum type at the same place in its list, that merges. If both add the same
parameter to an operation, it doesn't, because Dolt takes it for two. If both associate the same actor with the same
use case, both associations are there. If one branch associates two use cases and the other gives them a subject in
common, that merges too, though UML rules it out: remove the subject from one of them, or the association. If each makes one
use case include the other, one in each direction, both includes are there, and the two use cases include each other: have an
agent remove one of the includes. If both make the same include, it is there twice. Where they changed such a list, or
anything else, in different ways, or where one removed what the other uses, Dolt says that there are
conflicts or constraint violations and stops. Give the merge up, and both branches are as they were:

```sh
dolt --branch=main merge --abort
```

Then take the change back on one of them, save, and merge again. A merge you neither finish nor give
up keeps the branch from opening:

> a merge in it is not finished. Finish it, or give it up with this command in the project's database
> folder:
>
> ```
> dolt --branch=main merge --abort
> ```

**Merging a branch back takes conversations away.** The Chat conversations in the version the branch
started from are gone from the target after the merge. **New branch…** starts from the newest version, or
from the last one before
[a change from outside](#when-the-project-is-changed-while-it-is-open), and **Start a branch here…** from
the version you chose. Conversations that began later stay. If one that goes went on after that version,
Dolt can report a conflict, and then the merge has to be given up.

### What happens to unsaved work

Every branch keeps unsaved work of its own, also while the project is closed. The commands shown here
name the branch they change. The unsaved work of every other branch stays as it is, whichever branch
the command line is on. On the branch they name, they do this:

| The command | Unsaved work on `main` |
|---|---|
| `dolt --branch=main merge` | Stays, and stays unsaved. If there are unsaved changes to the model, Dolt refuses every merge that changes the model, and it can refuse others too: *local changes would be stomped by merge*. Nothing is merged then |
| `dolt --branch=main merge --abort` | What was there when the merge began stays. What came in after that **is deleted**, conversations too |
| `dolt --branch=main commit -A` | Becomes a version. Don't save that way: [save in Archforge](#what-archforge-doesnt-support) |
| `dolt branch later main` | Stays on `main`. The new branch doesn't have it |
| `dolt --branch=main reset --hard` | **Is deleted**. Only in a project that was never saved does the model stay. With a version behind it, as Archforge's messages have it, every version after that one goes too. [Keep it first](#keep-what-came-after-the-merge) |

**When Dolt says *Please commit your changes before you merge*, nothing has changed.** Open the
project, and switch to the branch you merge into if it opens on another. Save a version there, never
with `dolt commit`. Then close the project and merge again.

**If there is nothing to save there, a conversation is in the way.** That happens when Archforge ended
while an answer was being written. Opening that branch and closing the project is enough. Then merge
again.

A merge brings in only what is saved on the other branch. `dolt branch -D later` deletes that branch
with its unsaved work.

**Don't use `dolt checkout` in a project.** It can take the unsaved work of the branch the command line
is on along to the branch you go to. There a `reset --hard` deletes it, and the branch it came from no
longer has it.

### When the project is changed while it is open

Another program can change the project's database while you have the project open: by a merge, a
version made by hand, or a changed row. Each time before Archforge writes or saves, and before it sends
a question in Chat, it looks whether the model is still as it left it. If not, it writes nothing over
the change. Your work stays on screen, and the status bar says:

> Archforge stopped saving, because the project was changed outside it. New branch… keeps your work.
> To go on with the changed project, close it and open it again.

Your changes are not written from then on. **Save**, **Restore this version…** and **Don't save** are
refused with the same words, and so is **Switch** while you have unsaved changes. Only a branch that already
holds exactly your work lets you go there, such as the one you made with **New branch…**. An undo that could
not be written is not kept on the branch you leave: if Archforge had written the edit before it stopped
saving, the edit is still there. **Start a branch here…** still makes the branch, but while you have unsaved
changes you stay where you are, unless the version you start it from is exactly your work. With nothing to
save, **Save** doesn't look for a change. Once the status bar says that the project was changed, **Save**
looks each time. If the change is taken back, Archforge goes on by itself with your next change or save.

Chat doesn't send a question then. A new one stays in its field, and one you send again stays in its place in
the conversation. Chat says *Not sent, because the project was changed outside Archforge. Copy your question
before you close the project.*

A merge that somebody began and has not finished counts as a change too. An answer in Chat that was
already being written goes on, but it is kept in a version only once that merge is finished. **If the
merge is given up instead, what came into the conversation since it began is lost.**

**To keep your work,** choose **New branch…** and give it a name. The new branch starts with your work
as it is on screen, and Archforge goes there. *It starts from your work here in Archforge.* The branch
you leave stays as it was changed outside Archforge.

**To go on with the changed project,** close it, choose **Close without writing**, and open it again.
Everything that Archforge had not written yet is lost, also a question still in its field. Archforge
offers **Close without writing** only when something in the model is unsaved or could not be written.
Otherwise the project closes without asking.

**To have both,** merge the two branches. Here the change is on `main`, and your work goes to a new
branch `my-work`:

1. Choose **New branch…**, call it `my-work`, and save a version there.
2. Switch to `main`. It shows what was changed there. If the status bar says *Unsaved changes*, save a
   version there too. If the branch doesn't open, because a merge in it is not finished, close the
   project and finish that merge, or give it up with the command of the message. Then open it again.
3. Close the project, and merge in the project's database folder, as
   [above](#bring-branches-together-on-the-command-line):

   ```sh
   dolt --branch=main merge -m "Merged my-work" my-work
   ```

4. Open the project again, and switch to `main` if it opens on `my-work`. `main` has both.

Where the change and your work changed the same thing in different ways, Dolt reports a conflict, as
for any merge. The same happens with an element that was in no version yet, if it was changed on both
sides. An edit that you undid only after Archforge had stopped saving can come back: if Archforge had
written it before that and no version had it yet, the version you saved on `main` in step 2 has it. Change
it back there once more.

The save of a version can also meet a version somebody makes by hand in the same moment. Archforge then
doesn't say that your work is saved, but the same words as above. The version stays in **History**, with
the other change in it, and the steps above bring both together.

### What Archforge doesn't support

Use a normal `dolt merge`, as above. **A squash merge is not supported for Archforge projects**
(`dolt merge --squash`), and neither is anything else that drops or rewrites the history:

- `dolt cherry-pick`, `dolt rebase` and `dolt revert`
- changing a version that is saved already, with `dolt commit --amend`
- `dolt_squash_history()`

Archforge does not notice them. A later merge can then lose an element without a word, or the
project no longer opens.

**A table of your own must not have a name Archforge uses.** The branch stays closed then, also when you
have committed the table: *the table er_sequence does not have the shape Archforge writes*. Close the
project and give the table another name on that branch. Its rows and your unsaved work stay:

```sh
dolt --branch=main sql -q "rename table er_sequence to my_table"
```

**Unsaved work is saved only in Archforge: no `dolt commit` and no `dolt stash` beside it.** The one
exception is a project that doesn't open, where this manual says to do so. A version made with
`dolt commit` can lack what keeps a later merge from removing
[something the work refers to](#when-something-is-gone-that-the-work-refers-to).

### When a merge is not taken

Two people who merge each other's branches back and forth can get a merge that Dolt makes without
a word though something in it is lost. Archforge works such a merge out again and compares. If the
result isn't the same, it doesn't open the branch, changes nothing, and says why and how to take
the merge back. For example:

> two branches in it were merged after they had merged each other before, and both had changed Order
> and Customer. The merge may have lost something. To take it back, run these commands in the
> project's database folder, in this order. Run them one at a time, and stop when one reports an
> error.
>
> ```
> dolt branch kept-63c0vvdv 63c0vvdvbpk34qq7bu80s7u74t8d5468
> dolt --branch=main reset --hard g21cja8iapo85h4g84era8njvjuudaon
> ```
>
> That takes the branch back to before the merge b8qpl2d03f7t5mdjva9uhoqfbm6nk1s4.
>
> Then go on with one of these branches and make there again what only the others have. Do not merge
> them with each other again.

The first command makes a branch of the version that was merged in, so that nothing of it is lost.
There is one for each such version that needs it. The last command takes the branch back to where
it was before the merge, which the message names.

1. Select the message with the mouse and copy it: once the branch opens, the message is gone. A triple
   click selects a whole command. Don't type the commands by hand: `reset --hard` without its version
   takes nothing back, and still deletes the unsaved work on that branch.
2. Close the project, if it is open on another branch.
3. If the message says that something since then goes with it, be it versions, conversations or unsaved
   work, and you want it, keep it [first](#keep-what-came-after-the-merge).
4. In the project's database folder, run the commands of your message in their order, one at a time.
   Stop when one reports an error. If Dolt reports that a `kept-` name exists already, open the
   project again and follow the new message. If the project opens on another branch, switch to this
   one again to see it.
5. Open the project. Go on with **one** of the branches the message names: compare it with the
   others, and make there again what only they have. The branches starting with `kept-` are like any
   other: rename or delete them in Archforge when you no longer need them.
6. Don't merge the old branches with each other again. Make new branches from the one you went on
   with. They merge as usual.

If the other person's branch has the same merge, it doesn't open either. Follow the message it shows
in the same way.

### Keep what came after the merge

Taking a merge back takes everything with it that came after it on that branch: *2 versions and
unsaved work since then go with it.* Unsaved work is everything not committed yet, a conversation
included. The message then names the versions, the newest first: *What goes with it:* and up to 20 of
them. To keep all that, do this before the commands of the message, with your branch in place of
`main`:

1. If the message says *unsaved work*, make a version of it:

   ```sh
   dolt --branch=main commit -A -m "Kept"
   ```

   **Stop when Dolt reports an error,** for example because it has no user name yet: going on would
   lose the unsaved work. Set the name, and run the command again. Only *no changes added to commit*
   means that there is nothing to keep.
2. Make a branch of it all. If there is a branch `later` already, take another name, here and in the
   steps after this one:

   ```sh
   dolt branch later main
   ```

   **Stop when Dolt reports an error:** without the new branch, going on would lose it all. Otherwise run
   the commands of the message now.
3. Archforge can't open the branch `later`, because the bad merge is in it. Look at each version the
   message names, by its own name in both places:

   ```sh
   dolt diff 7qnd8pf4ckhqnl7b7s2p0r8e9jr7vmbe~1 7qnd8pf4ckhqnl7b7s2p0r8e9jr7vmbe
   ```

   Where the message only counts the last of them, as in *and 3 older ones*, find their names below the
   others in this list, which has every version that `later` has and your branch no longer has:

   ```sh
   dolt log main..later
   ```

   The message doesn't name conversations. In this list they are the versions by *Archforge chat*. They
   have a number and not the conversation's title, as in *Chat 1: started*. Look at them in the same way.

   Look at the work that was unsaved like this:

   ```sh
   dolt diff later~1 later
   ```

4. Make again what you want of it, on the branch you go on with. You can read conversations there, but
   not bring them back.
5. Delete `later` only when everything you want from the list is made again, with `dolt branch -D later`.
   **An empty comparison is never a reason to delete it.**

Don't use `dolt reset --soft` instead. It keeps the content of the bad merge and drops its history, so
Archforge can no longer tell that something is missing.

### When something is gone that the work refers to

After a merge a branch can stay closed with a message like this:

> a sequence refers to something that is gone. A merge has removed it. Go back to before the last
> merge. The manual says how.

It comes after a merge beside work that was saved with `dolt commit`. In rare cases it also comes after
a merge beside unsaved work, where branches had been merged back and forth before.

Nothing is lost yet, but the message doesn't say whether there is unsaved work, and going back deletes
it. So keep everything first, whatever you think is there. Close the project, if it is open on another
branch. Then do this with your branch in place of `main`:

1. Make a version of everything that isn't committed, conversations included:

   ```sh
   dolt --branch=main commit -A -m "Kept"
   ```

   **Go on only when Dolt shows the new version, or says *no changes added to commit*.** After any other
   answer, for example because Dolt has no user name yet, step 4 would delete the unsaved work. Put
   right what it says, and run the command again.
2. Make a branch of it all. If there is a branch `later` already, take another name, here and in the
   steps after this one:

   ```sh
   dolt branch later main
   ```

   **Stop when Dolt reports an error:** without the new branch, step 4 would delete everything.
3. Look up the last merge. The first version after *Merge:* is the one before it:

   ```sh
   dolt --branch=main log --merges -n 1
   ```

4. Go back to that version:

   ```sh
   dolt --branch=main reset --hard g21cja8iapo85h4g84era8njvjuudaon
   ```

5. Open the project. If it opens on another branch, such as `main`, switch to yours: only then do you
   see whether the message is gone. If it isn't, close the project and do steps 3 and 4 again, for the
   merge before.

   If your own last version is missing there, the merge had only moved your branch forward, and step 4
   went back to the other person's version. Yours is in the list of step 6. Do step 7 before step 6 then,
   with the name of that version in place of the other branch. Don't merge `later` itself, because the
   merge you took back is in it.
6. Everything your branch had is on the branch `later`, and `dolt log main..later` lists the versions
   that are only there. Make again what is missing now, as steps 3 to 5 of
   [Keep what came after the merge](#keep-what-came-after-the-merge) say, and save a version in
   Archforge.
7. Close the project and merge again. Dolt now says what stands in the way. Your own last version can
   go through without a word.

### When a branch's merges can't be checked

| The message | What happened | What to do |
|---|---|---|
| *its history was cut, so its merges cannot be checked. Make a full copy with `dolt clone`.* | The database was copied without its whole history, as `dolt clone --depth` does | Copy it again without `--depth`. The new copy has what was saved, and nothing unsaved |
| *its merges could not be checked:* and a reason | Something in the project's database couldn't be read. This says nothing about the merges | Open the project again. If it stays, the reason says what is wrong |

Back to the [contents](README.md).
