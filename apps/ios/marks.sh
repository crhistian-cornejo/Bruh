#!/bin/sh
# The logos of apps and clients, made out of the computer's own files into the folder given. Xcode and `android/build.sh`
# run it on each build: there is no copy kept in the phone's sources. With BRUH_SCENERY it also makes the backgrounds, which only
# the iPhone draws.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="${BRUH_LINK:-$HOME/Library/Caches/bruh-build/movil/link}"
workspace="${BRUH_WORKSPACE:-$here/../..}"
# Without the variables of Xcode: this runs on the computer that builds.
env -i HOME="$HOME" ${BRUH_SCENERY:+BRUH_SCENERY=1} PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin" CARGO_TARGET_DIR="$out/cargo" \
    cargo run --quiet -p bruh_marks --manifest-path "$workspace/Cargo.toml" -- "$workspace" "$1"
