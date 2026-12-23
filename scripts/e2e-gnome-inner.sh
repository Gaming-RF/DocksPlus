#!/bin/sh
# Runs inside the private D-Bus session started by e2e-gnome.sh (env: E2E_ROOT, E2E_T, E2E_UUID): timers, menubar, clipboard.
set -eu
BIN="$E2E_ROOT/target/debug"
EXT_IFACE=org.gnome.Shell.Extensions

gsettings set org.gnome.shell enabled-extensions "['$E2E_UUID']"
gsettings set org.gnome.shell welcome-dialog-last-shown-version "999"

"$BIN/dockplusd" </dev/null >/dev/null 2>"$E2E_T/daemon.log" &
DAEMON=$!
export XDG_RUNTIME_DIR="$E2E_T/run"
mkdir -m 700 -p "$XDG_RUNTIME_DIR"
WL=dp-e2e
# A desktop file for the e2e window (scripts/e2e-window.js), so the shell knows its app and the dock shows it.
mkdir -p "$XDG_DATA_HOME/applications"
printf '[Desktop Entry]\nType=Application\nName=DockPlus E2E\nExec=gjs %s\nIcon=application-x-executable\n' "$E2E_ROOT/scripts/e2e-window.js" > "$XDG_DATA_HOME/applications/io.github.gaming_rf.DockPlusE2E.desktop"
DOCKPLUS_DOCK_TRACE=1 DOCKPLUS_E2E_TABS=1 gnome-shell --headless --virtual-monitor 1280x800 --wayland --wayland-display "$WL" </dev/null >"$E2E_T/shell.log" 2>&1 &
SHELL_PID=$!
WLC=
# set -e also applies in the trap: a helper that already exited (wl-copy) must not turn a pass into exit 1.
trap 'kill $SHELL_PID $DAEMON $WLC 2>/dev/null || true; wait 2>/dev/null || true' EXIT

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

# Phase 9 first run: a fresh profile gets the welcome dialog; choosing from the CLI closes it.
"$BIN/dockplus" preset | grep -q "first run" || fail "first run not offered"
sleep 1
"$BIN/dockplus" preset keep >/dev/null || fail "preset keep"
sleep 1
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors around the welcome dialog"
echo "first run: welcome offered, closed by preset keep"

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
# Started from the CLI, so the first visible surface (alphabetical: dock, island, menubar...) rings; never "cli".
echo "$OWNER" | grep -qE 'ring_owner":"(dock|island|menubar)' || fail "no GNOME surface registered (ring owner: $OWNER)"

# Phase 2 MenuBar: the default items (overview, cpu, memory) watch providers; nothing else asks for cpu here.
timeout 8 "$BIN/dockplus" watch 2>/dev/null | grep -m1 -q '^provider.cpu ' || fail "menubar items did not watch the cpu provider"
echo "menubar: provider.cpu samples flowing"

# Phase 2 Clipboard: module on -> the extension captures a copy made in the headless shell.
# A full history first (the default cap, 1000 items): the window opens once by itself under e2e and logs its time.
# (adds need the module on; off and on again rebuilds it, so the timed open sees the full history).
"$BIN/dockplus" module on clipboard
i=0; while [ $i -lt 1000 ]; do echo "e2e history item $i with some words to search"; i=$((i+1)); done |
    while read -r line; do "$BIN/dockplus" clipboard add "$line" >/dev/null; done
