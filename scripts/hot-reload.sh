#!/bin/zsh
# Runs Bruh Native with GPUI hot reload (Subsecond via Dioxus CLI 0.7.10): scripts/hot-reload.sh [extra dx serve args].
# Patches view renders in place without restarting the window or touching the user's own data.
set -e
cd "${0:A:h}/.."

# Homebrew's Deno also ships a binary named `dx`, so verify it is Dioxus CLI 0.7.x.
find_dx() {
    local cand
    for cand in "$BRUH_DX" "$HOME/.local/share/bruh-dev/dioxus-0.7.10/dx" "$HOME/.cargo/bin/dx" "$(whence -p dx 2>/dev/null || true)"; do
        [[ -n $cand && -x $cand ]] || continue
        if "$cand" --version 2>/dev/null | grep -q '^dioxus 0\.7\.'; then
            print -r -- "$cand"
            return 0
        fi
    done
    return 1
}

dx_bin=$(find_dx) || {
    cat >&2 <<'EOF'
Dioxus CLI 0.7.10 (`dx`) is required for GPUI 0.3.0 hot reload (matching `subsecond = "=0.7.10"`).
Note: `/opt/homebrew/bin/dx` may be Deno, not Dioxus CLI.
Install verified Dioxus CLI 0.7.10 into ~/.local/share/bruh-dev/dioxus-0.7.10/dx (or set BRUH_DX):
  https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.10
EOF
    exit 1
}

# Keep hot-reload artifacts in this worktree's target and isolate app data from the user's Bruh.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export BRUH_NATIVE_HOME="${BRUH_NATIVE_HOME:-$CARGO_TARGET_DIR/dev-home}"
mkdir -p "$BRUH_NATIVE_HOME"

exec "$dx_bin" serve \
    --hot-patch \
    --desktop \
    --package bruh-native \
    --bin bruh-native \
    --features hot-reload \
    --skip-assets \
    --always-on-top false \
    "$@"
