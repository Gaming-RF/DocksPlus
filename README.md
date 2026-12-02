# DockPlus

One app for a dock, a notch island, desktop widgets, menu bar items, window tiling, a clipboard
history, a file manager and face unlock, on macOS and GNOME. It has a shared Rust core.

Status: Phase 1 (foundation). See `docs/STATUS.md`.

## Try it on GNOME
```sh
just build && just ext
just e2e                      # headless test, leaves your session alone
just daemon                   # terminal 1
just cli timer start 5m Tea   # terminal 2
just install                  # real install; log out and in, then enable the extension
```

Contributors and agents: read `AGENTS.md` first.
