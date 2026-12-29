#!/bin/sh
# The sounds of the computer, copied into the app as they are: the phone levels them when it loads them, as the computer does.
# The one folder of them is `crates/system/sounds`; the typing keys are only of the computer.
set -eu
rm -rf "$1"; mkdir -p "$1"
for file in "$(dirname "$0")"/../../crates/system/sounds/*.wav; do
    case "$(basename "$file")" in mac*|mec*) ;; *) cp "$file" "$1/" ;; esac
done
