# Working on Bruh

Notes for coding agents, and for people in a hurry. The full version is in [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/architecture.md](docs/architecture.md).

## Commands

Run them from the root of the repository.

```sh
cargo test --workspace                  # all the tests
cargo test -p bruh_core                 # one crate
scripts/build.sh debug                  # a Mac app to try
scripts/check-windows.sh --workspace    # Windows types, from a Mac
apps/ios/check.sh                       # the phone side, with no phone
apps/android/build.sh                   # Android app and its tests
```

## Where code goes

- `crates/core`: what Bruh does. It never draws.
- `crates/ui`: what screens share. It knows nothing of the app. Its [components](docs/architecture.md#inside-cratesui) bring their motion: use them before drawing one by hand.
- `apps/desktop`: what the window shows.
- `vendor/`: patched GPUI. Mark every change with a `Bruh:` comment and list it in `NOTICE`.

## Rules

- Follow the code around you. Do only what was asked.
- Comments in English, saying why. Texts for the user in Spanish, through `t!`, with English and Chinese in `crates/lang/words`.
- Icons take the colour of the text. Only brand logos have colour.
- Motion eases, can be interrupted and respects Reduce motion. Nothing draws when idle.
- Saved formats only grow: new fields have a default, and old files must still load.
- Never test against the user's own data. Set `BRUH_NATIVE_HOME` to an empty folder.
- To look at the window, use a script with `--features puppet` ([how](apps/desktop/README.md#drive-the-window-from-a-script)). Do not capture the user's screen.
- No keys, conversations or personal data in code, tests or pictures.
- Say what you tested and what you did not.
