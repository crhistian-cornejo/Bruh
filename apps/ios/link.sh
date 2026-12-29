#!/bin/sh
# The link, in Rust, for the phone or the simulator Xcode is building for. Xcode runs it on each build; cargo only works when
# something changed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
target=aarch64-apple-ios
[ "${PLATFORM_NAME:-iphonesimulator}" = iphonesimulator ] && target=aarch64-apple-ios-sim
out="${BRUH_LINK:-$HOME/Library/Caches/bruh-build/movil/link}"
# Without the variables of Xcode, which would build cargo's own tools for the phone.
env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin" CARGO_TARGET_DIR="$out/cargo" IPHONEOS_DEPLOYMENT_TARGET=26.0 \
    cargo build --release --lib -p bruh_link --target "$target" --manifest-path "${BRUH_WORKSPACE:-$here/../..}/Cargo.toml"
mkdir -p "$out/${PLATFORM_NAME:-iphonesimulator}"
cp "$out/cargo/$target/release/libbruh_link.a" "$out/${PLATFORM_NAME:-iphonesimulator}/"
