# DockPlus

One app for a dock, a notch island, desktop widgets, menu bar items, window tiling, a clipboard
history, a file manager and face unlock, on macOS and GNOME. It has a shared Rust core.

Status: Phase 9 (polish + release). See `docs/STATUS.md`.

## Install (Linux: GNOME or COSMIC)
```sh
git clone <this repo> && cd DocksPlus
./install.sh --deps     # installs build packages with sudo (apt / dnf / pacman), then builds + installs
./install.sh            # later runs: no sudo, everything goes into ~/.local
./install.sh --help     # --cosmic-shell, --no-files, --desktop, --uninstall [--purge]
```
Needs Rust (https://rustup.rs). Log out and in afterwards. Customise everything in **DockPlus Settings** (app menu,
or `dockplus-settings`).

## Develop on GNOME
```sh
just build && just ext
just e2e                      # headless test, leaves your session alone
just daemon                   # terminal 1
just cli timer start 5m Tea   # terminal 2
just install                  # real install; log out and in, then enable the extension
```

Contributors and agents: read `AGENTS.md` first.
