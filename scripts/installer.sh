#!/bin/zsh
# Makes the Mac installer: scripts/installer.sh [--whatsapp] [--app <Bruh Native.app>]. Without --app it builds the app first,
# and --whatsapp is passed on to that build. It is the window where Bruh is dragged to Applications, and it ends up in
# ~/Library/Caches/bruh-build/instaladores. Signed with a local certificate (apps/desktop/mac/certificate.sh), not one from Apple:
# on another Mac it has to be allowed once in System Settings.
set -e
cd "${0:A:h}/.."
given= whatsapp=()
while (( $# )); do
    case $1 in
        --whatsapp) whatsapp=(--whatsapp) ;;
        --app) given="${2:?Missing the path to the app}"; shift ;;
    esac
    shift
done
if [[ -n $given ]]; then app=$given; else app=$(scripts/build.sh $whatsapp | tail -1); fi
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(lipo -archs "$app/Contents/MacOS/bruh-native" | tr ' ' -)
name="Bruh Native $version"
folder="$HOME/Library/Caches/bruh-build/instaladores"
out="$folder/Bruh-Native-$version-mac-$arch.dmg"
mkdir -p "$folder"
# With two disks of the same name Finder may arrange the other one.
[[ ! -e "/Volumes/$name" ]] || { echo "First eject the disk \"$name\", which is open in Finder" >&2; exit 1; }
stage=$(mktemp -d) volume=
trap '[[ -z "$volume" ]] || hdiutil detach -quiet -force "$volume" || true; rm -rf "$stage"' EXIT

codesign --verify --deep --strict "$app"
hdiutil create -quiet -volname "$name" -size "$(( $(du -sm "$app" | cut -f1) + 24 ))m" -fs HFS+ "$stage/draft.dmg"
volume=$(hdiutil attach -readwrite -noverify -noautoopen "$stage/draft.dmg" | sed -n 's|.*\(/Volumes/.*\)$|\1|p' | tail -1)
[[ -d "$volume" ]] || { echo "Could not open the disk to lay out its window" >&2; exit 1; }
mkdir "$volume/.fondo"
cp apps/desktop/mac/installer.tiff "$volume/.fondo/fondo.tiff"
# iCloud marks the files, and with those marks the signature is no longer valid.
ditto --noextattr --norsrc "$app" "$volume/Bruh Native.app"
ln -s /Applications "$volume/Aplicaciones"
cp apps/desktop/mac/AppIcon.icns "$volume/.VolumeIcon.icns"
SetFile -a C "$volume"
# Finder keeps how a window looks inside the disk itself. The measures are those of the picture; 28 more points are the title bar.
osascript - "$(basename "$volume")" >/dev/null <<'APPLESCRIPT' || { echo "Finder could not lay out the window. Allow control of it in System Settings → Privacy & Security → Automation." >&2; exit 1; }
on run {disco}
    with timeout of 60 seconds
        tell application "Finder"
            tell disk disco
                open
                tell container window
                    set current view to icon view
                    set toolbar visible to false
                    set statusbar visible to false
                    try
                        set pathbar visible to false
                    end try
                    set bounds to {300, 140, 760, 768}
                end tell
                set opciones to icon view options of container window
                set arrangement of opciones to not arranged
                set icon size of opciones to 128
                set text size of opciones to 13
                set background picture of opciones to file ".fondo:fondo.tiff"
                set position of item "Bruh Native.app" to {230, 190}
                set position of item "Aplicaciones" to {230, 438}
                update without registering applications
                delay 1
                close
            end tell
        end tell
    end timeout
end run
APPLESCRIPT
for _ in {1..10}; do [[ -s "$volume/.DS_Store" ]] && break; sleep 0.5; done
[[ -s "$volume/.DS_Store" ]] || { echo "Finder did not save the window" >&2; exit 1; }
rm -rf "$volume/.fseventsd"
sync
hdiutil detach -quiet "$volume" || { sleep 2; hdiutil detach -quiet -force "$volume"; }
volume=
rm -f "$out"
hdiutil convert -quiet "$stage/draft.dmg" -format ULMO -o "$out"
. apps/desktop/mac/sign.sh
sign "$out"

# What a user gets: the image is whole and the app inside keeps its signature.
hdiutil verify -quiet "$out"
codesign --verify --strict "$out"
mkdir "$stage/disk"
volume="$stage/disk"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$out"
good=1
codesign --verify --deep --strict "$volume/Bruh Native.app" && cmp -s "$app/Contents/MacOS/bruh-native" "$volume/Bruh Native.app/Contents/MacOS/bruh-native" \
    && [[ "$(readlink "$volume/Aplicaciones")" == /Applications && -s "$volume/.DS_Store" && -s "$volume/.fondo/fondo.tiff" ]] || good=0
hdiutil detach -quiet -force "$volume"
volume=
[[ $good == 1 ]] || { rm -f "$out"; echo "The installer came out wrong, so it was removed" >&2; exit 1; }
echo "$out"
