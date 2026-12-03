#!/bin/sh
# Files smoke (phase 7 gate, app half): 10,000-item folder on GTK Broadway: loads fast, no criticals; with Chrome, scrolls end to end within 16.7 ms/frame.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'kill $B 2>/dev/null; rm -rf "$T"' EXIT
mkdir "$T/big"
i=0
while [ $i -lt 10000 ]; do : > "$T/big/file$i.txt"; i=$((i + 1)); done
gtk4-broadwayd :9 >"$T/broadway.log" 2>&1 & B=$!
sleep 1
set +e
HOME="$T" XDG_STATE_HOME="$T/state" XDG_DATA_HOME="$T/data" GDK_BACKEND=broadway BROADWAY_DISPLAY=:9 DOCKPLUS_FILES_TRACE=1 \
    timeout 8 "$ROOT/gnome/files-app/target/release/dockplus-files" "$T/big" >"$T/app.log" 2>&1
set -e
cat "$T/app.log"
grep -q "CRITICAL\|panicked" "$T/app.log" && { echo "FILES SMOKE FAIL: errors"; exit 1; }
MS=$(sed -n 's/.*10000 items shown in \([0-9]*\) ms.*/\1/p' "$T/app.log")
[ -n "$MS" ] || { echo "FILES SMOKE FAIL: the folder did not load"; exit 1; }
[ "$MS" -lt 1000 ] || { echo "FILES SMOKE FAIL: 10,000 items took $MS ms"; exit 1; }
echo "FILES SMOKE PASS ($MS ms for 10,000 items)"
# Smooth scroll: a headless Chrome (throwaway profile) attaches to Broadway so frames tick at the real rate;
# the app scrolls 120 px per frame top to bottom and reports each frame's work (update -> paint).
CHROME=$(command -v google-chrome || command -v chromium || true)
if [ -z "$CHROME" ]; then echo "FILES SMOKE: no Chrome, scroll check skipped"; exit 0; fi
HOME="$T" XDG_STATE_HOME="$T/state" GDK_BACKEND=broadway BROADWAY_DISPLAY=:9 DOCKPLUS_FILES_SCROLL_TEST=1 \
    timeout 120 "$ROOT/gnome/files-app/target/release/dockplus-files" "$T/big" >"$T/scroll.log" 2>&1 & A=$!
sleep 0.5
"$CHROME" --headless=new --user-data-dir="$T/chrome" --no-first-run --disable-gpu --window-size=1100,700 http://127.0.0.1:8089/ >/dev/null 2>&1 & C=$!
wait $A || true
kill $C 2>/dev/null || true
cat "$T/scroll.log"
LINE=$(grep "scroll:" "$T/scroll.log") || { echo "FILES SMOKE FAIL: scroll test did not finish"; exit 1; }
FRAMES=$(echo "$LINE" | sed -n 's/.* in \([0-9]*\) frames.*/\1/p')
SLOW=$(echo "$LINE" | sed -n 's/.*over 16.7 ms: \([0-9]*\).*/\1/p')
[ "$FRAMES" -gt 500 ] || { echo "FILES SMOKE FAIL: only $FRAMES frames"; exit 1; }
# Gate: at most 1% of frames slow (measured on a desktop). Shared CI runners render in software at ~2x the
# work per frame, so CI passes a looser FILES_SLOW_PCT that still catches a real regression.
PCT=${FILES_SLOW_PCT:-1}
[ $((SLOW * 100)) -le $((FRAMES * PCT)) ] || { echo "FILES SMOKE FAIL: $SLOW of $FRAMES frames over 16.7 ms (limit $PCT%)"; exit 1; }
echo "FILES SCROLL PASS ($SLOW of $FRAMES frames over 16.7 ms)"
