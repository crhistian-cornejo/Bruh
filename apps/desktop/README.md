# Bruh for Mac and Windows

The desktop app, in Rust with [GPUI](https://gpui.rs). One interface for both systems. How the folders fit together is in [architecture.md](../../docs/architecture.md).

All commands run from the root of the repository.

## Build and open

You need Rust 1.95 or later and Python 3. On a Mac you also need Xcode 27. On Windows, the C++ tools of Visual Studio.

On a Mac:

```sh
scripts/build.sh
open ~/Library/Caches/bruh-build/native/"Bruh Native.app"
```

On Windows:

```powershell
.\scripts\build.ps1
```

The script prints where the app is. To chat you also need Claude Code, Codex or another supported client, installed and signed in.

The WhatsApp program is optional and not included. See [bridges/whatsapp](../../bridges/whatsapp/README.md).

## Test

```sh
CARGO_TARGET_DIR=~/Library/Caches/bruh-build/native-core cargo test --workspace
```

From a Mac, `scripts/check-windows.sh --workspace` checks the types for Windows.

CI builds and tests the Windows app, installs it, opens it and takes screenshots ([windows.yml](../../.github/workflows/windows.yml)). Nobody has used it on their own PC yet.

## Scripts

| Script | What it does |
| --- | --- |
| `scripts/build.sh`, `build.ps1` | Builds the app |
| `scripts/installer.sh`, `installer.ps1` | Makes the `.dmg`, or the Windows installer with Inno Setup 6 |
| `scripts/check-windows.sh` | Checks the types for Windows from a Mac |
| `scripts/extra.sh <https://…>`, `extra.ps1` | Packs the WhatsApp program to publish it apart |
| `scripts/licenses.py` | Gathers the licences that go inside the app. `build` calls it |
| `apps/desktop/mac/certificate.sh` | Creates, once, the local certificate the Mac app is signed with |

The `.dmg` ends up in `~/Library/Caches/bruh-build/instaladores`. macOS asks whether the script may control Finder, to place the icons.

The app is not signed with an Apple or Microsoft certificate. Another Mac has to allow it once, and Windows SmartScreen will warn.

## Drive the window from a script

With the `puppet` feature the app reads a script, does what it says and saves what it draws. Use it to look at the window without touching it.

```sh
printf 'wait 1\nshot /tmp/bruh.png\nquit\n' > /tmp/script
BRUH_NATIVE_HOME=/tmp/bruh-home BRUH_SCRIPT=/tmp/script cargo run -p bruh-native --features puppet
```

There is one order per line, such as `new`, `type hello`, `send`, `size 964x640`, `wait 2`, `shot <file.png>` or `quit`. They are all in [puppet.rs](src/room/puppet.rs). With a script set, Bruh does not start the real model programs.

| Variable | What it does |
| --- | --- |
| `BRUH_SCRIPT` | The script to follow. Needs `--features puppet` |
| `BRUH_NATIVE_HOME` | Another data folder. Always set it for tests, so your own data is not touched |
| `BRUH_OWNER` | The name shown as yours, without your picture. For screenshots you will publish |
