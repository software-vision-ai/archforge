# Release checklist: what the gate cannot drive

`cargo xtask ci` runs every journey of the application end to end, but inside a test harness: it
never touches the operating system. Before a release, follow this list once in the running app on
macOS, in the light appearance and again in the dark one (the moon or sun at the top right switches
them). Each item takes a few minutes, says what to do and what you should see, and names what it
covers that the gate cannot.

[Releasing](releasing.md) says how a release is cut; this list is its fourth step.

Start from a clean build of the release commit:

```sh
cargo run -p archforge
```

## 1. The window and its icon

**Do:** start Archforge.

**Expect:** the window opens on Home; the Dock shows the Archforge icon (the beaver on a blue tile)
for the running app.

**Covers:** the real window, its title strip and the icon the operating system shows.

## 2. A new project opens without moving the mouse

**Do:** on Home choose **Create project**, type a name, choose **Create project**, then take your
hand off the mouse and keyboard.

**Expect:** within a second the dialog closes, the project's tab appears and its workspace is ready
(the Models explorer, the empty centre, Properties), with the pointer still.

**Covers:** the real window waking up on its own when work finishes, with nothing moving the
pointer.

## 3. Choosing a project's location

**Do:** in the New project dialog choose **Change…**, then **Cancel** in the picker; choose
**Change…** again and pick another folder; create the project. Then go to Home, open New project
again, choose **Change…**, move the picker aside and choose **Cancel** in the New project dialog. On
Home choose **Browse files** on the **Open a project** card; then pick a folder in the first picker,
and in the picker that follows, a `.archforge` folder.

**Expect:** the picker says **Choose project location** above its folders. After the cancel, the name and the
folder are as they were. After the pick, the field shows the chosen folder by its last two names,
and Finder shows the project there as a folder named `<name>.archforge`. Cancelling New project gives
Home back at once while its picker stays on screen. **Browse files** opens no second picker yet: the
first one comes to the front. The folder picked in it changes nothing (no project is made and none
opens), and as it closes the Open project picker opens on its own, without another click; the
project picked there opens.

**Covers:** the system folder picker and its title, a project made in a folder outside the default
one, and a picker asked for while one let go of is still on screen.

## 4. Pinning a folder and opening a project

**Do:** on Home choose **Pin a folder**; with its picker open, move the picker aside, click in the
Archforge window, then drag a file from Finder over the window and hold it there for a few seconds
before letting go of it back in Finder; then pick a folder in the picker. Choose **+ Open project…**
at the top (or press ⌘O), pick a `.archforge` folder and open it; then try ⌘O with a folder that is
not a project. Last, choose **Window ▸ Minimise** (⌘M), then **File ▸ Open project…** in the
menu bar; cancel the picker.

**Expect:** the first picker is a panel of its own beside the window and says **Pin a folder** above
its folders. While it is open the window keeps answering (Home's ways to open a project wait, shown
off), the picker stays where you moved it, and the file held over the window changes nothing:
Archforge keeps running. The folder picked appears under Pinned folders. The project opens in a tab
of its own. The folder that is not a project is refused: Home says in red **The project could not be
opened:** and why, and nothing else changes. With the window minimised, the picker still shows at
once, without the window coming back.

**Covers:** the system pickers for pinning and opening, shown beside a window that keeps running or
is minimised, and the refusal of a folder that is not a project.

## 5. The menu bar

**Do:** with a project open, look through the **Archforge** and **File** menus and point at
**Archforge ▸ Services**. With another application's window showing, choose **Archforge ▸ Hide Others**, then
**Archforge ▸ Show All**; type into a name field and, with the field still active, press ⌥⌘H, then choose
**Show All** again. Choose
**File ▸ Generate…**, take your hand off the mouse and keyboard, and watch; close the dialog; choose
**Archforge ▸ About Archforge…** and keep still again; with About open, look at **File** again. Close
About, type into a name field and, with the field still active, press ⌘Z and then ⇧⌘Z, and choose
**Edit ▸ Undo**. Open a class diagram (make one with **+** in **Diagrams** if the project has none),
place two classes on it and draw a line from one to the other. Click the canvas so the field lets go,
make a change, press ⌘Z and then ⇧⌘Z, then press ⌘A and look at **Edit**. With the field active again,
press ⌘A, ⌘C, ⌘X and ⌘V, then choose **Edit ▸ Select All**, **Edit ▸ Copy**, **Edit ▸ Cut** and
**Edit ▸ Paste** in turn. Select a few words in a skill's preview, look at **Edit** and press ⌘C; paste
them into a name field. Select a few other words in the preview, choose **Edit ▸ Copy** and paste them
into the name field. With the class diagram showing, look through **Model**, choose
**Model ▸ Interface** and click the canvas; open an ER diagram and look through **Model** again; go to
Home and look once more. Open a project with a version and a change since; look through **Versions**,
choose **Versions ▸ Save version…** and cancel; choose **Older version**, then press ⇧⌘H. Look through
**View**, choose **View ▸ Zoom in**, then **Whole diagram**, then **Skills**; type in a skill's text and press ⌘K;
click the canvas and press ⌘K. Look through **Window** and choose **Window ▸ Minimise**; bring the window back
by choosing its own row in **Window**, press ⌘M and bring it back from the Dock. Choose **Window ▸ Zoom**, then
**Window ▸ Zoom** once more. Open **Help** and type `Zoom` into its search field; point at a result, then
press Esc.
With **Generate…** open, look at **Window** and the **Archforge** menu again, then close the dialog. With the project showing, press ⌘W;
open it again and press ⌘S, so nothing is unsaved. Select an element in **Models**, press F2, type a new name
and, still typing, press ⌘W; choose **Cancel**, then press ⌘S. Rename it the same way and, still typing,
choose **File ▸ Close project**; choose **Cancel** again. Rename it once more and, still typing, choose
**File ▸ Open project…** and pick another project; then click the first one's tab. Go to Home, look at
**File** and press ⌘W.

