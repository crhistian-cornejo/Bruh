<p align="center">
  <img src="docs/images/logo.png" width="88" alt="Bruh logo">
</p>

<h1 align="center">Bruh</h1>

<p align="center">
  <strong>A native desktop companion for the coding agents you already use.</strong><br>
  Claude Code, Codex, Gemini, Grok, Devin, and OpenCode in one Rust + GPUI app.<br>
  Bring your own plans — no Bruh account, no Bruh server, no telemetry.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/v0.0.1-early%20preview-orange?style=flat-square" alt="v0.0.1 early preview">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-111827?style=flat-square" alt="Rust + GPUI">
  <img src="https://img.shields.io/badge/desktop-macOS%20%C2%B7%20Windows-2563eb?style=flat-square" alt="macOS and Windows">
  <img src="https://img.shields.io/badge/mobile-iOS%20%C2%B7%20Android-7c3aed?style=flat-square" alt="iOS and Android">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-16a34a?style=flat-square" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#workspace">Workspace</a> ·
  <a href="#showcase">Showcase</a> ·
  <a href="#phone-apps">Phone apps</a> ·
  <a href="#works-with">Models</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#safety-and-privacy">Safety</a> ·
  <a href="docs/features.md">Feature guide</a> ·
  <a href="docs/architecture.md">Architecture</a>
</p>

<br>

<p align="center">
  <img src="docs/images/flash.webp" width="100%" alt="Bruh Flash — product showcase">
</p>

> [!WARNING]
> **Bruh is at version 0.0.1.** Expect rough edges and breaking changes. There are no signed downloads yet, so you build it from source.

---

## Workspace

Bruh puts your command-line coding agents into one fast, native interface. Projects, named agents, and threads stay on the left; live code diffs, files, browser, canvas, and terminal sit right beside the conversation.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/chat-dark.webp">
    <img src="docs/images/chat-light.webp" width="100%" alt="Bruh workspace showing named agents, chat with Claude Opus, and a live Git diff">
  </picture>
</p>

<br>

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>Your subscriptions, your real limits</strong><br>
      No token resale and no middleman cloud. Bruh drives the CLI clients already signed in on your machine, tracks their real quotas, and lets you hand work to another model when one runs low.
    </td>
    <td width="50%" valign="top">
      <strong>Parallel agents without tab chaos</strong><br>
      Give each agent a name, model, folder, and permission level. Call them with <code>@name</code>, run tasks in isolated Git worktrees, and undo any individual reply with one click.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Full tools around the chat</strong><br>
      Review diffs line by line, open a built-in terminal, inspect <code>localhost</code> in visual Design mode, sketch UI on an interactive Canvas, search project documents, and automate GitHub workflows.
    </td>
    <td width="50%" valign="top">
      <strong>Native speed, local-first, phone-ready</strong><br>
      One Rust + GPUI codebase for macOS and Windows, paired over an end-to-end encrypted link with native iPhone and Android apps — plus a companion character that reacts to your work and music.
    </td>
  </tr>
</table>

---

## Showcase

