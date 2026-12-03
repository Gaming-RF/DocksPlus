# cosmic/ — COSMIC desktop shell (libcosmic, Rust)

Own Cargo workspace (libcosmic pulls iced + wgpu; keeps root builds fast). Plan: `docs/plan/cosmic.md`.

| Path | Does |
|---|---|
| `Cargo.toml` | workspace; pinned libcosmic `rev` |
| `applet/src/main_applet.rs` | applet entry (`cosmic::applet::run`) |
| `shell/src/main_shell.rs` | `dockplus-cosmic-shell island`: layer-shell surfaces (no main window); shares `core_link.rs` with the applets |
| `shell/src/island_app.rs` | Island state + update: hover dwell, grow/shrink the surface, keyboard on demand only after a click in Notes |
| `shell/src/island_tasks.rs`, `island_view.rs`, `island_tabs.rs` | core calls + events; pill and panel views; Home / Now Playing / Timer / Notes tabs |
| `shell/src/dock_*.rs` | `dockplus-cosmic-shell dock`: layer-shell dock (exclusive zone); apps via .desktop (`dock_apps.rs`), tiles + cards |
| `shell/src/widgets_*.rs` | `dockplus-cosmic-shell widgets`: one Bottom-layer surface per placed widget, drawing core faces (clocks as digital text) |
| `shell/data/*.desktop` | autostart entries for the Island, Dock and Widgets (`just install-cosmic` puts them in ~/.config/autostart) |
| `applet/src/core_link.rs` | subscription: connect to dockplusd via `dp-client`, list, events, reconnect on restart |
| `applet/src/timers_applet.rs` | Timers panel item + popup (pause/resume/cancel/dismiss, presets) |
| `applet/src/stat_applet.rs` | generic system applet `StatApplet<M: Meter>`: figure in the panel, popup lines |
| `applet/src/meters.rs`, `meters_io.rs` | one `Meter` per catalog item (overview, cpu, memory, disk, network): pure samples -> text |
| `applet/data/*.desktop` | `X-CosmicApplet=true` entries; file name = APP_ID; `Exec=dockplus-cosmic-applet <item id>` |

## Rules
- Talk to the core only through `dp-client` (generated typed API; `just gen` after API changes).
- `Message` must be `Clone + Debug`: wrap non-Debug handles (see `Link`).
- Tick (1 s) only while a timer is running; otherwise idle.
- libcosmic API reference: `~/.cargo/git/checkouts/libcosmic-*/<rev>/examples/applet` after `cargo fetch`.
- Commands: `just cosmic`, `just cosmic-lint`, `just cosmic-smoke`, `just install-cosmic`.
