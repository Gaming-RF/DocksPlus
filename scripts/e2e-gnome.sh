#!/bin/sh
# Phase 1 gate on GNOME, isolated: private D-Bus session, temp XDG dirs, headless gnome-shell,
# dockplusd; the CLI starts a timer and we check the extension is ENABLED and sees it.
# Usage: just e2e   (needs `just build ext` first). Never touches the real session.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT INT TERM

export E2E_ROOT="$ROOT" E2E_T="$T" E2E_UUID=dockplus@gaming-rf.github.io
export XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/state"
export DOCKPLUS_DATA_DIR="$T/dockplus"
mkdir -p "$XDG_DATA_HOME/gnome-shell/extensions"
cp -r "$ROOT/gnome/extension/dist" "$XDG_DATA_HOME/gnome-shell/extensions/$E2E_UUID"

dbus-run-session -- sh "$ROOT/scripts/e2e-gnome-inner.sh"
