# Features

What Bruh does, area by area. See [architecture.md](architecture.md) for how it is built and [windows.md](windows.md) for what differs on Windows. The pictures show the app in Spanish; it also speaks English and Chinese.

Bruh is at version 0.0.1. It is early, it is not signed by Apple or Microsoft, and it does not update itself. Shortcuts below are the Mac ones; on Windows, read Ctrl for ⌘ unless the [table](#shortcuts) says otherwise.

## Chat

![Bruh takes a request, shows its steps and replies when the tests pass](images/features/chat.webp)

- Steps appear as the model works: what it thinks, reads, edits and runs. Each one opens. **Settings → General → Show the process** controls how much you see. With **Group the steps**, on from the start, all the work of an answer is one line with its time, and what the model says on the way is inside it. The code it reads or writes goes by in a window that says which file it is. When a command takes long, Bruh runs over a terminal in that window; click to jump.
- What you type while a model is working reaches it without stopping the task.
- **Side question** (`/side`) asks something without stopping the task or adding to it.
- On a reply you can **Go back here** or **Fork from here**. Split the window to follow two conversations.
- A model can suggest a child thread for work outside your request. It starts only if you open it, and comes back with a report.
- Drag a conversation to the message field, or name it with **@**, so that the model reads it, writes to it or waits for it to finish before going on.
- **Plan first** makes the model ask what only you can decide, then waits for you to apply the plan.
- Type `@` and pick **Goal** to say what must be true. You can add a command that has to pass.
- Replies can draw [maps, charts, cards, timelines, diagrams and questions](generated-ui.md).
- Conversations started in Claude Code or Codex can be copied in with **Settings → Projects & Git → Bring in conversations**.
- **⌘ K** searches threads, actions, settings, agents and pull requests, also among what is archived.
- The **tasks** of an answer are a small pill over the message field. Click it to see each step, what was done for it and how long it took.
- **Threads**, in the sidebar, has all your conversations with filters. Mark one as resolved and it folds away until something new arrives.

## Models

![The model picker](images/features/models.webp)

Bruh runs the command-line clients you have installed and signed in to. It needs at least one.

| In the picker | Program | In a project |
| --- | --- | --- |
| Claude | `claude` | Edits and runs commands in its folder |
| ChatGPT | `codex` | Edits and runs commands in its folder |
| Gemini | `agy` (Antigravity) | Edits and runs commands in its folder |
| Grok | `grok` | Edits files, does not run commands |
| Devin | `devin` | Edits files |
| OpenCode | `opencode` | Edits files; meant for query commands only (see [SECURITY.md](../SECURITY.md)) |

Cursor is recognised only in read-only mode and is not in the model picker.

- Change model and effort without losing the conversation. Keep your favourites, each with its effort, at the top of the picker.
- **Compare models**: type `@` in a new chat to send one question to up to four at once.
- When a service is busy or the net fails, Bruh asks again and says which try it is. What you had in the queue behind a task that failed is held until you send it.
- Long conversations are summarised. **Settings → General → Compact the context** changes when. Going back to a long one after more than an hour says how much will be read again and offers to compact it first.

## Agents

![Picking agents with @](images/features/agents.webp)

- An agent has a name, a face, a role, a model, a folder, a personality and permissions. Create one by hand or from a template.
- Call it with `@name` inside a sentence. It reads what was said, answers there and can keep working in its own chat.
- Each agent can have its own skills, apps and daily token limit.
- An agent can ask another for help. The helper has no more permissions than the one asking.
- Agents can be in a **group**. One of them answers and shares out the work; the others work in the group and not in their own chat. The group has its own memory, and **Environment** shows what each one does, the files it is changing and its subagents. It also says who needs you, who waits for whom and what each one answered last.
- A group can have a **goal** that all of them read, and share one isolated computer with its sessions and files. Who leads it can bring in another of your agents, or let one go; unless it has full access, it asks you first.
- Groups can use a **cloud computer**, with your own [InstaBox](https://instabox.sh) account. The first agent that needs it asks for your key in a card. The free plan has one machine, so groups take turns of up to 10 minutes when others wait, and who leads a group can pause everybody else for one analysis; **Environment** says who has it and lets you resume. Bruh reads the plan from your account: with a paid one each conversation or group has its own machine and nobody waits.
- When a model needs a password or a key it asks for it in a **private card**. The model never sees it: it gets the path of a file only you can read, which is deleted when the turn ends.
- Agents, groups and threads keep what is **pending** from one turn to the next, and set an **alarm** to come back to something. You see both in **Environment**, and what waits for you is marked with a hand. With **Rounds** on, an agent or a group goes back to its list by itself. With nothing open it spends nothing, and after 12 starts in a row with no word from you it waits; what you asked to be repeated goes on.
- Hide the bar and they stay in a notch at the left edge of the chat, the ones at work first and the groups after a line. Under the pointer it opens as a dock.
- `/swarm` shares a goal among several subagents with limits you set: how many at once, how many in all and how much they can spend.
- A model can split big work among subagents that run in parallel. **Settings → General → Subagent limit** caps them.

## Permissions

![The permissions menu of an agent](images/features/permissions.webp)

| Mode | What it does |
| --- | --- |
| **Read only** | Reads and answers, changes nothing |
| **Ask** | Asks before each change and command |
| **Automatic** (default) | Asks before deleting, sending, paying, pushing code or leaving the safe zone |
| **Full access** | Asks only before paying. No safe zone |

- Change the mode next to the **+** in the chat. An agent can also follow **As in the chat**.
- To use the mouse and keyboard, Bruh asks once per app in each task.
- Automatic relies on a list of dangerous actions, and a list can miss a case. [SECURITY.md](../SECURITY.md) says what is and is not protected.

## Running tasks

![Tasks grouped by what they need](images/features/running.webp)

- **Running** shows who needs you, who is working, what is waiting and what finished. Answer, stop or hand a task to someone else from there.
- With **Settings → General → Resume on launch**, a task cut off by closing Bruh is taken up again.
- On a Mac, the notch area also shows work in progress and pending permissions.

## Review and Git worktrees

![Changes in one column and in two](images/features/changes.webp)

- After a reply that edits files, you see what changed. Read it in one column or two, select lines, comment or ask about them.
- **Undo** reverts one reply without touching the rest. Undo copies live outside your project's Git. Files over 24 MB are not kept, so they cannot be undone.
- A task can work in its own **worktree**, on its own branch. **Merge into project** brings the work back and removes the copy.
- Once the branch of a worktree is merged, from Bruh, the terminal or GitHub, the worktree and its branch are removed. One with work that is not merged stays. The ones made in a terminal or by an agent go too, an hour after the last thing done in them, unless they are locked or keep files that git ignores and no tool makes again.
- If another conversation is changing the same folder, Bruh asks before it begins: a worktree of its own, or the same folder.
- The bar over the message field has the branch, what is not committed and the commits to push (↑) and to pull (↓). Its button is always the next step: commit, push, pull, update from the main branch or open the pull request. The arrow beside it has the rest, and the message is written from what changed.
- Updating a branch rebases it when only you have it, and merges when it is already on the server. If there are conflicts it stays as it was, and you can ask the agent to resolve them.
- On a Mac a new worktree starts as a clone of the project's files, so it takes little space until things change.

## Pull requests

- The **Pull requests** page gathers those of all your projects, grouped by what they wait for. It works with your GitHub session.
- Clicking the link of a pull request, in an answer, a message or a mail, opens it on that page, even if its repository is in no project. Right-click it to open it on GitHub, or turn off **Open pull requests in Bruh** in Settings to always go there.
- **Review with an agent** and **Fix with an agent** hand the work to your agents. The review agent can comment, merge, request changes or close on GitHub, so read its permissions first.
- Your own approve, comment, merge and close buttons ask before acting.
- **Fix automatically** handles failing checks, review requests and conflicts. It stops after three tries and never merges by itself.

## Terminal

![The terminal beside the chat](images/features/terminal.webp)

- **⌘ J** opens a terminal with your own shell, with tabs, in the same window.
- Command blocks in a reply can be run there with a button.
- **Settings → General → Talk from the terminal** lets any terminal speak with your agents, groups and threads while Bruh is open: `bruh-native chat` lists them, `bruh-native chat <who> <message>` waits for the answer, and with no message it is a conversation. It is off at first, because any program of your user could then write to them. Permissions are still answered in Bruh.

## Browser and design mode

![Design mode marks a button and opens its properties](images/features/browser.webp)

- The built-in browser opens your local pages (such as `localhost:3000`) and, if you type them, any https page.
- When your project has a web (Astro, Next.js, Nuxt, Vite, React, Angular and others, or a plain `index.html`), **Environment** and the start of the browser have a button to launch it: it installs what is missing, starts its server and opens it at `localhost`.
- **Point** lets you choose an element, comment it, or try changes to text, colour, size and spacing. A button takes it to the message field, where you go on writing before you send it. Nothing changes in your files until then.
- Models can read the page and your comments. **Settings → Computer control** turns browser use off or blocks sites.
- A model can also turn on an Android emulator, or an iPhone simulator on a Mac with Xcode, and tap through your app.
- On a Mac with Apple's [`container`](https://github.com/apple/container), agents can use an isolated Linux computer. It asks before it looks like they will buy, publish, send or delete. That check can be fooled by an innocently named button.

## Canvas

![A canvas with a page design](images/features/canvas.webp)

- Turn the canvas on with its button beside the permissions in the message field, or with **⌘ L**. The conversation stays at the left and the canvas takes the rest. It can also fill the window, with the chat small over it.
- Ask in the chat. The model looks things up first if it needs to, and then draws: the page fills in as the model writes it, and named cursors (design, images, video, texts…) show which part each one is on.
- Each turn that changes something leaves a version of the whole canvas. Go back to any of them from the canvas.
- Pages, mobile screens, components, notes, images and videos live on the same canvas. Pick one element and say what changes. Link screens to try a prototype.
- Export as HTML, TypeScript or Swift. Checking that the Swift compiles needs Xcode.
- Images and videos are made through your connected services (such as ChatGPT, Gemini, Grok or Google Flow) and may cost credits. A simple video editor joins clips and exports them; on Windows it has no fades.
- **Google Flow** is experimental. Google offers no official way to use it from another app, so it may stop working.

## Files and citations

![A citation opens the document at the right place](images/features/documents.webp)

- Attach up to 10 files to a message. Models get the text of Word, Excel, PowerPoint and PDF files.
- Images, audio, PDF, spreadsheets and code open inside the chat.
- **Results**, in the side panel, keeps everything the conversation made, grouped by type and with its versions. Compare two, go back to one or ask for a change.
- Document citations open the file at the right page or cell, with the text highlighted.
- The **Documents** panel searches every document of the project at once and opens each result at its place. Scanned pages are read too.
- Ask for a spreadsheet to be filled in: the cells are proposed in the sheet, and the file changes only when you press **Apply**. You can write in the cells too.
- **Bruh Science** looks for related research papers and writes references in styles such as APA, Chicago, Vancouver or BibTeX. Check them before you use them.

## Automations

![Creating an automation](images/features/automations.webp)

- Run an agent at a set time, every so often, or when a check fails, a pull request arrives or an issue arrives on GitHub.
- It reports **Only in Bruh**, or through Messages on a Mac. It can stay quiet when there is nothing new.
- It works in the background: the chat of its agent only gets what it found, and one line for the times in a row with nothing new.
- **Automations run with full access: they do not stop to ask.** Write them with that in mind.
- Local ones need the computer awake and Bruh open. Timed Claude agents can run in your Claude account instead, so they work with the computer off. Those cannot report through Messages.

## Voice

![A live call with Bruh](images/features/voice.webp)

- Dictate, say "Hey Bro", or press **⌥ Space** to talk live.
- Live calls need your own Phonic or Gemini key and send your voice to that service. Phonic stores conversations. On Gemini's free tier, Google may use and review them.
- Replies can be read aloud (**Settings → Voice & Sounds**).

## Music and the notch

![Music, work in progress and a permission in the notch](images/features/notch.webp)

- On a Mac, what you ask to hear plays inside Bruh with its own YouTube Music page. It also controls Spotify and Apple Music.
- Lyrics, cover colours, listening history, and Bruh dancing to the beat. Lyrics from lrclib.net are fetched only if you turn that on.
- On a Mac, the notch holds the song, running agents, permissions and files you drag to it. It only remembers where the files are.
- When several tasks run at once, the ones that wait for you or failed always keep their row. Once all are over, a card says in a sentence what the last one came to, without paths, keys or addresses.

## Inbox

![The inbox with a drafted reply](images/features/inbox.webp)

- **⌘ I** gathers what your agents need, plus mail and Slack (through your connectors, using your plan), WhatsApp, and Messages on a Mac.
- Bruh can draft a reply. You send it.
- Linking WhatsApp inside Bruh uses an unofficial program. WhatsApp's terms do not allow it and your number could be blocked.

## Connectors and skills

- Use the Gmail, Drive, Calendar, Notion and other connectors or MCP servers you already set up in Claude or ChatGPT. Choose which each agent may use.
- Type `/` to use an installed skill.
- **Memory** keeps what you tell it about yourself. Read or delete it in **Settings → Memory**.

## Passwords

- **Settings → Connectors & passwords** imports a CSV from Apple Passwords, 1Password, NordPass, Chrome or Bitwarden into the system keychain. The CSV is not encrypted, so delete it afterwards.
- You decide for each site whether an agent may sign in: **Never**, **Ask** or **Always**. **Always** also applies to automations. The agent never sees the password.

## Limits

![The limits panel](images/features/limits.webp)

- For Claude, ChatGPT and Gemini, Bruh shows how much of each plan is used and when it renews, as their own programs report it.
- For other clients it counts only what you do in Bruh.
- It warns you before you run out. When a client has no quota, you can hand the task to another model or agent. **Settings → General → Continue when the quota is back** resumes it by itself.

## Phone apps

- Pair an [iPhone](../apps/ios/README.md) or [Android](../apps/android/README.md) app with a one-time code. You build these apps yourself.
- Follow agents, answer permissions, review changes, send tasks and dictate.
- The line is encrypted, with no account or server. It works on the same network, with Tailscale, or through [your own relay](../services/relay/README.md). The computer must be awake.
- Phone notices can arrive late or not at all.

## Appearance

<img src="images/bruh.gif" width="160" alt="Bruh moving">

![Backgrounds](images/features/backgrounds.webp)

- **Settings → Background**: scenes, gradients, colour themes or your own picture, with blur and grain.
- **Settings → Avatar**: Bruh's shape, palette, texture, size and position.
- **Settings → General**: light or dark, language, font, icons, corners, zoom (75 to 150%), how wide the chat is, how the sidebar is laid out, what Return does and how code is read. The classic design is there too.
- Animation respects the system's reduce motion setting.

## Shortcuts

Change them in **Settings → Shortcuts**.

| Action | Mac | Windows |
| --- | --- | --- |
| Open or close the chat (from any app) | ⌥⌘B, or ⌃⌥B if taken | Ctrl+Alt+B |
| Open or close Music (from any app) | ⇧⌥⌘B | Ctrl+Shift+Alt+B |
| Talk (from any app) | ⌥ Space | Alt+Space |
| Show or hide Bruh (from any app) | ⇧⌥ Space | Shift+Alt+Space |
| Attach the active window (from any app) | ⌃⌥⌘V | Ctrl+Shift+Alt+V |
| New chat | ⌘N | Ctrl+N |
| Search everything | ⌘K | Ctrl+K |
| Previous conversation | ⌃Tab | Ctrl+Tab |
| Stop the response | ⌘Esc | Ctrl+. |
| Archive conversation | ⌘D | Ctrl+D |
| Back / forward | ⌘[ / ⌘] | Ctrl+[ / Ctrl+] |
| Agents or threads in the sidebar | ⌥S | Alt+S |
| Sidebar / right panel | ⌘B / ⇧⌘B | Ctrl+B / Ctrl+Shift+B |
| Canvas / inbox | ⌘L / ⌘I | Ctrl+L / Ctrl+I |
| Changes / terminal | ⇧⌘D / ⌘J | Ctrl+Shift+D / Ctrl+J |
| Settings | ⌘, | Ctrl+, |

## Data and privacy

- Conversations, agents and settings are kept on your computer, **unencrypted**: `~/Library/Application Support/Bruh Native` on a Mac, `%APPDATA%\Bruh Native` on Windows.
- Bruh has no server of its own, no analytics and no crash reports.
- What you type goes to the client you choose, under its own data policy. When Bruh looks at your screen, the picture and text go to that model.
- Some features call other services: image search (Openverse, Wikimedia Commons), music covers and recommendations (iTunes, Spotify, YouTube), and model prices and scores (artificialanalysis.ai).
- **Companion**, which warns about errors on screen, is off by default. With Claude Haiku it sends Claude a picture of the window.
