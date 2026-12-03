#!/usr/bin/env bash
# install.sh: build DockPlus from this checkout and install it for the current user (GNOME or COSMIC, no root needed).
#
#   ./install.sh                 detect the desktop, install core + Files + that desktop's parts
#   ./install.sh --deps          first install build packages with sudo (apt, dnf or pacman)
#   ./install.sh --desktop cosmic|gnome|none
#   ./install.sh --cosmic-shell  COSMIC: also autostart the DockPlus dock, island, widgets and clipboard history
#   ./install.sh --no-files      skip the Files app
#   ./install.sh --uninstall [--purge]   remove it again (--purge also deletes settings and data)
#
# Everything goes under ~/.local and ~/.config. Face unlock (PAM) is never set up here: see packaging/linux/pam/README.md.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
AUTOSTART="$HOME/.config/autostart"
DBUS_SVC="$HOME/.local/share/dbus-1/services/org.dockplus.Core1.service"
UNIT="$HOME/.config/systemd/user/dockplusd.service"
UUID="dockplus@gaming-rf.github.io"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/$UUID"
DATA_DIR="${DOCKPLUS_DATA_DIR:-$HOME/.local/share/dockplus}"

desktop="" deps=0 files=1 settings=1 cosmic_shell=0 uninstall=0 purge=0

say()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

usage() { sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit "${1:-0}"; }

while [ $# -gt 0 ]; do
    case "$1" in
        --deps) deps=1 ;;
        --desktop) shift; desktop="${1:-}" ;;
        --desktop=*) desktop="${1#*=}" ;;
        --cosmic-shell) cosmic_shell=1 ;;
        --no-files) files=0 ;;
        --uninstall) uninstall=1 ;;
        --purge) purge=1 ;;
        -h|--help) usage 0 ;;
        *) warn "unknown option: $1"; usage 1 ;;
    esac
    shift
done

[ "$(id -u)" -ne 0 ] || die "run this as your normal user, not root (it installs into your home)."
[ "$(uname -s)" = Linux ] || die "install.sh is for Linux. On macOS see docs/release.md."

detect_desktop() {
    local d="${XDG_CURRENT_DESKTOP:-}${XDG_SESSION_DESKTOP:-}"
    d="$(printf '%s' "$d" | tr '[:upper:]' '[:lower:]')"
    case "$d" in
        *cosmic*) echo cosmic ;;
        *gnome*|*ubuntu*|*unity*) echo gnome ;;
        *) if have cosmic-comp || have cosmic-panel; then echo cosmic
           elif have gnome-shell; then echo gnome
           else echo none; fi ;;
    esac
}
[ -n "$desktop" ] || desktop="$(detect_desktop)"
case "$desktop" in cosmic|gnome|none) ;; *) die "--desktop must be cosmic, gnome or none (got '$desktop')" ;; esac

# ---------- uninstall ----------
if [ "$uninstall" = 1 ]; then
    say "Removing DockPlus"
    if have systemctl; then
        systemctl --user disable --now dockplusd.service 2>/dev/null || true
    fi
    if have gnome-extensions; then gnome-extensions disable "$UUID" 2>/dev/null || true; fi
    rm -f "$BIN"/dockplusd "$BIN"/dockplus "$BIN"/dockplus-files "$BIN"/dockplus-settings \
          "$BIN"/dockplus-cosmic-applet "$BIN"/dockplus-cosmic-shell
    rm -f "$APPS"/io.github.gaming_rf.DockPlus.*.desktop "$AUTOSTART"/io.github.gaming_rf.DockPlus.*.desktop
    rm -f "$DBUS_SVC" "$UNIT"
    rm -rf "$EXT_DIR"
    have systemctl && systemctl --user daemon-reload 2>/dev/null || true
    if [ "$purge" = 1 ]; then
        rm -rf "$DATA_DIR"
        say "Deleted settings and data ($DATA_DIR)"
    else
        echo "Settings kept in $DATA_DIR (add --purge to delete them)."
    fi
    say "Done. Log out and in to clear anything still on screen."
    exit 0
fi

