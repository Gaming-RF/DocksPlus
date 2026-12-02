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

# fmt check, clippy (deny warnings), generated files + map up to date
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run -q -p dp-codegen -- --check
    scripts/map.sh --check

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
    timeout -k 5 120 scripts/e2e-gnome.sh

# Install daemon, D-Bus activation, systemd unit and extension for this user (log out/in to load the extension)
install: ext
    cargo build --release -p dp-daemon -p dp-cli
    install -Dm755 target/release/dockplusd ~/.local/bin/dockplusd
    install -Dm755 target/release/dockplus ~/.local/bin/dockplus
    sed "s|@BINDIR@|$HOME/.local/bin|" packaging/linux/org.dockplus.Core1.service | install -Dm644 /dev/stdin ~/.local/share/dbus-1/services/org.dockplus.Core1.service
    sed "s|@BINDIR@|$HOME/.local/bin|" packaging/linux/dockplusd.service | install -Dm644 /dev/stdin ~/.config/systemd/user/dockplusd.service
    systemctl --user daemon-reload
    rm -rf ~/.local/share/gnome-shell/extensions/{{uuid}}
    cp -r {{ext}}/dist ~/.local/share/gnome-shell/extensions/{{uuid}}
    @echo "Installed. Log out and in, then: gnome-extensions enable {{uuid}}"

# macOS only: build the Rust core as an XCFramework, then generate the Xcode project
mac:
    scripts/build-mac-core.sh
    cd macos && xcodegen generate