> **Note:** The workspace capture above shows English; the feature screens below show Spanish. Bruh speaks **English, Spanish, and Chinese** — and adapts automatically to Light and Dark mode.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/features/agents.webp" width="100%" alt="Calling named agents with @ inside a conversation">
      <br><br>
      <strong>Named agents &amp; <code>@mentions</code></strong><br>
      Build specialized helpers with their own model, role, folder, skills, and permissions. Call multiple agents inside a single sentence or gather them in groups.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/features/running.webp" width="100%" alt="Running tasks panel grouped by what needs you and what is working">
      <br><br>
      <strong>Mission control for parallel tasks</strong><br>
      See who needs approval, who is actively editing or running tests, live token counts, and resume interrupted work across Claude, GPT, Gemini, and more.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/features/canvas.webp" width="100%" alt="Interactive Canvas designing a page alongside notes and screens">
      <br><br>
      <strong>Interactive Canvas</strong><br>
      Design pages, mobile screens, components, notes, images, and videos live alongside the chat. Roll back versions, test prototypes, and export to HTML, React/Tailwind, TypeScript, or Swift.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/features/browser.webp" width="100%" alt="Built-in browser with Design mode inspecting a local web app">
      <br><br>
      <strong>Built-in Browser &amp; Design mode</strong><br>
      Preview <code>localhost</code> right next to the chat, click any element to leave comments or try visual tweaks, and drive iOS simulators or Android emulators directly.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/features/documents.webp" width="100%" alt="Inline audio player and PDF, spreadsheet, Markdown, and archive previews">
      <br><br>
      <strong>Files, spreadsheets &amp; citations</strong><br>
      Open PDFs, spreadsheets, audio, and code inline. Search every document in a project at once (including scans), jump directly to cited pages or cells, and review spreadsheet edits before applying.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/features/limits.webp" width="100%" alt="Usage limits panel showing live quotas for Claude, ChatGPT, and Gemini">
      <br><br>
      <strong>Live plan limits</strong><br>
      Check real 5-hour and weekly quotas for Claude, ChatGPT, and Gemini in one place. Get warned before hitting a cap and hand the thread off to another provider seamlessly.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/features/voice.webp" width="100%" alt="Live voice call inside Bruh in dark mode">
      <br><br>
      <strong>Voice &amp; live calls</strong><br>
      Dictate with code-aware chips, wake Bruh with "Hey Bro", or hold real-time voice sessions through Phonic or Gemini Live with optional spoken replies.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/features/inbox.webp" width="100%" alt="Unified Inbox showing agent questions, mail, Slack, WhatsApp, and Messages">
      <br><br>
      <strong>Unified Inbox &amp; Automations</strong><br>
      Gather agent questions, mail, Slack, WhatsApp, and Mac Messages in one inbox with drafted replies — and schedule recurring or GitHub-triggered automations.
    </td>
  </tr>
</table>

<p align="center">
  Explore every screen — terminal, Git worktrees, pull requests, generated UI, passwords, and shortcuts — in the <a href="docs/features.md"><strong>full Feature Guide →</strong></a>
</p>

---

## Phone apps

Pair the native [iPhone](apps/ios/README.md) or [Android](apps/android/README.md) app with a one-time code to monitor running agents, approve commands, review diffs, and dictate tasks from anywhere. The link is end-to-end encrypted with no account or server — over your local network, Tailscale, or [your own relay](services/relay/README.md).

<p align="center">
  <img src="docs/images/features/iphone-permission.webp" width="230" alt="Bruh on iPhone showing active projects and conversations">
  &nbsp;&nbsp;&nbsp;
  <img src="docs/images/features/iphone-changes.webp" width="230" alt="Bruh on iPhone showing a code reply and permission approval">
  &nbsp;&nbsp;&nbsp;
  <img src="docs/images/features/android-permission.webp" width="230" alt="Bruh on Android showing task progress and permission approval">
</p>

<br>

<table>
  <tr>
    <td width="160" align="center" valign="middle">
      <img src="docs/images/bruh.gif" width="120" alt="Animated Bruh character">
    </td>
    <td valign="middle">
      <strong>A living companion on your screen &amp; Mac notch</strong><br>
      Bruh reacts while agents work, rests at the edge of your display, dances to Spotify, Apple Music, or YouTube Music, and surfaces active tasks, permissions, and now-playing tracks inside the Mac notch. Respects system Reduce Motion.
      <br><br>
      <img src="docs/images/features/notch.webp" width="440" alt="Bruh living inside the Mac notch with now-playing music">
    </td>
  </tr>
</table>

---

## Works with

Install and sign in to at least one supported CLI client. You can switch models and reasoning effort mid-conversation, or compare up to four models side by side.

