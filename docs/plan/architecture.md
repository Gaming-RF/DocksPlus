# Architecture

All logic and state live in one Rust core; each platform adds a thin native shell that only draws
and handles input. Keeps parity cheap and the GNOME extension small (GNOME breaks extension APIs ~6 months).

## Process model
| Piece | macOS | Linux (GNOME) |
|---|---|---|
| Core | `libdockplus_core` in-process via UniFFI Swift bindings (`core/dp-ffi`) | `dockplusd` user daemon (systemd user unit), `org.dockplus.Core1` on session D-Bus (`core/dp-daemon`) |
| Shell host | DockPlus.app, LSUIElement agent: Dock, Island, MenuBar, Tiles, Clipboard, Unlock | `dockplus@dockplus.app` Shell extension: Dock, Island, MenuBar, Tiles, Clipboard, desktop widgets |
| Widgets | DockPlusWidgets.appex (WidgetKit) reading App Group SQLite snapshot | drawn by extension on background layer; picker in Settings |
| Files | window in DockPlus.app | `dockplus-files` GTK4/libadwaita app |
| Settings | SwiftUI Settings window | `dockplus-settings` GTK4/libadwaita app |
| Unlock | DockPlusUnlockHelper (SMAppService) + lock-screen panel | Howdy PAM; extension draws island on unlock dialog |
| Updater | Sparkle 2 | distro packages / Flatpak / extensions.gnome.org |

COSMIC reuses `dockplusd`; its surfaces are libcosmic processes using `core/dp-client` (see `cosmic.md`).

## IPC and data flow
- One versioned API (`api/dockplus.api.toml`): commands (`timer.start`, `shelf.add`, `clip.pin`),
  queries (`timer.list`), events (`timer.changed`, `shelf.changed`, `activity.started`).
- macOS: UniFFI callbacks into Swift; one ObservableObject store per module subscribes to events.
  Widgets read a SQLite snapshot in the App Group, refreshed with `WidgetCenter.reloadTimelines`.
- Linux: D-Bus methods for commands/queries, signals for events. Extension uses `Gio.DBusProxy`;
  GTK apps use zbus.
- Clipboard and key events are captured by the shell (compositor/event taps) and pushed into the core.
- Providers run in the core on a shared scheduler and poll only while a visible surface subscribes.
- Timers do not tick over IPC: clients render remaining time from `started_at`/`duration`; the core
  sends only state changes and `timer.finished` (ADR 0002).
