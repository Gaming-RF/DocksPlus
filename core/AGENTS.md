# core/ — Rust crates

| Crate | Does |
|---|---|
| `dp-core` | `Core` = SQLite store + event bus + API dispatch + timer scheduler thread. `Core::call(method, json)`, `Core::subscribe`. |
| `dp-daemon` | `dockplusd` (Linux): serves `Core` on session D-Bus `org.dockplus.Core1` (`Call(s,s)->s`, signal `Event(s,s)`). |
| `dp-cli` | `dockplus` CLI over D-Bus: `timer start/list/pause/resume/cancel/dismiss`, `watch`, `call`. |
| `dp-ffi` | UniFFI `DockPlusCore` for Swift (in-process on macOS). Also builds the `uniffi-bindgen` bin. |
| `dp-client` | async Rust D-Bus client (typed API generated into `src/gen/api.rs`, event + presence streams, timer format helpers). Used by COSMIC. |
| `dp-codegen` | `api/*.toml` + `design/tokens.json` → `gnome/extension/src/gen/*`, `macos/Shared/gen/*`, `core/dp-client/src/gen/*`. |

Planned: `dp-providers` (phase 2), `dp-clipboard` (2), `dp-tiles` (5), `dp-files` (7), `dp-unlock` (8).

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
