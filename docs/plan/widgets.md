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

## Status (phase 6, started 2026-12-02)
- Core: `dp-widgets` computes a face for all 56 desk widgets; 33 show real data (clocks, calendar, year dots,
  progress, countdown, moon, daylight, word of the day, today, timer, pomodoro, activity, battery, network, storage,
  disk activity, top apps, machine health, now playing, photo frame, note); 23 say which provider they still need
  (calendar, screen time, devices, sensors, Wi-Fi, backups, developer providers, lyrics, stopwatch / to-do objects).
- Gate, core half: snapshot test of every widget × size × appearance passes (`core/dp-widgets/tests`); palettes
  checked for contrast (text 4.5:1, dim 3:1; Clear / Tinted over a mid-grey wallpaper). Pixel snapshots on the
  shells and the real refresh rate (macOS) are still open.
- GNOME: cards under the windows, desktop menu "Add Widget" (by group) and "Widget Look", drag to move, right-click
  size / remove; live faces every 2 s, others each minute; clocks tick every second on their own; Clear / Tinted blur
  the wallpaper. Typechecked + bundled, not yet run in a real shell (e2e adds two widgets and checks).
- COSMIC: one Bottom-layer surface per widget; CLI to add / move (`dockplus call widgets.add ...`).
- Phase 9: Up Next, Birthdays, On This Day, Lyrics, Devices, Temperature and Fans, Wi-Fi, Backups, AI Usage,
  Dev Servers, Containers have data (providers sensors, wifi, devservers, docker, backups, devices, ai_usage).
- Phase 9: faces carry `actions` (label, API method, JSON args; "{text}" asks for text). Click runs the first,
  the card menu lists all. Stopwatch and To-do objects (`objects/stopwatch.rs`, `objects/todo.rs`, `api_todo.rs`).
- Phase 9: screen time — `screentime.focus` from the GNOME widgets module (`screen-time.ts`), `objects/usage.rs`,
  `api_screentime.rs`, sums in `dp-widgets/src/screen.rs`, faces in `faces_screen.rs`.
- Phase 9: widget jobs — `dp_widgets::jobs::for_widget` lists them from options, `api_jobs.rs` caches and asks the
  platform runner (`Core::set_job_run`), the daemon runs `dp_providers::jobs::run` and calls `Core::set_job`
  (event `widgets.data`). Commands run only on click, and only those in the widget's own options.
- Phase 9: options are data (`catalog/widget-options.toml`, `WidgetDef.options`); the Settings app draws them
  (`settings_widget_list.rs`, `settings_widget_options.rs`) and has the gallery.
- Not yet: Desktop Icons NG moved aside, dimming with the desktop, macOS WidgetKit.