| Provider | CLI client | Capabilities in a project |
| --- | --- | --- |
| **Claude** | [Claude Code](https://code.claude.com/docs) (`claude`) | Edits files and runs commands in your project folder |
| **ChatGPT** | [Codex CLI](https://github.com/openai/codex) (`codex`) | Edits files and runs commands in your project folder |
| **Gemini** | Antigravity (`agy`) | Edits files and runs commands in your project folder |
| **Grok** | `grok` | Edits files (does not run shell commands) |
| **Devin** | `devin` | Edits files |
| **OpenCode** | [OpenCode](https://opencode.ai) (`opencode`) | Edits files; query commands only (see [SECURITY.md](SECURITY.md)) |

See [Models in the feature guide](docs/features.md#models) for full capability differences.

---

## Get started

### macOS

Requires **macOS 14 or later**, **Xcode 27**, **Rust 1.95+**, and **Python 3**.

```sh
git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
scripts/build.sh
open ~/Library/Caches/bruh-build/native/"Bruh Native.app"
```

### Windows

Requires **Windows 10/11 (x64)**, **Rust 1.95+**, **Visual Studio C++ build tools**, and **Python 3**.

```powershell
git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
.\scripts\build.ps1
```

> [!NOTE]
> The first build takes several minutes. The Windows app is compiled and opened on every change by CI, but has seen little real-world PC testing so far. See [what differs on Windows](docs/windows.md).

### iPhone & Android

Build the [iPhone app](apps/ios/README.md) (SwiftUI) or [Android app](apps/android/README.md) (Kotlin & Compose), then pair with a one-time code from desktop Settings.

---

## Safety and privacy

Bruh runs commands and edits files on your machine. Start in **Ask** mode if you are working with untrusted code, and read [SECURITY.md](SECURITY.md) before enabling **Automatic** or **Full access**.

| Mode | Behavior |
| --- | --- |
| **Read only** | Reads and answers; changes nothing |
| **Ask** | Asks before every edit and shell command |
| **Automatic** *(default)* | Works autonomously, but asks before deleting, sending, paying, pushing code, or leaving the safe zone |
| **Full access** | Asks only before paying; no safe zone |

- **Local-first storage:** Conversations, agents, and settings stay on your computer (unencrypted) — zero Bruh servers, zero analytics, zero crash reports.
- **Direct to your provider:** What you type goes straight to the CLI agent you selected, under its own terms.
- **WhatsApp bridge:** Off by default, uses an unofficial client, and [carries its own warning](bridges/whatsapp/README.md).

---

## Repository

| Folder | What is inside |
| --- | --- |
| [`apps/`](apps) | `desktop` (Rust + GPUI), `ios` (SwiftUI), `android` (Kotlin), `web` (product site) |
| [`crates/`](crates) | Shared Rust crates: engine (`core`), UI kit (`ui`), voice, documents (`papers`), encrypted phone link (`link`), character (`figure`), and more |
| [`bridges/`](bridges) | External bridges for Android JNI and WhatsApp |
| [`services/`](services) | Optional self-hosted Cloudflare Worker relay for mobile pairing |
| [`tools/`](tools) & [`scripts/`](scripts) | Build, verification, packaging, and recording scripts |
| [`docs/`](docs) | Feature guide, architecture notes, generated UI reference, and Windows guide |

Read [docs/architecture.md](docs/architecture.md) for how the crates fit together, or see [CHANGELOG.md](CHANGELOG.md) for recent changes.

---

## Contributing and license

Bug reports and small, focused pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Code is licensed under the [MIT License](LICENSE). Bruh logos, mascots, and certain third-party assets are not covered by MIT — see [TRADEMARKS.md](TRADEMARKS.md) and [NOTICE](NOTICE). Bruh is an independent project and is not affiliated with Anthropic, OpenAI, Google, xAI, or any other company whose tools it integrates with.
