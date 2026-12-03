# core/ — Rust crates

| Crate | Does |
|---|---|
| `dp-core` | `Core` = SQLite store + event bus + API dispatch + timer scheduler thread. `Core::call(method, json)`, `Core::subscribe`. |
| `dp-daemon` | `dockplusd` (Linux): serves `Core` on session D-Bus `org.dockplus.Core1` (`Call(s,s)->s`, signal `Event(s,s)`). |
| `dp-cli` | `dockplus` CLI over D-Bus: `timer start/list/pause/resume/cancel/dismiss`, `watch`, `call`. |
| `dp-ffi` | UniFFI `DockPlusCore` for Swift (in-process on macOS). Also builds the `uniffi-bindgen` bin. |
| `dp-client` | async Rust D-Bus client (typed API generated into `src/gen/api.rs`, event + presence streams, timer format helpers). Used by COSMIC. |
| `dp-codegen` | `api/*.toml` + `design/tokens.json` → `gnome/extension/src/gen/*`, `macos/Shared/gen/*`, `core/dp-client/src/gen/*`. |

| `dp-providers` | read-only providers (`catalog/providers.toml`): pure `/proc` parsers + readers; `Provider::sample()` -> JSON shaped like `type.<Id>Sample`. Linux only so far. |
| `dp-media` | now playing on Linux: MPRIS players over D-Bus signals (no polling), current-player pick, controls. `dockplusd` feeds it into the core (`Core::set_media`, `set_media_control`). |
| `dp-clipboard` | pure clipboard logic: `judge` (password-manager guard, kind, secrets), search, transforms, colours, URL cleaning. Lists live in `catalog/clipboard.toml`. |

Planned: `dp-tiles` (5), `dp-files` (7), `dp-unlock` (8).

## Providers and clipboard in the core
- `provider_hub.rs` thread samples a provider only while some surface watches it (`provider.watch`); idle otherwise.
  `dockplusd` drops a D-Bus client's surfaces when it leaves the bus (`dp-daemon/src/client_surfaces.rs`).
- `api_clipboard.rs`: capture goes through `dp_clipboard::judge`; images are blobs in `<data>/clipboard/<sha256>.png`;
  secrets expire via the scheduler. Clipboard is off until `module.set clipboard on`.
- Contract test checks each provider sample's keys against its api type.

## Widgets in the core
- `dp-widgets` (pure): a Face per desk widget (kind, value, lines, bars, cells, palette) from plain inputs; time maths
  without a date library (`time.rs`). Snapshot test = every widget × size × appearance (`UPDATE_SNAPSHOTS=1`).
  `api_widgets.rs`: placed instances in settings, appearance, gallery, `widgets.faces` (gathers samples, timers,
  notes, media, photo folder listings). Widgets without a data source yet get an honest "unavailable" face.

## Tiles in the core
- `dp-tiles` (pure, no I/O): every action's rect from catalog/tiles-actions.toml, cycles, display moves, snap zones.
  `api_tiles.rs`: `tiles.place` / `tiles.zones` for shells, layouts in the kv table (`tiles.layouts`), scaled
  onto missing displays. Shells move windows; the core never sees a window handle.

## Dock in the core
- `api_dock.rs`: dock items (app / widget / folder / separator), settings (clamped), starter docks = `catalog/presets`
  dock lists (desk-only widgets dropped), recents (kv table). `folders.rs`: read-only folder listing ("downloads" = XDG).

## Island in the core
- `activities.rs`: live activities (timers, now playing, meeting, download, headphones, charging) in
  `catalog/island-tabs.toml` priority order; recomputed when their events go out and when the scheduler reaches
  `activities::next_change` (meeting soon / over), sent as `island.activities` only when they change.
- `api_calendar.rs` (events a shell reports), `api_shelf.rs` (kv list), `api_tools.rs` (keep awake in memory,
  colour recents), `api_lyrics.rs` (LRC parsing; `Core::set_lyrics_fetch` hook, dockplusd's `lyrics.rs` fetches
  from LRCLIB, its `awake.rs` holds the inhibitor).
- `api_island.rs`: island tabs, sets, signs (settings), notes (`objects/note.rs`), `media.now` / `media.control`.
- `api_todo.rs`: the shared stopwatch (kv JSON, `objects/stopwatch.rs`) and to-do list (`objects/todo.rs`).
- `api_screentime.rs`: focus stretches for screen time (`objects/usage.rs`); sums live in `dp-widgets/src/screen.rs`.
- `api_jobs.rs`: widget jobs (git, http, gh, shell) — asks the platform runner, caches results by key.

## Adding an API method
1. Add it to `api/dockplus.api.toml`.
2. Handle it in `dp-core/src/api.rs` and add it to `METHODS` (test `contract.rs` enforces both match).
3. Object logic goes in `dp-core/src/objects/<name>.rs` (pure transitions + table fns + unit tests);
   new tables are appended to `MIGRATIONS` in `store.rs` (never edit a shipped one).
4. `just gen`, then use the typed client in Swift (`DPApi`) / TS (`Api`) / Rust (`dp_client::Client`).

## Conventions
- No polling: the scheduler sleeps until the next deadline; providers poll only while subscribed.
- Events are emitted outside the state lock. Listeners may call back into `Core`.
- Errors: `dp_core::Error`, stable `code()` strings cross IPC as `"Code: message"`.
- Tests: unit tests next to code; integration in `dp-core/tests/`. Data dir override: `DOCKPLUS_DATA_DIR`.

## dp-unlock
Policy, liveness, Howdy doctor and the root PAM gate (`dockplus-unlock-gate`). Everything fails closed:
any unknown means "do not try the face", never "unlock". The gate runs as root: read user files only if owned by
the user, never follow symlinks there, never write outside /var/lib/dockplus-unlock. Spoof tests:
`tests/spoofs.rs` (synthetic heads in `tests/synth/`); a change to a liveness constant must keep them green.

## dp-files
File engine for the Files app (linked directly, ADR 0005). Every change to user files goes through
`ops::Files::run`: never overwrite (free names), undo for everything but `Delete`, which needs `confirmed`.
