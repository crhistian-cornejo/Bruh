#!/bin/sh
# An emulator of its own for `check.sh`, with no window and no sound: `start` prints its serial, `stop` shuts it down and erases it.
# It lives in the cache, so the emulators and the phones of whoever runs this are never touched.
set -eu
out="${BRUH_ANDROID_OUT:-$HOME/Library/Caches/bruh-build/android}"
sdk="${ANDROID_SDK:-/opt/homebrew/share/android-commandlinetools}"
# Far from the ports that Android Studio takes first.
port=5584; serial="emulator-$port"; adb="$sdk/platform-tools/adb"; home="$out/avd"
case "${1:-}" in
start)
    image=$(cd "$sdk" && ls -d system-images/*/*/arm64-v8a 2>/dev/null | head -1)
    [ -n "$image" ] || { echo "There is no system image in $sdk/system-images." >&2; exit 1; }
    rm -rf "$home"; mkdir -p "$home/bruh.avd"
    printf 'avd.ini.encoding=UTF-8\npath=%s\n' "$home/bruh.avd" > "$home/bruh.ini"
    printf '%s\n' abi.type=arm64-v8a hw.cpu.arch=arm64 hw.cpu.ncore=4 hw.ramSize=3072 hw.lcd.width=1080 hw.lcd.height=2400 hw.lcd.density=420 \
        hw.keyboard=yes disk.dataPartition.size=2G "image.sysdir.1=$image/" "tag.id=$(basename "$(dirname "$image")")" > "$home/bruh.avd/config.ini"
    ANDROID_SDK_ROOT="$sdk" ANDROID_HOME="$sdk" ANDROID_AVD_HOME="$home" nohup "$sdk/emulator/emulator" -avd bruh -port $port \
        -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics > "$home/log" 2>&1 & echo $! > "$home/pid"
    for _ in $(seq 1 90); do
        [ "$("$adb" -s $serial shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { echo $serial; exit 0; }
        kill -0 "$(cat "$home/pid")" 2>/dev/null || break
        sleep 1
    done
    echo "The emulator did not start: see $home/log" >&2; exit 1 ;;
stop)
    [ -f "$home/pid" ] || exit 0
    "$adb" -s $serial emu kill > /dev/null 2>&1 || true
    for _ in $(seq 1 20); do kill -0 "$(cat "$home/pid")" 2>/dev/null || break; sleep 0.5; done
    kill "$(cat "$home/pid")" 2>/dev/null || true
    rm -rf "$home" ;;
*) echo "./emulator.sh start | stop" >&2; exit 2 ;;
esac
