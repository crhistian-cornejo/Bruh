#!/bin/zsh
# Draws the reactions of the agents' chat and packs them for the app: core/assets/gifs. Needs img2webp and cwebp (brew install webp).
# WebP and not GIF: its edges are soft over any colour. Each one leaves its first frame too, for when nothing moves.
set -e
cd "${0:h}/.."
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
cargo run --release -q -p bruh_figure --example gifs -- "$work" "$@"
to=core/assets/gifs; mkdir -p $to/still
for folder in "$work"/*(/); do
  { img2webp -loop 0 -lossy -q 78 -m 4 -d 40 "$folder"/*.png -o "$to/${folder:t}.webp" >/dev/null 2>&1
    cwebp -quiet -q 86 "$folder/00.png" -o "$to/still/${folder:t}.webp"; } &
done
wait
ls -l $to/*.webp | awk '{n += $5} END {print NR " reacciones, " int(n / 1024) " KB"}'
