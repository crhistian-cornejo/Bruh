#!/bin/sh
# Builds the app for the simulator and says where it is. `./build.sh device` checks that it also builds for a real iPhone, unsigned:
# to install it there, open Bruh.xcodeproj, choose your team and press Run.
set -eu
cd "$(dirname "$0")"
out="$HOME/Library/Caches/bruh-build/movil"
place='generic/platform=iOS Simulator'; kind=iphonesimulator
[ "${1:-}" = device ] && { place='generic/platform=iOS'; kind=iphoneos; }
xcodebuild -project Bruh.xcodeproj -scheme Bruh -configuration "${CONFIGURATION:-Debug}" -destination "$place" -derivedDataPath "$out/xcode" \
    ARCHS=arm64 CODE_SIGNING_ALLOWED=$([ "$kind" = iphoneos ] && echo NO || echo YES) -quiet build
echo "$out/xcode/Build/Products/${CONFIGURATION:-Debug}-$kind/Bruh.app"
