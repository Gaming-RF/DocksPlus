# cosmic/ — COSMIC desktop shell (libcosmic, Rust)

Own Cargo workspace (libcosmic pulls iced + wgpu; keeps root builds fast). Plan: `docs/plan/cosmic.md`.

| Path | Does |
|---|---|
| `Cargo.toml` | workspace; pinned libcosmic `rev` |
| `applet/src/main_applet.rs` | applet entry (`cosmic::applet::run`) |
| `applet/src/core_link.rs` | subscription: connect to dockplusd via `dp-client`, list, events, reconnect on restart |
| `applet/src/timers_applet.rs` | Timers panel item + popup (pause/resume/cancel/dismiss, presets) |
| `applet/data/*.desktop` | `X-CosmicApplet=true` entries; file name = APP_ID |

## Rules
- Talk to the core only through `dp-client` (generated typed API; `just gen` after API changes).
- `Message` must be `Clone + Debug`: wrap non-Debug handles (see `Link`).
- Tick (1 s) only while a timer is running; otherwise idle.
- libcosmic API reference: `~/.cargo/git/checkouts/libcosmic-*/<rev>/examples/applet` after `cargo fetch`.
- Commands: `just cosmic`, `just cosmic-lint`, `just cosmic-smoke`, `just install-cosmic`.
