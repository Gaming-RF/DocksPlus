# Overview, goals, platforms

DockPlus is one app doing the jobs of eight modules — Dock, Island, Widgets, Files, Tiles, Unlock,
Clipboard, MenuBar — on macOS and Linux (GNOME and COSMIC), on one shared Rust core.
Name, icon, copy and artwork are original: never reuse ZincWolf names or assets.

## Goals
- One install, eight modules, each switchable in Settings; off = no cost.
- Shared state: notes, timers, Shelf, to-dos, Keep Awake, clipboard pins, recent colours are the same
  objects in every surface (dock, island, widgets, menu bar).
- Native look: Liquid Glass on macOS 26, frosted glass on 14–15, Shell blur on GNOME, libcosmic theme on COSMIC.
- One calm motion language: a single spring, quick, smooth, never bouncy.
- Live only when it matters: surfaces stay small until something plays, counts, charges or downloads.
- Developer breadth: AI usage, Git, GitHub, Docker, dev servers, simulators, endpoints.
- First run already looks finished (persona presets).

## Non-goals (v1)
- Mac App Store / Snap Store.
- KDE, Windows, other desktops. Linux = GNOME 46+ and COSMIC Epoch 1+.
- Writing to Git, Docker or fans: developer and sensor modules are read-only.
- Weather widget.

## Platforms
| Platform | Minimum | Shell UI | Notes |
|---|---|---|---|
| macOS | 14 Sonoma | SwiftUI + AppKit | Liquid Glass on 26, frosted on 14–15; Apple Silicon + Intel |
| Linux | GNOME 46, Wayland + X11 | GNOME Shell extension (GJS) + GTK4/libadwaita | Ubuntu 24.04+, Fedora 41+, Axon-OS first-class |
| Linux | COSMIC Epoch 1, Wayland | libcosmic applets + layer-shell surfaces (Rust) | Pop!_OS 24.04+, Fedora COSMIC; details `docs/plan/cosmic.md` |

## Open decisions
See `docs/adr/`. Undecided: icon/logo, license+pricing, min macOS (14 vs 15), ship Mac Unlock,
Linux packaging of dockplusd, launch AI tools, lyrics default, Axon-OS preinstall.
