# DockPlus commands. The only place build/test/lint commands live. `just --list` to see all.
# Rust comes from rustup (~/.cargo/bin); /usr/bin/cargo on this machine is too old.

export PATH := env_var('HOME') + "/.cargo/bin:" + env_var('PATH')
ext := "gnome/extension"
uuid := "dockplus@gaming-rf.github.io"

default:
    @just --list

# Build all Rust crates (core, daemon, CLI, FFI, codegen)
build:
    cargo build --workspace

# Rust tests + extension typecheck
test:
    cargo test --workspace
    cd {{ext}} && npx tsc --noEmit

# fmt check, clippy (deny warnings), generated files + map up to date, release version rules
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run -q -p dp-codegen -- --check
    scripts/map.sh --check
    scripts/release-plan-test.sh

# Regenerate gen/ folders (TS + Swift clients, tokens) and Swift UniFFI bindings
gen:
    cargo run -q -p dp-codegen
    cargo build -q -p dp-ffi
    cargo run -q -p dp-ffi --bin uniffi-bindgen -- generate --library target/debug/libdockplus_core.so --language swift --out-dir macos/Shared/gen

# Rewrite docs/MAP.md (file index for agents)
map:
    scripts/map.sh

# Build the GNOME extension into gnome/extension/dist
ext:
    cd {{ext}} && (test -d node_modules || npm ci) && node build.mjs

# Run the daemon in the foreground on the real session bus
daemon: build
    target/debug/dockplusd

# CLI shortcut: just cli timer start 5m Tea
cli *args: build
    target/debug/dockplus {{args}}

# Headless GNOME Shell end-to-end test (isolated; never touches your session)
e2e: build ext
    timeout -k 5 180 scripts/e2e-gnome.sh

# Perf budget: release daemon with default menu bar providers watched (< 0.5% core, < 40 MB)
perf:
    cargo build -q --release -p dp-daemon -p dp-cli
    timeout -k 5 90 scripts/perf-budget.sh

# Install daemon + CLI, D-Bus activation and systemd user unit (shared by GNOME and COSMIC)
install-core:
    cargo build --release -p dp-daemon -p dp-cli
    install -Dm755 target/release/dockplusd ~/.local/bin/dockplusd
    install -Dm755 target/release/dockplus ~/.local/bin/dockplus
    sed "s|@BINDIR@|$HOME/.local/bin|" packaging/linux/org.dockplus.Core1.service | install -Dm644 /dev/stdin ~/.local/share/dbus-1/services/org.dockplus.Core1.service
    sed "s|@BINDIR@|$HOME/.local/bin|" packaging/linux/dockplusd.service | install -Dm644 /dev/stdin ~/.config/systemd/user/dockplusd.service
    systemctl --user daemon-reload

# GNOME: install core + extension for this user (log out/in to load the extension)
install: install-core ext
    rm -rf ~/.local/share/gnome-shell/extensions/{{uuid}}
    cp -r {{ext}}/dist ~/.local/share/gnome-shell/extensions/{{uuid}}
    @echo "Installed. Log out and in, then: gnome-extensions enable {{uuid}}"

# COSMIC applet (separate workspace in cosmic/: libcosmic is a heavy first build)
cosmic:
    cd cosmic && cargo build

# COSMIC: fmt + clippy
cosmic-lint:
    cd cosmic && cargo fmt --check && cargo clippy -- -D warnings

# COSMIC applet smoke test: boots under a headless compositor, checks its D-Bus link (isolated)
cosmic-smoke: build cosmic
    timeout -k 5 90 scripts/cosmic-applet-smoke.sh

# dp-client against a live daemon in a private D-Bus session
client-smoke:
    timeout 60 scripts/client-smoke.sh

# Install the COSMIC applets for this user (then add them in Settings > Desktop > Panel > Applets)
install-cosmic: install-core
    cd cosmic && cargo build --release
    install -Dm755 cosmic/target/release/dockplus-cosmic-applet ~/.local/bin/dockplus-cosmic-applet
    for f in cosmic/applet/data/*.desktop; do install -Dm644 "$f" ~/.local/share/applications/$(basename "$f"); done
    install -Dm755 cosmic/target/release/dockplus-cosmic-shell ~/.local/bin/dockplus-cosmic-shell
    for f in cosmic/shell/data/*.desktop; do install -Dm644 "$f" ~/.config/autostart/$(basename "$f"); done

# Files app (GTK; own workspace in gnome/files-app)
files:
    cd gnome/files-app && cargo build --release

# Files: fmt + clippy
files-lint:
    cd gnome/files-app && cargo fmt --check && cargo clippy -- -D warnings

# Files smoke: 10,000-item folder on GTK's headless Broadway backend
files-smoke: files
    timeout -k 5 200 scripts/files-smoke.sh

# Install the Files app for this user (optional: make it the folder handler with `xdg-mime default`)
install-files: files
    install -Dm755 gnome/files-app/target/release/dockplus-files ~/.local/bin/dockplus-files
    install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.desktop ~/.local/share/applications/io.github.gaming_rf.DockPlus.Files.desktop

# Settings app (GTK; own workspace in gnome/settings-app)
settings:
    cd gnome/settings-app && cargo build --release

# Settings: fmt + clippy + catalog tests
settings-lint:
    cd gnome/settings-app && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test -q

# Install the Settings app for this user
install-settings: settings
    install -Dm755 gnome/settings-app/target/release/dockplus-settings ~/.local/bin/dockplus-settings
    install -Dm644 gnome/settings-app/data/io.github.gaming_rf.DockPlus.Settings.desktop ~/.local/share/applications/io.github.gaming_rf.DockPlus.Settings.desktop

# Face unlock PAM gate (install by hand as root: packaging/linux/pam/README.md)
unlock-gate:
    cargo build --release -p dp-unlock
    @echo "Built target/release/dockplus-unlock-gate. Install steps: packaging/linux/pam/README.md"

# Release: .deb (daemon, CLI, Files, unlock gate, extension) into dist-pkg/
package-deb:
    scripts/package-deb.sh

# Release: extensions.gnome.org zip into dist-pkg/
package-ego:
    scripts/package-ego.sh

# What the next automatic release would be: version + notes (docs/release.md)
release-plan:
    scripts/release-plan.sh /dev/stderr

# Phase 9 gate: .deb -> empty HOME -> first run -> preset -> working setup, timed (< 2 min)
clean-install: package-deb
    timeout -k 5 150 scripts/clean-install-test.sh

# Translations: rebuild po/dockplus.pot (needs gettext)
pot:
    scripts/pot.sh

# macOS only: build the Rust core as an XCFramework, then generate the Xcode project
mac:
    scripts/build-mac-core.sh
    cd macos && xcodegen generate

# macOS without Xcode (Command Line Tools only): unsigned dev app in macos/build/dev, then open it
mac-dev:
    scripts/build-mac-dev.sh
    open macos/build/dev/DockPlus.app
