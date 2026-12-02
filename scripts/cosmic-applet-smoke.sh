#!/bin/sh
# Starts the COSMIC applet outside COSMIC (headless gnome-shell as the Wayland compositor, private D-Bus,
# fresh dockplusd), starts a timer from the CLI, and checks the applet registered its surface with the core.
# Proves the applet boots and its D-Bus link works; drawing inside cosmic-panel needs a real COSMIC session.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT INT TERM
export E2E_ROOT="$ROOT" E2E_T="$T" WL="dockplus-smoke-$$"
export XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" XDG_CACHE_HOME="$T/cache" DOCKPLUS_DATA_DIR="$T/dp"
dbus-run-session -- sh -eu -c '
  BIN="$E2E_ROOT/target/debug"
  "$BIN/dockplusd" </dev/null >/dev/null 2>"$E2E_T/daemon.log" & D=$!
  gnome-shell --headless --wayland --no-x11 --wayland-display "$WL" --virtual-monitor 1280x800 </dev/null >"$E2E_T/shell.log" 2>&1 & S=$!
  trap "kill \$A \$S \$D 2>/dev/null; wait 2>/dev/null" EXIT
  A=""
  i=0; until [ -S "$XDG_RUNTIME_DIR/$WL" ]; do i=$((i+1)); [ $i -gt 60 ] && { echo "no compositor"; exit 1; }; sleep 0.5; done
  WAYLAND_DISPLAY="$WL" RUST_LOG=warn "$E2E_ROOT/cosmic/target/debug/dockplus-cosmic-applet" </dev/null >"$E2E_T/applet.log" 2>&1 & A=$!
  sleep 4
  kill -0 $A 2>/dev/null || { echo "APPLET EXITED:"; tail -20 "$E2E_T/applet.log"; exit 1; }
  "$BIN/dockplus" timer start 1s Ping >/dev/null
  sleep 2.5
  OWNER=$("$BIN/dockplus" call timer.list | grep -o "ring_owner\":\"[a-z-]*" || true)
  echo "applet alive; Ping $OWNER"
  echo "$OWNER" | grep -q cosmic-panel && echo "COSMIC SMOKE PASS" || { echo "COSMIC SMOKE FAIL"; tail -20 "$E2E_T/applet.log"; exit 1; }
'
