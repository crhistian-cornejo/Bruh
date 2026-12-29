#!/bin/sh
# Builds the Rust link and the app, runs the JVM tests and says where the APK is. `./build.sh release` makes the unsigned one.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="${BRUH_ANDROID_OUT:-$HOME/Library/Caches/bruh-build/android}"
sdk="${ANDROID_SDK:-/opt/homebrew/share/android-commandlinetools}"
# A view of the SDK in the cache: what Gradle downloads stays there, and the licenses are the ones already accepted.
mkdir -p "$out/sdk" "$out/home"
for d in platforms platform-tools ndk cmdline-tools; do [ -e "$out/sdk/$d" ] || ln -s "$sdk/$d" "$out/sdk/$d"; done
[ -d "$out/sdk/licenses" ] || cp -R "$sdk/licenses" "$out/sdk/licenses"
export ANDROID_HOME="$out/sdk" ANDROID_USER_HOME="$out/home" GRADLE_USER_HOME="$out/gradle"
export ANDROID_NDK_HOME="$sdk/ndk/30.0.16248370" PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"
(cd "$here/../../bridges/android-jni" && CARGO_TARGET_DIR="$out/cargo" cargo ndk -t arm64-v8a -t x86_64 -P 29 -o "$out/jniLibs" build --release)
BRUH_WORKSPACE="$here/../.." BRUH_LINK="$out" "$here/../ios/marks.sh" "$out/assets/marks"
mkdir -p "$out/assets/sounds"
cp -f "$here/../../crates/system/sounds/"*.wav "$out/assets/sounds/" 2>/dev/null || true
kind=Debug; [ "${1:-}" = release ] && kind=Release
"$here/gradlew" -p "$here" --project-cache-dir "$out/project-cache" -PbruhOut="$out" -Pkotlin.project.persistent.dir="$out/kotlin" \
    ":app:assemble$kind" :app:testDebugUnitTest --console=plain
echo "$out/build/app/outputs/apk/$(echo $kind | tr DR dr)/"
