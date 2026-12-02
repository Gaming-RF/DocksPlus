# Shared core

The core owns all shared state and all providers: a timer started in the dock is the same timer in
the island, widget and menu bar, and rings once, in one place.

## Shared objects (SQLite WAL, one file per user) — code: `core/dp-core/src/objects/<name>.rs`
| Object | Fields | Shown in |
|---|---|---|
| Timer | id, label, duration, started_at, paused_at, state, ring_owner | Dock, Island, Widgets, MenuBar |
| Stopwatch | id, started_at, laps[], state | Dock, Widgets, MenuBar |
| Pomodoro | focus/break lengths, round, state, today's focus total | Dock, Widgets |
| Note | id, body (Markdown), updated_at | Dock, Island, Widgets, MenuBar |
| To-do | id, text, done, due, list | Dock, Widgets, MenuBar |
| Shelf item | id, file bookmark/path, added_at, source | Dock, Island, MenuBar |
| Clipboard item | id, kinds[], text, blob ref, source app, copied_at, pinned_board, sensitive, expires_at | Clipboard, Island, Dock |
| Pinboard | id, name, colour, symbol | Clipboard, Island |
| Colour | hex, picked_at | Dock, Island, MenuBar |
| Countdown date | id, title, date | Dock, Widgets, MenuBar |
| Keep Awake | on, until | Dock, Island, MenuBar |
| Layout (Tiles) | id, name, shortcut, display fingerprint, windows[] | Tiles |
| Face template | id, label, encrypted embedding | Unlock only, never synced |

Ring ownership: when a timer finishes the core picks one surface (the starter, else first visible)
to ring; the rest show it silently. Code: `core/dp-core/src/ring.rs`.

## Providers
Full table (sources per platform, intervals): `catalog/providers.toml`.
Read-only; poll only while subscribed. Each AI-usage adapter is its own file in
`core/dp-providers/src/ai_usage/` and must be checked against the tool's current version before shipping.

## Settings and presets
- One TOML settings schema in the core with every module's switches; both platforms render it.
- Module off = its providers stop and its UI is removed.
- Presets in `catalog/presets/*.json`: everyday, developer, designer, student, minimal, sysmon.
- Import/export the whole setup as one file.
