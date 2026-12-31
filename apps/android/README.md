# Bruh for Android

A remote control for Bruh on your computer, the sibling of the [iPhone app](../ios/README.md). Same Rust link ([crates/link](../../crates/link)), with Kotlin and Compose on top.

<p>
  <img src="../../docs/images/features/android-permission.webp" width="220" alt="Answering a permission">
  <img src="../../docs/images/features/android-limits.webp" width="220" alt="Plan limits">
</p>

## Build and test

```sh
apps/android/build.sh            # Rust link, the APK to install and JVM tests
apps/android/build.sh debug      # the APK to debug, which opens much more slowly
apps/android/build.sh unsigned   # the APK to sign apart
apps/android/check.sh            # the real link on a connected emulator or phone, against a made-up computer
```

You need the Android SDK (platform 37.2 and NDK 30), Java 21 and `cargo-ndk`. The scripts look for the SDK where Homebrew puts it on a Mac. Set `ANDROID_SDK` to use another. Everything built goes to `~/Library/Caches/bruh-build/android/`.

With no device connected, `check.sh` starts its own emulator with no window ([emulator.sh](emulator.sh)). It needs an arm64 system image in the SDK.

## Where things are

- [bridges/android-jni](../../bridges/android-jni): the JNI bridge. It is its own Cargo workspace, so `cargo test --workspace` and Windows do not see it. `examples/blocks.rs` is a made-up computer that answers with cards (port 38428, for the emulator).
- `app/src/main/java/pe/corx/bruh/`
  - `Store.kt`: the app state.
  - `link/`: messages, the link, the stored key and notifications.
  - `logic/`: what the screens decide, without UI.
  - `md/`: the parser for answers and cards.
  - `device/`: dictation and remote pictures.
  - `scenery/`: the backgrounds.
  - `ui/`: the screens. The design is due to be redone.

## Good to know

- The phone's key is stored encrypted with an AES key from the Android Keystore. It does not live inside the Keystore itself.
- Photos in cards load by themselves only from known public sites (`KNOWN_PHOTOS` in `logic/Rules.kt`, the same list as the desktop's [frame.rs](../desktop/src/cards/frame.rs)). Others show "Load photos from {site}" and wait for a tap, because an address can carry data from the conversation.
- Notifications use `JobScheduler`, at most every fifteen minutes. They can arrive late or not at all.
- The face is drawn with `Canvas`, not with the iPhone's shader.
