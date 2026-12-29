#!/bin/bash
# The desktop, already without any privilege.
cd "$HOME"
# The screen has a key, which only its own user can read.
xauth -q -f "$XAUTHORITY" add :1 . "$(mcookie)"
Xvfb :1 -screen 0 1280x800x24 -auth "$XAUTHORITY" -nolisten tcp -noreset >/run/bruh/xvfb.log 2>&1 &
screen=$!
for _ in $(seq 100); do xdpyinfo >/dev/null 2>&1 && break; sleep .1; done
xsetroot -solid '#1c1c1e'
mkdir -p .fluxbox
printf 'session.screen0.toolbar.visible: false\nsession.screen0.defaultDeco: NONE\nsession.screen0.tabs.usePixmap: false\n' > .fluxbox/init
fluxbox -rc "$HOME/.fluxbox/init" >/run/bruh/fluxbox.log 2>&1 &
# No password: nothing outside reaches it, and Bruh comes in through the system that runs this machine.
(while :; do x11vnc -display :1 -forever -shared -localhost -no6 -rfbport 5900 -nopw -noxdamage -q; sleep 1; done) >/run/bruh/vnc.log 2>&1 &
# Killed with the machine, it leaves a lock of a browser that is no longer there.
rm -f .browser/Singleton*
(while :; do
  chromium --user-data-dir="$HOME/.browser" --remote-debugging-port=9222 --no-first-run --disable-dev-shm-usage --hide-crash-restore-bubble \
    --window-position=0,0 --window-size=1280,800 --start-maximized about:blank
  sleep 1
done) >/run/bruh/browser.log 2>&1 &
trap 'pkill -TERM chromium; sleep 1; kill $screen' TERM INT
wait $screen
