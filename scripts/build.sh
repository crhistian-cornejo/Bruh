#!/bin/zsh
# Builds Bruh Native for this Mac: scripts/build.sh [debug|try] [--whatsapp]. `try` goes as fast as the published one and is
# quick to build again.
# The WhatsApp program is not in the app unless you ask for it (see bridges/whatsapp/README.md).
set -e
cd "${0:A:h}/.."
kind=release; flag=(--release); small=small; whatsapp=
for arg; do
    case $arg in
        debug) kind=debug; flag=(); small=debug ;;
        try) kind=try; flag=(--profile try); small=debug ;;
        --whatsapp) whatsapp=1 ;;
    esac
done
# Each worktree shares its debug artifacts with its own tests, never another agent's app.
if [[ $kind != release ]]; then
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
else
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/bruh-build/native}"
fi
# The line to WhatsApp is a program of its own, and optional. Published (extra.sh), a release build knows where to bring it from when
# somebody links WhatsApp. If not, it goes inside only with --whatsapp. A debug build always needs the flag.
published="bridges/whatsapp/publicado/mac-$(uname -m | sed s/arm64/aarch64/)"
if [[ $kind == release && -s "$published" ]]; then
    set -a; . "./$published"; set +a
    inside=()
else
    unset BRUH_WHATSAPP_URL BRUH_WHATSAPP_SHA256 BRUH_WHATSAPP_SIZE
    inside=()
    if [[ -n $whatsapp ]]; then
        inside=(bruh-whatsapp)
        if [[ $kind == release ]]; then cargo build -p bruh_whatsapp --profile small; else cargo build -p bruh_whatsapp; fi
    fi
fi
cargo build -p bruh-native $flag
app="$CARGO_TARGET_DIR/Bruh Native.app"
# The app is made again each time, so a WhatsApp program from an earlier build does not stay in it.
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp apps/desktop/mac/Info.plist "$app/Contents/Info.plist"
# The icon in layers, which macOS 26 turns into light, dark, clear and tinted. It needs its Xcode: without it, and before that system,
# the plain one is shown.
icon=$(mktemp -d)
xcrun actool apps/desktop/mac/AppIcon.icon --compile "$icon" --app-icon AppIcon --platform macosx --minimum-deployment-target 14.0 --output-partial-info-plist "$icon/icon.plist" >/dev/null 2>&1 \
    && [[ -s "$icon/Assets.car" ]] && cp "$icon/Assets.car" "$app/Contents/Resources/" || echo "Without Xcode 26, the icon of this copy does not change with the system." >&2
rm -rf "$icon"
[[ -f apps/desktop/mac/AppIcon.icns ]] && cp apps/desktop/mac/AppIcon.icns "$app/Contents/Resources/"
cp "$CARGO_TARGET_DIR/$kind/bruh-native" "$app/Contents/MacOS/"
for one in $inside; do cp "$CARGO_TARGET_DIR/$small/$one" "$app/Contents/MacOS/"; done
# Without their table of symbols they weigh 19 MB less. The whole ones stay in the build folder, to read a crash with `atos`.
[[ $kind == release ]] && strip "$app/Contents/MacOS/"* 2>/dev/null
python3 scripts/licenses.py "$(uname -m | sed s/arm64/aarch64/)-apple-darwin" "$app/Contents/Resources/Licencias.txt" >&2
. apps/desktop/mac/sign.sh
# What is inside is signed first.
for one in $inside; do sign "$app/Contents/MacOS/$one"; done
sign "$app"
echo "$app"
