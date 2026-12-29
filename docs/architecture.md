# Architecture

How Bruh is built and where each thing goes. All cargo and script commands run from the root of the repository.

## The idea

Bruh has no model and no server of its own. It starts the command-line program you already have (Claude Code, Codex, OpenCode and others), with your session, and puts a window, a character, tools and order around it.

```mermaid
flowchart LR
  desktop["apps/desktop: the window"] --> core["crates/core: the engine"]
  core --> cli["Claude Code, Codex, OpenCode..."]
  cli -- "Bruh's tools" --> desktop
  desktop --> ui["crates/ui: shared look"]
  desktop --> system["crates/system: music, notices, keychain"]
  desktop --> hands["crates/hands: mouse, keyboard, screen"]
  desktop --> voice["crates/voice: calls and dictation"]
  desktop --> figure["crates/figure: the character"]
  link["crates/link: encrypted line"] --> desktop
  phone["apps/ios and apps/android"] --> link
```

Three rules hold the rest up:

1. **Logic does not draw.** `crates/core`, `crates/papers`, `crates/code` and `crates/diagram` know nothing about windows. They are tested without opening one.
2. **The window only shows.** What is going on lives in `Desk` (`crates/core/src/desk.rs`). The window reads it and asks it for changes.
3. **Slow work runs on another thread.** Each turn has its own, and nothing slow happens while the state is held.

## The folders

| Folder | What it is | Needs a window |
| --- | --- | --- |
| `apps/desktop` | The Mac and Windows app, in Rust with [GPUI](https://gpui.rs) | Yes |
| `apps/ios` | The iPhone app, in SwiftUI. See its [README](../apps/ios/README.md) | Yes |
| `apps/android` | The Android app, in Kotlin and Compose. See its [README](../apps/android/README.md) | Yes |
| `apps/web` | The product page, in Vite and React | Browser |
| `crates/core` | Conversations, clients, worktrees, git, goals, automations, inbox | No |
| `crates/ui` | What every screen is made of: theme, controls, icons, motion, glass and tooltips | Yes |
| `crates/figure` | How Bruh moves and how he is drawn | No |
| `crates/hands` | See the screen, point, click, type and open | No |
| `crates/voice` | Calls, dictation and reading aloud | No |
| `crates/system` | Music, sounds, notices, keychain, usage limits, shell, simulator | No |
| `crates/papers` | Read PDF, Excel, Word and PowerPoint files, and find research papers | No |
| `crates/code` | Code highlighting, the same on the computer and the phone | No |
| `crates/diagram` | Read and lay out Mermaid diagrams | No |
| `crates/lang` | The words of the app in Spanish, English and Chinese | No |
| `crates/link` | The encrypted line between the computer and the phone | No |
| `crates/computer` | The agents' computer: an isolated Linux machine with a live screen. Mac only. See its [README](../crates/computer/README.md) | No |
| `bridges/android-jni` | The Java bridge that lets the Android app use `crates/link`. Its own cargo workspace | No |
| `bridges/whatsapp` | A separate program that keeps the WhatsApp line open | No |
| `services/relay` | An optional Cloudflare Worker to reach your computer from outside without Tailscale. See its [README](../services/relay/README.md) | No |
| `tools/marks` | Prepares logos and backgrounds for the phone apps when they build | No |
| `tools/recordings` | Scripts that record the animations of the docs | No |
| `tools/sounds` | A script that records the interface sound styles | No |

Outside those folders:

- `vendor/`: patched copies of GPUI. Each change carries a comment that starts with `Bruh:`. [NOTICE](../NOTICE) lists them.
- `scripts/`: build, package and check.

## A message, from start to end

1. The field in `apps/desktop/src/typing/` hands over the text and the attachments.
2. `crates/core/src/desk/talk.rs` saves it in the conversation. If a turn is already running, it passes it to the model or keeps it waiting.
3. `crates/core/src/desk/brief.rs` gathers what the model has to know: the folder, the rules, what is remembered and the connectors.
4. `crates/core/src/clients/` starts the client's program and translates what it says into one set of words: text, steps, questions and permissions.
5. `crates/core/src/desk/turn.rs` notes it down, and `apps/desktop/src/speech/` draws it as it arrives.
6. When it ends, `crates/core/src/snapshot.rs` compares the folder with how it was before. That gives the changes and the undo button.

When the model uses one of Bruh's tools (find a file, play a song, point at something), its client runs `bruh-native mcp`. That talks to the open app through a local door (`crates/core/src/door.rs`).

## Inside the engine

`crates/core/src/desk.rs` defines the state and its settings. What is done with it is split up. Paths are relative to `crates/core/src/`.

| File | What it handles |
| --- | --- |
| `desk/talk.rs` | What is said in a conversation |
| `desk/turn.rs` | A turn, from start to end |
| `desk/brief.rs` | What the model is told in each turn |
| `desk/forks.rs` | Going back and forking |
| `desk/threads.rs` | Child threads born from a conversation |
| `desk/copies.rs` | Worktree copies and comparing them |
| `desk/light.rs` | When an idle copy drops what it built |
| `builds.rs` | Cloning files and build output, and sharing the compilers |
| `desk/ship.rs` | Goals, commit and pull request |
| `desk/autofix.rs` | Taking a pull request to where it can be merged |
| `desk/starts.rs` | What starts by itself |

## Inside the window

Paths are relative to `apps/desktop/src/`.

| Folder | What it draws |
| --- | --- |
| `room/` | The window and the settings pages |
| `sides/`, `outputs/`, `review/`, `terminal/`, `simulator/`, `web/`, `computer/` | Side bars and panels |
| `speech/`, `cards/`, `math/` | Replies: text, steps, tables, charts, formulas |
| `typing/` | The message field and its menus |
| `canvas/` | The canvas |
| `crew/`, `inbox/`, `links/`, `pulls/` | Agents, inbox, connectors and pull requests |
| `tunes/`, `notch/` | Music and the notch |
| `scenery/`, `landscape/` | Backgrounds and welcome |
| `float/`, `face/`, `stage/` | Bruh outside the window and how he holds on to it |
| `callcard/` | The card of a live voice call |
| `usage/` | Plan limits |
| `remote/` | What the phone sees and asks |

A file such as `rage.rs` with a `rage/` folder beside it is one module: the file says what it is and the folder holds its parts.

## The data

Data lives outside the program:

- On a Mac: `~/Library/Application Support/Bruh Native`.
- On Windows: `%APPDATA%\Bruh Native`.

`BRUH_NATIVE_HOME` points the app at another folder, and tests always set it.

A saved format only grows. New fields get a default value, so a newer version keeps reading what was saved before.

## Where to put something new

- **Can it be decided without a screen?** In `crates/core`, with a test beside it.
- **Does it talk to the operating system?** In `crates/system` or `crates/hands`, with a Mac and a Windows version.
- **Is it a control, a colour or a movement that any screen could use?** In `crates/ui`. It must not know about conversations, agents or files.
- **Is it visible in one area?** In the folder of `apps/desktop/src/` that already draws that area.
- **Is it a text?** In Spanish in the code, with its translation in `crates/lang/words/`. A test fails if it is missing.
- **Is a file over about a thousand lines?** It is probably two things by now.

## More detail

- [generated-ui.md](generated-ui.md): the blocks a model can draw in the chat and how a document is cited.
- [windows.md](windows.md): building for Windows and what does not exist there.
