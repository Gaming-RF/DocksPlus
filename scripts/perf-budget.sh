#!/bin/sh
# Perf budget (docs/plan/perf-privacy.md): release dockplusd with the default menu bar providers watched must stay
# under the core budget (< 0.5% of one core, < 40 MB RSS). Isolated: private D-Bus, temp data dir. Usage: just perf
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SECS=${PERF_SECS:-20}
CPU_MAX=${PERF_CPU_MAX:-0.5}   # % of one core
RSS_MAX_KB=${PERF_RSS_MAX_KB:-40960}
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT INT TERM
export DOCKPLUS_DATA_DIR="$T" PERF_SECS SECS CPU_MAX RSS_MAX_KB ROOT

dbus-run-session --config-file="$ROOT/scripts/private-bus.conf" -- sh -c '
BIN="$ROOT/target/release"
"$BIN/dockplusd" 2>/dev/null &
D=$!
trap "kill $D 2>/dev/null" EXIT
sleep 0.5
# What overview + cpu + memory watch. Each watcher is a live D-Bus client: the daemon drops a
# client'"'"'s watches when it leaves the bus, which the end of this script checks.
W=
for p in cpu memory disk; do
    "$BIN/dockplus" provider "$p" 1000000 >/dev/null &
    W="$W $!"
done
trap "kill $D $W 2>/dev/null" EXIT
sleep 1
N=$(timeout 3 "$BIN/dockplus" watch 2>/dev/null | grep -c "^provider\\." || true)
[ "$N" -ge 1 ] || { echo "PERF FAIL: providers are not sampling ($N events in 3 s)"; exit 1; }
ticks() { awk "{print \$14 + \$15}" /proc/$D/stat; }
T0=$(ticks)
sleep "$SECS"
T1=$(ticks)
HZ=$(getconf CLK_TCK)
RSS=$(awk "/^VmRSS/ {print \$2}" /proc/$D/status)
CPU=$(awk -v d=$((T1 - T0)) -v hz="$HZ" -v s="$SECS" "BEGIN { printf \"%.2f\", d * 100 / hz / s }")
echo "$N provider events in 3 s; dockplusd over ${SECS}s with cpu+memory+disk watched: CPU ${CPU}% of one core (max ${CPU_MAX}), RSS ${RSS} kB (max ${RSS_MAX_KB})"
awk -v c="$CPU" -v m="$CPU_MAX" "BEGIN { exit !(c <= m) }" || { echo "PERF FAIL: CPU over budget"; exit 1; }
[ "$RSS" -le "$RSS_MAX_KB" ] || { echo "PERF FAIL: memory over budget"; exit 1; }
kill $W
sleep 1
LEFT=$(timeout 3 "$BIN/dockplus" watch 2>/dev/null | grep -c "^provider\\." || true)
[ "$LEFT" -eq 0 ] || { echo "PERF FAIL: providers still sampling after their watchers left ($LEFT events)"; exit 1; }
echo "watchers gone -> providers idle"
echo "PERF PASS"
'