"$BIN/dockplus" module off clipboard; sleep 0.5; "$BIN/dockplus" module on clipboard
for _ in $(seq 20); do [ "$(grep -c "clipboard: window shown with [1-9]" "$E2E_T/shell.log")" -ge 3 ] && break; sleep 1; done
OPEN_MS=$(grep -o 'window shown with [1-9][0-9]* rows in [0-9.]* ms' "$E2E_T/shell.log" | tail -1)
[ -n "$OPEN_MS" ] || fail "clipboard: the window did not open"
echo "clipboard: $OPEN_MS (every open: $(grep -o 'rows in [0-9.]* ms' "$E2E_T/shell.log" | awk '{print $3}' | tr '\n' ' '))"
# The first open lands in the middle of the 1000 adds: it may wait, but their events must not freeze the shell for seconds.
SLOW=$(grep -o 'rows in [0-9.]* ms' "$E2E_T/shell.log" | awk '$3 > 3000 {print $3; exit}')
[ -z "$SLOW" ] || fail "clipboard: a burst of copies held the window up for $SLOW ms (budget 3000 ms)"
# The last open is the timing gate.
ms=$(echo "$OPEN_MS" | awk '{print int($(NF-1))}')
# The target is 80 ms on a desktop GPU. Headless gnome-shell draws with llvmpipe, which compiles each new shader on
# first use (first opens take seconds) and is slower after, so only the warm open is gated, with a software budget.
[ "$ms" -le "${CLIP_OPEN_MS:-150}" ] || fail "clipboard: window took $ms ms to open (budget ${CLIP_OPEN_MS:-150} ms)"
# Double-tap Super (on by default) holds the shell's own Super handler, so one tap never flashes the overview.
for _ in 1 2 3 4 5; do grep -q 'shell Super handler held' "$E2E_T/shell.log" && break; sleep 1; done
grep -q 'shell Super handler held' "$E2E_T/shell.log" || fail "clipboard: did not take over the Super key for double-tap"
echo "clipboard: double-tap holds the shell's Super handler"
sleep 1.5
WAYLAND_DISPLAY=$WL wl-copy --foreground "dockplus e2e copy" 2>/dev/null &
WLC=$!
sleep 1.5
if [ "$(WAYLAND_DISPLAY=$WL timeout 3 wl-paste -n 2>/dev/null)" = "dockplus e2e copy" ]; then
    "$BIN/dockplus" clipboard list | grep -q "dockplus e2e copy" || fail "clipboard: shell selection set but core did not capture it"
    echo "clipboard: copy captured"
else
    echo "clipboard: SKIP capture check (wl-copy could not set the headless shell's selection)"
fi
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after phase 2 checks"

# Phase 3 Island (on by default): the pill watches the battery provider (10 s interval) for the charging activity,
# and a timer becomes a live activity.
timeout 13 "$BIN/dockplus" watch 2>/dev/null | grep -m1 -q '^provider.battery ' || fail "island did not watch the battery provider"
echo "island: provider.battery samples flowing"
"$BIN/dockplus" timer start 2m Island >/dev/null
"$BIN/dockplus" call island.activities | grep -q '"title":"Island"' || fail "island: timer is not a live activity"
echo "island: timer is a live activity"
# Every built island tab comes up once (DOCKPLUS_E2E_TABS) without errors.
TABS=$(grep -o "self-test built [0-9]* of [0-9]* tabs" "$E2E_T/shell.log" | tail -1)
[ -n "$TABS" ] || fail "island: tab self-test did not run"
set -- $TABS
[ "$3" = "$5" ] || fail "island: $TABS"
echo "island: $TABS"
. "$E2E_ROOT/scripts/e2e-lyrics.sh"
# A meeting within 10 minutes (reported like the shell's calendar feed does) is a live activity.
"$BIN/dockplus" call calendar.set_events "{\"events\":[{\"id\":\"m\",\"title\":\"Standup https://meet.google.com/abc-defg-hij\",\"start_ms\":$(( $(date +%s) * 1000 + 300000 )),\"end_ms\":$(( $(date +%s) * 1000 + 900000 )),\"all_day\":false,\"url\":null}]}" >/dev/null
"$BIN/dockplus" call island.activities | grep -q '"kind":"up_next"' || fail "island: a meeting in 5 min is not a live activity"
"$BIN/dockplus" call calendar.upcoming '{"limit":3}' | grep -q 'meet.google.com' || fail "calendar: Join link not found"
echo "island: meeting in 5 min is a live activity with a Join link"
"$BIN/dockplus" call shelf.add "{\"paths\":[\"$E2E_ROOT/README.md\"]}" | grep -q README.md || fail "shelf.add"
"$BIN/dockplus" call colour.add '{"hex":"#3a7"}' | grep -q '#33aa77' || fail "colour.add"
echo "island: shelf and colour recents work"
# Terminal popup (GJS + VTE, outside the shell): the island pins its window under the pill. Skipped without gjs / VTE.
if command -v gjs >/dev/null && gjs -c "imports.gi.versions.Vte = '3.91'; imports.gi.Vte" 2>/dev/null; then
    WAYLAND_DISPLAY=$WL gjs -m "$XDG_DATA_HOME/gnome-shell/extensions/$E2E_UUID/popup/dockplus-popup.js" terminal >"$E2E_T/popup.log" 2>&1 &
    POP=$!
    i=0
    until grep -q "DockPlus popup: placed io.github.gaming_rf.DockPlus.Terminal" "$E2E_T/shell.log"; do
        i=$((i + 1)); [ $i -gt 20 ] && { cat "$E2E_T/popup.log"; fail "terminal popup was not placed under the island"; }
        sleep 0.5
    done
    kill $POP 2>/dev/null || true
    echo "island: terminal popup placed under the pill"
