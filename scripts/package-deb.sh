#!/bin/sh
# Builds dist-pkg/dockplus_<version>_<arch>.deb: daemon, CLI, Files app, unlock gate, user units, extension (system-wide).
# PAM is never edited by the package (packaging/linux/pam/README.md). Needs: cargo, node, dpkg-deb.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(dpkg --print-architecture)
UUID=dockplus@gaming-rf.github.io
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
cargo build -q --release -p dp-daemon -p dp-cli -p dp-unlock
(cd gnome/files-app && cargo build -q --release)
(cd gnome/settings-app && cargo build -q --release)
(cd gnome/extension && node build.mjs >/dev/null)
install -Dm755 target/release/dockplusd "$STAGE/usr/bin/dockplusd"
install -Dm755 target/release/dockplus "$STAGE/usr/bin/dockplus"
install -Dm755 gnome/files-app/target/release/dockplus-files "$STAGE/usr/bin/dockplus-files"
install -Dm755 target/release/dockplus-unlock-gate "$STAGE/usr/libexec/dockplus-unlock-gate"
sed "s|@BINDIR@|/usr/bin|" packaging/linux/dockplusd.service | install -Dm644 /dev/stdin "$STAGE/usr/lib/systemd/user/dockplusd.service"
sed "s|@BINDIR@|/usr/bin|" packaging/linux/org.dockplus.Core1.service | install -Dm644 /dev/stdin "$STAGE/usr/share/dbus-1/services/org.dockplus.Core1.service"
install -Dm755 gnome/settings-app/target/release/dockplus-settings "$STAGE/usr/bin/dockplus-settings"
install -Dm644 gnome/settings-app/data/io.github.gaming_rf.DockPlus.Settings.desktop "$STAGE/usr/share/applications/io.github.gaming_rf.DockPlus.Settings.desktop"
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.desktop "$STAGE/usr/share/applications/io.github.gaming_rf.DockPlus.Files.desktop"
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.metainfo.xml "$STAGE/usr/share/metainfo/io.github.gaming_rf.DockPlus.Files.metainfo.xml"
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/io.github.gaming_rf.DockPlus.Files.svg"
mkdir -p "$STAGE/usr/share/doc/dockplus"
cat > "$STAGE/usr/share/doc/dockplus/copyright" <<'COPYRIGHT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: DockPlus
Source: https://github.com/Gaming-RF/DocksPlus

Files: *
Copyright: 2026 Gaming-RF
License: GPL-3.0-or-later
 The full text is in /usr/share/common-licenses/GPL-3.
COPYRIGHT
install -Dm644 packaging/linux/pam/README.md "$STAGE/usr/share/doc/dockplus/face-unlock.md"
mkdir -p "$STAGE/usr/share/gnome-shell/extensions"
cp -r gnome/extension/dist "$STAGE/usr/share/gnome-shell/extensions/$UUID"
SIZE=$(du -sk "$STAGE/usr" | cut -f1)
mkdir -p "$STAGE/DEBIAN"
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: dockplus
Version: $VERSION
Architecture: $ARCH
Maintainer: DockPlus maintainers <noreply@users.noreply.github.com>
Installed-Size: $SIZE
Depends: libc6, libgtk-4-1 (>= 4.14), libadwaita-1-0 (>= 1.5), dbus-user-session
Recommends: gnome-shell (>= 46), gjs, gir1.2-vte-3.91
Suggests: howdy, gir1.2-gstreamer-1.0, gstreamer1.0-gtk4
Section: gnome
Priority: optional
Homepage: https://github.com/Gaming-RF/DocksPlus
Description: Dock, island, widgets, files, tiling and clipboard for GNOME
 DockPlus adds a dock, a dynamic island, desktop widgets, menu bar items, window
 tiling, clipboard history and a fast file manager. All logic runs in a small
 user daemon (dockplusd); the GNOME Shell extension only draws.
CONTROL
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
glib-compile-schemas /usr/share/gnome-shell/extensions/dockplus@gaming-rf.github.io/schemas 2>/dev/null || true
POST
chmod 755 "$STAGE/DEBIAN/postinst"
mkdir -p dist-pkg
OUT="dist-pkg/dockplus_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group -Zxz --build "$STAGE" "$OUT" >/dev/null
echo "deb: $OUT ($(du -h "$OUT" | cut -f1))"
