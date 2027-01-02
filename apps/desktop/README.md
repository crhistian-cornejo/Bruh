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

For local work, use `scripts/build.sh debug` or `.\scripts\build.ps1 -Debug`.
This keeps the app in this checkout's `target/` next to the artifacts used by
Cargo tests. To judge how the app moves, use `scripts/build.sh try`: a debug
window spends several times longer on each frame. An explicit `CARGO_TARGET_DIR` wins. Use the release commands
above for distribution and performance measurements.

For rapid UI edits on a Mac without restarting the window, run
`scripts/hot-reload.sh`. It enables GPUI 0.3.0's built-in Subsecond hot reload
(`--features hot-reload`, debug-only) through Dioxus CLI 0.7.10 (`dx serve --hot-patch`)
and isolates app data under `$CARGO_TARGET_DIR/dev-home`.

The WhatsApp program is optional and not included. See [bridges/whatsapp](../../bridges/whatsapp/README.md).

## Test

```sh
export BRUH_NATIVE_HOME="$(mktemp -d)"
cargo test --locked -p bruh_core       # while working on core
cargo test --locked --workspace        # after integration
```

Before creating several copies, run `cargo test --locked -p bruh_core --no-run`
once in the parent, or substitute the crate and features the agents will use.
If already warm, skip this. On a Mac with a clone-capable volume, Bruh gives
each new copy an independent snapshot of idle Cargo artifacts. For a worktree
created with Git instead, run `python3 scripts/prepare-rust.py` there **before**
the first Cargo command. It tries the main checkout's debug cache once and
never replaces an existing target. Cargo still checks freshness in the copy.
When bringing edits across worktrees, don't preserve old modification times
on changed files. If you restored files with older dates, update the timestamps
of those files before testing so Cargo can see the edits.

Keep one local target per worktree, not one per command or one writable
directory for all agents. If no snapshot is possible, Cargo builds locally.
Bruh also uses `sccache` when available for unrestricted commands without a
configured wrapper. For manual work outside Bruh, optionally set
`RUSTC_WRAPPER=sccache` if it is installed and no wrapper is configured.
Use `--timings` to compare fresh and rebuilt units. A check is not a test run.

From a Mac, `scripts/check-windows.sh --workspace` checks the types for Windows.

CI builds and tests the Windows app, installs it, opens it and takes screenshots ([windows.yml](../../.github/workflows/windows.yml)). Nobody has used it on their own PC yet.

## Scripts

| Script | What it does |
| --- | --- |
| `scripts/build.sh`, `build.ps1` | Builds the app |
| `scripts/hot-reload.sh` | Runs the Mac debug app with GPUI hot reload (`dx serve --hot-patch`) |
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