# ---------- build dependencies ----------
install_deps() {
    local pkgs=()
    if have apt-get; then
        pkgs=(build-essential pkg-config curl libgtk-4-dev libadwaita-1-dev)
        [ "$desktop" = cosmic ] && pkgs+=(libxkbcommon-dev libwayland-dev libinput-dev libudev-dev libexpat1-dev libfontconfig-dev libfreetype-dev)
        [ "$desktop" = gnome ] && pkgs+=(nodejs npm gjs gir1.2-vte-3.91)
        say "Installing build packages with apt (sudo)"
        sudo apt-get update && sudo apt-get install -y "${pkgs[@]}"
    elif have dnf; then
        pkgs=(gcc gcc-c++ make pkgconf-pkg-config curl gtk4-devel libadwaita-devel)
        [ "$desktop" = cosmic ] && pkgs+=(libxkbcommon-devel wayland-devel libinput-devel systemd-devel expat-devel fontconfig-devel freetype-devel)
        [ "$desktop" = gnome ] && pkgs+=(nodejs npm gjs vte291-gtk4)
        say "Installing build packages with dnf (sudo)"
        sudo dnf install -y "${pkgs[@]}"
    elif have pacman; then
        pkgs=(base-devel pkgconf curl gtk4 libadwaita)
        [ "$desktop" = cosmic ] && pkgs+=(libxkbcommon wayland libinput systemd-libs expat fontconfig freetype2)
        [ "$desktop" = gnome ] && pkgs+=(nodejs npm gjs vte4)
        say "Installing build packages with pacman (sudo)"
        sudo pacman -S --needed --noconfirm "${pkgs[@]}"
    else
        warn "no apt, dnf or pacman found: install a C toolchain, pkg-config, GTK 4 and libadwaita dev packages yourself."
    fi
}
[ "$deps" = 1 ] && install_deps

