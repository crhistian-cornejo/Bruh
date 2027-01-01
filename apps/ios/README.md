# Bruh for iPhone

A remote control for Bruh on your computer. See what it is doing, answer what it asks and send it tasks. SwiftUI, iOS 26 or later, no third-party Swift packages. The link to the computer is the same Rust the desktop uses ([crates/link](../../crates/link)).

<p>
  <img src="../../docs/images/features/iphone-permission.webp" width="220" alt="Answering a permission">
  <img src="../../docs/images/features/iphone-voice.webp" width="220" alt="Dictating a message">
  <img src="../../docs/images/features/iphone-changes.webp" width="220" alt="Reviewing changes">
</p>

## Build and test

You need Xcode and Rust with the iOS targets (`aarch64-apple-ios` and `aarch64-apple-ios-sim`).

```sh
apps/ios/build.sh           # builds for the simulator and prints where the app is
apps/ios/build.sh device    # checks that it also builds for an iPhone, unsigned
apps/ios/check.sh           # tests the phone side on the Mac, against a made-up computer (crates/link/examples/mac.rs)
```

To install it on an iPhone, open `apps/ios/Bruh.xcodeproj`, choose your team and press Run. Run builds the optimised app, which is the one to use. To debug, change Run to Debug in Product › Scheme › Edit Scheme.

## Pairing and reach

- On the computer, open Settings › Remote access and press "Pair…". The one-time code lasts five minutes. Scan it with the camera or paste it. After that each side knows the other's key. There is no account and no server of ours.
- It works on the same network. From outside it needs Tailscale on both, or your own [relay](../../services/relay/README.md). It opens no router ports.
- The computer has to be awake. "Keep the Mac awake" does that while it is plugged in.

## What it does

- Answers permission requests, including sensitive ones. The card shows exactly what will run. Only a paired phone that you have allowed on the computer can answer, and each permission once.
- Creates, edits and deletes agents. In the chat, `/` offers the computer's skills and `@` offers agents, apps and project files.
- Shows conversations by project, your plan limits, the steps of each answer and the captures an agent is looking at.
- Pins, marks as done and deletes conversations, and unlinks or deletes projects. The folder on the computer is never touched.
- Shows what is playing on the cover, the Dynamic Island and the lock screen.
- Says when an automation begins, has its result or fails, with the name of its agent. A touch opens its conversation.
- Has three widgets, for the home and the lock screen: the open pull requests and the open issues of the project in use, and your agents.

## Limits

- Notifications are made by the app itself while iOS lets it look. They can arrive late or not at all. Reliable ones need an Apple developer account and a server that sends them.
- The widgets show the last thing the app heard from the computer, with its age. The computer reads GitHub with your `gh` session, every five minutes at most and only while a phone is connected. Only projects on github.com are shown.
- The app and its widgets share the group `group.pe.corx.Bruh.movil`. Without it in your signing, the widgets stay empty.
- iOS does not let the Dynamic Island animate all the time or hear other apps. The wave is drawn from the tempo, and the next song shows when you come back to Bruh.
- Some features need a recent version of Bruh on the computer.

## The code

- `Bruh/Figure` draws the same figure as [crates/figure](../../crates/figure), in Metal. It came from the first app (tag `app-swift`).
- `Compartido/Weave.swift` is a copy of the desktop's [weave.rs](../desktop/src/notch/weave.rs).
- The backgrounds and the logos are not copied here. They are made at build time from the desktop's sources by [tools/marks](../../tools/marks).
- The island's face is two pictures in `Isla/Caras.xcassets`. To make them again, open the app in the simulator with `BRUH_OPEN=caras`. They are saved in the app's Documents.

## For simulator tests

| Variable | What it does |
| --- | --- |
| `BRUH_WELCOME=1` to `4` | Opens that step of the welcome |
| `BRUH_OPEN` | With the welcome: `approved`, `wide` (landscape), `play` (walks through it) or `type` (keyboard up, on the pairing screen) |
| `BRUH_STEPS=1` | On the made-up computer: keeps working in the `web` conversation |
| `BRUH_SIGHTS=1` | On the made-up computer: looks at one capture after another |
| `BRUH_WORK=1`, with `BRUH_RUN=1` | On the made-up computer: three at work, and an automation of Ana with them |

With a simulator running, the Mac shows "Connect the simulator" in Settings › Remote access.
