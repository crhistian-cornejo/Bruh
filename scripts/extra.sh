#!/bin/zsh
# Packs the WhatsApp program to publish it apart: scripts/extra.sh <https://folder/where/it/will/be>. It uploads nothing.
# It leaves the .gz in ~/Library/Caches/bruh-build/programas and writes its address and checksum to bridges/whatsapp/publicado, which build.sh reads.
set -e
cd "${0:A:h}/.."
base="${1:?Missing the https address of the folder where it will be published}"
[[ $base == https://* ]] || { echo "The address has to be https" >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/bruh-build/native}"
cargo build -p bruh_whatsapp --profile small
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m | sed s/arm64/aarch64/)
out="$HOME/Library/Caches/bruh-build/programas"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$CARGO_TARGET_DIR/small/bruh-whatsapp" "$work/"
strip "$work/bruh-whatsapp" 2>/dev/null
. apps/desktop/mac/sign.sh
sign "$work/bruh-whatsapp"
codesign --verify --strict "$work/bruh-whatsapp"
# Without the name and the hour, the same program always gives the same sum.
gzip -9n "$work/bruh-whatsapp"
sum=$(shasum -a 256 "$work/bruh-whatsapp.gz" | cut -d' ' -f1)
# The sum goes in the name: one that is published is never replaced by another.
name="bruh-whatsapp-$version-mac-$arch-${sum:0:12}.gz"
mv "$work/bruh-whatsapp.gz" "$out/$name"
print -l "BRUH_WHATSAPP_URL=${base%/}/$name" "BRUH_WHATSAPP_SHA256=$sum" "BRUH_WHATSAPP_SIZE=$(stat -f %z "$out/$name")" > "bridges/whatsapp/publicado/mac-$arch"
echo "$out/$name"
