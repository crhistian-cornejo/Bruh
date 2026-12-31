#!/bin/sh
# Takes our own code out of a build folder and leaves that of others, for CI to keep: scripts/only-deps.sh <build folder>.
set -e
cd "$(dirname "$0")/.."
target="${1:?which build folder}"
# The packages of the workspace and the patched ones. Without --no-deps cargo would bring those of every system.
ours=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json, sys; print(" ".join(p["name"] for p in json.load(sys.stdin)["packages"]))')
for kind in debug release; do
    [ -d "$target/$kind" ] || continue
    rm -rf "$target/$kind/incremental" "$target/$kind/examples"
    for name in $ours $(ls vendor); do rm -rf "$target/$kind/build/$name"; done
    find "$target/$kind" -maxdepth 1 -type f -delete
done
rm -rf "$target/Bruh Native.app" "$target/cargo-timings"
