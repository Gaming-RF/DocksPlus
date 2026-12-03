#!/bin/sh
# Phase 9 gate (machine half): from the .deb into an empty HOME to a working setup (first run -> preset -> timer, dock,
# island, Files window) in under 2 minutes. Private D-Bus session, nothing installed system-wide.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
DEB=$(ls "$ROOT"/dist-pkg/dockplus_*.deb 2>/dev/null | tail -1)
[ -n "$DEB" ] || { echo "no .deb: run scripts/package-deb.sh"; exit 1; }
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
START=$(date +%s)
dpkg-deb -x "$DEB" "$T/root"
mkdir -p "$T/home"
cat > "$T/inner.sh" <<INNER
#!/bin/sh
set -eu
export HOME="$T/home" XDG_DATA_HOME="$T/home/.local/share" XDG_STATE_HOME="$T/home/.local/state" XDG_CONFIG_HOME="$T/home/.config"
B="$T/root/usr/bin"
"\$B/dockplusd" >"$T/daemon.log" 2>&1 &
D=\$!
i=0; until "\$B/dockplus" module list >/dev/null 2>&1; do i=\$((i+1)); [ \$i -lt 50 ] || { cat "$T/daemon.log"; exit 1; }; sleep 0.1; done
"\$B/dockplus" preset | grep -q "first run" || { echo "FAIL: first run not offered"; exit 1; }
"\$B/dockplus" preset everyday >/dev/null
"\$B/dockplus" preset | grep -q "first run" && { echo "FAIL: first run still offered"; exit 1; }
"\$B/dockplus" module list | tee "$T/modules.txt"
for m in dock island menubar; do grep -Eq "^on +\$m\$" "$T/modules.txt" || { echo "FAIL: \$m not on"; exit 1; }; done
"\$B/dockplus" call dock.state '{}' | grep -q '"kind":"widget"' || { echo "FAIL: dock has no tiles"; exit 1; }
"\$B/dockplus" call island.state '{}' | grep -q '"set":"everyday"' || { echo "FAIL: island set"; exit 1; }
"\$B/dockplus" timer start 5m Tea | grep -q Tea || { echo "FAIL: timer"; exit 1; }
"\$B/dockplus" unlock | grep -q "face unlock: off" || { echo "FAIL: unlock must be off"; exit 1; }
kill \$D
INNER
chmod +x "$T/inner.sh"
# Private bus (scripts/private-bus.conf): the packaged daemon only, never this machine's own dockplusd or data.
<busconfig><type>session</type><listen>unix:tmpdir=$T</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
CONF
dbus-run-session --config-file="$ROOT/scripts/private-bus.conf" -- "$T/inner.sh"
# Files opens from the package (headless GTK backend).
mkdir -p "$T/home/Documents" && : > "$T/home/Documents/a.txt"
if command -v gtk4-broadwayd >/dev/null; then
    gtk4-broadwayd :11 >/dev/null 2>&1 & BW=$!
    sleep 1
    HOME="$T/home" GDK_BACKEND=broadway BROADWAY_DISPLAY=:11 DOCKPLUS_FILES_TRACE=1 timeout 5 "$T/root/usr/bin/dockplus-files" "$T/home/Documents" >"$T/files.log" 2>&1 || true
    kill $BW 2>/dev/null || true
    grep -q "items shown" "$T/files.log" || { cat "$T/files.log"; echo "FAIL: Files did not open"; exit 1; }
fi
# The extension in the package has its schemas and metadata.
EXT="$T/root/usr/share/gnome-shell/extensions/dockplus@gaming-rf.github.io"
grep -q '"unlock-dialog"' "$EXT/metadata.json" && glib-compile-schemas --strict --dry-run "$EXT/schemas"
SECS=$(( $(date +%s) - START ))
[ "$SECS" -lt 120 ] || { echo "FAIL: took ${SECS}s"; exit 1; }
echo "CLEAN INSTALL PASS: package -> first run -> preset -> working setup in ${SECS}s (gate: < 120 s)"
