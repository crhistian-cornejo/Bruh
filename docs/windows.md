# Bruh on Windows

Bruh is one Rust and GPUI codebase for Mac and Windows. **The Windows version has only been tested on GitHub's machines. No person has used it on a PC yet.** Expect rough edges.

## Requirements

- Windows 10 (version 1903, build 18362, or later) or Windows 11, 64-bit (x64).
- At least one supported client installed and signed in, such as Claude Code or Codex.
- To build: Rust 1.95 or later, the Visual Studio C++ tools and Python 3.
- To make the installer: Inno Setup 6 (`winget install JRSoftware.InnoSetup`).

## Build and install

Run these from the root of the repository, in PowerShell.

```powershell
.\scripts\build.ps1
.\scripts\installer.ps1
```

- `build.ps1` leaves the app in `%LOCALAPPDATA%\bruh-build\Bruh Native`. Add `-Debug` for a debug build.
- `installer.ps1` builds first, then writes `Bruh-Native-<version>-windows-x64.exe` to `%LOCALAPPDATA%\bruh-build\instaladores`. Add `-Built` to reuse the last build.
- The installer is for one user and does not ask for administrator rights.
- Nothing is signed. In the SmartScreen warning, choose **More info**, then **Run anyway**.

Your conversations and settings are in `%APPDATA%\Bruh Native`. They are not part of the program folder.

## Check Windows types from a Mac

```bash
scripts/check-windows.sh --workspace
```

This needs the Rust target (`rustup target add x86_64-pc-windows-msvc`), not the Windows SDK. It only checks types: it does not link or run anything.

## What works

The same code serves both systems for conversations, clients, agents, worktrees, review, pull requests, automations, the canvas and the phone link. Windows also has its own versions of the parts that talk to the system, among them the terminal (ConPTY), media controls, notices, saved keys, screen reading, mouse and keyboard, and voice.

"Has its own version" means the code exists and passes type checks. It does not mean a person has tried it.

## What does not exist on Windows

- Messages (iMessage), both in the inbox and as a way to report an automation.
- Apple Music.
- Apple's Shortcuts.
- The iPhone simulator. The Android emulator is the one to use.
- The agents' computer, which needs Apple's `container`.
- Icons of installed apps.
- Thumbnails of documents.
- Apple's glass material. Windows draws an imitation.

Smaller differences: the video editor has no fades, and some shortcuts differ (see [features.md](features.md#shortcuts)).