**Expect:** the application menu offers **About Archforge…**, **Settings…** (⌘,), **Services**, **Hide Archforge** (⌘H),
**Hide Others** (⌥⌘H), **Show All** and **Quit Archforge** (⌘Q) in that order, with a divider after About Archforge…,
after Settings…, after Services and after Show All. Services opens the system's own list of services, whose rows
depend on what is installed and what is selected. Hide Others and ⌥⌘H each hide every other application's windows
and leave Archforge's showing; the name field's text does not change. Show All brings the others back. With the dialog
up, Services, Hide Archforge and Hide Others are enabled as before; Show All is the system's to grey out, for
instance while nothing is hidden. File offers
**New project…**, **Open project…** (⌘O), **Close project** (⌘W), **Save** (⌘S) and **Generate…** (⇧⌘G), with a divider after
Close project and after Save and none at the end, each enabled while it can act: Save, Close project and Generate… need an open project, and Save is disabled while a
save runs. Each dialog opens within a second of choosing it, with the pointer still. While any dialog
is up, every File item is disabled. Edit offers **Undo** (⌘Z) and **Redo** (⇧⌘Z). While a field has the
keyboard, both are enabled and act on the field's own text, never the model; on the canvas they take the
change back and bring it again, and are disabled when there is no step to take. Edit also offers **Cut**
(⌘X), **Copy** (⌘C), **Paste** (⌘V) and **Select All** (⌘A). On the canvas Cut, Copy and Paste are
disabled, and Select All selects every box and line the diagram draws. On the field all four are enabled, and
the keys and the items alike select, copy, cut and paste its text. With words selected in the preview,
Copy is enabled and Cut and Paste are not, and the words paste into the field, those copied with ⌘C and
those copied with **Edit ▸ Copy** alike. On Windows and Linux, where the menu bar sits in the window,
the words stay selected while you open **Edit** with the pointer, and **Edit ▸ Copy** chosen there
copies them. Model on a class
diagram lists Class to Package, Object, Link, the kinds of the Relationship tool, then **Note** and **Link note**,
and Interface places an interface where you click. On an ER diagram it lists **Entity**, **Relationship**, **Note** and **Link note**, and on a UML use case diagram **Actor**, **Use case**, **Existing system**, **New class**, **New component**, **Association**, **Include**, **Note** and **Link note**. On Home it lists Note and Link note, disabled. Versions lists **Save version…** (⇧⌘S), **History…**
(⇧⌘H), **Compare…**, **New branch…**, **Switch branch…** (⇧⌘B), **Older version** (⌥⌘←), **Newer version** (⌥⌘→) and **Back to
current work** (⇧⌘H). While an earlier version shows, History… is disabled and Back to current work enabled,
and ⇧⌘H goes back; otherwise ⇧⌘H opens the list. With a project open that has at least two versions, press ⌥⌘← and see the next older version show, press it again and see the one before it, then press ⌥⌘→ and see the newer one again; from current work ⌥⌘→ does nothing and moves nothing on the canvas. ⇧⌘S opens Save version and never saves. View lists
**Find…** (⌘K), **Zoom in**, **Zoom out**, **Whole diagram**, **Minimap**, **Diagrams**, **Models**, **Versions**, **Chat**, **Appearance**, **Properties** and **Skills**, the
last eight each with a tick while its minimap, explorer or panel shows; the
zoom grows about the canvas's centre, the whole diagram comes into view and the Skills panel opens, its row then ticked. Choosing
**Skills** again folds the panel away and the tick goes. In the
skill's text ⌘K makes a link and opens no search; on the canvas it opens the search. **Window** follows
**Versions** and offers **Minimise** (⌘M) and then **Zoom** first. Below them macOS adds its own rows in the
system's words, among them a row for Archforge's window and **Bring All to Front**; which others it adds depends
on the macOS release. Minimise and ⌘M
each put the window in the Dock, and the window's row brings it back; Zoom grows it to fill the screen beside the Dock, and the second Zoom
brings back its earlier size and place. Minimise and Zoom stay enabled while a dialog is up. **Help** ends the
bar after **Window** and holds the system's search field and no rows of Archforge's own; typing `Zoom` lists
**Zoom in** and **Window ▸ Zoom** among the results, and pointing at one shows the row in its menu. ⌘W closes the project
shown as **File ▸ Close project** does. With a name still being typed, both first finish the name, which
then shows in **Models**, and ask about it as an unsaved change; **Cancel** keeps the project open.
**File ▸ Open project…** chosen while typing finishes the name before the picker shows: back on the first
project's tab the new name shows in **Models**, no longer open for typing. On Home
**Close project** is disabled and ⌘W does nothing, the window staying open.

