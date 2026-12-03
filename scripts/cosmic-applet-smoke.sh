#!/bin/sh
# Starts the COSMIC applet outside COSMIC (headless gnome-shell as the Wayland compositor, private D-Bus,
# fresh dockplusd), starts a timer from the CLI, and checks the applet registered its surface with the core.
# Proves the applet boots and its D-Bus link works; drawing inside cosmic-panel needs a real COSMIC session.
# Phase 3: also boots dockplus-cosmic-shell (Island). gnome-shell has no layer-shell, so this only proves it starts
# and links to the core (it watches the battery provider as cosmic-island); drawing needs COSMIC.
# Phase 4: same for the Dock (seeds its apps on first link). Phase 6: Widgets (watches what its faces need).
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT INT TERM
export E2E_ROOT="$ROOT" E2E_T="$T" WL="dockplus-smoke-$$"
export XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" XDG_CACHE_HOME="$T/cache" DOCKPLUS_DATA_DIR="$T/dp"
dbus-run-session --config-file="$ROOT/scripts/private-bus.conf" -- sh -eu -c '
  BIN="$E2E_ROOT/target/debug"
  "$BIN/dockplusd" </dev/null >/dev/null 2>"$E2E_T/daemon.log" & D=$!
  gnome-shell --headless --wayland --no-x11 --wayland-display "$WL" --virtual-monitor 1280x800 </dev/null >"$E2E_T/shell.log" 2>&1 & S=$!
  trap "kill \$A \$S \$D 2>/dev/null || true; wait 2>/dev/null || true" EXIT
  A=""
  i=0; until [ -S "$XDG_RUNTIME_DIR/$WL" ]; do i=$((i+1)); [ $i -gt 60 ] && { echo "no compositor"; exit 1; }; sleep 0.5; done
  WAYLAND_DISPLAY="$WL" RUST_LOG=warn "$E2E_ROOT/cosmic/target/debug/dockplus-cosmic-applet" </dev/null >"$E2E_T/applet.log" 2>&1 & A=$!
  sleep 4
  kill -0 $A 2>/dev/null || { echo "APPLET EXITED:"; tail -20 "$E2E_T/applet.log"; exit 1; }
  "$BIN/dockplus" timer start 1s Ping >/dev/null
  sleep 2.5
  OWNER=$("$BIN/dockplus" call timer.list | grep -o "ring_owner\":\"[a-z-]*" || true)
  echo "applet alive; Ping $OWNER"
  echo "$OWNER" | grep -q cosmic-panel || { echo "COSMIC SMOKE FAIL"; tail -20 "$E2E_T/applet.log"; exit 1; }
  WAYLAND_DISPLAY="$WL" RUST_LOG=warn "$E2E_ROOT/cosmic/target/debug/dockplus-cosmic-shell" island </dev/null >"$E2E_T/island.log" 2>&1 & I=$!
  trap "kill \$I \$A \$S \$D 2>/dev/null || true; wait 2>/dev/null || true" EXIT
  timeout 13 "$BIN/dockplus" watch 2>/dev/null | grep -m1 -q "^provider.battery " || { echo "COSMIC SMOKE FAIL: island did not link"; tail -20 "$E2E_T/island.log"; exit 1; }
  echo "island linked (battery watched)"
  # Phase 4: the dock seeds its apps (from COSMIC favourites, none here) on first link.
  WAYLAND_DISPLAY="$WL" RUST_LOG=warn "$E2E_ROOT/cosmic/target/debug/dockplus-cosmic-shell" dock </dev/null >"$E2E_T/dock.log" 2>&1 & K=$!
  trap "kill \$K \$I \$A \$S \$D 2>/dev/null || true; wait 2>/dev/null || true" EXIT
  sleep 4
  "$BIN/dockplus" call dock.state | grep -q "\"apps_seeded\":true" || { echo "COSMIC SMOKE FAIL: dock did not link"; tail -20 "$E2E_T/dock.log"; exit 1; }
  echo "dock linked (apps seeded)"
  # Phase 6: a placed Top Apps widget makes the widgets surface fetch faces and watch processes.
  "$BIN/dockplus" call widgets.add "{\"widget\":\"top_apps\",\"size\":\"M\",\"monitor\":0,\"x\":40,\"y\":60}" >/dev/null  # escaped double quotes: this runs inside a single-quoted sh -c
  WAYLAND_DISPLAY="$WL" RUST_LOG=warn "$E2E_ROOT/cosmic/target/debug/dockplus-cosmic-shell" widgets </dev/null >"$E2E_T/widgets.log" 2>&1 & G=$!
  trap "kill \$G \$K \$I \$A \$S \$D 2>/dev/null || true; wait 2>/dev/null || true" EXIT
  timeout 10 "$BIN/dockplus" watch 2>/dev/null | grep -m1 -q "^provider.processes " || { echo "COSMIC SMOKE FAIL: widgets did not link"; tail -20 "$E2E_T/widgets.log"; exit 1; }
  echo "widgets linked (processes watched)"
  echo "COSMIC SMOKE PASS"
'
