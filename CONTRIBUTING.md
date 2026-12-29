# Contributing

Thanks for wanting to improve Bruh. One person maintains it, so small and focused changes are the ones most likely to get in.

## Before you start

- **A bug:** open an issue with the steps, your system version and the agent you were using.
- **A feature:** open an issue first and wait for an answer. It saves you from building something that does not fit.
- **A security problem:** do not open an issue. Follow [SECURITY.md](SECURITY.md).

## Set up

You need Rust 1.95 or later and Python 3. On a Mac, also Xcode 27. On Windows, also the Visual Studio C++ build tools.

```sh
git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
cargo test --workspace
scripts/build.sh          # Windows: .\scripts\build.ps1
```

The tests use made-up agents and never spend your plans. For the phone apps, see [apps/ios](apps/ios/README.md) and [apps/android](apps/android/README.md).

## Where things go

[docs/architecture.md](docs/architecture.md) explains every folder. In short:

- What Bruh **does** goes in `crates/core` or another crate without windows.
- What several screens **share** (colours, controls, icons, motion) goes in `crates/ui`.
- What one screen **shows** goes in `apps/desktop`.

## Style

- One file, one responsibility.
- Code comments are in English and say why, not what.
- The app's source texts are in Spanish. Their English and Chinese versions are in `crates/lang/words`, and a test fails if one is missing. If you do not speak Spanish, say so in the pull request and we will help.
- Icons use the colour of the text. Only brand logos have their own colour.
- Animations can be interrupted, respect **Reduce motion**, and draw nothing when idle.
- Ask in the issue before you add a dependency.

## Send a pull request

1. One change per pull request.
2. Add a test when you change behaviour.
3. Run `cargo test --workspace`. From a Mac, also run `scripts/check-windows.sh --workspace`.
4. If people will see the change, add before and after pictures, update [docs/features.md](docs/features.md) and add a line to [CHANGELOG.md](CHANGELOG.md).
5. Do not include keys, conversations, personal data, or music, images and video that belong to others.

Code written with an AI agent is fine. You are responsible for it: read it, test it, and be ready to explain it.

By contributing you agree that your work is released under the [MIT license](LICENSE).