**Covers:** the native macOS menu bar, which the harness has no part of, the real window waking
when an item in it is chosen, and a real pointer on the in-window bar over a real preview's selection.

## 6. About Archforge and its support links

**Do:** in About Archforge choose **Ko-fi**; then look at **GitHub Sponsors**; with a table selected
in Models behind the dialog, press the arrow keys and Delete; then press Escape.

**Expect:** Ko-fi opens https://ko-fi.com/dejanwho in your browser and Archforge stays as it was.
GitHub Sponsors says **Not set up yet** until its profile is published, and opens nothing. The keys
change nothing behind the dialog; Escape closes it, and the table is still selected.

**Covers:** opening links in the system browser, and the real keyboard behind a dialog.

## 7. Quitting with unsaved changes

**Do:** make a change in a project without saving, then quit with ⌘Q; choose **Cancel**; quit again
and choose **Save**. Open the project again; select an element in **Models**, press F2, type a new name
and, still typing, choose **Archforge ▸ Quit Archforge**; choose **Cancel**. Rename it again and, still
typing, click the window's close button; choose **Cancel**. Last, with every change saved, choose
**Pin a folder** on Home and, with its picker still open, quit with ⌘Q.

**Expect:** Archforge asks **Save the changes to `<name>`?** with Save, Cancel and Don't save. Cancel
keeps Archforge open with the change. Save saves, then Archforge quits; opening the project again
shows the change. A name still being typed when quitting, by the menu or the close button, is finished
first, then shows in **Models**, and Archforge asks about it as an unsaved change; **Cancel** keeps
Archforge open with the new name. Quitting with the folder picker open quits at once, and the picker
goes with the window; started again, Home pins no new folder.

**Covers:** the operating system's quit request and closing the real window.

## 8. Agent access

**Do:** quit, then start Archforge with a control port, open a project, and ask it what is open:

```sh
cargo run -p archforge -- --control 47000
cargo run -p archforge-cli -- app document.inspect --port 47000
```

**Expect:** the command prints the open project's name and what is selected, and **File ▸
Generate…** says **Agent access is on**. Started without `--control`, Generate… says **Agent access
is off** and the command finds no Archforge.

**Covers:** the loopback port and the token file the operating system keeps for agent access.

## 9. The macOS disk image

This item uses the package from the draft release, not the build above. One appearance is enough.

**Do:** on a Mac that has never run Archforge (or in a new user account), download
`archforge-<version>-macos-universal.dmg` from the draft release with a browser. Open it, drag
Archforge to **Applications**, and open Archforge from **Applications**.

**Expect, when the release's notes say the macOS package is signed:** macOS asks only whether you
want to open an app downloaded from the internet, and says Apple checked it for malicious software.
Choose **Open**, and Archforge starts on Home. macOS never says it cannot check Archforge, and
**System Settings** → **Privacy & Security** offers no **Open Anyway**.

**Expect, when they say the packages are not signed:** macOS says it cannot check Archforge for
malicious software and doesn't open it. **System Settings** → **Privacy & Security** names Archforge
and offers **Open Anyway**. Choose it and confirm, and Archforge starts on Home; after that it opens
without asking. The steps are the ones the README gives.

**Covers:** Gatekeeper's check of the disk image, which only a downloaded package shows.

## Keeping this list current

A change that adds or changes behaviour the gate cannot drive (a native menu item, a system dialog,
a link opened outside the app, a new agent-access step) updates this list in the same change. The
list names only what Archforge does today.
