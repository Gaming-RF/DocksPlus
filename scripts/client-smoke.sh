#!/bin/sh
# Runs dp-client's smoke example against a fresh dockplusd in a private D-Bus session.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
cargo build -q -p dp-daemon
cargo build -q -p dp-client --example client_smoke
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
DOCKPLUS_DATA_DIR="$T" dbus-run-session --config-file="$ROOT/scripts/private-bus.conf" -- sh -c '
  target/debug/dockplusd </dev/null >/dev/null 2>&1 & D=$!
  sleep 0.5
  target/debug/examples/client_smoke; R=$?
  kill $D; exit $R'
