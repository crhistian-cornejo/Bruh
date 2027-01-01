#!/bin/sh
# Tries the phone's side of the link on a connected emulator or phone, against a computer with made-up data (crates/link/examples/mac.rs).
# With none connected it starts one of its own, with no window, and erases it at the end (emulator.sh).
# It installs the app and its tests, and Gradle removes them when it ends.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="${BRUH_ANDROID_OUT:-$HOME/Library/Caches/bruh-build/android}"
"$here/build.sh" debug > /dev/null
mkdir -p "$out/check"
(cd "$here/../.." && CARGO_TARGET_DIR="$out/cargo-mac" PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH" cargo build -p bruh_link --example mac)
rm -f "$out/check/code"
# On a port of its own: the usual one may be taken by the Bruh of this computer.
BRUH_PORT="${BRUH_PORT:-38432}" "$out/cargo-mac/debug/examples/mac" "$out/check/code" > "$out/check/mac.log" & mac=$!
own=
trap 'kill $mac 2>/dev/null; [ -z "$own" ] || "$here/emulator.sh" stop' EXIT
for _ in $(seq 1 25); do [ -s "$out/check/code" ] && break; sleep 0.2; done
[ -s "$out/check/code" ] || { echo "The made-up computer did not start: see $out/check/mac.log" >&2; exit 1; }
adb="${ANDROID_SDK:-/opt/homebrew/share/android-commandlinetools}/platform-tools/adb"
if ! "$adb" devices | grep -q "device$"; then own=yes; ANDROID_SERIAL=$("$here/emulator.sh" start); export ANDROID_SERIAL; fi
export ANDROID_HOME="$out/sdk" ANDROID_USER_HOME="$out/home" GRADLE_USER_HOME="$out/gradle"
"$here/gradlew" -p "$here" --project-cache-dir "$out/project-cache" -PbruhOut="$out" -Pkotlin.project.persistent.dir="$out/kotlin" \
    -Pandroid.testInstrumentationRunnerArguments.code="$(cat "$out/check/code")" :app:connectedDebugAndroidTest --console=plain