else
    echo "island: SKIP terminal popup (no gjs or VTE for GTK 4)"
fi
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after phase 3 checks"

# Phase 4 Dock (on by default): first run puts the GNOME favourites into the core's dock (apps_seeded).
"$BIN/dockplus" call dock.state | grep -q '"apps_seeded":true' || fail "dock did not seed its apps"
echo "dock: apps seeded from GNOME favourites"
# Dock self-test (DOCKPLUS_E2E_TABS): every tool card builds, and a drop on the row pins / moves an app.
for _ in 1 2 3 4 5; do grep -q 'dock: self-test dropped' "$E2E_T/shell.log" && break; sleep 1; done
CARDS=$(grep -o 'self-test built [0-9]* of [0-9]* cards' "$E2E_T/shell.log" | tail -1)
set -- $CARDS; [ -n "$CARDS" ] && [ "$3" = "$5" ] || fail "dock: tool cards self-test ($CARDS)"
DROPPED=$(grep -o 'self-test dropped [^ ]* at the front' "$E2E_T/shell.log" | awk '{print $3}')
[ -n "$DROPPED" ] || fail "dock: drop self-test did not run"
sleep 1
"$BIN/dockplus" call dock.state | python3 -c 'import json,sys; s=json.load(sys.stdin); print(s["items"][0]["id"])' | grep -qx "$DROPPED" || fail "dock: dropped app is not first"
echo "dock: $CARDS; dropping $DROPPED moved it to the front"
# Every starter dock builds (face tiles, tool tiles, island tabs as cards) without a JS error.
for S in developer designer student everyday sysmon; do
    "$BIN/dockplus" call dock.apply_starter "{\"starter\":\"$S\"}" >/dev/null
    sleep 1
done
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors after building the starter docks"
echo "dock: every starter dock's tiles built"
# Every tool tile at once (quick tools, Breathe, Mic & Camera, Desktop Icons…), then back to a starter.
TOOLS='counter dictionary shortcuts calculator converter timestamp generator text_tools qr_code emoji breathe mic_camera desktop_icons sound spaces appearance lock_sleep'
"$BIN/dockplus" call dock.set_items "{\"items\":[$(for t in $TOOLS; do printf '{"kind":"widget","id":"%s"},' $t; done | sed 's/,$//')]}" >/dev/null
sleep 1
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors after building the tool tiles"
"$BIN/dockplus" call tools.run '{"tool":"converter","input":"5 km in mi","utc_offset_min":0}' | grep -q '3.106856' || fail "tools.run converter"
"$BIN/dockplus" call counter.add '{"by":2}' | grep -q '"count":2' || fail "counter.add"
"$BIN/dockplus" call dock.apply_starter '{"starter":"sysmon"}' >/dev/null
sleep 1
echo "dock: tool tiles built, tools.run answers"
# Genie: a real window minimizes into its dock icon and comes back (the shell's own animation stays off meanwhile).
if command -v gjs >/dev/null && gjs -c "imports.gi.versions.Gtk = '4.0'; imports.gi.Gtk" 2>/dev/null; then
    SET=$("$BIN/dockplus" call dock.state | python3 -c "import json,sys; s=json.load(sys.stdin)['settings']; s.update(animation='genie'); print(json.dumps({'settings': s}))")
    "$BIN/dockplus" call dock.set "$SET" >/dev/null
    WAYLAND_DISPLAY=$WL gjs "$E2E_ROOT/scripts/e2e-window.js" >"$E2E_T/window.log" 2>&1 || true
    grep -q 'genie minimize io.github.gaming_rf.DockPlusE2E' "$E2E_T/shell.log" || { cat "$E2E_T/window.log"; fail "dock: genie did not minimize the window"; }
    grep -q 'genie unminimize io.github.gaming_rf.DockPlusE2E' "$E2E_T/shell.log" || fail "dock: genie did not restore the window"
    grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors during genie"
    echo "dock: genie minimized a window into its icon and restored it"
