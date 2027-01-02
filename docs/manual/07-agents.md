# Working with an agent

An AI agent can work in the project you have open while you watch. It reads the model and the
skills that apply, and it changes the model with the same commands you use, so every change it
makes shows in the window at once and ⌘Z (Ctrl Z) takes it back.

There are two ways to work with one:

- **Chat**, inside Archforge: ask Claude or Codex in the Chat panel. Set it up once in
  [Setting up AI agents for Chat](#setting-up-ai-agents-for-chat), then see [Chat](#chat).
- **Your own agent**, outside Archforge: the coding assistant or tool you already use, connected
  through Archforge's command-line tool. See [Connecting an agent](#connecting-an-agent).

Both work on macOS and Linux. On Windows they are not available yet; everything else in Archforge
works as usual.

## What does what

- **Archforge** holds the model, draws it, checks every change, keeps the history and saves. It
  never generates code or text itself.
- **The agent** does the writing: an answer about the model, SQL DDL, documentation, a change to the
  model you asked for. It runs either in Archforge's Chat panel or outside Archforge, talking to
  Archforge through `archforge-cli`, an [MCP](https://modelcontextprotocol.io) server.
- **The agent's provider** runs the AI model behind it: Anthropic for Claude, OpenAI for Codex.
  What the agent reads is sent there; see
  [What is sent to the provider](#what-is-sent-to-the-provider).

## Setting up AI agents for Chat

Chat talks to an agent program installed on your computer: Claude through the program `claude`,
or Codex through the program `codex`. Archforge never bundles them. You install one, give it a key
or a sign-in, and Chat is ready. You need to do this once.

You set them up in **Settings ▸ AI Agents**: click the avatar at the right of the bar, or press
⌘, (Ctrl ,), and choose **AI Agents** on the left.

<!-- picture: settings-ai-agents-ready light | Settings, AI Agents: Claude with a saved API key and its model, Codex signed in with ChatGPT -->

The page has a card for each agent, then **Check connection** and **Send test message**.
**Default agent**, at the top, is the agent a new conversation starts with.

Opening the page sends nothing over the network. Archforge looked for the programs when it
started, asking each only for its version. Your keys are read from the secure store the first
time you open the page or the Chat panel, never when Archforge starts, so the system asks for
access only once you use AI agents. Who Codex is signed in as is read by starting the codex
program on your computer: the first time the page shows or a Codex conversation starts, and then
again each time you open the page, choose **Check connection**, or a Codex conversation says
*Sign-in expired*.

### What you need

- **macOS or Linux.** On Windows the page says *Not available on this system yet*, and Chat stays
  off.
- **The agent's program**, of a version Archforge works with (below).
- **An account with the agent's provider**, to pay for what Chat asks (see
  [How you pay](#how-you-pay)).
- **On Linux, a running Secret Service** (such as GNOME Keyring or KWallet) to save an API key.
  Without one, only Codex's sign-in with ChatGPT works (see
  [Where your keys are kept](#where-your-keys-are-kept)).
- **From the source**, build the command-line tool too, `cargo build -p archforge-cli`: Chat runs
  it to reach the model. The packages carry it already.

### Installing the programs

Install the program of the agent you want, as its maker documents it. The commands need Node.js and
npm; each card's **Installation guide** opens the maker's own page, with other ways to install.

| Agent | Program | Install | Versions Archforge works with |
|---|---|---|---|
| Claude | `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.286 or later 2.x; tested with 2.1.317 |
| Codex | `codex` | `npm install -g @openai/codex` | 0.166.0 or later 0.x; tested with 0.166.0 |

1. In a terminal, run the install command.
2. In **Settings ▸ AI Agents**, look at the agent's card. If it says *Not found*, choose **Look
   again**.

The card's badge says what Archforge found:

- *Found · claude 2.1.317*: ready to use.
- *Not yet tested with this version · claude 2.1.320*: a newer version of the same major version,
  as a fresh install usually is. It works; Archforge was not tested with it yet.
- *Not found*: the card shows the install command, **Copy the command**, **Look again** and
  **Installation guide**.
- *Too old*: update the program with the command the card shows, then choose **Look again**.
- *Can't be used*: the card says why. A version of the next major version (Claude 3, Codex 1) is
  not used until Archforge is tested with it.

<!-- picture: settings-ai-agents-missing light | Settings, AI Agents: Claude's program not found, with its install steps, and Codex on a saved API key -->

Archforge looks on your `PATH`, then in the folders installers use: npm's global folder,
`~/.local/bin`, `~/.claude/local`, Volta's, Bun's and the Node version manager's folders,
`/opt/homebrew/bin` on macOS, Homebrew's folder on Linux, and `/usr/local/bin`. An application
started from the macOS Finder does not see the `PATH` your terminal has, so these folders are how
it finds a program you installed from a terminal. A program found only in one of these folders is
used only when no other account on the computer can change it.

To use a program somewhere else, start Archforge from a terminal with `ARCHFORGE_CLAUDE` or
`ARCHFORGE_CODEX` set to the program's full path. Archforge then looks there alone.

### How you pay

Every question Chat sends is paid for by your account with the agent's provider. Archforge itself is
free and takes no part in the payment.

| Agent | How Chat signs in | What it uses |
|---|---|---|
| Claude | **API key** only | Your Anthropic API account, billed for what you use. A Claude subscription cannot be used in Chat. |
| Codex | **Sign in with ChatGPT** | Your ChatGPT plan: the Codex use it includes, within its limits. |
| Codex | **API key** | Your OpenAI API account, billed for what you use. |

When a plan's or an account's limit is reached, Chat says *Rate limited* (see
[When something goes wrong](#when-something-goes-wrong)).

### Adding a key or signing in

For **Claude**:

1. Create an API key in your Anthropic account.
2. On the Claude card, paste it under **API key**.
3. Choose **Save key**.

The field then shows only the key's last four characters, with **Replace** and **Remove**. Choose a
**Model** below it: **The program's default**, **Sonnet**, **Opus** or **Haiku**. The model can be
chosen once a key is saved.

For **Codex** with your ChatGPT account:

1. On the Codex card, choose **Sign in with ChatGPT** under **Sign-in**.
2. Choose **Sign in…**. Your browser opens the sign-in page.
3. Sign in there. The card then says *Signed in as* your email and plan.

On a computer without a browser, choose **No browser on this computer? Sign in with a device
code.** instead of step 2. The card shows a code, which runs out in 15 minutes, and under it the
sign-in page's address:

1. On any device with a browser, open that address. Type it, or select it on the card or copy it
   with the icon beside it (**Copy the address**) and send it to the device.
2. Enter the code there. The icon beside the code copies it (**Copy the code**).
3. Sign in. The card then says *Signed in as* your email and plan.

**Open sign-in page** opens the same address in this computer's browser, if it has one.
**Cancel** stops the sign-in.

The codex program names the page each time. Archforge shows the address, and opens it, only when
it is on `https://auth.openai.com/`. For any other address the card says *Not an address
Archforge opens* in its place, in red, with nothing to copy, and **Open sign-in page** is greyed
out; choose **Cancel**.

<!-- picture: settings-ai-agents-device-code light | Settings, AI Agents: Codex's device code and the sign-in page's address, each with its copy icon, Open sign-in page and Cancel -->

A sign-in not finished within 15 minutes, or one the codex program cancels, says so under it; sign
in again. **Sign out** ends the sign-in.

When a sign-in expires, Chat says *Sign-in expired*, and the Codex card then shows it too, with
the email (*The ChatGPT sign-in for … has expired.*) and **Sign in again…**, without a restart.
Until the codex program or a Codex conversation reports the expiry, the card may still say
*Signed in as*.

For **Codex** with an API key:

1. Create an API key in your OpenAI account.
2. On the Codex card, choose **API key** under **Sign-in**.
3. Paste the key and choose **Save key**.

Codex's **Model** stays **The program's default**: the codex program chooses.

### Where your keys are kept

Archforge keeps API keys in the system's secure store and nowhere else: never in the project, never
in the preferences, never in a file of its own. A key reaches the agent's program only while Chat
runs it or sends the test message: Claude's through the program's environment, Codex's through its
input, never on a command line. A ChatGPT sign-in is kept by the codex program itself, in its own
files in Archforge's private settings folder (`agents/codex-home`, which other users of the
computer cannot open), on macOS and Linux alike; it never goes in the system's Keychain or Secret
Service. Unlike a key in the Keychain, it is an ordinary file: programs you run can read it, and
backups of your home folder include it. **Sign out** asks the codex program to remove it. Archforge
reads only who is signed in, never the sign-in's tokens.

| System | API keys (Claude, Codex) | Codex's sign-in with ChatGPT |
|---|---|---|
| macOS | The macOS Keychain, under *Archforge* | The codex program's own files, in `agents/codex-home` |
| Linux with a Secret Service | The Secret Service | The codex program's own files, in `agents/codex-home` |
| Linux without a Secret Service | Cannot be saved | The codex program's own files, in `agents/codex-home` |
| Windows | Not available yet | Not available yet |

On Linux without a running Secret Service, the page says *No secure store on this system*, and
**Save key** says *Can't be saved: there is no secure store to keep it in.* Start one and restart
Archforge to save keys. Once Codex is signed in with ChatGPT, its card says that the codex program
keeps the sign-in in its own files, so that sign-in works without the secure store.

Archforge's private settings folder is `~/Library/Application Support/Archforge` on macOS and
`~/.config/archforge` on Linux (`$XDG_CONFIG_HOME/archforge` where that is set). The agents' working
files are in its `agents` folder.

### How Chat reaches the model

Chat is ready as soon as the default agent is: its program is found, and a key is saved or it is
signed in. Each Chat conversation then gets agent access of its own while it runs. Chat reads the
project's model through it. A conversation changes the model only when **Allow changes to the
model** is on in it (see [Chat](#chat)).

Archforge enforces that itself: through its agent access, a conversation without Allow changes is
refused every change, undo and save it asks for. The access opens on your computer alone when a
conversation needs it. It closes when the last conversation ends, and when you quit.

The status bar says which, at its right beside the project's location:

- *Chat is using the model*, with a blue dot, while a conversation holds agent access;
- *Agent access off*, with a purple dot, otherwise.

Click it, or reach it with Tab and press Enter, to open **Settings ▸ AI Agents**.

### Checking it works

- **Check connection** is free and runs on your computer. It looks again for each program, asking
  it only for its version, and reads which API keys are saved and who Codex is signed in as;
  Archforge sends nothing. The badge on each card sums up its agent.
- **Send test message** sends one message to the default agent's provider: *Reply with the single
  word OK.* It uses a little of your plan or API credit. It runs without access to your model, in a
  folder of its own that is removed afterwards. The page then says *Claude answered the test
  message* (or Codex), or why it failed. A key the provider refuses is marked on its card: replace
  it, or remove it.

<!-- picture: settings-ai-agents-refused light | Settings, AI Agents: Claude's key refused by the test message, and Codex's sign-in expired -->

The test message goes to the default agent only. To test the other one, make it the default for a
moment.

## Chat

The Chat panel is the speech bubble at the top of the right rail. It holds the open project's
conversations with Claude or Codex.

Until the default agent is ready, a new conversation says *No agent set up yet*; **Configure
agent** opens **Settings ▸ AI Agents** (see [Setting up AI agents for
Chat](#setting-up-ai-agents-for-chat)). A key the test message found refused counts as not ready.

<!-- picture: workspace-chat light | The Chat panel ready: the intro, the context chips, the composer with Claude's badge, Allow changes off -->

### Asking a question

**A project made with Archforge 0.12 or earlier** is raised to a newer project format by the first
question asked in it, as it then holds conversations. Archforge 0.12 and earlier cannot open it
after that: they say the project is in a format they do not read. If someone still opens the
project with an older Archforge, copy its `.archforge` folder first, or wait with Chat until they
have moved on. Opening the project alone changes nothing.

1. Open a project, and the diagram your question is about.
2. Select the elements it is about, if any.
3. Type your question in the box at the foot of the panel, *Ask about this model…*.
4. Press Enter, or choose Send (the arrow).

Shift Enter starts a new line. A question is at most 64 KiB.

Your question is kept in the project first, then sent. A question that holds one of your saved API
keys is neither sent nor kept: the panel says so and leaves it in the box for you to edit. So does a
project that cannot be written.

- **The chips** above the box are sent with your question: the project, the open diagram and what
  is selected, by name. Remove one with its ×; it stays removed for this conversation, also when
  you open it again from **Conversations**. A removed chip cannot be put back in that conversation:
  start a new conversation to have every chip again. Which chips **Send again** sends is in
  [What Send again and Enter send](#what-send-again-and-enter-send). The line under
  them is a reminder: they, and everything the agent reads, go to the agent's provider.
- **What the agent does** shows as it happens, under its name: a row such as *Read diagram
  Commerce* with *8 classes* beside it, or *Changed Customer* with *description*. Each row is what
  Archforge itself answered the agent, so a refused change says *refused*. The reply is written in
  after them.
- **Stop** (the square in place of Send) ends the reply; what was written so far stays, marked as
  stopped. If the agent's program does not stop within ten seconds, Archforge ends it. While a reply
  runs you can type the next question, but Enter, the badge, the switch, New conversation and the
  history wait: *Stop the reply first*.
- **The badge** in the box names the agent and its model, *Claude · Sonnet*, then the exact version
  once the agent names it, *Claude · Sonnet 4.5*. Choose another of Claude's models there (Codex has
  only the program's default); before the first question you can choose the other agent too. A
  conversation keeps its agent and model: changing the default in Settings never switches a
  conversation already started.

Links in a reply open only after you confirm them, and only web addresses; pictures show their
description, and HTML shows as text.

The conversation keeps its end in view as a reply comes in, until you scroll up; then it stays where
you are, and going back to the end keeps the end in view again. With the keyboard, Tab and Shift+Tab
come to the conversation itself, before its links and buttons, and then move through those and it
follows, so every one can be reached, also in a conversation that has none; while it or one of them
has the keyboard, Page Up and Page Down scroll the conversation by what shows, and Home and End go
to its start and its end. In the box you type in, these keys stay with the box, and
while a link waits for you to confirm it they do not scroll.

### Read-only, or Allow changes

**Allow changes to the model**, under the box, is off for every new conversation, and every time
one is opened again from **Conversations**, the one already shown included. While it is off, the
agent can only read: Archforge refuses every change, undo and save it asks for.

Turn it on, and the agent may change the model:

<!-- picture: workspace-chat-changes light | A turn with changes: five changes as one step, with Undo this turn's changes -->

- Everything one question changes is **one step** of the project's undo history, named *Chat 1:
  Turn 2*, as long as nothing else changes the model while the reply runs.
- The green card under the changes offers **Undo this turn’s changes**. It takes back exactly those
  changes and keeps your own.
- If you or another conversation change the model while the reply runs, the question's changes
  become separate steps around yours. Then, or once the model was changed since, or the project was
  closed in between, the card says the changes can no longer be undone on their own. ⌘Z (Ctrl Z)
  still works step by step.

Turn it off again whenever you only want answers.

### What is sent to the provider

Chat runs the agent's program on your computer, and the program sends to its provider (Anthropic
for Claude, OpenAI for Codex):

- **your question**, as you typed it;
- **the chips you kept**, as one line after the question, *[Context the person chose: …]*: the
  name, kind and id of the project, the open diagram and each selected element, up to 50 in all;
  past that the line only counts the rest (*and 120 more selected*). To have the agent told every
  element by name, select fewer at a time;
- **the conversation so far**: this conversation's earlier questions and replies, as the agent's
  program kept them in Archforge's private folder on this computer (see below). Claude keeps the
  whole conversation in its transcript, but may sum up earlier parts when its context fills, so a
  long conversation's later questions may not carry every earlier word. Codex keeps only its text
  messages, not what the agent read or changed, and at most 4,096 messages and 4 MiB of text, the
  oldest going first; whenever its program starts again (the conversation reopened, **Allow
  changes** or the model switched), Codex gets only that copy, so repeat details it may have lost;
- **what the agent reads in the model**, exactly as Archforge answers it: the elements it looks at
  with their names, descriptions, attributes and other details, the diagrams, the skills, and what
  is open and selected, with the project's name and its folder's location on your computer;
- **the results of its changes**, while Allow changes is on;
- **the list of Archforge's tools** it may use (only the reading ones while Allow changes is off),
  and the program's own instructions.

The rows under the agent's name sum up what the agent read and changed, each by a label and a
detail, such as *Read diagram Commerce* with *8 classes*. They are a summary, not the data that
went: looking up Archforge's commands makes no row, and past 2,000 calls in one turn the rest are
counted in a single line.

Beyond that, Chat sends nothing of yours:

- **No files from your computer.** The programs run with their own tools switched off (no shell,
  no file reading, no web search), in a folder of their own. They reach only the open
  project's model, through Archforge.
- **No other project's model**, and **no other conversation**: each conversation has its own
  folder.
- **No saved API key in a question**: a question that holds one is neither sent nor kept.
- **The programs' own traffic** is not yours, and Archforge switches off what it can of it:
  Claude's updates, telemetry, error reports and feature-flag fetches, and Codex's analytics, web
  search and plugins.

The conversation so far comes from the program's own copy in Archforge's private settings folder,
not from the project. Open the project on another computer, or after that copy is gone, and the
panel still shows the earlier messages, but the agent does not get them: Codex answers without
them, and Claude cannot pick the conversation up, so the question ends with *No answer*. Start a
new conversation there, and repeat what the agent needs to know.

Opening Settings, **Check connection** and the history send nothing. **Send test message** sends
only its one sentence.

### When something goes wrong

A card in the conversation says what went wrong and what to do.

<!-- picture: workspace-chat-network-lost light | Connection lost: the question back in the box, ready to send again -->

| Card | What happened | What to do |
|---|---|---|
| *Rate limited* | The provider asks Chat to wait: a limit of your plan or account is reached. | Wait a while, then **Send again**. |
| *Connection lost* | The network went away. | Check your connection, then **Send again**. If it went before the agent answered anything and the box is empty, your question is back in the box, ready to send, edited or not. |
| *Model not available* | The model is not offered to your key or plan, or is busy. | Claude: choose another model in the badge, then **Send again**. Codex offers only the program's default, so there is nothing to choose: **Open Settings** to check the key or sign-in, or ask again later. |
| *Program not found* | The agent's program is not on this computer. | **Open Settings**, install it, choose **Look again**, then ask again. |
| *Key refused* | The provider refused the saved key: it is wrong, or was revoked. | **Open Settings**, **Replace** the key, then ask again. |
| *No key saved* | There is no key or sign-in for the agent. | **Open Settings**, add one, then ask again. |
| *Sign-in expired* | Codex's ChatGPT sign-in has expired. | **Open Settings**: the Codex card says the sign-in expired. Choose **Sign in again…**, then ask again. |
| *Not started yet* | The conversation's working files are being removed: a copy of the project deleted it, or it was just brought back with Undo. | **Send again** in a moment. Reopened from **Conversations** later, the same turn shows *No answer*, as the reason is not kept. |
| *No answer* | Anything else: the agent stopped before answering. | **Send again**. |

**Send again** asks the same question again in the same place: the conversation keeps it once. A
question whose turn already changed the model is not sent again; ask again in your own words.

#### What Send again and Enter send

A failed question either stays in the conversation or, after *Connection lost* with the box
empty, comes back into the box. What the card's **Send again** and Enter then send:

| Where the failed question is | **Send again** on its card sends | Enter sends |
|---|---|---|
| In the conversation, the box empty | The question as last sent, with the chips it last went with | Nothing |
| In the conversation, other text in the box | The question as last sent, with the chips it last went with | The box's text, as a new question, with the chips shown now |
| Back in the box, as it came back or edited | The box's text, with the chips shown now | The box's text, with the chips shown now |
| Back in the box, then the box emptied | The question as last sent, with the chips it last went with | Nothing |

- **Send again** and Enter on a question back in the box run the failed turn again in its place:
  the conversation keeps the question once. Enter on other text starts a new turn.
- *As last sent*: each time a question is sent again, what was sent replaces the earlier question
  and chips.
- *The chips shown now* are the chips above the box, a newly selected element included, without
  those you removed in this conversation.
- **Opened again from Conversations** (after another conversation was shown), a question that was
  back in the box counts as in the conversation: the first two rows. The box keeps its text when
  you switch conversations, so an edited question still in it goes with Enter as a new question,
  with the chips shown now.
- The card offers **Send again** only on the conversation's last turn, and only as the
  [table above](#when-something-goes-wrong) says: not on a card that sends you to Settings, and on
  *Model not available* only after another model was chosen. Once you ask another question, the
  earlier card no longer offers it: ask that question again as a new turn.

To send only the chips shown now, ask a new question. The earlier question, with its chips' line,
stays part of the conversation so far, so it may still reach the provider.

While the provider does not answer (no network, or the provider is busy), the agent's program
keeps trying again for a while: Claude for about three minutes without a network. The reply says
so in an amber line, *No answer from Claude's provider yet. Trying again, attempt 3 of 10…*, with
the attempt and of how many as far as the program says them, and **Stop** ends the wait at once.
When the program gives up, the card for what went wrong shows: *Connection lost* when the network
stayed away, *Rate limited* when the provider kept asking Chat to wait.

A turn that was running when Archforge closed says *Interrupted: Archforge closed while this turn
ran.*

### Conversations

**Conversations** (the clock at the top of the panel) lists the project's conversations, newest
first, with when, the agent and how many messages. Click one to open it again, read-only until you
allow changes; this holds for the conversation already shown too. **New conversation** (+) starts
another.

With the keyboard, Tab and Shift+Tab move through the conversations and the list follows, so every
one can be reached. While one of them has the keyboard, Page Up and Page Down move it by what shows,
and Home and End to the first conversation and the last; each comes whole into view.

<!-- picture: workspace-chat-history light | The project's conversations, newest first, saved with the project -->

Conversations are kept in the project: they travel with it and its copies, and never show in a
different project.
Once the project has a second branch, the list says *Conversations stay on the branch where they
started*: each branch lists only its own, and numbers them from *Chat 1*. A new branch starts with
none, and an empty conversation there says *No conversations on this branch yet.* Switching branch
ends a reply that runs, keeping what it has written so far, and the panel then shows the
conversations of the branch you switched to.
A conversation is kept as you go, without a save; the changes the agent made to the model are not:
save them as your own (⌘S), or **Don't save** drops them and their card says *Not kept: the changes
were not saved.* Anyone you give a copy of the project can read them. Leaving the project's tab
stops a reply that runs; closing the project ends its conversation.

### Deleting a conversation

Point at a conversation in the list and click its bin, or right-click it (or press the menu key,
or Shift F10) and choose **Delete conversation**. With the keyboard on a row, ⌫ or Delete does the
same. Archforge asks first:

<!-- picture: workspace-chat-delete-confirm light | Delete this conversation? Its title, messages, agent and age, and what deleting it does -->

- **It is removed from this project's conversation list.** Nothing else changes: not the model,
  not its undo history, not whether the project has unsaved changes.
- **It stays in the project's saved history.** Archforge keeps every version of a project, so
  anyone with a copy of the project can still find the conversation there. Deleting it does not
  erase it.
- If its reply is still running, the reply stops first; what was written so far is kept with the
  conversation.

Cancel (where the keyboard starts) or Esc keeps it. Delete takes it out of the list; if it was the
open conversation, the next one in the list opens (or the one above, or a new one).

A note at the foot of the window says it was deleted and is still in the project's saved history,
with **Undo**. Undo brings the conversation back, whole and in its place. The note stays about
eight seconds, longer while you point at it or the keyboard is on Undo. ⌘Z (Ctrl Z) never deletes
or brings back a conversation: it stays the model's undo.

<!-- picture: workspace-chat-deleted light | The conversation deleted: the list without it, and the note with Undo -->

When the note has gone (or the project closes, or Archforge quits), the agent program's own working
files for that conversation are removed from your computer, with these exceptions, each said in
Archforge's log:

- a copy of the project open beside it still shows that conversation;
- that copy asks the conversation something in those few seconds: its card says *Not started
  yet*, *This conversation is being removed. Try again in a moment.*, and **Send again** a moment
  later goes through;
- the program did not end in time, the project did not answer, Archforge was closing, or the
  removal failed.

Then the files stay in the `agents` folder of Archforge's private settings folder, as a
`conversation-…` folder, until you remove it; nothing removes it later. While a copy of the project
open beside it still shows the conversation, leave the folder: that copy's conversation uses it,
and without it Claude cannot pick the conversation up and Codex loses its saved copy. Remove it
only once no open project shows the conversation.

When the project's conversations cannot be changed (for example because one of its tables is
damaged), the bin and the menu item are greyed out and say why.

## Connecting an agent

To work with an agent of your own, outside Archforge, connect it to the open project. You need
none of this for Chat. Agent access works on macOS and Linux for now.

1. Start Archforge with a control port: on macOS
   `/Applications/Archforge.app/Contents/MacOS/archforge --control 47000`, on Linux
   `archforge --control 47000`, or from the source,

   ```sh
   cargo run -p archforge -- --control 47000
   ```

2. Find the command-line tool. The macOS and Linux packages carry it beside the application:
   `/Applications/Archforge.app/Contents/MacOS/archforge-cli` on macOS, `/usr/bin/archforge-cli`
   from the deb or rpm package, and `bin/archforge-cli` beside `bin/archforge` in the tar.gz. The
   AppImage carries it inside the image, at `usr/bin/archforge-cli` of what
   `--appimage-extract` unpacks. From the source, build it:

   ```sh
   cargo build -p archforge-cli
   ```

3. Let your agent run its MCP server, bridged to that port: `archforge-cli mcp --bridge 47000`,
   with the path of step 2 (`target/debug/archforge-cli` from the source). The repository's
   `.mcp.json` registers the source build for agents that read it.

**File ▸ Generate…** says whether you turned agent access on for this start; a Chat conversation
doesn't change what it says. The port listens only on your own computer, and a token made for each
start, kept in a file only you can read in Archforge's settings folder, guards it. Without
`--control`, this port stays closed; Chat's own access, described above, is separate.

For an agent short of context, `archforge-cli mcp --bridge 47000 --compact` lists a few general
tools and `search_tools` in place of one tool per command. To try agent access by hand,
`archforge-cli app <method> [<json>] --port 47000` sends one request to the running window, and
`archforge-cli commands` lists the commands there are.

## Read-only sessions and labelled changes

Two more flags of `archforge-cli mcp` shape what an agent may do. You set them where the MCP server
is started (your agent's MCP settings, or the program that starts the agent); nothing the agent
sends can change them.

| Flag | What it does |
|---|---|
| `--bridge <port>` | Connects to Archforge started with `--control <port>`. Needed. |
| `--token-file <path>` | Reads the token from that file, an absolute path, instead of the settings folder's `control-<port>.token`. Archforge gives each Chat conversation a file of its own; you do not need it for your own agent. |
| `--compact` | Lists the general tools and `search_tools` in place of one tool per command. |
| `--read-only` | Offers only the tools that read: listing commands, `inspect_document`, the reads such as `er_entity_list` or `uml_class_get` (listed even with `--compact`), and the resources. Every other tool is left out of the list, and a call to one is refused with an error that names it and says the session is read-only. Nothing reaches the model. |
| `--origin <label>` | Labels every change the agent makes. Its undo step is named *label: change*, for example `Chat 1: Add entity`, or `Chat 1: Add tables` for a batch, and each result gives the label back as `origin`. The window does not show undo step names yet; the agent's results and `inspect_document` do, and `inspect_document` names the origin of the steps undo and redo would take (`undo_origin`, `redo_origin`). |

The flags combine. For example, an agent you only want answers from:

```sh
archforge-cli mcp --bridge 47000 --read-only
```

and one whose changes you want to tell apart from yours in the history, for the program that
started it or a later look at `inspect_document`:

```sh
archforge-cli mcp --bridge 47000 --origin "Chat 1"
```

A label is 1 to 64 characters of printable text: letters, digits, spaces and punctuation, in any
language. It may not start or end with a space or hold line breaks, tabs, control characters or
characters that hide or reorder text. A label that breaks these rules is refused and the server
does not start (exit code 2). Your own changes in the window carry no label, nor do those of an
agent started without `--origin`, and a change by one origin never merges into another's undo
step.

Neither flag fences the agent off from your computer: an agent that may run commands could still
start `archforge-cli` itself. Keep its other tools to what you trust it with.

## What the agent can do

- **Change the model**: one tool per command, such as `er_entity_add`, `er_relationship_add`,
  `uml_class_add`, `uml_association_add` or `diagram_place`, plus `batch` to make several changes
  as one undo step, `undo`, `redo`, `inspect_document` to see what is open and selected and which branch it is on, and
  `save_project`, which saves on that branch as ⌘S does and can describe the version in one line.
  Agents cannot create, rename, switch or delete branches. While the project is being replaced (a branch
  change or a restore), a request that would change it is refused and says so, and a request sent
  before another version, branch or project took its place is refused rather than run on that one.
- **Read the model and the skills**: `skill_list` and `skill_effective` as tools, and as MCP
  resources `archforge://project` (the open project, its undo history and revision, the selection),
  `archforge://skills`, `archforge://element/{id}` (a schema with its tables, a table, a diagram, or
  a class, an interface, an enumeration with its literals, a data type, a primitive type or an
  association class, each with its attributes, operations and description) and
  `archforge://skills/effective/{id}` (the skills that apply to an element, optionally for one
  trigger: modelling, drawing, naming or export). Other elements are read through the tools:
  packages with `uml_package_list`, a class's or a package's relationships with `uml_relationship_list` and an
  element's constraints with `uml_constraint_list`, or, with `--compact`, `execute_command` given
  the command ids `uml.package.list`, `uml.relationship.list` and `uml.constraint.list`.
  `uml_package_list` gives each package's `path`: the names of the packages that own it, from the
  root package down to its parent, empty for the root package itself.
- **Findings**: `uml_package_list` gives each package, and `uml_relationship_list` each
  relationship, its `findings`: what UML's rule checks found that names it, ordered by the path of
  what each concerns first, then by the ids. Each has its `rule`, its `status` (`violation`,
  `unresolved` or `diagnostic`), the ids of its `subjects`, the one it concerns first, their
  display `paths` read with it, joined by `::` (an import's or a merge's two ends by ` → `), the
  same paths name by name as `path_names`, each subject's a list of its paths (one, or an import's
  or a merge's two ends), each a list of names, so a name holding `::` stays whole, and
  `inspected`, the revision it was read at, `{history, revision}`
  as the project state gives them; an earlier version's are its own. The import rules:
  `ns.import.endpoint` (an import held by no namespace of the model, of nothing, or, a package
  import, with an end that is no package of the model), `ns.import.self` (a package importing
  itself), `ns.import.visibility` (an import neither public nor private), `pkg.visibility` (a
  package's element that is protected or package), and, as diagnostics about the importing
  namespace, then the member left out, what keeps it out and the imports it comes by,
  `ns.members-distinguishable` (two imported members of one name that cannot be told apart, both
  left out) and `ns.shadowing` (an imported member hidden by an owned one of its name). A namespace
  too large to check within the work limit gets those two as `unresolved`, never a clean answer.
  `ns.unresolved`, `unresolved`, is a member no single answer of the import cycles above the
  namespace settles, where either of two same-named members could keep the other out: it is about
  the namespace, then the member, the packages of those cycles and the imports it may come by.
  Such a member is neither
  admitted nor left out; a cycle that settles gives none.
  The package merge rules are listed there too, each `merge.…` as the merge's own answer and
  `uml_package_merge_findings` name it (the merge rules, below); a receiving package whose merges
  cannot be checked, past the merge rules' limits or over a model they cannot read, gets one
  `merge.general.C5`, `unresolved`, about its merges, never nothing. What objects and links have wrong
  has a tool of its own, `uml_object_findings` (**What a snapshot has wrong**, below).
- **An invalid stored model**: a project whose stored merges break a rule no edit can break, as a
  project from an earlier version or edited by hand may hold (a merge in a cycle of merges,
  `merge.general.C1`, or a merge between two packages of which either holds the other, `C2` and
  `C3`), opens as it was stored, and `inspect_document` marks it with `invalid_stored_model`: its
  `total`, how many merges break one, and the first hundred of them as `violations`, in the order
  of the merges' ids, each with its `rule`, its `route` (the packages that show it by their paths,
  the receiving package first, as a refusal of the merge names them) and `omitted`, how many
  packages a route too long leaves out. Any other model gives null. The mark is set as the project
  opens, as a version is loaded in the work's place (a restore or a branch change), and as a
  version is looked at, for that version alone; it stays until the model is opened again, and the
  work a version is looked at from keeps its own. Nothing is deleted or repaired for it, and no
  edit is refused for it: each such merge answers `violations` as its status, and edits run as
  they do on any model. While the model still breaks such a rule, a package's effective contents
  are unavailable (`invalidStoredModel`, under a package's effective contents below); once no
  merge breaks one, a merge of each cycle removed and each merge between packages that hold each
  other, they are available again. A merge that breaks only a rule about what its packages hold
  never marks the model: its status and findings say so, as they do after an edit.
- **Diagram kinds**: `diagram_add` makes a diagram of the kind `uml.structure`, a UML structure
  diagram of a package, `uml.use-case`, a UML use case diagram, or `er`, an ER diagram of a schema. A
  UML use case diagram is of a package, a model, a class, an association class, an interface, a
  component, a use case, an activity, an interaction or a state machine, wherever the model holds it.
  Activities, interactions and state machines come from projects another tool made, as Archforge does not make
  them yet. `diagram_add` refuses anything else, saying what the element is. The
  diagram shows actors, use cases, the associations and includes between them, classes, components and notes:
  `diagram_place`
  puts an actor, a component or a class of any package and a use case of any owner on it and refuses any
  other
  element, an association class and a stereotype among them, `diagram_connect` draws an association between an actor
  and a use case, or an include, and `diagram_note` adds a
  note. It is never its package's
  default diagram. Any other kind, the `uml.class` of
  earlier versions among them, is refused, naming the kinds it takes, and changes nothing.
- **Diagram types**: a UML structure diagram is a class, package or object diagram. `diagram_add`
  takes its `type`, `class`, `package` or `object`, and makes a class diagram when it is left out.
  `diagram_set_type` with `diagram` and `type` changes it in one undo step; the type it has already
  changes nothing. `diagram_list` and `diagram_get` give every diagram's `type`, `class` for one made
  without a type and null for an ER or a UML use case diagram, whose kinds have no types. Any other
  type, and any type for a diagram of those two kinds, is refused under `type`, naming the types the
  kind has, and changes nothing.
  The kind stays `uml.structure` whatever the type, and the type is kept in the model's tags, so
  Archforge 0.15 opens the project and shows each of them as a structure diagram. A comparison of
  two versions lists a type change as the diagram's, `Shop packages: type Class diagram → Package
  diagram`. In the window, New diagram asks for the type and Properties changes it (see
  [New diagram](03-workspace.md#new-diagram)).
- **Packages on a UML structure diagram**: `diagram_place` puts any package of the model on a UML
  structure diagram, wherever it is owned: one of another branch, the root package, the diagram's own
  package or one that holds it. The package is shown there and keeps its owner; nothing is copied.
  A package the diagram shows already is refused as shown already, an id that names no element of
  this project as no element, and a profile's diagram shows no package.
  A command that changes the model only on the revision the agent read takes `expected_revision`,
  `{"history": h, "revision": r}` as `inspect_document` gives them. Another revision, another
  history, or none at all is refused and changes nothing. While a drag in the window shows a
  preview, the revision given is the preview's own, which never matches: read again once the drag
  ends.
- **Objects on a UML structure diagram**: `diagram_place` puts an object of any package on a
  package's UML structure diagram as a card headed by its underlined header, such as `don :
  Person`, then its value, if it has one. A card placed without a `width` has room for that whole
  header and the value, and one placed without
  a `height` is as high as it needs; renaming the object later leaves the card's size as it is.
  The object stays in its package. A link between two objects, an object's slot and an applied
  stereotype have no card and are refused, and a profile's diagram shows no object.
- **What a card is titled**: each node `diagram_get` lists has a `title`, the text its card is
  headed by: `don : Person` for an object, `streetName : String = "S. Crown Street"` for an
  object with a value, the name for a class, a package or a table. It is null
  for a node that draws no card, such as a note. Read it to know what the window shows without
  asking for the element. The node of an object has `rows` too, what its card lists under the
  header, such as `^name = "Don"`, and `rows_fit`, whether the card is drawn tall enough to show
  them all. A link object's card is drawn taller than its node's `height` by the end rows a line
  that shows another object gives back; the node keeps its own height, and the card is back at it
  once the line is mended. Both are null for any other node.
  Each edge has a `title` too, the underlined name its line writes at its middle, such as a link's
  `: frames`, null for none, and `texts`, what the line writes at its source end and at its target
  end, null for an end that writes nothing: `[null, "size"]` for a slot's path, and
  `["0..1", "panes 1..*"]` for an association, each end's role before its multiplicity. The
  qualifiers of an association are boxes at its ends and are not in `texts`; read them with
  `uml_relationship_list`.
- **An object's value**: `uml_object_set` takes `specification`, the value an object stands for
  as text, read as its first classifier that reads it reads a value: a whole number for an
  `Integer`, `true` or `false` for a `Boolean`, any text for a `String`, without quotes, and a
  literal's name for an enumeration. For another classifier, and for an object of none, it is kept
  as an expression. A value none of them reads is refused with the reason, an empty text clears it,
  and leaving it out keeps it. `uml_object_list` gives it as `specification`, null for none.
- **A package's default diagram**: a package's first UML structure diagram is its default from the
  moment it is made: `diagram_add` binds it in the same undo step. A second UML structure diagram leaves the default as it is, a profile's diagram is no one's
  default, and a package that has UML structure diagrams but no default gets none by adding another.
  `uml_package_default_get` (`uml.package.default.get`) reads the
  diagram a package opens to, from the one binding that names it, never the first diagram found.
  It gives the package's id with `state` `bound` and the ids of the binding and the diagram,
  `no_diagram_yet` for a package without a UML structure diagram, or `does_not_apply` for a profile, which
  has no default. A package whose binding is unsound (UML structure diagrams but no default, more than one
  default, a default that is gone, is no UML structure diagram or belongs to another element) is refused
  with the ids concerned and what to choose. Given `expected_revision`, it answers only on that
  revision and refuses another as changed since read. It only reads. `uml_package_diagram`
  (`uml.package.diagram`) gives `{"id": …}`, the diagram a package opens to: its default, the one
  Open, ⌘↓ and zooming in reach in the window. It only reads and never makes a diagram, so its
  answer no longer has `made`. A package with no UML structure diagram yet is refused as having none, and
  one whose binding is unsound is refused as `uml_package_default_get` refuses it; make a diagram
  with `diagram_add` or choose one with `uml_package_default_set` first. A package's default diagram
  is not removed on its own: `diagram_remove` of it is refused, naming the package, unless it
  names exactly one replacement, with the `expected_revision` the project state gives: a
  `replacement_diagram`, another of the package's UML structure diagrams, or a `create_replacement`,
  `{"name": …}`, a new empty UML structure diagram of the package of that name. Then, in one undo step, the
  new diagram is made in the model when asked for, the package's binding keeps its id and names the
  replacement, which keeps its boxes as they were, and the diagram goes; the model elements it
  showed stay. Undo takes a diagram made this way away again, never one that was there before. A package with more than one binding keeps the first, as
  `uml_package_default_set` mends them, and the others are removed in the same step. The diagram itself, an id of nothing, another package's diagram or
  a diagram of another kind as the replacement, both replacements at once, a new one's name that is
  blank, is no text, holds a control character, starts or ends with a space or is too long, a replacement for a
  diagram that is no default, and a revision left out or changed since read are each refused and
  change nothing. Its other diagrams
  are removed as before, with no revision needed, and leave the default as it is; a revision given
  is checked all the same. `diagram_remove` answers `removed` (how many objects went), the
  `diagram`'s id, the ids of the `replacement` and the `binding` kept (null when there is none),
  `bindings_removed`, the ids of the other bindings removed, and `created`, true when the
  replacement was made new. A diagram another package names as its default, which is unsound, is kept the
  same way: `element_remove` of a package with no parent that holds it, its own package among them,
  is refused, naming the package whose default it is, unless that package is removed in the same
  call. Choose a default of that package's own first. A nested package hands the diagram up to its
  parent and goes. Its UML structure diagrams join the parent's, whose default stays, so `element_remove`
  of a nested package that has UML structure diagrams is refused while its parent has no UML structure diagram
  yet or its default is unsound, naming the parent. Repair the package named, then remove again:
  with no UML structure diagram and no binding, `diagram_add` a UML structure diagram for it, which becomes its
  default; with UML structure diagrams but a default that is missing, doubled or unsound, choose one of
  them with `uml_package_default_set`; with no UML structure diagram of its own but a binding that names a
  diagram that is gone or another element's, do both, in this order: `diagram_add` a UML structure diagram
  for it (the binding stays as it is), read the revision again with `inspect_document`, then
  `uml_package_default_set` with the new diagram and that `expected_revision`. Removed together with its parent, or with any other package above it, it hands
  them to the first package above the highest of its own ancestors removed in the call, which is
  judged and named instead (packages removed on other branches play no part); a package between
  them that a removed package hands up stays, but does not take the diagrams. Inside a package with
  no parent removed in the same call, nothing is judged: that package takes everything below it
  along, as it does when removed alone.
- **What a removal answers**: `element_remove` answers `removed`, how many objects went in all,
  and four counts beside it. `moved_elements` and `moved_diagrams` say how many elements and
  diagrams a removed nested package handed up to the package above, counting only those still
  there: what is removed in the same call, and what a package with no parent takes along, is not
  counted. `bindings` says how many default-diagram bindings went, and `relationships` how many
  relationships of any kind went: one named in `ids`, even though both its ends stay, and every
  one taken along, with a class or a table at one of its ends or with the package that holds it,
  whatever its ends. Only relationships that went are counted; those that stay are not. One call
  that removes ER and UML elements together adds up what each took.
- **Choosing a package's default diagram**: `uml_package_default_set`
  (`uml.package.default.set`) makes one of the package's own UML structure diagrams its default, given
  `package`, `diagram` and `expected_revision`, which it needs: left out or changed since read, it
  is refused and changes nothing. Something that is no package, a diagram that is gone, is no UML
  structure diagram (an ER diagram, say) or belongs to another element is refused the same way. The package
  keeps one binding, the one its first UML structure diagram came with, or one made now for a package that
  has none; it keeps its id when another diagram is chosen. It is
  also how a binding that `uml_package_default_get` refuses is mended; a package with more than one
  default keeps the first binding, now naming the chosen diagram, and the others are removed, each
  with the links it is an end of. It answers the ids of the package, the binding and the
  diagram, those of the bindings removed (`removed`) and those of the links removed with them
  (`links_removed`).
  Choosing the default a package with one binding has already changes nothing and adds no undo
  step; any other choice, mending a duplicate included, is one undo step. While Archforge shows an earlier version, it is refused like every change.
- **Dependencies**: `uml_dependency_add` draws a dependency from `client` to `supplier`, each
  the id of a package or of a class, an interface, an enumeration, a data type, a primitive type
  or an association class, in any mix, with an optional `name`. A package client owns the
  dependency; for a classifier client, the classifier's package owns it. Anything else at either
  end, such as an attribute, a comment, a diagram, a profile or a template parameter's own
  classifier (the `element` `uml_template_parameter_add` answers), is refused as the wrong end and
  changes nothing, as are UML's own library and metaclasses and a package outside the model. An
  element cannot depend on itself, while a cycle
  of dependencies is allowed. Two ends, no dependency on itself and both ends in one model are
  Archforge's own rules, not UML's. A dependency that already joins that client alone to that
  supplier alone is reused, never repeated: this is a change from earlier versions, where a second
  call for the same two ends added a parallel dependency. The match is by the two ends' ids in
  that order and the kind, never by a name: the reverse direction, a realization, an import, a
  merge and a dependency of several clients or suppliers loaded from a file are no match. Every
  result keeps `id` and adds `outcome` and `candidates`: every dependency that joins the two when
  a choice is needed, the one selected after a selection and none after one is added, each with
  its `id`, `name`, `client`, `supplier` and `detail` (empty for a dependency). With none, the
  dependency is added as before (`"outcome": "created"`). With one, that one is returned and
  selected (`"selected"`): nothing in the model changes, no undo step is added, and its name and
  description stay as they are, so a `name` sent is not applied, though it is still checked first,
  as every part of the call is, and refused when it is no valid name; leaving `name` out skips
  that check. Sending an id as `existing` makes the call reuse only: a dependency that still joins
  the two is selected and any other choice is refused, so nothing is added; only a call with
  `existing` left out or null may add one. Rename a reused dependency with
  `uml_relationship_rename`. With several, nothing changes and `id` is null (`"choiceRequired"`):
  call again with `existing` set to the id of the candidate to use. One that was removed or
  reconnected since, or never joined the two, is refused under `existing`, naming the ids of those
  that join them now (the sentence names the first 12 and how many more), and another is never
  picked in its place: when it names any, send one of them as `existing`; when it names none,
  nothing joins the two any more, so stop if the aim was only to reuse one. A call without
  `existing` is no lookup: it lists every candidate only while several remain, and otherwise
  reuses the one left or, with none left, adds a dependency. To show the dependency on a
  diagram in the same call, add `diagram` with `source`, the id of the diagram's node that shows
  the client, and `target`, the node that shows the supplier. A dependency added then gets its
  line there with its name at the middle, and one Undo takes both back. One that joins the two
  already and that the diagram shows is selected with nothing changed and no undo step
  (`"selected"`), its line and its route as they are. One the diagram does not show gets its line
  there and nothing else (`"appearanceAdded"`), as one undo step that takes back only the line.
  With a diagram, each candidate also has `shown`, whether the diagram showed it before the call,
  so a choice among several can tell those on the diagram apart. Nodes that do not show the
  client and the supplier in that order, a node of another diagram, and `source` or `target`
  without `diagram` are refused as `diagram_connect` refuses them, and nothing changes. Without
  `diagram`, nothing is drawn. A new supplier and its dependency, which the window makes when a
  dependency is let go on empty canvas and **Class** or **Package** is chosen, take no command of
  their own: send them as one `batch`, naming the kind and the diagram yourself, and a step
  refused rolls back every step before it. For a package on the diagram `D` of the package `P`,
  from the element `S` its node `N` shows:

  ```json
  {"label": "Add dependency", "steps": [
    {"command": "uml.package.add", "params": {"name": "Package 1", "parent": "P"}},
    {"command": "diagram.place", "params": {"diagram": "D", "element": "$0.id", "x": 300, "y": 240, "width": 240, "height": 148}},
    {"command": "diagram.add", "params": {"kind": "uml.structure", "element": "$0.id", "name": "Package 1"}},
    {"command": "uml.dependency.add", "params": {"client": "S", "supplier": "$0.id", "diagram": "D", "source": "N", "target": "$1.id"}}
  ]}
  ```

  `diagram.add` gives the new package its own diagram, its default from the start, as the window
  does. For a class, the first step is `uml.class.add` with `package` and `name`, its card 240 ×
  146, and there is no `diagram.add`. One Undo takes back the supplier, its card, a package's
  diagram, the dependency and its line. A reply larger than the control
  channel's 16 MiB is replaced whole by an error saying so. Reusing a dependency rather than
  repeating it is Archforge's rule, not UML's, which allows parallel dependencies; parallel
  dependencies loaded from earlier versions stay as they are. `element_remove` of a package
  removes, in the same step, every dependency whose client or supplier is that package or a
  package it takes along, with its lines, never moving that end onto another element;
  `relationships` counts them. A dependency a removed nested package holds between two elements
  that stay is handed up with the rest, and `diagram_disconnect` on a dependency's line keeps the
  dependency. `uml_relationship_reconnect` moves either end of a
  dependency onto another package or classifier of the model, in a project of packages alone too;
  an association's or a generalization's end still moves onto a classifier only. Moving the source
  moves the dependency to its new client's package in the same step; a new target leaves its owner as it
  is. Moving a classifier client to another package, or nesting it in a classifier elsewhere,
  takes the dependencies it is the only client of to its new package too. A dependency with more than one client or
  supplier, or a new end outside the model, is refused, and so is a reconnect that would keep an
  end that is no package or classifier, or is outside the model, naming that end's role: move that
  end instead. A reconnected dependency stays the same dependency, with its id, name and
  description, and its line follows on every diagram that shows the new end; a diagram that does
  not show it loses that line alone. One moved onto the end it has already is checked like any
  other move first, so a wrong end that stays, or a classifier client in no package, is still
  refused; once every check passes, it changes nothing in the model and adds no undo step, and
  like any reconnect it selects the dependency. Reconnecting a dependency needs `expected_revision`, as
  `inspect_document` gives it. This is a change from earlier versions: a call that reconnects a
  dependency without it, with null or with another revision, is now refused and changes nothing. Read the project
  again, check that the dependency's client and supplier are still the ones the move was planned
  for, as another change may have moved them, and only then retry with the revision it gives. The other relationships' ends move without it as
  before, left out or null, and only on that revision when it is given. Moving a dependency so that it joins one
  client to one supplier that another dependency alone joins already is refused, naming that
  dependency: the two are never merged into one, so select that one instead. Like the two ends and no dependency on itself,
  this is Archforge's rule, not UML's. `uml_relationship_rename` renames a dependency between packages in a project with no
  classifier.
- **Package imports**: `uml_package_import_add` makes the package `importing_package` import the
  package `imported_package`, with `visibility` `public` («import»: the imported members pass on
  to what imports the importing package) or `private` («access»: they stay with it); protected,
  package or any other word is refused before anything runs. It needs `expected_revision`, as
  `inspect_document` gives it, and is refused without it, with null or with another revision.
  Both ends are packages of the model: a classifier, a template parameter's own classifier (the
  `element` `uml_template_parameter_add` answers), a profile or a diagram is refused as the wrong
  end; a package outside the model, a removed package or an id of nothing is refused
  naming its parameter, as for a dependency; UML's own library and its metaclasses are refused
  as UML's own; and a package cannot import itself. The importing package holds the import; the new import is
  selected and is one undo step. It answers the import's `id`, `importing_package`,
  `imported_package` and `visibility`, with `outcome` and `candidates` as for a dependency. An
  import that already joins the importing package to the imported package, in that order, is
  reused, never repeated: this is a change from earlier versions, where each call added an import.
  The match is by the two packages' ids in that order, whatever the visibility: the other way
  round and a dependency of the same two packages are no match. Every check comes first, the
  revision included. With none, the import is added (`"outcome": "created"`, no candidates). With
  one, that one is answered as it is and selected (`"selected"`, it alone as the candidate):
  nothing in the model changes, no undo step is added, and its visibility stays as it is though
  the call asks for the other one, so read `visibility` in the answer and change it with
  `uml_package_import_set` when that is the aim. With several, as a project from an earlier
  version may hold, nothing changes and `id` is null (`"choiceRequired"`): call again with
  `existing` set to the id of the candidate to use. Each candidate has its `id`, an empty `name`,
  `importing_package`, `imported_package` and `detail` with its `visibility`, `public` or
  `private`, or null for one no import takes, which only a project edited by hand holds; such an
  import answers a null `visibility` too. An `existing` that was removed or changed since, or never
  joined the two, is refused under `existing`, naming the ids of those that join them now, and
  another is never picked in its place, as for a dependency. Reusing an import rather than
  repeating it is Archforge's rule, not UML's. To show the import on a diagram in the same call,
  add `diagram` with `source`, the id of the diagram's node that shows the importing package, and
  `target`, the node that shows the imported package, as for a dependency. An import added then
  gets its line there, and one Undo takes both back. One that joins the two already and that the
  diagram shows is selected with nothing changed and no undo step (`"selected"`), its line and its
  route as they are. One the diagram does not show gets its line there and nothing else
  (`"appearanceAdded"`), its visibility kept, as one undo step that takes back only the line.
  With a diagram, each candidate also has `shown`, whether the diagram showed it before the call.
  Nodes that do not show the importing and the imported package in that order, a node of another
  diagram, and `source` or `target` without `diagram` are refused as `diagram_connect` refuses
  them, and nothing changes. Without `diagram`, nothing is drawn. Show an import on a UML structure
  diagram also with `diagram_connect`, from the
  importing package's node to the imported package's, or with `diagram_connect_all`: a dashed line
  with an open arrow at the imported package, labelled «import» or «access», never translated, and
  with no name. A diagram shows an import once. `diagram_disconnect` on an import's line removes
  the line alone and keeps the import. `element_remove` of an import removes it alone, with its
  lines: both packages and their members stay. `element_remove` of a package removes, in the same
  step, the imports it holds and the imports of it, and those of every package it takes along, with
  their lines, never moving an end onto another package; a package a removed package hands up
  keeps its imports. `relationships` counts them. `uml_package_import_set` changes the import
  `relationship` in place, keeping its id: its `visibility`, its `importing_package`, which then
  holds it instead, and its `imported_package`, each left out kept, with the same checks as when
  adding; it needs `expected_revision` likewise, and answers the import's `id`,
  `importing_package`, `imported_package` and `visibility`, as `uml_package_import_add` does, with
  no `outcome` or `candidates`. When
  an end moves, its line stays on a diagram only when that diagram shows both its packages, and
  follows them there; a diagram that does not show both loses that line alone. A change that moves
  no end leaves its lines as they are. An import a project holds with an end that is no package
  of the model is refused under `relationship`, whatever the change, its visibility alone
  included, until that end is given as well. Moving it onto the two packages another import joins in the same direction is refused
  under `relationship`, naming that import by its id, and in the canvas's words by its packages
  as its line runs, Sales → Shared: the two are never merged into one, so select that one
  instead; the refusal names the kind, `package import`, or `package access` when that import
  is private, as one for a dependency moved onto another's ends names `dependency`. `uml_relationship_list` given `package` instead of `class`
  lists the package's imports, those it holds and those of it, each with its `kind`
  `package_import`, `importing`, `imported` and `visibility`, and its dependencies either way; give
  one of the two, never both.
- **Package merges**: `uml_package_merge_add` makes the package `receiving_package` merge the
  package `merged_package`: what the merged package holds is taken into the receiving package as
  UML's package merge says, while both stay as they are stored. It needs `expected_revision`, as
  `inspect_document` gives it, and is refused without it, with null or with another revision. Both
  ends are checked as an import's are: a classifier, a template parameter's own classifier, a
  profile or a diagram is refused as the wrong end; a package outside the model, a removed package
  or an id of nothing is refused naming its parameter; UML's own library and its metaclasses are
  refused as UML's own; and a package cannot merge itself. UML's merge rules about the two
  packages refuse it under `merged_package`, the message starting with the rule's id and naming
  the packages by their paths, `Model::Sales`: `merge.general.C1` when the merged package already
  merges the receiving one, directly or through other merges, naming the shortest such cycle the
  new merge would close, `Model::Shared → Model::Sales → Model::Shared`; `merge.general.C2` when
  the merged package holds the receiving one; and `merge.general.C3` when the receiving package
  holds the merged one, however deep. A refusal stays short however long the cycle: a path longer
  than 256 bytes keeps its end, the package's own name, after `…`, and a route longer than about
  2 KB keeps its first packages and the receiving package last, saying `… and N more packages`
  before it. Then every other merge rule is checked over the receiving package's merges with the
  new one among them, in one fixed order, `merge.general.C5` last: what the packages hold matched
  by name and metatype (`merge.package.C1`–`T2`; an association, usually unnamed, needs no name
  there, while an association class does, as a class), the general rules `C4`–`C8` and `T1`–`T13`,
  and the class, property, association, operation, enumeration and constraint rules, with
  `merge.integrity.dangling-type` for a type that refers to nothing. None of these rules refuses a
  merge: one that breaks a rule, or that stands beside a merge of the same package that breaks one
  already, is stored, and its answer says so (`status` `violations`, with the findings), so you
  can mend it with later edits. A check that reaches its limits, more than 256 levels
  of ownership or nesting or more than 2,000,000 units of rule work, refuses the merge typed
  `ResourceLimit`, with the `resource`, `depth` or `work`, the value the check would have
  `attempted` and the `cap`: a merge is never stored unchecked, and trying again reaches the same
  cap. Each refusal changes nothing and adds no undo step. The receiving package holds the merge;
  the new merge is selected and is one undo step. It answers the merge's `id`, `receiving_package`,
  `merged_package`, its `status`, the `total` of its findings and `findings`, the first page of
  at most 100 of them in the findings' order: by their first path, then by their `subjects`.
  The check covers all the receiving package's merges, so a violation of another of its merges is
  among them. `status` is `noViolations` when every rule could be evaluated and holds,
  `violations` when one is broken, and `notFullyVerified` when none is broken but one could not be
  evaluated, as a constraint's text, which is never evaluated, leaves `merge.constraint.C1` or
  `merge.property.C3` unresolved; the merge is stored in every case. Each
  finding has its `rule`, its `status` (`violation`, `unresolved` or `diagnostic`), `subjects`,
  the ids of what it is about, and their `paths` and `path_names`; `merge.general.C5` names the receiving package's
  merges, following the worst other finding. A pair of constraints two rules find, matching
  constraints of matching attributes, is listed once, as `merge.property.C3`'s. A merge
  that already makes the receiving package merge the merged package is reused, never repeated, as
  an import is, once every check a new merge meets has passed: with one, it is returned and
  selected (`"selected"`), with nothing changed and no undo step, its rules checked as the project
  holds them; with several, as a project from
  an earlier version may hold, nothing changes and `id` is null (`"choiceRequired"`), so call again
  with `existing` set to the id of the candidate to use; with none, the merge is added
  (`"created"`). Every result keeps the fields above and adds `outcome` and `candidates`, each
  candidate with its `id`, `name` (empty), `receiving_package`, `merged_package` and its `detail`,
  the merge's stored `status`, as `uml_relationship_list` gives it. An `existing` that was removed or changed since, or never joined
  the two, is refused under `existing`, naming the ids of those that join them now. To show the
  merge on a diagram in the same call, add `diagram` with `source`, the id of the diagram's node
  that shows the receiving package, and `target`, the node that shows the merged package, as for
  an import. A merge added then gets its line there, and one Undo takes both back. One that joins
  the two already and that the diagram shows is selected with nothing changed and no undo step
  (`"selected"`), its line and its route as they are. One the diagram does not show gets its line
  there and nothing else (`"appearanceAdded"`), as one undo step that takes back only the line,
  the merge staying. With a diagram, each candidate also has `shown`, whether the diagram showed
  it before the call. Nodes that do not show the receiving and the merged package in that order, a
  node of another diagram, and `source` or `target` without `diagram` are refused as
  `diagram_connect` refuses them, with nothing changed. Without `diagram`, nothing is drawn. A
  line is no part of what the merge rules read, so `status`, `total` and `findings` are the same
  with a diagram or without. Show a merge on a UML structure
  diagram also with `diagram_connect`, from the receiving package's node to the merged package's, or
  with `diagram_connect_all`: a dashed line with an open arrow at the merged package, labelled
  «merge», never translated, and with no name. A diagram shows a merge once.
  `uml_package_merge_set` changes the merge `relationship` in place, keeping its id: its
  `receiving_package`, which then holds it instead, and its `merged_package`, each left out kept.
  It needs `expected_revision` likewise, and the merge as changed is checked as a new one is,
  the merge itself not counted in the cycle it would close: turning it the other way round is
  allowed. Every other merge rule is then checked with the change made, a change of nothing too,
  and answered as for a merge added: a broken one is in `status` and `findings`, never a refusal,
  and only a check past its limits is refused (`ResourceLimit`). A refusal names the parameter
  of the end that moved, or `relationship` when none did,
  so a merge a project holds that breaks `merge.general.C1`, `C2` or `C3` is refused until a
  change mends it. An end that stays and is no package of the model is refused under
  `relationship` until that end is given as well. Moving it onto the two packages another merge
  joins in the same direction is refused under `relationship`, naming that merge by its id and,
  typed as `package merge`, by its packages as its line runs, Sales → Shared. It answers as
  `uml_package_merge_add` does for a merge added, without `outcome` and `candidates`; its lines
  follow its ends as an import's do, and a change of nothing adds no undo step.
  In short, both answer a merge stored with `status` `noViolations`, `notFullyVerified` or
  `violations`, and refuse, with nothing changed: a stale or missing `expected_revision` as
  `StaleRevision`; a wrong end as `WrongEnd`; a package merging itself as `Itself`; a cycle of
  merges or a package holding the other (`merge.general.C1`–`C3`) as `MergeViolation`, naming the
  packages; a check past its limits as `ResourceLimit`; a merge moved onto another's packages as
  `ConnectionExists`; and a stale `existing` as `StaleChoice`. No other merge rule refuses.
  When a merge has more than 100 findings, its answer adds `next_cursor`, and
  `uml_package_merge_findings`, a read-only tool, lists the rest. It takes the merge
  `relationship`, an optional `cursor` and an optional `page_size` from 1 to 100 (100 when left
  out), checks every merge rule over the receiving package's merges as the project holds them, as
  adding the merge does, and answers the merge's id as `relationship`, its `status`, the `total`,
  the page's `offset` in the findings' order, its `page_size` and `findings`, each as the merge's
  answer gives it, with `next_cursor` while more findings follow. Without a cursor it starts at the
  first finding; with the `next_cursor` of `uml_package_merge_add`, `uml_package_merge_set`,
  `uml_relationship_convert_apply` (in its `validation`) or an earlier page, it goes on where
  that left off, so the pages together list every finding once, in order. The last page has no
  `next_cursor`. Pass a cursor back exactly as it was given; its text means nothing to read. A
  cursor belongs to the model as it was when the cursor was given: after any change since, an undo
  or a redo included, or in another session, it is refused as `ExpiredResult` (the message starts
  `expiredResult:`), never answered with what the model holds now, so ask for the first page
  again. Text that is no cursor, a cursor cut short or changed, one of another merge and one past
  the findings are refused under `cursor`, and a `page_size` of 0 or over 100 is refused naming
  the range. The tool changes nothing and adds no undo step; a conversion's preview gives no
  cursor, as no project holds the merge it shows.
  `uml_relationship_list` given `package` lists its merges too, those it holds and those of it,
  each with its `kind` `package_merge`, `receiving`, `merged` and `status`: `notFullyVerified`,
  or `violations` for a merge a project holds that breaks `merge.general.C1`, `C2` or `C3`.
  `element_remove` of a merge removes it alone, with its lines: both packages stay.
  `element_remove` of a package removes, in the same step, the merges it holds and the merges
  of it, and those of every package it takes along, never moving an end onto another package; a
  package a removed package hands up keeps its merges. `relationships` counts them.
- **A package's effective contents**: what a package holds once its imports are taken in, its own
  elements and members, the imported ones, and the sources each comes from, is worked out in the
  background, as the window does it, so it is asked for, followed and cancelled rather than read
  at once, and then read a page at a time. These are control-channel methods of UML's,
  `uml.package.effective.request`, `.status`, `.cancel`, `.members`, `.findings` and `.sources`,
  each an MCP tool of the same name (`uml_package_effective_request`,
  `uml_package_effective_status`, `uml_package_effective_cancel`,
  `uml_package_effective_members`, `uml_package_effective_findings`,
  `uml_package_effective_sources`) and reachable with `call_app` and `archforge-cli app`. None of
  them changes anything, so a read-only session, a Chat conversation without Allow changes and a
  version in view may call them. `uml_package_effective_request` takes the package's id as
  `package` and answers at once with the request's number as `request`, its `context` (the
  project's and the package's ids, and the `history` and `revision` of the work, or the `version`
  shown, as its commit, while one shows: the request is about what the window shows) and its
  `state`: `pending` while the work runs, never an empty result; `ready` when the project already
  holds the result; or `failed`. Ask `uml_package_effective_status` with that `request` until it is
  `ready` or `failed`. Ready, it gives the receiving package's `path`, the result's `status`
  (`noViolations`, `notFullyVerified` or `violations`, from its imports' and merges' findings, a
  violation over anything unresolved; an element two packages' merges both make, met in one result
  under two names and given two different types there, has its type unresolved, with the finding
  `merge.integrity.conflicting-results`), its `counts` (`elements`, `members`, `relationships`, `findings`,
  `sources`) and `pages`, the handles of the first pages of its `members` and `findings`. Failed,
  it gives a `reason`, one word in every language, and a `message`:
  `resourceLimit` (the work would pass one of its caps, and asking again unchanged reaches it
  again), `deadlineExceeded` (it was unfinished after 10 seconds; asking again may finish),
  `cancelled`, `unresolvedNamespaceResolution` (the imports the package reaches give some of its
  members no one stable answer, so it has no effective contents), `invalidStoredModel` (the model
  shown is an invalid stored model, as `inspect_document` marks it, and still breaks the rules it
  names: the request fails at once and nothing runs, as the window's own request does; once those
  merges are corrected, asking again runs; or an element it would hold refers to a type the model
  does not hold, `merge.integrity.dangling-type`, never read as untyped) or `expiredResult` (the
  window came to show another revision or version before it was ready; ask again). The 10 seconds count
  on, and the work stops at them, whether or not anything asks. `uml_package_effective_cancel`
  stops a request while it is pending, which then reads `failed` with `cancelled`; it changes no
  model, revision or undo history, and one already answered stays as it was. The project works on
  one request at a time: a new one for another package, or the window asking for its own view,
  takes the place of the one pending. A `status` or `cancel` of a request the project no longer
  holds (never made there, replaced by a later one, or from before the project was replaced, as a
  branch switch replaces it) is refused, the message starting `expiredResult:`; ask again. Given
  `request` as well as `package`, `uml_package_effective_request` answers that earlier request as
  it stands, starting nothing again, while the project holds it for that package as the window
  shows it now, and refuses it as `expiredResult` otherwise. A `package` that is no package of the
  model shown is refused under `package`, and a parameter it does not take is refused naming those
  it takes.

  A ready request is read in pages of 1 to 100 entries (`page_size`, 100 when left out; any other
  size is refused). `uml_package_effective_members` gives the members of its elements (their
  attributes, operations and literals, own, imported and merged), by the path of what owns them,
  then by their sources' ids: each with its `names`, its `metatype` (`Property`, `Operation`,
  `EnumerationLiteral`), that owning `path`, its `origins` (`local`, `imported`, `merged`, any of
  them), `sources`, the ids of the model's elements it comes from, never one made up for it, and
  `pages.sources`, the handle of the first page of where those come from.
  `uml_package_effective_findings` gives its findings, each with its `rule`, `status`, `subjects`,
  `paths`, `path_names` and the revision it was read at. `uml_package_effective_sources`, given a member's
  `pages.sources` as `cursor`, gives each route by which one of its sources reaches the package:
  the source's id as `source`, its `package`'s id, its `path`, the revision it was read at and
  `route`, the ids of the imports and merges from the package asked for to the source's package,
  in order, empty for the package's own. Each takes the ready request as `request` and a `cursor`,
  the handle `status` gave, or the `next_cursor` of the page before, passed back as it was given;
  without a cursor, members and findings start at the first page. A page gives the `request`, the
  `total`, the `offset`, the `page_size`, its entries under `members`, `findings` or `sources`, and
  `next_cursor` while more follow. `complete` is false only when a cap of the work (its 2,000,000
  units, or 256 packages deep) cut a page of sources short: more routes may follow than `total`
  counts. With a `next_cursor` the routes go on from there; without one, the cap stopped them
  where they stand, and asking again stops at the same place. Pages are
  bound to what the result was worked out for: once the project no longer holds the request
  (replaced by a later one), shows another revision or version (an edit, an undo or a redo
  included), or no longer keeps its result, a page, and any cursor of it, is refused as
  `expiredResult`, never answered from newer work; ask again with
  `uml_package_effective_request`. A cursor of another request is refused the same way, and one of
  another list, a findings cursor given for members, is refused naming the cursor. A request
  still pending has no pages yet, and one failed has none, refused with its failure's reason.
- **Converting a relationship, previewed**: `uml_relationship_convert_preview` says what
  converting the ordinary dependency, package import or package merge `relationship` to
  `target_kind`, `dependency`, `package_import` or `package_merge`, would do, and changes nothing:
  it is a query, with no undo step and no new revision. A usage or another specialised dependency,
  and a dependency of several clients or suppliers, is no relationship it takes. The direction is
  kept: the client, the importing package and the receiving package stand for one another, and so
  do the supplier, the imported package and the merged package. `ends` gives each end's `id`, its
  `path`, the `role` it has and the role it `becomes`. A relationship is never converted to the
  kind it is (refused under `target_kind`, typed `SameKind`). An import and a merge join two
  packages of the model only, so a dependency with a class or another classifier at either end is
  refused under `target_kind` as the wrong end of the new kind, naming the end by its role. An
  import needs `visibility`, `public` or `private`, which is never assumed: left out it is refused
  (`VisibilityNeeded`); a dependency and a merge take none here, and one given is refused. A
  merge meets the merge rules about its two packages, refused as `uml_package_merge_add` refuses
  them (`merge.general.C1`, `C2`, `C3`); a check of its other rules that reaches a limit is refused
  under `target_kind` too (`ResourceLimit`), as adding the merge is. `final` gives the new relationship's fields: its `owner`,
  the end drawn from (the client's package for a dependency whose client is a classifier); a new
  dependency's `name` (empty), `name_expression` (null) and `visibility` (`public`, as
  `uml_dependency_add` leaves one); an import's `visibility`; a merge has none. `removed` lists the
  fields the old relationship has and the new kind has not, each with its `value`: a dependency's
  `name` when it has one, its `name_expression` by its id, and its own `visibility`; an import's
  `visibility`. `losses` says what it stops doing, each by its `loss` code and a fixed English
  sentence under `said`, never as a list of members: `importAvailability`, the imported members no
  longer available in the importing package, and for a public import `importReexport`, no longer
  passed on; `mergeContribution`, the merged package's contents no longer taken in, though no member
  is deleted. A dependency loses nothing beyond its fields. `validation` gives `status`, `total`
  and `findings`: `noViolations` for a dependency or an import. For a merge, new or reused, every
  merge rule is checked over the receiving package's merges as the model would hold them once the
  conversion is applied, as `uml_package_merge_add` checks them: `violations`, `notFullyVerified` or
  `noViolations`, the `total` of the findings and the first 100 of them, as adding the merge
  answers. A broken rule, one this conversion breaks or one a merge stored already breaks, never
  refuses the conversion: it is listed, and applied, stored. The merge a conversion makes has no id
  until it is applied, so the findings name it by the nil id, `00000000-0000-0000-0000-000000000000`;
  a merge reused is named by its own. `token` holds the `history` and `revision` the preview read, the
  preview's own number `preview`, which the session gives no other preview, and a `digest` of
  everything else it says, so the same preview has the same digest and any change to what it says
  gives another. `appearances` lists each diagram that shows the relationship, by its
  `diagram` id, `name` and owning `path`, ordered by path: the line `kept`, as `diagram_get` gives
  it with its waypoints, style and the labels it keeps, which stays and shows the new relationship
  with its route; `removed_labels`, each label of a slot the new kind has not (a dependency's name
  on an import's or a merge's line) with its place, offset and the `text` it shows; and `before`
  and `after`, the lines counted. `survivor_line`, `removed_edges`, `redirected_links` and `removed_links`
  are for the survivor reused in its place (below): its line beside the kept one removed, its note
  links moved onto the kept line (or removed for a note linked to both), and a diagram showing only
  it left as it is, `kept` null. A label of a text slot neither kind has is
  refused (`InvalidLabelSlot`), as is a relationship a diagram shows as more than one line
  (`DuplicateAppearanceIntegrity`, naming the lines); no line is created, and moving a line gives
  another `digest`.
  `comments` lists the comments the new relationship owns, each by its `comment` id with its `body`,
  `from` the `original` (moved over, the same comment) or the `survivor` (listed first).
  `references` lists every other reference to the relationship redirected to the new one, each by
  its `referrer` id and UML's name of the `field` (a comment's `annotatedElement`, a constraint's
  `constrainedElement`), with `joins_survivor` for one that lists the survivor already. A field the
  new kind cannot fill, as another dependency's `supplier` for an import or a merge, is refused
  (`UnsupportedReferenceMapping`, naming the referrer and the field). `applications` lists the
  stereotype applications kept with their values, each by its `application` id, its `stereotype`
  id and `name`, and the survivor's application it `joins`; a stereotype that extends no
  metaclass the new kind is, is refused (`InapplicableStereotype`), as is one the survivor carries
  with other values (`ConflictingStereotype`). Nothing is dropped, and a reference added or
  removed gives another `digest`.
  An existing relationship of the new kind that joins the same two ends in the same direction is
  reused in its place, never a parallel one made beside it (this product's rule, not UML's):
  `candidates` lists each, as `uml_dependency_add` lists its candidates, the ends named by the new
  kind's roles. `survivor` chooses one of them; one that is none of them (removed or reconnected
  since) is refused under `survivor` (`StaleChoice`), naming those that are. Left out or null, the
  only one is the survivor, and several are refused under `survivor` (`SurvivorNeeded`), naming
  them, as none is ever picked by its place or its name; with none, the conversion makes a new
  relationship. The answer's `survivor` is the one reused, as a candidate with its `action`,
  "Reuse existing and remove original", or null. `requested` gives the fields a new relationship
  would take (an import's `visibility` as given), `existing` the survivor's own (null without
  one), with its `owner`, and `final` the fields that result: a new one's as requested, or the
  survivor's own, a requested visibility left a draft. `final_visibility`, `public` or `private`,
  sets an import survivor's final visibility; one other than its own is listed under `changes`,
  each by its `field` with its `existing` and `final` value, and its own again gives the preview
  it had, `digest` and all. It is refused without a survivor and for a dependency or a merge.
  The survivor's lines, comments, references and stereotypes are those listed above, and a merge
  reused is checked with its receiving package's merges as `validation` says. Choosing another survivor gives another `digest`.
- **Converting a relationship, applied**: `uml_relationship_convert_apply` applies the conversion
  a preview listed, as one undo step. It takes the parameters the preview took (`relationship`,
  `target_kind`, `visibility`, `survivor`, `final_visibility`) and the preview's `token`. Before
  anything changes it previews again from those parameters: a `token` of another history (another
  session's, or an earlier opening's) or whose `digest` is not the new preview's, as the model
  changed what the preview says since it was read, is refused under `token` (`ReviewRequired`),
  with nothing changed and nothing recomputed and applied in its place; preview again and review
  that. An edit the preview does not say anything about, elsewhere in the model, leaves the token
  good. Every refusal the preview gives, it gives too. It makes the new relationship with a new id,
  joining the same two ends in the same direction, held by the end drawn from as `final` says, with
  the `final` values; moves onto it the `comments` (the same comments), the `references`, the
  stereotype `applications` and the lines `appearances` lists, each line kept with its route and
  style and its removed labels gone; and removes the original as `element_remove` removes it. The
  answer gives the new relationship's `id`, its `kind` and `mapping`, `{ "old", "new" }`, the
  original's id and the new one's, and its `validation`, checked as the model holds it now: the
  preview's, a new merge named by its id, which is what `uml_package_merge_add` answers for the same
  merge, with its `next_cursor` past the first 100 findings, which the preview never gives; the new
  relationship is selected. Undo gives the original back
  by its id with everything it had, and Redo the same new relationship by the same id. A preview
  that reuses an existing relationship of the new kind (its `survivor` not null, chosen or the only
  one) makes none: the survivor takes the `final` values the preview listed, its `changes` (an
  import's `final_visibility`) and nothing else, keeping its id, and the original's comments
  (after the survivor's own), `references` and `applications` move onto it, joining it where the
  preview says so: a reference with `joins_survivor` keeps the survivor alone, and an application
  that `joins` the survivor's goes, the survivor's own staying. Where both lines are drawn, the
  original's line, with its route and style, takes the survivor's place and the survivor's line in
  `removed_edges` goes, its `redirected_links` moved onto the kept line and its `removed_links`
  removed; where only the original's is drawn it shows the survivor; a diagram showing only the
  survivor stays as it is. The answer's `id` and `mapping`'s `new` are the survivor's, and the
  survivor is selected. Undo gives back both, the original by its id and the survivor with its
  previous values, every line with its route, and Redo the same result. A survivor removed,
  reconnected or changed since the preview changes what the preview says: the token is refused
  as `ReviewRequired` (or, for a `survivor` chosen that no longer joins the two ends, under
  `survivor` as `StaleChoice`, as the preview refuses it), and another relationship is never
  reused in its place. A `final_visibility` given for the only import offered, which is gone
  since, is refused as `ReviewRequired` too, though the preview read again refuses it under
  `final_visibility`.
  A token is applied once. Applying with a token an apply in this session used already, as a retry
  after an answer that was lost does, is refused under `token` (`PreviewSpent`) with the earlier
  answer's `old` and `new` ids, so the retry learns what it did, and nothing is applied again, also
  after Undo has given the original back; preview again to convert once more. The session keeps the
  numbers of its last 64 previews, each with its `digest`, and its last 64 tokens applied, and none
  once the project is closed: a token of an earlier opening or another session is refused as
  `ReviewRequired`. A token whose `preview` number the session did not give for its `digest` (one
  changed by hand, or another preview's, an applied one's included, which is never answered with
  that apply's ids), one older than the last 64 previews, and one applied so
  long ago that it is no longer among the last 64 applied are refused under `token`
  (`PreviewUnverifiable`) and never applied; preview again. Nothing of it is saved in the project.
  A `token` that lacks the `history`, the `preview` number or the `digest` a preview gives is
  refused under `token` (`PreviewTokenMissing`), and one left out by the engine as a missing
  parameter, nothing changed either way.
- **Visibility of packages and classifiers**: `uml_package_set` makes the package `package`
  `public` or `private` with `visibility`, and `uml_classifier_set` does the same for a class, an
  interface, an enumeration, a data type, a primitive type or an association class beside `final`
  and `leaf`. A public element is visible outside its owner, and a package that imports its owner
  takes it in; a private one is kept to its owner, so imports pass it by. Every package and
  classifier is public until it is set otherwise, and so is one a project from an earlier version
  holds; there is no third state, so to undo a private setting, set `public` again.
  Protected, package or any other word is refused before anything runs. A `visibility` left out
  keeps what the element has. `uml_package_set` needs `expected_revision`, as `inspect_document`
  gives it, and is refused without it, with null or with another revision; `uml_classifier_set`
  needs it whenever `visibility` is given, and without `visibility` checks it only when it is
  given, as before. A built-in type (`Integer`, `String`, `Boolean`, `Real`, `UnlimitedNatural`)
  stays public, and UML's own library and its metaclasses are refused as UML's own. Each change is
  one undo step; one to the visibility the element has already changes nothing and adds no step.
  Both answer the element's `id` and its `visibility`; `uml_classifier_set` answers `final` and
  `leaf` as well. `uml_class_get` gives a classifier's `visibility`, and `uml_package_list` each
  package's.
- **Constraints**: `uml_constraint_add`, `uml_constraint_set`, `uml_constraint_move` and
  `uml_constraint_show`, which shows a constraint on a UML structure diagram as braces or as a linked
  note. The expression is kept exactly as sent and never evaluated; an empty one, or an element
  outside the model, is refused. A constraint is removed with `element_remove`.
- **Qualifiers**: `uml_qualifier_add` qualifies one end of an association or an association class
  (`end` 0 or 1, the end whose class does the picking) with a name, a type and a multiplicity;
  `uml_qualifier_set` changes them, a field left out keeping its value; `uml_qualifier_move` puts
  one at another place among its end's. A name another qualifier of the end has, whatever the case,
  is refused. `uml_relationship_list` gives each end's qualifiers. A qualifier is removed with
  `element_remove`.
- **Templates**: `uml_template_parameter_add` gives a class, an interface or a data type a
  template parameter (`kind` class, interface, data-type, enumeration or primitive-type, an
  optional `constraint` and `default`, each a classifier's id or a built-in type's name), making it
  a template; `uml_template_parameter_set` changes one, a field left out keeping its value;
  `uml_template_parameter_move` puts one at another place; `uml_template_parameter_list` lists them
  with the bindings that use them, and `uml_class_get` gives them too. The kinds `value` and
  `operation` are refused as not supported yet, never turned into another kind. A name another
  parameter of the template has, whatever the case, a constraint of another kind and a default that
  does not fit are refused. A parameter's `element` types the template's own attributes,
  operations and parameters, and no other classifier's. A parameter is removed with
  `element_remove`, refused while a binding that stays uses it; the template's last parameter takes
  its signature along, and is refused while a binding that stays names the template. `element_remove` also
  refuses removing a generalization or a classifier when a parameter's default, or a binding's
  argument, would then no longer specialize the parameter's constraint. A parameter without a
  default is refused on a template a binding names, and so is clearing a default a binding
  relies on.
- **Template bindings**: `uml_template_binding_add` makes `bound` (a class, an interface or a data
  type) bind `template` (one of the same kind with template parameters), with `arguments`, an
  object mapping each parameter's name or id to a classifier's id or a built-in type's name; a
  parameter without a default needs one, and one left out uses its default.
  `uml_template_binding_set` changes the bound element, the template (its arguments given anew) or
  some arguments (`""` takes one back to its default); `uml_template_binding_list` gives a
  classifier's bindings (`binds`) and those to it (`bound_by`), each with its `label`, `«bind» <T ->
  Order, Key -> Integer>`, and every parameter's argument, `default` true where the default is
  used. An argument of another kind, one that does not fit the parameter's constraint, a template
  parameter's own classifier, a template of another kind, a second binding of the same template and
  a cycle of bindings are refused. Show it on a UML structure diagram with `diagram_connect` and its text
  with `diagram_label` (`kind` name). `uml_relationship_reconnect` moves its source to another
  bound element, or its target to another template whose parameters all have defaults.
  `element_remove` removes it with its substitutions; a classifier a binding uses as an argument,
  or as the default of a parameter it gives none, is refused, naming the binding, until that changes
  or the binding goes; removing the bound element or
  the template takes the binding along.
- **N-ary associations**: `uml_association_add_nary` joins three to 32 classes or interfaces in one
  association (`classes`, in order; a class given twice has two ends), each end named after its
  class and starting at `*`. On a UML structure diagram it is a diamond: `diagram_place` with the
  association's id, then `diagram_connect` from the diamond's node to each class's node with the
  end's id (or `diagram_connect_all`), all in one `batch` for one undo step.
  `uml_association_set_end` sets an end by its place among the ends; its role must differ from every
  other end's, and an n-ary end takes no aggregation. `uml_association_add_end`,
  `uml_association_reconnect_end` and `uml_association_remove_end` add, move and remove an end; a
  leg is drawn or kept only on the diagrams that show both the diamond and the end's class, and what
  the ends subset or redefine that a move or removal makes invalid is dropped and listed. Removing
  one of three ends is refused unless `binary` is true, which makes it an ordinary association
  between the two classes left. `uml_relationship_list` gives it with the kind `n-ary association`
  and all its ends.
- **Generalization sets**: `uml_generalization_set_add` groups generalizations to one general
  class, complete or incomplete and disjoint or overlapping; `uml_generalization_set_set` renames
  it, changes either flag, and adds or takes out members; `uml_generalization_set_place` puts its
  label somewhere on a UML structure diagram; `uml_generalization_set_list` lists the sets of the model, of
  a class or of a generalization. Generalizations to different classes are refused. A set is
  removed with `element_remove`, which keeps its generalizations; a set left with no member goes
  with its last one. A generalization in a set cannot be reconnected until it is taken out.
- **Actors**: `uml_actor_add` makes an actor, a role that somebody or something outside the system plays
  towards it, in a package, which it always needs. No two actors of one package share a name, whatever
  the case, while an actor may share a class's or that of an actor in another package.
  `uml_actor_rename` renames it, `uml_actor_move` puts it in another package with its id and its
  description, `element_describe` describes it, and `element_remove` removes it. Only a package holds
  an actor: a move to a class or a profile is refused, and so is one to a package that has an actor of
  its name. `uml_actor_list` lists one package's own actors, or without a package those of the whole
  model, each with its id, name, description, package and `path`: the names of the packages that hold
  it, from the root package down. `uml_package_list` counts each package's `actors`. An actor is no
  classifier here: given as a type, an object's classifier, an end of a relationship other than an
  association with a use case, an owner of a classifier, a constrained element or an element for a
  stereotype, it is refused, saying it is an actor.
  `diagram_place` shows it on a UML use case diagram as a stick figure with its name below, once on each
  diagram and on as many of them as needed; `diagram_get` gives its node with the actor's id as `element`
  and its name as `title`. `diagram_move`, `diagram_resize`, `diagram_style` and `diagram_arrange` change
  that one diagram, `diagram_unplace` takes the figure off it and keeps the actor, and a batch of
  `uml_actor_add` and `diagram_place` is one undo step. Every other kind of diagram refuses an actor.
- **Components**: `uml_component_add` makes a component, a system or a part of one that offers use cases, in a
  package, which it always needs. It shares the names of the package's classifiers: no class, interface,
  enumeration, data type, primitive type, association class or component there has its name, whatever the case.
  `uml_component_rename` renames it, `uml_component_move` puts it in another package with its id, its
  description, its use cases and its diagrams, `element_describe` describes it, and `element_remove` removes it
  with the use cases it owns and its diagrams; a use case it only offers stays. Only a package holds a component,
  and a component holds nothing but use cases. `uml_component_list` lists one package's own components, or without
  a package those of the whole model, each with its id, name, description, package, `path` from the root package
  down, `owned_use_cases` and `offered_use_cases`. `uml_package_list` counts each package's `components`.
  `uml_use_case_add` and `uml_use_case_move` take a component as the `owner`, `uml_use_case_subject_add` says that
  it offers a use case, and `diagram_add` makes a UML use case diagram of it. A component is no class here: given
  as a type, an object's classifier, an end of a relationship, an owner of a classifier, a template or an argument,
  a constrained element or an element for a stereotype or a skill, it is refused, saying it is a component. A UML
  structure diagram refuses a component.
- **System boundaries**: `diagram_place` shows a class or a component on a UML use case diagram as a system
  boundary, a rectangle with «class» or «component» and its name, 480 by 400 unless a size is given, once on each
  diagram and on as many of them as needed. `diagram_get` gives its node with the element's id as `element` and its
  name as `title`, and no rows. It lies behind the actors, the use cases, the notes and the lines of the diagram,
  whichever was placed first, and a larger boundary lies behind a smaller one. Placing one changes neither the owner
  nor the subjects of a use case drawn inside it, and no relationship of a class is drawn to it. A use case is inside
  the boundary that the middle of its ellipse is in, the smallest of them where one lies in another. `diagram_move`,
  `diagram_resize`, `diagram_style` and `diagram_arrange` change that one diagram; a move takes nothing along that
  stands inside it but what was placed with the boundary as its `parent`, and its size stays whatever the class gets.
  `diagram_unplace` takes the boundary off and keeps the element. The card of the same class on a UML structure
  diagram is a node of its own, with a place, a size and a look of its own.
- **Use cases**: `uml_use_case_add` makes a use case, a goal that the system lets its actors reach, in the
  `owner` it always needs: a package, a class, an interface, an enumeration, a data type, a primitive type,
  an association class, a component, an actor or another use case. A built-in type, a stereotype, an
  association that is no class and anything else is refused, saying what it is. No two use cases of one owner
  share a name, whatever the case. `uml_use_case_rename` renames one, `element_describe` describes it, and
  `element_remove` removes it with the use cases inside it. `uml_use_case_move` gives it another owner in one
  undo step and changes nothing else about it: its id, its description, its subjects and the use cases inside
  it stay. A move into itself, into a use case inside it, to an owner that has one of its name or to one where a
  stereotype inside it would lose its profile is refused.
  `uml_use_case_owners` lists every element that could own it, each `allowed` or with the `reason` why not.
  `uml_use_case_subject_add` and `uml_use_case_subject_remove` say which classes and components offer it, its
  subjects; they never change its owner, and a move never changes them. `diagram_place` and `diagram_move` never add
  one, so to draw a use case inside a system's boundary put `uml_use_case_subject_add` and the placement or the move
  in one batch. A subject stays while a diagram draws the use case inside its boundary: `uml_use_case_subject_remove`
  is refused then. It names up to ten diagrams, each with the node on it, and counts the rest. Move each node out with
  `diagram_move`, or take it off with `diagram_unplace`, first or in the same batch. `uml_use_case_list` lists the use
  cases of one owner, or without an owner those of the whole model, each with its id, name, description, owner,
  `path` from the root package down to its owner, subjects, extension points and extends, and under `includes` the id
  and the name of each use case it includes, with the id of that `include`.
  `uml_package_list` counts each package's own `use_cases`. A use case is no classifier here, as an actor is
  none, and it is refused in the same places, saying it is a use case.
  `diagram_place` shows it on a UML use case diagram as an ellipse with its name inside, 240 by 92 unless a size
  is given, once on each diagram and on as many of them as needed, whatever owns it; `diagram_get` gives its
  node with the use case's id as `element` and its name as `title`. `diagram_move`, `diagram_resize`,
  `diagram_style` and `diagram_arrange` change that one diagram, `diagram_unplace` takes the ellipse off it and
  keeps the use case, and a batch of `uml_use_case_add` and `diagram_place` is one undo step. Every other kind of
  diagram refuses a use case.
- **Actors that take part in use cases**: `uml_association_add` with an actor and a use case, either one as
  `from`, says that the actor takes part in the goal. It goes into the nearest package around the element given as
  `from`; its first end is always the actor's, whichever it was made from. One that a project has from elsewhere may
  start with the use case: `uml_relationship_list` gives the ends of each in their order. Each pair is associated
  once: a second time it is refused, with the id of the association there is. `name` names it, and `uml_association_set_end` gives an end
  a role and a multiplicity; the kinds `directed`, `aggregation` and `composition` are refused, and so is setting
  `navigable` or `aggregation` afterwards. `uml_relationship_reconnect` moves the actor's end to another actor and
  the use case's to another use case, in one undo step, and keeps the id, the name, the roles and the package.
  With the other end's new element as `other` it moves both in one edit: only the pair that results counts, so
  it works too where one of the two moves alone would make a pair that is associated already.
  `uml_relationship_list` takes an actor's, a use case's or a component's id as `class`, and lists a use case's includes and
  extends too, whichever end it is at. An actor with an actor, or with an interface, an enumeration, a data type or a primitive type, is
  refused as UML rules it out. A class or a component with an actor, and a use case with anything but an actor, is
  refused as Archforge makes none; those a project has from elsewhere are listed, renamed, moved and removed like
  the others, each end only onto an element of its own kind. Two associated use cases never get a subject in
  common: `uml_use_case_subject_add`, `uml_relationship_reconnect` and a batch as a whole are refused, naming both
  use cases and the subject. A UML use case diagram draws the association where it shows both ends:
  `diagram_connect` draws its line, `diagram_connect_all` every missing one, and `diagram_disconnect` takes a line off
  the diagram and leaves the association. `diagram_place` draws no line, so connect after it. An association of two use
  cases, which only a project from elsewhere has, is drawn too; one that ends at a class or a component is refused,
  saying so.
- **Use cases that include others**: `uml_include_add` says that the use case `including` always does what the use
  case `included` does, wherever the two are owned. Anything else at either end is refused, saying what it is. A use case
  includes another once: a second time it is refused, with the id of the include there is. None includes itself,
  directly or through others. The refusal then names the use cases on the shortest way back, such as *Reserve a book
  already includes Check availability through Find a copy*, and of more than four between them the first two, the
  last and how many more. Only includes count in this, neither extends nor generalizations nor associations.
  `uml_relationship_list` gives an include its two use cases as `including` and `included`, in place of `from` and
  `to`. `uml_relationship_reconnect` moves the `source`, the use case that includes, or the `target`, and with
  `other` both in one edit, judged without the include that moves. The include keeps its id and its description, and
  always belongs to the use case that includes. `element_describe` describes it and `element_remove` removes it; it
  goes with either use case too. A batch that would close a circle is refused as a whole. A circle, or a pair that is included
  twice, in a project from elsewhere stays until you move or remove an include of it. A UML use case diagram draws the include
  where it shows both use cases, as a dashed arrow: `diagram_connect` draws its line, from the use case that includes,
  `diagram_connect_all` every missing one, and `diagram_disconnect` takes a line off the diagram and leaves the include.
  `diagram_place` draws no line, so connect after it. A UML structure diagram refuses an include, saying so.
- **Objects**: `uml_object_add` makes an object in a package, named or anonymous, an instance of
  none or more of the model's classes, interfaces, data types, enumerations, primitive types or
  association classes, abstract and built-in ones among them; never a stereotype, which is applied
  instead, nor an association, whose instance is a link. Two objects of one package never
  share a name, whatever the case, while an object may share a class's. `uml_object_rename`
  renames it, or makes it anonymous with an empty name; `uml_object_move` puts it in another
  package; `uml_object_set` replaces its classifiers, refused while a slot one of them alone has
  holds a value, and while a link has the object at an end, or an object's value names it, as an
  instance of a type it would no longer be; a link object it leaves an object alone, its
  association class taken once its ends are cleared, loses its lines in the same step;
  `uml_object_list` lists a package's objects with their
  classifiers, and `uml_object_instances` a classifier's instances: the objects it classifies
  itself, not those of its subclasses, each with its header and package. An object is removed by
  `element_remove` with its slots, the links at it and every value that names it; a slot left
  without a value goes too.
- **An object's values**: `uml_slot_set` gives an object the `values` of one attribute its
  classifiers have, their own or an inherited one, private ones too. Name the attribute by its id,
  or by its name while one of them has it. Each value is text read by the attribute's type, as for
  a stereotype's property: no more than the multiplicity allows, each once while the attribute is
  unique. Fewer than the multiplicity asks for are taken, as an object says only what is known of
  it. `[null]` says that the attribute is null; `["null"]` is the text null. `uml_slot_clear` leaves
  the attribute out again. An attribute an object sets is not removed until it is cleared, and the
  object keeps a classifier that has it. The attribute may get another type, bounds or uniqueness:
  what its values then have wrong is a finding (**What a snapshot has wrong**). `uml_slot_list` lists every
  attribute an object may have a value for, with the classifier that owns it, its type, its
  multiplicity, whether it is inherited, and its values: null when none is set, and
  `{kind, text}` for a value made elsewhere that no text gives back, such as an OCL expression.
  Every edit elsewhere keeps such a value whole; setting the attribute replaces it. An attribute
  the object has a value for though its classifiers no longer have it comes last, with `slottable`
  false: clear it, by its id where an attribute its classifiers have shares its name, as that name
  names theirs.
- **An object as a value**: an attribute typed by a class, an interface or an association class
  takes objects as its `values`: instances of that type, of a class that specializes it or, for an
  interface, of a class that realizes it. Give each object by its id, or by its name, whatever the
  case, while one such object alone has it; an object without a name is given by its id. The value
  follows the object, so it says the object's name after a rename. `uml_slot_list` and
  `uml_slot_set` give such a value as `{id, name, value}`, the name being the object's header,
  `: Person`, when it has none, and `value` the id of the value itself; `id` gives it back, and
  `{"id": …}` alone keeps an object the attribute, or a
  link object's end, holds as it is, as it keeps a data value. Refused, each with its reason: a
  name or an id no object has, an id alone of an object the attribute does not hold, a name several have, another element, an object of another class, and one object twice in a
  unique attribute, by its id or its name. Text an older version kept for such an attribute is
  listed as `{kind, text}` until the attribute is set again. A default of such a type stays text.
- **A data type's value**: an attribute typed by a data type with attributes of its own takes a
  value field by field, `{"fields": {"street": "Crown Street 14", "city": "Springfield"}}`, each
  field named by its name, or by its id where two have the name, and given `values` as a slot is.
  A field typed by a data type takes such a value in turn. A field left out has no value. Setting
  the attribute again writes each value in place, so it and its fields keep their ids; a value
  given with its `id` keeps it at another place, as when the first of two is taken away, and
  `{"id": …}` alone keeps a value the attribute holds as it is, its fields untouched. Each value
  belongs to the one object that holds it: it goes with that object, its slot or the value itself,
  and is never shared. A refusal names where the value is, `ann.address.street`, as does a finding
  of `uml_object_findings`. `uml_slot_list` gives such a value as `{id, fields}`, `fields` keyed by
  name. Given that `id` as the `object`, `uml_slot_list` lists the value's fields in the order of
  the data type's attributes, and `uml_slot_set` and `uml_slot_clear` change one field. An object's
  card writes the value `address = (street = "Crown Street 14", city = "Springfield")`. An
  attribute or a data type a value sets is not removed until the value is cleared. A primitive type
  of the model's own keeps taking text.
- **An object's values on a diagram**: an object's card lists its values, `name = "Don"`, with `^`
  before an inherited attribute, and `uml_slot_set` makes a card that is too short high enough.
  `uml_slot_show_type` with `diagram`, `object`, `feature` and `show` has one diagram show the type
  of one value, `age : Integer = 42`, or hides it again. It is refused when the diagram does not
  show the object or the object has no value for the attribute. The choice is that diagram's alone;
  clearing the value ends it. Given a `diagram` that shows the object, `uml_slot_list` says for each
  attribute whether that diagram is set to show its type, as `type_shown`. The setting stays while
  the card is too short for the row.
- **A value drawn as a path**: `uml_slot_show_path` with `diagram`, `object`, `feature` and `show`
  draws the attribute's values that name objects the diagram shows as paths, or lists them on the
  card again (UML 2.5.1, Figure 9.32). A path is a solid line from the object's node to the named
  object's node, with an open arrow and the attribute's name there; the card then leaves that value
  out. Given a `value`, the id of one of its values, which `uml_slot_list` gives as `value` beside
  the object it names, it draws or takes off that value's path alone. The answer gives the `paths`,
  the ids of the edges drawn. In `diagram_get` each path is an edge whose `element` is the value's
  id, with `texts` `[null, "size"]`, the attribute named as the card's row names it, `Framed::size`,
  where the object has two attributes of one name. Given a `diagram`, `uml_slot_list` lists each
  attribute's `paths` on that diagram. `uml_slot_show_path` is refused, each with its reason, when
  no value asked for names an object the diagram shows, unless a merge left an edge of one there,
  which the call takes away, when the object has no such `value` for the attribute, for an end of a
  link object, which the link's line shows, and when the diagram does not show the object. Drawing a
  path changes only the diagram: no value changes, and one undo takes it back. `diagram_disconnect`
  on a path's edge takes it off the diagram and keeps the value. Where a path goes and its value
  stays, the node of the object that has the value grows on that diagram to show the row that comes
  back, and no other node does: with `show` false or `diagram_disconnect`, with the named object's
  node taken off, and with a package removed whose node holds the named object's node while the
  object itself is in another package. Removing the named object removes the value too, so no row
  comes back. A link object's node takes the size its rows ask, both ways. Each value's paths follow
  that value alone when `uml_slot_set` sets the attribute again: a value kept keeps the paths it
  had, wherever it is given in the list, so a path taken off stays off and a value removed beside it
  takes no other value's path. Of two values that say the same, give the one to keep as `{"id": …}`
  alone, with the value's own id, its `value` in `uml_slot_list` and its path's `element`; otherwise
  the first that says the same is kept. A value set to another object keeps its edge, with its id,
  labels and style, moved onto that object's node, or loses it where the diagram does not show that
  object; and a value added after another is drawn where the value before it is drawn. Clearing the
  attribute, or removing the object named or the object itself, takes the path too. A merge can
  leave a path's edge at another object's node than its value names, or two edges of one value: an
  edge at the wrong node is not drawn, its `texts` are null and no `paths` list it, until
  `uml_slot_show_path` or `uml_slot_set` on the attribute runs it to the right node, or takes it
  away where the diagram does not show the object named. Either leaves one edge of each value on a
  diagram, with the notes linked to the others linked to it. `diagram_connect` and
  `diagram_connect_all` never draw a path.
- **Links**: `uml_link_add` joins objects along an association, binary or n-ary, one object at
  each end: `ends` lists the objects by id in the order of the association's ends, or as
  `{end, object}` items, the end by its place from 0 or its id. Each object is an instance of its
  end's type, of a classifier that specializes it or, for an interface, of a class that realizes
  it; one object at several ends makes a link to itself. The link goes in the package given, or in
  the package of the object at its first end. A qualified end takes no qualifier value.
  `uml_link_reconnect` moves one end of a link, by its place, onto
  another object; `uml_link_list` lists links by package or by object, each with its association
  and the object at each end. A link is removed with its slots by `element_remove`; an association
  or an end a link has stays until the link goes. An association's link is never an object: it is
  not listed, counted or named as one.
- **Link objects**: along an association class, `uml_link_add` makes a link that is an object too.
  `uml_link_list` and `uml_object_list` both list it, under one id. `uml_slot_set` gives it values for
  the association class's attributes, and sets its ends as well. On a diagram `diagram_place` draws its
  card and `diagram_connect` its line; a card without its line lists the ends as rows.
- **Links on a UML structure diagram**: draw a link between two objects with `diagram_connect`, the
  link's id as `element`, from the node of the object at its first end to that of the object at its
  second. A link of three objects or more is a diamond: `diagram_place` with the link's id, then
  `diagram_connect` from the diamond's node to each object's node with the id of that end's slot. An
  end's slot is what the link holds there: `uml_link_add` answers with the link's `id` and its
  `slots`, in the order of the ends, and `uml_link_list` gives each end's `slot`. Or place the objects
  and the diamond and use `diagram_connect_all`, which draws every link between the objects that the
  diagram shows. `uml_link_reconnect` moves the link's line too, on every diagram that shows the new
  object, and takes it off the others. A link's line shows its association's arrows and diamonds and
  its ends' roles, and no multiplicity. A diagram writes the link's own name, `: frames`, while
  exactly one end it shows has a role or a mark, and, for a link between two objects, while the
  diagram draws a slot's path between those objects; a link object's line writes its name by the
  same rules where the diagram does not show its card. Nothing sets or keeps that name. The `title`
  of the diamond, or of the link's edge, in `diagram_get` is the name as drawn, and empty or null
  while none is.
- **What a snapshot has wrong**: `uml_object_findings`, a read-only tool, lists what objects and links
  have provably wrong against their classes. It takes an optional `package`, whose objects and links
  it lists with those of the packages inside it (the whole model when left out), and `cursor` and
  `page_size` as `uml_package_merge_findings` does. It answers `total`, `offset`, `page_size`,
  `findings` and, while more follow, `next_cursor`. Each finding has `rule`, `status`, `subjects`,
  `paths` and `path_names` as above, the object or the link first. The rules:
  - `object.slot.type`: a value that is not of its attribute's type;
  - `object.slot.upper`: more values than the attribute's upper bound;
  - `object.slot.unique`: one value twice, though the attribute is unique;
  - `object.slot.feature`: a slot of an attribute that no classifier of the object has, or that one of
    them redefines;
  - `object.slot.repeated`: several slots of one attribute;
  - `link.end.type`: an object at a link's end that is no instance of the end's type;
  - `link.end.upper`: objects that more links join to an end than its upper bound allows, listed with
    the end and the links. Links to the same object count as one where the end is unique;
  - `link.end.shape`: a link's end that does not name exactly one object: several slots, or one slot
    with no value, several values, or a value that is no object, as a file or a merge may leave it. An
    end without a slot is not given yet and is not listed. `uml_link_reconnect`, and `uml_slot_set` at a
    link object's end, set such an end whole, but refuse one of several slots, as `SlotRefused` with
    `EndShape`: at a link object's end `Clear`, as `uml_slot_clear` takes the slots away first, and at a
    plain link's `Redraw`, as no command clears it, so `element_remove` takes the link and
    `uml_link_add` makes it again. `diagram_connect` refuses the line of a binary link with such an
    end, as it lacks an end, and `diagram_connect_all` skips it. A leg drawn for such an end's slot
    stays its link's leg, and `uml_link_reconnect` moves it with the end; `diagram_connect` draws a new
    leg only for a slot that names one object;
  - `link.end.line`: a line of a link on a diagram that ends at the card of another object than its
    end names, or at any card, a note's too, where its end is not given yet, or at no card of its
    diagram at all, as a file may leave it at a card of another diagram or at another line, which no
    line can be drawn to; or a leg of a link of three ends or more that starts at another link's
    diamond. `uml_link_reconnect` onto the object the end names moves that end of it back, a leg onto
    its own diamond, and leaves a line it cannot move there, as the diagram shows no card of that
    object, as it is. Moving the other end keeps such a line, never takes it away. `uml_slot_clear` on
    a link object's end keeps its lines, their bends and their notes, listed here at that end until
    it is set again, which sets it as setting it directly from the object whose card the line is drawn
    at does: onto the new object's card, or away where the diagram shows none. While a drawn binary link's other end
    is misshapen, `uml_link_reconnect` and `uml_slot_set` set this end and leave the link's line as it
    is, with its bends and its notes, as it can join no cards yet; the line is listed here until that
    other end is set too, which moves it onto both ends' cards;
  - `object.value.type`: an object's own value, its `specification`, that is of none of its
    classifiers. `uml_object_set` refuses one, so only a file holds it.

  Each is a `violation`. The three type rules are `unresolved` where the model cannot tell: a value of a
  data type or of a primitive type of your own, an expression, an instance without a classifier.
  `object.slot.unique` is `unresolved` where only such texts repeat, as two alike may give two values, and
  `object.slot.upper` where the attribute has an upper bound and such a text among its values, as one
  may give no value or several. So `10 EUR` in an attribute of multiplicity 1 has both findings. The
  window shows no badge for those. A missing slot, a link's end's too, too few values or links, and an instance of a more
  specific class are never listed. No edit is refused for a finding.
- **Nested classifiers**: `uml_nested_add` makes a class, an interface, an enumeration or a data
  type inside a class, an interface or an association class; `uml_classifier_set_owner` moves any
  classifier under a package or a classifier, keeping its id, members, relationships and the types
  that use it, and refuses a cycle, an owner that owns no classifiers and a name the owner holds
  already, with the reason; only a class, an interface, an enumeration or a data type goes under a
  classifier, so a primitive type and an association class stay in packages, and a built-in type
  does not move at all; `uml_nested_list` lists what a classifier nests and
  `uml_classifier_owners` where a classifier may go, each owner allowed or with its reason.
  `uml_class_get` says a classifier's owner and what it nests. Removing an owner with
  `element_remove` removes what it nests.
- **Profiles and stereotypes**: `uml_profile_add` makes a profile in a package, the root package
  when none is named; `uml_stereotype_add` makes a stereotype in it, with the metaclasses it
  extends by UML's names (Class, Interface, Enumeration, DataType, Property, Operation,
  Association, Generalization, Package; any other is refused, saying a stereotype cannot extend it yet);
  `uml_stereotype_set` renames it, moves it to another profile or replaces what it extends;
  `uml_attribute_add` with the stereotype's id adds a property, typed by a primitive type, an
  enumeration or a data type; `uml_profile_apply` and `uml_profile_unapply` apply a profile to a
  package and take it away; `uml_profile_diagram` gives the profile's diagram, made the first time
  and filled with every stereotype, every metaclass they extend and the extension lines, what it
  showed already kept, as the window's Open profile diagram does. Unapplying,
  deleting, dropping an extension, moving a stereotype or moving what a use sits in is refused
  while elements use the stereotypes, the uses named; deleting a used element with
  `element_remove` removes its applications with it, and the applications on a removed package
  itself, on a dependency it takes along, on the other elements removed in the same call, on the
  relationships of a class that goes and, for a package with no parent, on everything it holds go
  with it and count as no use, as do those on the elements removed in the same call as a profile,
  a stereotype or a property whose values are set, and on their relationships. `uml_profile_list`, `uml_stereotype_get`, `uml_package_profiles`, `uml_profile_uses` and
  `uml_metaclass_list` read them; a profile or a stereotype is removed with `element_remove`.
- **Stereotypes applied**: `uml_stereotype_apply` applies a stereotype to an element (a classifier,
  an attribute or an association end, an n-ary association's ends included, which the window's
  Properties do not offer yet (their ids come from `uml_association_add_nary` or
  `uml_relationship_list`), an operation, an association, a generalization or a package)
  whose metaclass it extends, its profile applied to the element's package or a package
  around it, each stereotype once; `uml_stereotype_unapply` takes it off with its values, the
  stereotype kept; `uml_stereotype_set_value` sets one property's `values` as text, read by the
  property's type as a default is (a literal's name for an enumeration) and checked against its
  multiplicity, `[]` clearing them so the default shows; `uml_stereotype_show_values` turns a UML
  structure diagram's values compartments on or off; `uml_stereotype_list_applied` reads an element's
  stereotypes with every property's values, `set` telling a value set from a default, and
  `uml_stereotype_applicable` every stereotype with whether it applies and why not. Removing a
  literal a value names, retyping a property whose values are set or giving it a multiplicity a set
  value breaks is refused, naming the value.

Ask it in your own words, for example: *"Add a table Invoice to the Shop schema with an id
primary key and a foreign key to Order."* The table appears on screen as the agent adds it.

## A walkthrough: the Commerce platform

This walkthrough builds a small shop's UML model through agent access, one tool call at a time, in
the order an agent makes them: the packages *Sales*, *Shared* and *Operations* under the root
package *Commerce platform*, a class or two in each, the lines between them, and what *Sales* holds
once its imports are taken in. Each step names the tool and the parameters it is given, and shows
what Archforge answers. An id is written as the name of what it names in angle brackets, such as
`<Sales>`. Each parameter is described in the entry of [What the agent can do](#what-the-agent-can-do)
that the step names, and `describe_command` gives one command's parameters.

Start with a new project named *Commerce platform* and an agent connected to it (see [Connecting an
agent](#connecting-an-agent)). A command's tool is named after the command's id, with each dot and
hyphen made an underscore: the tool `uml_package_import_add` runs `uml.package-import.add`. With
`--compact`, call `execute_command` with the command's id instead.

### 1. Read the revision

`inspect_document` answers what is open, with the `history` and the `revision` of the model. A
command that takes `expected_revision` needs those two as `{"history": h, "revision": r}`. Read them
just before such a call: every change moves the revision on.

### 2. Make the packages and their diagrams

1. `uml_model_root`, with no parameters, answers the root package's id:
   `{"result": {"id": "<Commerce platform>"}, "undo": "Make the root package"}`. The root package
   is named after the project, and is made only when there is none.
2. `uml_package_add` with `name` Sales and `parent` `<Commerce platform>` answers the new
   package's id. Add Shared and Operations the same way.
3. `diagram_add` with `kind` `uml.structure`, `element` `<Commerce platform>` and `name` Commerce
   platform makes the root package's diagram. Make one for each package the same way. A package's
   first UML structure diagram is its default from the same undo step on: `uml_package_default_get`
   with `package` `<Sales>` answers `"state": "bound"` with the ids of the binding and of Sales's
   diagram. See **A package's default diagram**.

### 3. Add classes and attributes

`uml_class_add` with `package` and `name` adds Order and Customer to Sales, Money and
CurrencyConverter to Shared, and Shipment and Warehouse to Operations. `uml_attribute_add` gives
Money the attribute `amount` of `type` Real, and Order `total` of `type` `<Money>`.

### 4. Show several packages and their classes on one diagram

`diagram_place` with `diagram` `<Commerce platform diagram>`, and `element` `<Sales>`, `<Shared>`,
`<Order>` and `<Money>` in turn, each with its `x` and `y`, answers each new node's id. The root
diagram now shows two packages and a class of each; every element stays in its own package. See
**Packages on a UML structure diagram**.

### 5. Add dependencies, and read the outcome

1. `uml_dependency_add` with `client` `<Order>`, `supplier` `<Money>`, `diagram` `<Commerce
   platform diagram>`, `source` `<Order's node>` and `target` `<Money's node>` adds the dependency
   and its line as one undo step:

   ```json
   {"result": {"candidates": [], "id": "<Order → Money>", "outcome": "created"}, "undo": "Add dependency"}
   ```

2. The same `client` and `supplier` again, now with `name` *pays in*, add nothing. The dependency
   there is comes back selected, as the only candidate, with no undo step and its name unchanged:

   ```json
   {"result": {"candidates": [{"client": "<Order>", "detail": {}, "id": "<Order → Money>", "name": "", "supplier": "<Money>"}], "id": "<Order → Money>", "outcome": "selected"}, "undo": "Add dependency"}
   ```

   `undo` names the step that Undo would take back, here still the first call's.
3. Place Order and Money on Sales's diagram too, and call again with that `diagram` and their two
   nodes. That diagram shows both classes but not the dependency, so only its line is added:
   `"outcome": "appearanceAdded"`, the candidate with `"shown": false`.
4. `client` `<Sales>`, `supplier` `<Shared>` and `name` *Pricing lookup*, with the root diagram and
   the two packages' nodes, add a dependency between two packages: `"outcome": "created"`.

A fourth outcome, `"choiceRequired"` with `id` null, comes only when several dependencies join the
two already, as a project from an earlier version may hold. Call again with the chosen candidate's
id as `existing`. See **Dependencies**.

### 6. Add a new supplier in one batch

In the window, a dependency let go on empty canvas makes its supplier there. An agent sends the
same as one `batch`, as the entry **Dependencies** describes. Here Shipment, shown on Operations's
diagram by the node `<Shipment's node>`, comes to depend on a new package, Carriers:

```json
{"label": "Add dependency", "steps": [
  {"command": "uml.package.add", "params": {"name": "Carriers", "parent": "<Operations>"}},
  {"command": "diagram.place", "params": {"diagram": "<Operations diagram>", "element": "$0.id", "x": 400, "y": 40, "width": 240, "height": 148}},
  {"command": "diagram.add", "params": {"kind": "uml.structure", "element": "$0.id", "name": "Carriers"}},
  {"command": "uml.dependency.add", "params": {"client": "<Shipment>", "supplier": "$0.id", "diagram": "<Operations diagram>", "source": "<Shipment's node>", "target": "$1.id"}}
]}
```

The answer gives each step's result in order under `results`, the last
`{"candidates": [], "id": "<Shipment → Carriers>", "outcome": "created"}`, and the one undo step,
`"undo": "Add dependency"`. One `undo` takes all four steps back. When a step is refused, every
step before it is rolled back too, and the error names the step:
`the batch was rolled back: step 1: uml.dependency.add failed: target: the node does not show the relationship's second end`.

### 7. Import a package, then change the import

1. Read the revision, then call `uml_package_import_add` with `importing_package` `<Operations>`,
   `imported_package` `<Sales>`, `visibility` private and `expected_revision`. Operations now has
   access to Sales: Order and Customer are available in Operations, which passes them on to no
   package.

   ```json
   {"result": {"candidates": [], "id": "<Operations → Sales>", "imported_package": "<Sales>", "importing_package": "<Operations>", "outcome": "created", "visibility": "private"}, "undo": "Add package import"}
   ```

2. The same call with `visibility` public, at the revision read again, answers
   `"outcome": "selected"` with `"visibility": "private"`: the existing import is reused and keeps
   its visibility.
3. `uml_package_import_set` with `relationship` `<Operations → Sales>`, `visibility` public and the
   revision read again changes it in place: the answer gives the import with
   `"visibility": "public"`. See **Package imports**.

### 8. Merge a package

1. `uml_package_merge_add` with `receiving_package` `<Operations>`, `merged_package` `<Shared>` and
   `expected_revision` stores the merge and answers what UML's merge rules found:

   ```json
   {"result": {"candidates": [], "findings": [], "id": "<Operations merges Shared>", "merged_package": "<Shared>", "outcome": "created", "receiving_package": "<Operations>", "status": "noViolations", "total": 0}, "undo": "Add package merge"}
   ```

2. Shared merging Operations would close a cycle of merges, so that call is refused, naming the
   cycle:
   `merged_package: merge.general.C1: the merge would close a cycle of merges, Commerce platform::Shared → Commerce platform::Operations → Commerce platform::Shared; a package never merges itself, directly or through others`.
3. `uml_package_merge_set` with `relationship` `<Operations merges Shared>` and
   `receiving_package` `<Commerce platform>` is refused as well, because the root package holds
   Shared:
   `receiving_package: merge.general.C3: the receiving package holds the merged package (Commerce platform → Commerce platform::Shared); a package cannot merge a package it holds`.
   Turning the same merge round with `uml_package_merge_set`, so that Shared merges Operations,
   would be allowed: it is then the only merge between the two, and closes no cycle.

`uml_package_merge_findings` with the merge's id lists its findings a page at a time. See
**Package merges**.

### 9. Change a dependency into an import: preview, then apply

1. `uml_relationship_convert_preview` with `relationship` `<Pricing lookup>`, `target_kind`
   package_import and `visibility` public changes nothing. It answers what the conversion would
   do: `ends`, Sales's role `client` becoming `importing_package` and Shared's `supplier` becoming
   `imported_package`; `final`, `{"owner": "<Sales>", "visibility": "public"}`; `removed`, the
   dependency's `name` and its own `visibility`; `losses`, empty; `appearances`, the root
   diagram's line, kept, with its name label under `removed_labels`; `validation`,
   `noViolations`; and the `token`, such as
   `{"digest": "2bcfc44cd6b20ec4", "history": 1, "preview": 1, "revision": 32}`.
2. `uml_relationship_convert_apply` with the same `relationship`, `target_kind` and `visibility`,
   and that `token`, applies it as one undo step, and the new import is selected:

   ```json
   {"result": {"id": "<Sales → Shared>", "kind": "package_import", "mapping": {"new": "<Sales → Shared>", "old": "<Pricing lookup>"}, "validation": {"findings": [], "status": "noViolations", "total": 0}}, "undo": "Apply relationship conversion"}
   ```

   Undo gives the dependency back, by its id.
3. The same token sent again is refused, naming what it did, and nothing is applied twice:
   `token: this token was applied already, <Pricing lookup> becoming <Sales → Shared>; a token is applied once, so nothing was changed; preview again to convert once more`.

When the model changes what the preview says before the apply, as renaming the dependency does, the
apply is refused:
`token: the preview this token was read with is not what converting the relationship does now: the model changed what it says, or the token is another session's; preview it again and review that`.
Preview again, check the answer, and apply with the new token. See **Converting a relationship,
previewed** and **Converting a relationship, applied**.

### 10. Read what Sales holds once its imports are taken in

1. `uml_package_effective_request` with `package` `<Sales>` answers at once with
   `"state": "pending"` and the request's number, such as `"request": 1`.
2. `uml_package_effective_status` with `request` 1, asked again while it reads pending, then
   answers `"state": "ready"`, with `"path": "Commerce platform::Sales"`,
   `"status": "noViolations"`, the `counts`, among them `"members": 2`, and `pages`, the cursors
   of the first pages.
3. `uml_package_effective_members` with `request` 1 and `pages.members` as `cursor` gives both
   members: Order's `total`, with `"origins": ["local"]`, and Money's `amount`, with
   `"origins": ["imported"]` and `"path": "Commerce platform::Shared::Money"`. Each has its own
   `pages.sources`.
4. `uml_package_effective_sources` with `request` 1 and `amount`'s `pages.sources` as `cursor`
   gives the one route that brings it: `"path": "Commerce platform::Shared::Money::amount"`,
   `"package": "<Shared>"` and `"route": ["<Sales → Shared>"]`, the import of step 9.

These calls only read. After any change to the model, a page is refused, its message starting
`expiredResult:`; ask again with `uml_package_effective_request`. See **A package's effective
contents**.

### 11. Remove what is no longer needed

`element_remove` with `ids` `["<Operations → Sales>"]` removes the import alone, and both packages
stay:

```json
{"result": {"bindings": 0, "moved_diagrams": 0, "moved_elements": 0, "relationships": 1, "removed": 1}, "undo": "Remove"}
```

`element_remove` of `<Shared>` moves Money, CurrencyConverter and Shared's diagram up to Commerce
platform, then removes Shared. Its default diagram's binding, its card on the root diagram and the
two relationships at it go with it: Sales's import of Shared, with its line, and Operations's merge
of Shared. The dependency of Order on Money stays, since both its ends stay:

```json
{"result": {"bindings": 1, "moved_diagrams": 1, "moved_elements": 2, "relationships": 2, "removed": 6}, "undo": "Remove"}
```

The root package is never removed: `ids: the model's root package holds the whole model and stays`.
See **What a removal answers**.

## Rebuild the specification's object diagrams

This is how an agent builds the five figures of [Walk through five object
diagrams](05-uml-class-model.md#walk-through-five-object-diagrams), UML 2.5.1's Figures 9.28 to 9.32.
Each figure is one `batch`, so one `undo` takes it back. This one is Figure 9.30, two objects and a
link, and runs as it stands:

```json
{"label": "Figure 9.30", "steps": [
  {"command": "uml.package.add", "params": {"name": "Figure 9.30"}},
  {"command": "diagram.add", "params": {"kind": "uml.structure", "type": "object", "element": "$0.id", "name": "Figure 9.30"}},
  {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Person"}},
  {"command": "uml.association.add", "params": {"from": "$2.id", "to": "$2.id"}},
  {"command": "uml.association.set-end", "params": {"association": "$3.id", "end": 0, "role": "father"}},
  {"command": "uml.association.set-end", "params": {"association": "$3.id", "end": 1, "role": "son"}},
  {"command": "uml.object.add", "params": {"package": "$0.id", "name": "Don", "classifiers": ["$2.id"]}},
  {"command": "uml.object.add", "params": {"package": "$0.id", "name": "Josh", "classifiers": ["$2.id"]}},
  {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$6.id", "x": 60, "y": 90, "width": 200}},
  {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$7.id", "x": 440, "y": 90, "width": 200}},
  {"command": "uml.link.add", "params": {"association": "$3.id", "ends": ["$6.id", "$7.id"]}},
  {"command": "diagram.connect", "params": {"diagram": "$1.id", "element": "$10.id", "source": "$8.id", "target": "$9.id"}}
]}
```

The others start the same way, with a package, an object diagram, the classes and their objects. They
differ in what the objects get, and `diagram_get` says whether it worked:

| Figure | After the classes and the objects | `diagram_get` answers |
|---|---|---|
| 9.28 | `uml_object_set` with `specification` *S. Crown Street*, before `diagram_place`, so that the card has room for it | `title` `streetName : String = "S. Crown Street"` |
| 9.29 | `uml_slot_set` for each attribute and, after `diagram_place`, `uml_slot_show_type` for *streetNumber* | `title` `myAddress : Address`, `rows` `streetName = "S. Crown Street"` and `streetNumber : Integer = 381` |
| 9.30 | `uml_link_add`, then `diagram_connect` | `title` `Don : Person` and `Josh : Person`; an edge with `texts` `["father", "son"]` and no `title` |
| 9.31 | `uml_slot_set` of *size*, with the id of *medium* in `values` | `title` `: Window` with `rows` `size = medium`, and `title` `medium : Area` |
| 9.32 | the same and, after `diagram_place` for both objects, `uml_slot_show_path` with `show` true | `title` `: Window` without `rows`; an edge with `texts` `[null, "size"]` |

Figure 9.28's object is a *String*, a built-in type that is in the model once an attribute uses it.
`uml_type_list` gives its id, and so does that attribute's `type` in `uml_class_get`.

## When a call is refused

A refused call changes nothing and adds no undo step. A command's error starts with the command
and the parameter it is about, such as
`uml.package-import.add failed: imported_package: a package cannot import itself`. A value that
the parameter check refuses before the command runs gives the error alone, as in
`the parameter "visibility" must be one of public, private`. The effective-contents calls start
theirs with the parameter, as in `request: expiredResult: …`.

Inside, Archforge gives most refusals a typed reason, so that the window can say it in your
language. The table names them as the code does, such as `StaleRevision`. An agent does not
receive that name. It reads the sentence, and a word in two places: the `reason` of a failed
effective-contents request, and the start of a message such as `expiredResult: …`. Archforge's
design sorts what can go wrong into the kinds below; two of them are answers, not refusals. The
table gives the reasons of each kind and what to do.

| Kind | `Reason` names | Example | What to do |
|---|---|---|---|
| `invalidEndpoint` | `WrongEnd`; `UmlOwn` for UML's own library and metaclasses. An id of nothing, or of an element outside the model, has no typed reason. | `imported_package: <Order> is a class; a package import here joins packages only` | Give an end the relationship joins: a package for an import or a merge, a package or a classifier for a dependency. |
| `selfRelationship` | `DependsOnItself` for a dependency; `Itself` for an import, a merge or a conversion. | `supplier: a class cannot depend on itself` | Choose another end. |
| `duplicateChoiceRequired` | None: the answer's `outcome` is `choiceRequired`, with `id` null. `StaleChoice` for an `existing` or a `survivor` that does not join the two ends; `SurvivorNeeded` for a conversion with several candidates and none chosen; `ConnectionExists` for a change onto the two ends of another relationship of the kind. | `existing: <Order> is no dependency from Order to Money; those that do now: <Order → Money>` | Send one of the ids named as `existing` or `survivor`. For `ConnectionExists`, select the relationship named instead: the two are never merged. |
| `invalidVisibility` | None for a visibility other than public or private, which the parameter check refuses; `VisibilityNeeded` for a conversion to an import without one. | `visibility: a package import is public or private; give its visibility, which is never assumed` | Send `public` or `private`. |
| `mergeViolation` | `MergeViolation`, for `merge.general.C1` (a cycle of merges), `C2` (a package merging one that holds it) or `C3` (a package merging one it holds); the message starts with the rule and names the packages by their paths. | `merged_package: merge.general.C3: the receiving package holds the merged package (…)` | Choose packages that neither hold each other nor close a cycle of merges. The other merge rules never refuse: they come back as findings. |
| `unresolvedChecks` | None: not a refusal. The merge is stored, with `status` `notFullyVerified` and findings whose `status` is `unresolved`. | `"status": "notFullyVerified"` | Read the findings: they name the rules that could not be checked, such as one that would read a constraint's text. |
| `invalidBinding` | `InvalidBinding`, `NoDiagramYet`, `NotOwnDiagram`, `DefaultDiagramOf`, `ParentDefaultUnsound`; for a default diagram's replacement, `OneReplacement`, `ReplacementIsRemoved`, `ReplacementNotNeeded`, `NotReplacement`. | `package: the package Sales has no UML structure diagram yet, so none opens; make one for it with diagram.add first` | Make a diagram with `diagram_add` or choose one with `uml_package_default_set`, as **A package's default diagram** says. |
| `stalePreview` | `ReviewRequired`, `PreviewSpent`, `PreviewUnverifiable`, `PreviewTokenMissing`. | `token: this token was applied already, … becoming …` | Preview again and apply with the new token. After `PreviewSpent`, the conversion was applied already: its message names the old and the new id. |
| `unsupportedReferenceMapping` | `UnsupportedReferenceMapping`, refusing a conversion: another element refers to the relationship through a field the new kind cannot fill. | | Change the reference named first; it is never dropped. |
| `duplicateAppearanceIntegrity` | `DuplicateAppearanceIntegrity`, refusing a conversion: a diagram shows the relationship as more than one line. | | Remove the extra lines named first. |
| `invalidLabelSlot` | `InvalidLabelSlot`, refusing a conversion: a line has a label that neither kind has. | | Remove the label named first. |
| `resourceLimit` | `ResourceLimit`, refusing a merge, a change of a merge, a package move or a conversion; `resourceLimit` as a failed request's `reason`. | | Make the change smaller: the same change reaches the same limit again. |
| `deadlineExceeded` | `DeadlineExceeded`, as a failed request's `reason`. | | Ask again; it may finish. |
| `cancelled` | `Cancelled`, as a failed request's `reason`. | | Ask again when you need the result. |
| `invalidStoredModel` | `InvalidStoredModel`, as a failed request's `reason`. | | Remove a merge of each cycle, and each merge between packages that hold each other, as `inspect_document` lists them under `invalid_stored_model`. |
| `unresolvedNamespaceResolution` | `UnresolvedNamespaceResolution`, as a failed request's `reason`: a cycle of imports has no one stable answer. | | Change the imports of the cycle so that it settles on one. |
| `expiredResult` | `ExpiredResult`; the message starts `expiredResult:`. | `request: expiredResult: request 3 was resolved for another revision or version than the project shows now; …` | Ask for a new request, or for the first page again. |

Some refusals belong to none of these kinds:

- `StaleRevision`: `expected_revision` left out, null or not the model's revision, as in
  `expected_revision: the model is at revision 28 of history 1, not revision 1 of history 1; read the project again and retry`.
  Read the project with `inspect_document`, check that what the call was planned for still holds,
  then retry with the revision it gives.
- `NameTaken`: a name its owner holds already, whatever the case, as in
  `name: there is a package named Sales already`.
- `ShownAlready`: the diagram shows the element already, as in
  `element: the diagram shows this element already`.
- `NotAtEnd`: a `source` or `target` node that does not show that end, as in
  `source: the node does not show the relationship's first end`.
- `SameKind`, `InapplicableStereotype` and `ConflictingStereotype`, which a conversion gives, as
  **Converting a relationship, previewed** describes.

## The Generate handoff

To have an agent generate something from the model, such as SQL DDL for a schema:

1. Select a schema, table, class or diagram (or none, for the open diagram).
2. Open **Generate…**: ⇧⌘G (Ctrl+Shift+G), **File ▸ Generate…** in the menu bar, or **Generate…** in a
   table's or class's right-click menu.
3. Choose the output, **SQL DDL** with its dialect or **Documentation**. The dialog lists the export
   skills that apply, where each comes from, and which one overrides another.
4. Choose **Copy request** and paste it to your agent. The request names the MCP resources the
   agent reads and the model's revision.

<!-- picture: workspace-generate light | The Generate handoff: what it is from, the output, the export skills and the request for the agent -->

The dialog itself changes nothing and generates nothing: the agent does the generating, in its own
window. If the model changes after you copy the request, the dialog says so; copy it again so the
agent reads the current revision.

## A small example to try

1. Build the ER model of [A first ER model](04-er-model.md).
2. Add a skill on the project named *DDL conventions*: *"Write PostgreSQL. Name constraints
   pk_<table> and fk_<table>_<column>."*
3. Select the schema *Shop*, open **Generate…**, keep **SQL DDL**, and copy the request to your
   connected agent.

Expected result: the agent reads the schema and the skill through agent access and answers with
`CREATE TABLE` statements for *Customer* and *Order*, their primary keys, and a foreign key from
*Order* to *Customer*, named as the skill says. Archforge's model is unchanged.

Next: [Help and support](08-help-and-support.md).
