#!/bin/sh
# Tries the phone's side of the link on the Mac, against a computer with made-up data. About ten seconds once built.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
"$here/words.sh"
out="$HOME/Library/Caches/bruh-build/movil/check"; mkdir -p "$out"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$out/cargo}"
cargo build -p bruh_link --lib --example mac --manifest-path "$here/../../Cargo.toml"
swiftc -swift-version 6 -o "$out/check" -import-objc-header "$here/../../crates/link/bruh_link.h" -L "$CARGO_TARGET_DIR/debug" -lbruh_link \
    "$here/Bruh/Link/Words.swift" "$here/Bruh/Link/Runs.swift" "$here/Compartido/WidgetLink.swift" "$here/Bruh/Link/Wire.swift" "$here/Bruh/Link/Shelf.swift" "$here/Bruh/Link/Pace.swift" "$here/Bruh/Link/Greeting.swift" "$here/Bruh/Link/Whereabouts.swift" "$here"/Bruh/Answer/*.swift "$here/Tests/reading.swift" "$here/Tests/welcome.swift" "$here/Tests/main.swift"
rm -f "$out/code"
# A port of its own: the usual one is taken while Bruh, or another made-up computer, is open. The tests read it too.
export BRUH_PORT="${BRUH_PORT:-38433}"
"$CARGO_TARGET_DIR/debug/examples/mac" "$out/code" > "$out/mac.log" & mac=$!
trap 'kill $mac 2>/dev/null' EXIT
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -s "$out/code" ] && break; sleep 0.2; done
# The tests read Spanish, whatever the Mac is in.
"$out/check" "$out/code" -AppleLanguages "(es)" -AppleLocale es_ES
