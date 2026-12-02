# Module: Widgets

56 desktop widgets: real WidgetKit widgets on macOS, our own desktop layer on GNOME, same designs
and sizes. List with sizes: `catalog/widgets.toml` (entries with `desk` in `surfaces`). No Weather.

## Behaviour
- Light, Dark, plus Clear and Tinted on Tahoe; dimmed with the desktop while an app is in front.
- Times and timers count by themselves; live widgets redraw every couple of seconds.
- Same widget can be added several times with different settings (city, folder, repo, app).
- Interactive: tick a to-do, start/pause a timer, run a Command, Eject a drive.

## macOS
- `DockPlusWidgets.appex` (WidgetKit + SwiftUI); App Group container; data from a read-only SQLite snapshot the core writes.
- Counting via `Text(date, style: .timer)` / `.relative`.
- Live widgets: main app calls `WidgetCenter.shared.reloadTimelines(ofKind:)` while visible; budgets
  apply in background. Measure real refresh rate on macOS 26 before promising.
- Interactivity: App Intents (`Button(intent:)`, `Toggle(intent:)`). Per-instance config: AppIntentConfiguration.

## GNOME
- St actors on `Main.layoutManager._backgroundGroup` (below windows, above wallpaper); one per instance; positions in core.
- Edit mode: "Edit Widgets" in desktop right-click opens a gallery (GTK app); Desktop Icons NG moved aside via its D-Bus if present.
- Clear/Tinted emulated with blur + tint.
- Not on Linux: Time Machine (→ Backups via Deja Dup/Timeshift), Simulators.

## Gate (phase 6)
Snapshot tests pass for every widget × size × appearance; real refresh rate measured and documented.

**COSMIC:** layer-shell background surfaces; see `cosmic.md`.