# Rust: rustup puts cargo in ~/.cargo/bin, which a fresh shell may not have on PATH yet.
[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
if ! have cargo; then
    die "Rust is not installed. Get it with:
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
then open a new terminal and run ./install.sh again."
fi
# Distro Rust is often too old (needs RUST_MIN); rustup's ~/.cargo/bin is preferred above.
RUST_MIN="1.88"
rust_ver="$(rustc --version 2>/dev/null | awk '{print $2}')"
if [ "$(printf '%s\n%s\n' "$RUST_MIN" "${rust_ver:-0}" | sort -V | head -1)" != "$RUST_MIN" ]; then
    die "Rust ${rust_ver:-?} ($(command -v rustc)) is too old; DockPlus needs $RUST_MIN or newer. Fix with:
    rustup update stable        (or install rustup: https://rustup.rs)"
fi
have pkg-config || die "pkg-config is missing (run ./install.sh --deps, or install it with your package manager)."

if [ "$files" = 1 ] && ! pkg-config --exists gtk4 libadwaita-1 2>/dev/null; then
    warn "GTK 4 / libadwaita dev files not found: skipping the Files app (./install.sh --deps installs them)."
    files=0
fi
pkg-config --exists gtk4 libadwaita-1 2>/dev/null || settings=0
if [ "$desktop" = cosmic ] && ! pkg-config --exists xkbcommon wayland-client 2>/dev/null; then
    die "COSMIC parts need xkbcommon and wayland dev files: run ./install.sh --deps"
fi
if [ "$desktop" = gnome ] && ! have npm; then
    die "the GNOME extension needs Node.js + npm to build: run ./install.sh --deps"
fi

say "Installing for: desktop=$desktop, files=$([ $files = 1 ] && echo yes || echo no)"
mkdir -p "$BIN" "$APPS"

# ---------- core: daemon + CLI ----------
say "Building the core (daemon + CLI); the first build takes a few minutes"
(cd "$ROOT" && cargo build --release -p dp-daemon -p dp-cli)
install -Dm755 "$ROOT/target/release/dockplusd" "$BIN/dockplusd"
install -Dm755 "$ROOT/target/release/dockplus" "$BIN/dockplus"
sed "s|@BINDIR@|$BIN|" "$ROOT/packaging/linux/org.dockplus.Core1.service" | install -Dm644 /dev/stdin "$DBUS_SVC"
sed "s|@BINDIR@|$BIN|" "$ROOT/packaging/linux/dockplusd.service" | install -Dm644 /dev/stdin "$UNIT"

# ---------- Files app ----------
if [ "$files" = 1 ]; then
    say "Building the Files app"
    (cd "$ROOT/gnome/files-app" && cargo build --release)
    install -Dm755 "$ROOT/gnome/files-app/target/release/dockplus-files" "$BIN/dockplus-files"
    install -Dm644 "$ROOT/gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.desktop" \
        "$APPS/io.github.gaming_rf.DockPlus.Files.desktop"
    install -Dm644 "$ROOT/gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.svg" \
        "$HOME/.local/share/icons/hicolor/scalable/apps/io.github.gaming_rf.DockPlus.Files.svg"
fi

# ---------- Settings app ----------
if [ "$settings" = 1 ]; then
    say "Building DockPlus Settings"
    (cd "$ROOT/gnome/settings-app" && cargo build --release)
    install -Dm755 "$ROOT/gnome/settings-app/target/release/dockplus-settings" "$BIN/dockplus-settings"
    install -Dm644 "$ROOT/gnome/settings-app/data/io.github.gaming_rf.DockPlus.Settings.desktop" \
        "$APPS/io.github.gaming_rf.DockPlus.Settings.desktop"
fi

# ---------- desktop parts ----------
case "$desktop" in
cosmic)
    say "Building the COSMIC applets (libcosmic: the first build is long)"
    (cd "$ROOT/cosmic" && cargo build --release)
    install -Dm755 "$ROOT/cosmic/target/release/dockplus-cosmic-applet" "$BIN/dockplus-cosmic-applet"
    install -Dm755 "$ROOT/cosmic/target/release/dockplus-cosmic-shell" "$BIN/dockplus-cosmic-shell"
    for f in "$ROOT"/cosmic/applet/data/*.desktop; do install -Dm644 "$f" "$APPS/$(basename "$f")"; done
    if [ "$cosmic_shell" = 1 ]; then
        mkdir -p "$AUTOSTART"
        for f in "$ROOT"/cosmic/shell/data/*.desktop; do install -Dm644 "$f" "$AUTOSTART/$(basename "$f")"; done
        echo "Dock, island and widgets start at login. Turn off COSMIC's own dock: Settings > Desktop > Dock."
    fi
    ;;
gnome)
    say "Building the GNOME extension"
    # Older npm (Ubuntu 24.04 ships npm 9) rejects the lockfile npm 10+ wrote: fall back to a plain install.
    (cd "$ROOT/gnome/extension" && { [ -d node_modules ] || npm ci --no-audit --no-fund >/dev/null 2>&1 \
        || { echo "npm ci needs npm 10+; using npm install"; npm install --no-save --no-audit --no-fund; }; } && node build.mjs)
    rm -rf "$EXT_DIR"
    mkdir -p "$(dirname "$EXT_DIR")"
    cp -r "$ROOT/gnome/extension/dist" "$EXT_DIR"
    ;;
esac

# ---------- start the daemon ----------
if have systemctl && systemctl --user show-environment >/dev/null 2>&1; then
    systemctl --user daemon-reload
    systemctl --user enable dockplusd.service >/dev/null 2>&1 || true
    systemctl --user restart dockplusd.service || warn "dockplusd did not start: journalctl --user -u dockplusd"
    have busctl && busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null 2>&1 || true
else
    warn "no systemd user session: the daemon starts on demand over D-Bus after your next login."
fi
# GNOME only sees a new extension after the next login, so `gnome-extensions enable` fails until then:
# put it in the enabled list directly and it loads at login.
enable_extension() {
    have gnome-extensions && gnome-extensions enable "$UUID" 2>/dev/null && return 0
    have gsettings || return 1
    local cur
    cur="$(gsettings get org.gnome.shell enabled-extensions 2>/dev/null)" || return 1
    case "$cur" in *"'$UUID'"*) return 0 ;; esac
    case "$cur" in
        "@as []"|"[]") cur="['$UUID']" ;;
        *) cur="${cur%]}, '$UUID']" ;;
    esac
    gsettings set org.gnome.shell enabled-extensions "$cur"
}
if [ "$desktop" = gnome ]; then
    enable_extension || warn "could not turn the extension on: after logging in run gnome-extensions enable $UUID"
    if [ "$(gsettings get org.gnome.shell disable-user-extensions 2>/dev/null)" = true ]; then
        warn "user extensions are switched off in GNOME: turn them on in the Extensions app."
    fi
fi

# ---------- check + next steps ----------
case ":$PATH:" in *":$BIN:"*) ;; *) warn "$BIN is not on your PATH yet (most distros add it at your next login)." ;; esac
if "$BIN/dockplus" module list >/dev/null 2>&1; then
    say "DockPlus core is running."
else
    warn "the core did not answer yet; it should after you log out and in."
fi

echo
say "Installed. Next:"
case "$desktop" in
cosmic)
    echo "  1. Log out and back in."
    echo "  2. Settings > Desktop > Panel > Applets: add the DockPlus applets (Timers, CPU, Memory, ...)."
    [ "$cosmic_shell" = 1 ] || echo "  (Want the DockPlus dock + island? Run ./install.sh --cosmic-shell)"
    ;;
gnome)
    echo "  1. Log out and back in."
    echo "  2. DockPlus starts with GNOME (if not: gnome-extensions enable $UUID)"
    echo "  3. Pick a starting setup in the welcome window (or: dockplus preset)."
    ;;
none)
    echo "  No GNOME or COSMIC found: the core and CLI are installed. Try: dockplus timer start 5m Tea"
    ;;
esac
[ "$settings" = 1 ] && echo "  Customise everything: 'DockPlus Settings' in your app menu (or run dockplus-settings)."
[ "$files" = 1 ] && echo "  Files app: 'DockPlus Files' in your app menu (or run dockplus-files)."
echo "  Remove everything later with: ./install.sh --uninstall"
