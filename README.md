<p align="center">
  <img src="docs/images/logo.png" width="96" alt="">
</p>

<h1 align="center">Bruh</h1>

<p align="center">A desktop companion for the coding agents you already use.</p>

<p align="center">
  <a href="docs/features.md">Features</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="docs/architecture.md">Architecture</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/chat-dark.webp">
  <img src="docs/images/chat-light.webp" alt="A Bruh conversation with an agent">
</picture>

Bruh puts Claude Code, Codex and other command-line agents in one native app for Mac and Windows. It uses the accounts and plans you already have. There is no Bruh account, no Bruh server and no analytics.

> [!WARNING]
> Bruh is at version 0.0.1. Expect bugs and changes. There are no signed downloads yet, so you build it yourself.

## What you get

- **One place for every agent.** Give each one a name, a role, a model, a folder and its own permissions. Call them with `@name`.
- **Work in parallel.** Each task can run in its own Git worktree. See who is working, who is waiting and who needs you.
- **Review before you keep.** Read the changes, comment on lines, or undo a single reply.
- **Pull requests.** See the ones from all your projects and hand a review or a fix to an agent.
- **Tools around the chat.** Terminal, browser with a design mode, canvas, automations, voice and document citations.
- **Your phone as a remote.** Follow work and answer permissions from iPhone or Android over an encrypted link.
- **A character.** Bruh lives on your screen, reacts to the work and dances to your music.

The [feature guide](docs/features.md) covers each one, with pictures.

## Works with

| Agent | Needs |
| --- | --- |
| Claude | [Claude Code](https://code.claude.com/docs) (`claude`) |
| ChatGPT | [Codex CLI](https://github.com/openai/codex) (`codex`) |
| Gemini | Antigravity (`agy`) |
| Grok | `grok` |
| Devin | `devin` |
| OpenCode | [OpenCode](https://opencode.ai) (`opencode`) |

You need at least one installed and signed in. They do not all have the same abilities: [see the differences](docs/features.md#models).

## Get started

**On a Mac** (macOS 14 or later). You need Xcode 27, Rust 1.95 or later and Python 3.

```sh
git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
scripts/build.sh
open ~/Library/Caches/bruh-build/native/"Bruh Native.app"
```

**On Windows.** You need Rust 1.95 or later, the Visual Studio C++ build tools and Python 3.

```powershell
git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
.\scripts\build.ps1
```

The first build takes several minutes. The Windows app is built and opened on every change by CI, but it has had little use on real PCs. [What differs on Windows](docs/windows.md).

**On your phone.** Build the [iPhone](apps/ios/README.md) or [Android](apps/android/README.md) app and pair it with a one-time code.

## Safety

Bruh runs commands and edits files on your computer. Start with **Ask** mode, which checks with you before each change, and read [SECURITY.md](SECURITY.md) before you use **Automatic** or **Full access**.

- Conversations are stored on your computer, unencrypted.
- What you type goes to the agent you choose, under its own terms.
- The WhatsApp bridge is an unofficial client. It is off by default and [has its own warning](bridges/whatsapp/README.md).

## Repository

| Folder | What is inside |
| --- | --- |
| [`apps/`](apps) | The apps: `desktop` (Rust and GPUI), `ios` (SwiftUI), `android` (Kotlin), `web` (the product page) |
| [`crates/`](crates) | Shared Rust: the engine (`core`), the interface kit (`ui`), voice, documents, the phone link and more |
| [`bridges/`](bridges) | Pieces that connect to something else: Android and WhatsApp |
| [`services/`](services) | The optional relay you can host yourself |
| [`tools/`](tools) and [`scripts/`](scripts) | What builds, checks and records the project |
| [`docs/`](docs) | Guides |

[How it fits together](docs/architecture.md).

## Contributing

Bug reports and small, focused pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first, and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

[MIT](LICENSE). Logos, mascots and some third-party files are not covered by it: see [TRADEMARKS.md](TRADEMARKS.md) and [NOTICE](NOTICE). Bruh is an independent project and is not affiliated with any of the companies whose products it works with.
