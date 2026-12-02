#!/bin/sh
# Runs inside the private D-Bus session started by e2e-gnome.sh (env: E2E_ROOT, E2E_T, E2E_UUID).
set -eu
BIN="$E2E_ROOT/target/debug"
EXT_IFACE=org.gnome.Shell.Extensions

gsettings set org.gnome.shell enabled-extensions "['$E2E_UUID']"
gsettings set org.gnome.shell welcome-dialog-last-shown-version "999"

"$BIN/dockplusd" </dev/null >/dev/null 2>"$E2E_T/daemon.log" &
DAEMON=$!
gnome-shell --headless --virtual-monitor 1280x800 --wayland </dev/null >"$E2E_T/shell.log" 2>&1 &
SHELL_PID=$!
trap 'kill $SHELL_PID $DAEMON 2>/dev/null; wait 2>/dev/null' EXIT

info() {
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
        --method $EXT_IFACE.GetExtensionInfo "$E2E_UUID" 2>/dev/null
}
fail() {
    echo "E2E FAIL: $1"
    echo "--- shell.log (dockplus/JS lines)"; grep -iE 'dockplus|JS ERROR|error' "$E2E_T/shell.log" | tail -30
    echo "--- daemon.log"; tail -10 "$E2E_T/daemon.log"
    exit 1
}

i=0
until info | grep -q "'state': <"; do
    i=$((i + 1)); [ $i -gt 60 ] && fail "gnome-shell did not come up"
    sleep 0.5
done
sleep 2

"$BIN/dockplus" timer start 5m Tea >/dev/null || fail "CLI could not start a timer"
sleep 1.5
LIST=$("$BIN/dockplus" timer list)
echo "$LIST"
echo "$LIST" | grep -q "running .* Tea" || fail "timer not running in core"

STATE=$(info | grep -o "'state': <[0-9.]*>" || true)
ERR=$(info | grep -o "'error': <[^>]*>" || true)
echo "extension $STATE $ERR"
echo "$STATE" | grep -q "<1.0>" || fail "extension not ENABLED"
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log"

# Ring ownership proves the extension registered its surface with the core over D-Bus.
"$BIN/dockplus" timer start 1s Ping >/dev/null
sleep 2.5
OWNER=$("$BIN/dockplus" call timer.list | grep -o '"label":"Ping"[^}]*"ring_owner":"[a-z]*"' | grep -o 'ring_owner":"[a-z]*' || true)
echo "Ping finished, $OWNER"
echo "$OWNER" | grep -q menubar || fail "menubar surface not registered (ring owner: $OWNER)"
echo "E2E PASS"
