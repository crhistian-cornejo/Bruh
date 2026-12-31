#!/bin/sh
# Makes apps/web/src/figure/figure.wasm and shader.js again. Run it when crates/figure changes.
# It needs Rust with wasm32-unknown-unknown (`rustup target add wasm32-unknown-unknown`) and Node.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
to="$here/../src/figure"
# Out of the repository: what Cargo leaves weighs a lot and is of no use to anybody else.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/bruh-web-wasm/target}"

# figure.glsl is written by hand from bruh.wgsl, so a change there does not arrive by itself.
now=$(shasum -a 256 "$here/../../../crates/figure/src/bruh.wgsl" | cut -d ' ' -f 1)
if [ "$now" != "$(cat "$here/bruh.wgsl.sha256")" ]; then
  echo "crates/figure/src/bruh.wgsl changed: bring the change to src/figure.glsl and then write its new sum in bruh.wgsl.sha256:" >&2
  echo "  $now" >&2
  exit 1
fi

cd "$here"
cargo test --quiet
cargo build --release --target wasm32-unknown-unknown
made="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/bruh_figure_web.wasm"
# A tenth smaller when binaryen is installed; the same without it.
if command -v wasm-opt >/dev/null; then wasm-opt -Oz "$made" -o "$to/figure.wasm"; else cp "$made" "$to/figure.wasm"; fi
chmod 644 "$to/figure.wasm"
node pack.mjs src/figure.glsl "$to/shader.js"
for f in figure.js figure.wasm shader.js; do printf '%-12s %6d gzipped\n' "$f" "$(gzip -9c "$to/$f" | wc -c)"; done