else
    echo "dock: SKIP genie (no gjs or GTK 4)"
fi
# Too many big icons for the screen (1280x800): the dock shrinks them instead of running off the edge.
"$BIN/dockplus" call dock.state | python3 -c 'import json,sys; s=json.load(sys.stdin)
tiles=["clock","timer","now_playing","battery","note","activity","storage","network"]
items=[i for i in s["items"] if i["id"] not in tiles]+[{"kind":"widget","id":t} for t in tiles]
print(json.dumps({"items":items}))' > "$E2E_T/items.json"
"$BIN/dockplus" call dock.set_items "$(cat "$E2E_T/items.json")" >/dev/null
for POS in left bottom; do
    SET=$("$BIN/dockplus" call dock.state | python3 -c "import json,sys; s=json.load(sys.stdin)['settings']; s.update(size=96, position='$POS'); print(json.dumps({'settings': s}))")
    "$BIN/dockplus" call dock.set "$SET" >/dev/null
    sleep 2
    PLACED=$(grep -o "DockPlus dock: placed $POS [0-9x]* icon [0-9]* room [0-9]*" "$E2E_T/shell.log" | tail -1)
    [ -n "$PLACED" ] || fail "dock: no placement traced for the $POS dock"
    set -- $PLACED
    W=${5%x*}; H=${5#*x}; ICON=$7; ROOM=$9
    if [ "$POS" = bottom ]; then LEN=$W; else LEN=$H; fi
    [ "$LEN" -le "$ROOM" ] || fail "dock: $POS is $LEN px long but has $ROOM px ($PLACED)"
    # Left (752 px of room) must shrink; bottom (1264 px) fits them all, so the icons must grow back to 96.
    if [ "$POS" = left ]; then [ "$ICON" -lt 96 ] || fail "dock: left did not shrink its icons ($PLACED)"
    else [ "$ICON" -eq 96 ] || fail "dock: bottom did not grow its icons back ($PLACED)"; fi
    echo "dock: $POS fits the screen ($LEN of $ROOM px, icons 96 -> $ICON)"
done
# Far too many tiles for a left dock even at the smallest size: it splits into pages, each fitting the screen.
"$BIN/dockplus" call dock.state | python3 -c 'import json,sys; s=json.load(sys.stdin)
many=["clock","timer","now_playing","battery","note","activity","storage","network","calculator","converter","timestamp","generator","text_tools","qr_code","emoji","breathe","sound","spaces","appearance","lock_sleep","shelf","clipboard","keep_awake","color_picker","mirror","controls","mic_camera","desktop_icons"]
print(json.dumps({"items":[i for i in s["items"] if i["kind"]=="app"]+[{"kind":"widget","id":t} for t in many]}))' > "$E2E_T/many.json"
"$BIN/dockplus" call dock.set_items "$(cat "$E2E_T/many.json")" >/dev/null
LEFT=$("$BIN/dockplus" call dock.state | python3 -c "import json,sys; s=json.load(sys.stdin)['settings']; s.update(size=96, position='left'); print(json.dumps({'settings': s}))")
"$BIN/dockplus" call dock.set "$LEFT" >/dev/null
sleep 2
PLACED=$(grep -o "DockPlus dock: placed left [0-9x]* icon [0-9]* room [0-9]* pages [0-9]*" "$E2E_T/shell.log" | tail -1)
set -- $PLACED
H=${5#*x}; ROOM=$9; PAGES=${11}
[ "${PAGES:-1}" -ge 2 ] || { grep "DockPlus dock: placed" "$E2E_T/shell.log" | tail -6; "$BIN/dockplus" call dock.state | head -c 600; fail "dock: an overfull left dock did not page ($PLACED)"; }
[ "$H" -le "$ROOM" ] || fail "dock: a page is $H px long but has $ROOM px ($PLACED)"
echo "dock: overfull left dock split into $PAGES pages ($H of $ROOM px)"
"$BIN/dockplus" call dock.set_items "$(cat "$E2E_T/items.json")" >/dev/null
SET=$(printf '%s' "$SET" | python3 -c "import json,sys; s=json.load(sys.stdin); s['settings'].update(size=48); print(json.dumps(s))")
"$BIN/dockplus" call dock.set "$SET" >/dev/null
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after phase 4 checks"

# Phase 5 Tiles (off by default): on = mutter edge tiling off + Ctrl+Alt+arrows freed; off = both put back as they were.
# No gsettings writes first: the headless shell's dconf cache does not see other processes' writes, so start from defaults.
EDGE0=$(gsettings get org.gnome.mutter edge-tiling)
RRB0=$(gsettings get org.gnome.desktop.wm.preferences resize-with-right-button)
WSL0=$(gsettings get org.gnome.desktop.wm.keybindings switch-to-workspace-left)
echo "$WSL0" | grep -q "<Control><Alt>Left" || echo "tiles: note: default workspace-left has no Ctrl+Alt+Left ($WSL0)"
"$BIN/dockplus" call module.set '{"id":"tiles","on":true}' >/dev/null
sleep 2
[ "$(gsettings get org.gnome.mutter edge-tiling)" = "false" ] || fail "tiles did not turn off edge tiling"
[ "$(gsettings get org.gnome.desktop.wm.preferences resize-with-right-button)" = "true" ] || fail "tiles did not turn on right-drag resize"
"$BIN/dockplus" call tiles.grid '{"work":{"x":0,"y":32,"w":1200,"h":800},"from_col":0,"from_row":0,"to_col":2,"to_row":3}' | grep -q '"w":600' || fail "tiles.grid"
"$BIN/dockplus" call tiles.todo_split '{"work":{"x":0,"y":32,"w":1200,"h":800}}' | grep -q '"strip"' || fail "tiles.todo_split"
# Only Ctrl+Alt+Left is ours; other bindings for the same action (Ubuntu adds Super+Alt+Left) stay.
WSL=$(gsettings get org.gnome.desktop.wm.keybindings switch-to-workspace-left)
echo "$WSL" | grep -qiE "<(control|primary)><alt>left|<alt><(control|primary)>left" && fail "tiles did not free Ctrl+Alt+Left ($WSL)"
"$BIN/dockplus" call tiles.zones '{"work":{"x":0,"y":32,"w":1024,"h":736},"screen":{"x":0,"y":0,"w":1024,"h":768}}' | grep -q top_left || fail "tiles.zones"
"$BIN/dockplus" call module.set '{"id":"tiles","on":false}' >/dev/null
sleep 2
[ "$(gsettings get org.gnome.mutter edge-tiling)" = "$EDGE0" ] || fail "edge tiling not restored to $EDGE0"
[ "$(gsettings get org.gnome.desktop.wm.keybindings switch-to-workspace-left)" = "$WSL0" ] || fail "workspace shortcut is $(gsettings get org.gnome.desktop.wm.keybindings switch-to-workspace-left), not back to $WSL0"
[ "$(gsettings get org.gnome.desktop.wm.preferences resize-with-right-button)" = "$RRB0" ] || fail "right-drag resize not restored to $RRB0"
echo "tiles: GNOME tiling off while on, restored after; grid and todo strip answer"
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after phase 5 checks"

# Phase 6 Widgets (off by default): a placed Top Apps widget makes the shell fetch faces and watch processes (nothing else does).
"$BIN/dockplus" call module.set '{"id":"widgets","on":true}' >/dev/null
"$BIN/dockplus" call widgets.add '{"widget":"top_apps","size":"M","monitor":0,"x":40,"y":60}' >/dev/null || fail "widgets.add"
"$BIN/dockplus" call widgets.add '{"widget":"calendar_month","size":"S","monitor":0,"x":420,"y":60}' >/dev/null
timeout 8 "$BIN/dockplus" watch 2>/dev/null | grep -m1 -q '^provider.processes ' || fail "widgets did not watch the processes provider"
"$BIN/dockplus" call widgets.faces '{"dark":true,"utc_offset_min":0}' | grep -q '"kind":"grid"' || fail "widgets.faces"
echo "widgets: faces drawn, processes provider watched"
"$BIN/dockplus" call module.set '{"id":"widgets","on":false}' >/dev/null
sleep 1
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after phase 6 checks"
# Gates, measured headless (software rendering, no animations; a real desktop still needs a look).
cpu_ticks() { awk '{print $14 + $15}' /proc/$SHELL_PID/stat; }
idle_cpu() { a=$(cpu_ticks); sleep 15; b=$(cpu_ticks); echo "$a $b $(getconf CLK_TCK)" | awk '{printf "%.2f", ($2 - $1) / $3 / 15 * 100}'; }
# Only the dock differs between the two samples: no timers, other modules off.
for id in $("$BIN/dockplus" timer list | awk '{print $1}'); do "$BIN/dockplus" timer cancel "$id" >/dev/null || true; done
for m in island menubar clipboard dock; do "$BIN/dockplus" module off $m >/dev/null; done
sleep 3
BASE_CPU=$(idle_cpu)
"$BIN/dockplus" module on dock >/dev/null
sleep 3
DOCK_CPU=$(idle_cpu)
DOCK_COST=$(awk "BEGIN{printf \"%.2f\", $DOCK_CPU - $BASE_CPU}")
echo "gate: gnome-shell idle CPU $BASE_CPU% without the dock, $DOCK_CPU% with it shown: dock costs $DOCK_COST% (budget 0.5%)"
awk "BEGIN{exit !($DOCK_COST < 0.5)}" || fail "dock idle CPU $DOCK_COST% over the 0.5% budget"
# Widgets: six common ones spread over the desktop (earlier ones removed), against the same desktop with widgets off.
for id in $("$BIN/dockplus" call widgets.state '{}' | python3 -c 'import json,sys; print(" ".join(i["id"] for i in json.load(sys.stdin)["instances"]))'); do
    "$BIN/dockplus" call widgets.remove "{\"id\":\"$id\"}" >/dev/null
done
n=0
for w in clock calendar_month battery moon note storage; do
    "$BIN/dockplus" call widgets.add "{\"widget\":\"$w\",\"size\":\"S\",\"monitor\":0,\"x\":$(( (n % 3) * 300 + 20 )),\"y\":$(( (n / 3) * 300 + 60 ))}" >/dev/null || fail "widgets.add $w"
    n=$((n + 1))
done
"$BIN/dockplus" module on widgets >/dev/null
sleep 8
WIDGET_CPU=$(idle_cpu)
"$BIN/dockplus" module off widgets >/dev/null
sleep 3
NOWIDGET_CPU=$(idle_cpu)
WIDGET_COST=$(awk "BEGIN{printf \"%.2f\", $WIDGET_CPU - $NOWIDGET_CPU}")
echo "gate: gnome-shell idle CPU $NOWIDGET_CPU% without widgets, $WIDGET_CPU% with 6: widgets cost $WIDGET_COST% (budget 1%)"
awk "BEGIN{exit !($WIDGET_COST < 1)}" || fail "6 widgets cost $WIDGET_COST% idle CPU, over the 1% budget"
gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method $EXT_IFACE.DisableExtension "$E2E_UUID" >/dev/null
sleep 2
grep -q 'dock: gone, GNOME dash visible true' "$E2E_T/shell.log" || fail "GNOME's dash did not come back after disabling DockPlus"
echo "gate: GNOME's dash is back after disabling DockPlus"
grep -q "JS ERROR" "$E2E_T/shell.log" && fail "JS errors in shell log after disabling"
# Not failures (a headless shell has no camera, gh login…), but worth a look when something changed.
grep -h 'DockPlus' "$E2E_T/shell.log" | sed 's/^.*DockPlus/DockPlus/' | sort | uniq -c | sort -rn | head -12 | sed 's/^/log: /'
echo "E2E PASS"
